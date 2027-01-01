// SPDX-License-Identifier: GPL-2.0-or-later
// Derived from ASAP 8.0.1 (Piotr Fusik and contributors), commit
// 466f96690aefeb09e51706b793f62a16f87644f0. See upstream/ for the
// original notices, source of the 6502 players and GPL terms.
// Adapted for Fliptune: only native 8-bit modules, fixed rate, bounded
// input and emulation, fixed storage and per-player read-only lookup tables.

#include "tables.inc"

// One copy per open decoder. Both chips and every seek state share the
// same immutable arrays. No floating point or unpacking on the audio path.
typedef struct {
    int16_t sinc[1024][32];
    uint8_t poly17[16385];
} PokeyTables;

static unsigned Pokey_NextNoise(unsigned reg)
{
    return (((reg ^ (reg >> 5)) & 255) << 9) | (reg >> 8);
}

static void PokeyTables_Init(PokeyTables *t)
{
    unsigned reg = 131071;
    for (int i = 0; i < 16384; i += 2) {
        reg = Pokey_NextNoise(reg);
        t->poly17[i] = (uint8_t)(reg >> 1);
        reg = Pokey_NextNoise(reg);
        t->poly17[i + 1] = (uint8_t)(reg >> 1);
    }
    t->poly17[16384] = (uint8_t)(Pokey_NextNoise(reg) >> 1);
    // Five ternary second differences fit in a byte. Keep the previous
    // coefficient and slope in registers while rebuilding one tap. Tiles
    // of 60 phases keep the destination window smaller than 4 KiB.
    memcpy(t->sinc, sincSeed, sizeof(sincSeed));
    const uint8_t *p = sincCurve;
    for (int block = 4; block < 1024; block += 60) {
        for (int j = 0; j < 32; ++j) {
            int value = t->sinc[block - 1][j];
            int slope = value - t->sinc[block - 2][j];
            for (int i = block; i < block + 60; i += 5) {
                unsigned x = sincExpand[*p++];
                slope += (int)(x & 3) - 1;
                t->sinc[i][j]     = (value += slope);
                slope += (int)(x >> 2 & 3) - 1;
                t->sinc[i + 1][j] = (value += slope);
                slope += (int)(x >> 4 & 3) - 1;
                t->sinc[i + 2][j] = (value += slope);
                slope += (int)(x >> 6 & 3) - 1;
                t->sinc[i + 3][j] = (value += slope);
                slope += (int)(x >> 8) - 1;
                t->sinc[i + 4][j] = (value += slope);
            }
        }
    }
}

#include "players.inc"
typedef struct ASAP ASAP;
typedef struct ASAPInfo ASAPInfo;
typedef enum { ASAPSampleFormat_U8, ASAPSampleFormat_S16_L_E, ASAPSampleFormat_S16_B_E } ASAPSampleFormat;
static int FuInt_Min(int x, int y)
{
    return x < y ? x : y;
}
typedef struct ASAPModuleTransfer ASAPModuleTransfer;
typedef struct ASAPMptSamples ASAPMptSamples;

typedef enum {
    NmiStatus_RESET,
    NmiStatus_ON_V_BLANK,
    NmiStatus_WAS_V_BLANK
} NmiStatus;

typedef enum {
    ASAPModuleType_SAP_B,
    ASAPModuleType_SAP_C,
    ASAPModuleType_SAP_D,
    ASAPModuleType_SAP_S,
    ASAPModuleType_CMC,
    ASAPModuleType_CM3,
    ASAPModuleType_CMR,
    ASAPModuleType_CMS,
    ASAPModuleType_DLT,
    ASAPModuleType_MPT,
    ASAPModuleType_MD1,
    ASAPModuleType_MD2,
    ASAPModuleType_RMT,
    ASAPModuleType_TMC,
    ASAPModuleType_TM2,
    ASAPModuleType_FC,
    ASAPModuleType_D15
} ASAPModuleType;
typedef struct Cpu6502 Cpu6502;
typedef struct PokeyChannel PokeyChannel;
typedef struct Pokey Pokey;
typedef struct PokeyPair PokeyPair;

struct ASAPModuleTransfer {
    uint8_t const *source;
    int sourceOffset;
    uint8_t *output;
    int outputOffset;
    int addressDiff;
    int sourceEnd;
    bool invalid;
};

static void ASAPModuleTransfer_WriteByte(ASAPModuleTransfer *self, int value);

static void ASAPModuleTransfer_WriteWord(ASAPModuleTransfer *self, int value);

static void ASAPModuleTransfer_WriteBytes(ASAPModuleTransfer *self, uint8_t const *source, int offset, int count);

static int ASAPModuleTransfer_ReadWord(ASAPModuleTransfer *self);

static void ASAPModuleTransfer_Copy(ASAPModuleTransfer *self, int count);

static void ASAPModuleTransfer_RelocateBytes(ASAPModuleTransfer *self, int lowOffset, int highOffset, int count, int shift);

static void ASAPModuleTransfer_RelocateLowHigh(ASAPModuleTransfer *self, int count);

static void ASAPModuleTransfer_RelocateWords(ASAPModuleTransfer *self, int count);

static void ASAPModuleTransfer_TransferModule(ASAPModuleTransfer *self, const ASAPInfo *info, int sourceEnd, bool header, bool rmtNames);

struct ASAPMptSamples {
    uint8_t content[12320];
    int contentLength;
    bool is15kHz;
};
struct Cpu6502 {
    ASAP *asap;
    uint8_t memory[65536];
    int cycle;
    uint16_t pc;
    int a;
    int x;
    int y;
    int s;
    int nz;
    int c;
    int vdi;
};

static void Cpu6502_Reset(Cpu6502 *self);

static int Cpu6502_Peek(const Cpu6502 *self, int addr);

static void Cpu6502_Poke(Cpu6502 *self, int addr, int data);

static int Cpu6502_PeekReadModifyWrite(Cpu6502 *self, int addr);

static int Cpu6502_Pull(Cpu6502 *self);

static void Cpu6502_PullFlags(Cpu6502 *self);

static void Cpu6502_Push(Cpu6502 *self, int data);

static void Cpu6502_PushPc(Cpu6502 *self);

static void Cpu6502_PushFlags(Cpu6502 *self, int b);

static void Cpu6502_AddWithCarry(Cpu6502 *self, int data);

static void Cpu6502_SubtractWithCarry(Cpu6502 *self, int data);

static int Cpu6502_ArithmeticShiftLeft(Cpu6502 *self, int addr);

static int Cpu6502_RotateLeft(Cpu6502 *self, int addr);

static int Cpu6502_LogicalShiftRight(Cpu6502 *self, int addr);

static int Cpu6502_RotateRight(Cpu6502 *self, int addr);

static int Cpu6502_Decrement(Cpu6502 *self, int addr);

static int Cpu6502_Increment(Cpu6502 *self, int addr);

static void Cpu6502_ExecuteIrq(Cpu6502 *self, int b);

static void Cpu6502_CheckIrq(Cpu6502 *self);

static void Cpu6502_Shx(Cpu6502 *self, int addr, int data);

/**
 * Runs 6502 emulation for the specified number of Atari scanlines.
 * Each scanline is 114 cycles, of which 9 are taken by ANTIC for memory refresh.
 * @param self This <code>Cpu6502</code>.
 */
static void Cpu6502_DoFrame(Cpu6502 *self, int cycleLimit);

struct PokeyChannel {
    int audf;
    int audc;
    int periodCycles;
    int tickCycle;
    int timerCycle;
    int mute;
    int out;
    int delta;
};

static void PokeyChannel_Initialize(PokeyChannel *self);

static void PokeyChannel_AddDelta(const PokeyChannel *self, Pokey *pokey, const PokeyPair *pokeys, int cycle, int delta);

static void PokeyChannel_Slope(PokeyChannel *self, Pokey *pokey, const PokeyPair *pokeys, int cycle);

static void PokeyChannel_DoTick(PokeyChannel *self, Pokey *pokey, const PokeyPair *pokeys, int cycle, int ch);

static void PokeyChannel_SlopeDown(PokeyChannel *self, Pokey *pokey, const PokeyPair *pokeys, int cycle);

static void PokeyChannel_DoStimer(PokeyChannel *self, Pokey *pokey, const PokeyPair *pokeys, int cycle, int reload);

static void PokeyChannel_SetMute(PokeyChannel *self, bool enable, int mask, int cycle);

static void PokeyChannel_SetAudc(PokeyChannel *self, Pokey *pokey, const PokeyPair *pokeys, int data, int cycle);

static void PokeyChannel_EndFrame(PokeyChannel *self, int cycle);

struct Pokey {
    PokeyChannel channels[4];
    int audctl;
    int skctl;
    int irqst;
    bool init;
    int divCycles;
    int reloadCycles1;
    int reloadCycles3;
    int polyIndex;
    int deltaBufferLength;
    int deltaBuffer[920];
    int sumDACInputs;
    int sumDACOutputs;
    int iirRate;
    int iirAcc;
    int trailing;
    const int16_t (*sinc)[32];
    const uint8_t *poly17;
};

static void Pokey_Bind(Pokey *self, const PokeyTables *tables)
{
    self->sinc = tables->sinc;
    self->poly17 = tables->poly17;
}

static const int16_t Pokey_COMPRESSED_SUMS[61] = { 0, 35, 73, 111, 149, 189, 228, 266, 304, 342, 379, 415, 450, 484, 516, 546,
    575, 602, 628, 652, 674, 695, 715, 733, 750, 766, 782, 796, 809, 822, 834, 846,
    856, 867, 876, 886, 894, 903, 911, 918, 926, 933, 939, 946, 952, 958, 963, 969,
    974, 979, 984, 988, 993, 997, 1001, 1005, 1009, 1013, 1016, 1019, 1023 };

static void Pokey_StartFrame(Pokey *self);

static void Pokey_Initialize(Pokey *self, int sampleRate);

static void Pokey_AddDelta(Pokey *self, const PokeyPair *pokeys, int cycle, int delta, bool muted);

static void Pokey_AddExternalDelta(Pokey *self, const PokeyPair *pokeys, int cycle, int delta);

/**
 * Fills <code>DeltaBuffer</code> up to <code>cycleLimit</code> based on the current Audf/Audc/Audctl values.
 * @param self This <code>Pokey</code>.
 */
static void Pokey_GenerateUntilCycle(Pokey *self, const PokeyPair *pokeys, int cycleLimit);

static void Pokey_EndFrame(Pokey *self, const PokeyPair *pokeys, int cycle);

static bool Pokey_IsSilent(const Pokey *self);

static void Pokey_Mute(Pokey *self, int mask);

static void Pokey_InitMute(Pokey *self, int cycle);

static int Pokey_Poke(Pokey *self, const PokeyPair *pokeys, int addr, int data, int cycle);

static int Pokey_CheckIrq(Pokey *self, int cycle, int nextEventCycle);

static int Pokey_StoreSample(Pokey *self, uint8_t *buffer, int bufferOffset, int i, ASAPSampleFormat format);

static void Pokey_AccumulateTrailing(Pokey *self, int i);

struct PokeyPair {
    int extraPokeyMask;
    Pokey basePokey;
    Pokey extraPokey;
    int sampleRate;
    int sampleFactor;
    int sampleOffset;
    int readySamplesStart;
    int readySamplesEnd;
};
static int PokeyPair_GetSampleFactor(const PokeyPair *self, int clock);

static void PokeyPair_Initialize(PokeyPair *self, bool ntsc, bool stereo, int sampleRate);

static int PokeyPair_Poke(PokeyPair *self, int addr, int data, int cycle);

static int PokeyPair_Peek(const PokeyPair *self, int addr, int cycle);

static void PokeyPair_StartFrame(PokeyPair *self);

static int PokeyPair_EndFrame(PokeyPair *self, int cycle);

/**
 * Fills buffer with samples from <code>DeltaBuffer</code>.
 * @param self This <code>PokeyPair</code>.
 */
static int PokeyPair_Generate(PokeyPair *self, uint8_t *buffer, int bufferOffset, int blocks, ASAPSampleFormat format);

static bool PokeyPair_IsSilent(const PokeyPair *self);

/**
 * Information about a music file.
 */
struct ASAPInfo {
    char title[128];
    int remaining;
    int channels;
    int songs;
    int defaultSong;
    int durations[32];
    bool loops[32];
    bool ntsc;
    ASAPModuleType type;
    ASAPModuleType originalType;
    int fastplay;
    int music;
    int init;
    int player;
    int covoxAddr;
    int headerLen;
    int mptSongBugExtra;
    uint8_t songPos[32];
};
struct ASAP {
    int nextEventCycle;
    Cpu6502 cpu;
    int nextScanlineCycle;
    NmiStatus nmist;
    int consol;
    uint8_t covox[4];
    PokeyPair pokeys;
    ASAPInfo moduleInfo;
    int mptSamplesPage;
    bool mptSamples15kHz;
    int mptSamplesCurrentAddress;
    bool mptSamplesSecondNibble;
    int nextPlayerCycle;
    int tmcPerFrameCounter;
    int currentSong;
    int currentDuration;
    int blocksPlayed;
    int silenceCycles;
    int silenceCyclesCounter;
    bool gtiaOrCovoxPlayedThisFrame;
    int currentSampleRate;
};
static int ASAP_GetFrameCycles(const ASAP *self);

static int ASAP_PeekHardware(const ASAP *self, int addr);

static void ASAP_PokeHardware(ASAP *self, int addr, int data);

static void ASAP_StoreJsr(ASAP *self, int addr, int target);

static void ASAP_Call6502(ASAP *self, int target);

static void ASAP_Call6502PreservingRegisters(ASAP *self, int target);

static void ASAP_Call6502Player(ASAP *self);

static bool ASAP_IsIrq(const ASAP *self);

static void ASAP_HandleEvent(ASAP *self);

static void ASAP_Do6502Cycles(ASAP *self, int cycles);

static int ASAP_Do6502Frame(ASAP *self);

static int ASAP_DoCycles(ASAP *self, int cycles);

static int ASAP_DoFrame(ASAP *self);

static bool ASAP_Do6502Init(ASAP *self, int pc, int a, int x, int y);

static bool ASAP_RestartSong(ASAP *self, int muteMask);

static int ASAP_MillisecondsToBlocks(const ASAP *self, int milliseconds);
static int ASAP_GenerateAt(ASAP *self, uint8_t *buffer, int bufferOffset, int bufferLen, ASAPSampleFormat format);

static uint8_t const *ASAP6502_GetPlayerRoutine(const ASAPInfo *info);
static bool ASAPInfo_IsValidChar(int c)
{
    return c >= ' ' && c <= '|' && c != '`' && c != '{';
}

static int ASAPInfo_GetWord(uint8_t const *array, int i)
{
    return array[i] + (array[i + 1] << 8);
}
static void ASAPModuleTransfer_WriteByte(ASAPModuleTransfer *self, int value)
{
    if ((unsigned)self->outputOffset >= 65536 || self->invalid) { self->invalid = true; return; }
    self->output[self->outputOffset++] = (uint8_t) value;
}

static void ASAPModuleTransfer_WriteWord(ASAPModuleTransfer *self, int value)
{
    ASAPModuleTransfer_WriteByte(self, value & 0xff);
    ASAPModuleTransfer_WriteByte(self, value >> 8);
}

static void ASAPModuleTransfer_WriteBytes(ASAPModuleTransfer *self, uint8_t const *source, int offset, int count)
{
    if (self->invalid || offset < 0 || count < 0 || offset > self->sourceEnd - count ||
        self->outputOffset < 0 || self->outputOffset > 65536 - count) { self->invalid = true; return; }
    memcpy(self->output + self->outputOffset, source + offset, count);
    self->outputOffset += count;
}

static int ASAPModuleTransfer_ReadWord(ASAPModuleTransfer *self)
{
    if (self->invalid || self->sourceOffset < 0 || self->sourceOffset > self->sourceEnd - 2) {
        self->invalid = true;
        self->sourceOffset += 2;
        return 0;
    }
    int value = ASAPInfo_GetWord(self->source, self->sourceOffset);
    self->sourceOffset += 2;
    return value;
}

static void ASAPModuleTransfer_Copy(ASAPModuleTransfer *self, int count)
{
    ASAPModuleTransfer_WriteBytes(self, self->source, self->sourceOffset, count);
    self->sourceOffset += count;
}

static void ASAPModuleTransfer_RelocateBytes(ASAPModuleTransfer *self, int lowOffset, int highOffset, int count, int shift)
{
    lowOffset += self->sourceOffset;
    highOffset += self->sourceOffset;
    if (count < 0 || lowOffset < 0 || highOffset < 0 ||
        lowOffset > self->sourceEnd - count || highOffset > self->sourceEnd - count) {
        self->invalid = true;
        return;
    }
    for (int i = 0; i < count; i++) {
        int address = self->source[lowOffset + i] + (self->source[highOffset + i] << 8);
        if (address != 0 && address != 0xffff)
            address += self->addressDiff;
        ASAPModuleTransfer_WriteByte(self, address >> shift & 0xff);
    }
    self->sourceOffset += count;
}

static void ASAPModuleTransfer_RelocateLowHigh(ASAPModuleTransfer *self, int count)
{
    ASAPModuleTransfer_RelocateBytes(self, 0, count, count, 0);
    ASAPModuleTransfer_RelocateBytes(self, -count, 0, count, 8);
}

static void ASAPModuleTransfer_RelocateWords(ASAPModuleTransfer *self, int count)
{
    while (!self->invalid && --count >= 0) {
        int address = ASAPModuleTransfer_ReadWord(self);
        if (address != 0 && address != 0xffff)
            address += self->addressDiff;
        ASAPModuleTransfer_WriteWord(self, address);
    }
}

static void ASAPModuleTransfer_TransferModule(ASAPModuleTransfer *self, const ASAPInfo *info, int sourceEnd, bool header, bool rmtNames)
{
    self->sourceOffset += 2;
    int startAddr = ASAPModuleTransfer_ReadWord(self);
    int endAddr = ASAPModuleTransfer_ReadWord(self);
    self->addressDiff = info->music < 0 ? 0 : info->music - startAddr;
    if (header) {
        ASAPModuleTransfer_WriteWord(self, 0xffff);
        ASAPModuleTransfer_WriteWord(self, startAddr + self->addressDiff);
        ASAPModuleTransfer_WriteWord(self, endAddr + self->addressDiff);
    }
    switch (info->originalType) {
    case ASAPModuleType_CMC:
    case ASAPModuleType_CM3:
    case ASAPModuleType_CMR:
    case ASAPModuleType_CMS:
        ASAPModuleTransfer_Copy(self, 20);
        ASAPModuleTransfer_RelocateLowHigh(self, 64);
        break;
    case ASAPModuleType_DLT:
        break;
    case ASAPModuleType_MPT:
    case ASAPModuleType_MD1:
    case ASAPModuleType_MD2:
        ;
        int trackAddr[5];
        trackAddr[4] = 0;
        for (int i = 0; i < 96; i++) {
            int address = ASAPModuleTransfer_ReadWord(self);
            if (address != 0) {
                address += self->addressDiff;
                if (trackAddr[4] == 0)
                    trackAddr[4] = address;
            }
            ASAPModuleTransfer_WriteWord(self, address);
        }
        if (trackAddr[4] == 0)
            trackAddr[4] = endAddr + 1 + self->addressDiff;
        ASAPModuleTransfer_Copy(self, 256);
        for (int ch = 0; ch < 4; ch++) {
            int address = self->source[self->sourceOffset + ch] + (self->source[self->sourceOffset + 4 + ch] << 8) + self->addressDiff;
            trackAddr[ch] = address;
            ASAPModuleTransfer_WriteByte(self, address & 0xff);
        }
        for (int ch = 0; ch < 4; ch++)
            ASAPModuleTransfer_WriteByte(self, trackAddr[ch] >> 8);
        self->sourceOffset += 8;
        if (info->mptSongBugExtra != 0) {
            int track0Len = trackAddr[1] - trackAddr[0];
            ASAPModuleTransfer_Copy(self, 2 + track0Len);
            for (int ch = 1; ch < 4; ch++) {
                int trackLen = trackAddr[ch + 1] - trackAddr[ch];
                if (trackLen <= track0Len) {
                    ASAPModuleTransfer_Copy(self, trackLen);
                    self->sourceOffset += track0Len - trackLen;
                }
                else {
                    ASAPModuleTransfer_Copy(self, track0Len);
                    for (; trackLen > track0Len; trackLen--)
                        ASAPModuleTransfer_WriteByte(self, 0xff);
                }
            }
        }
        break;
    case ASAPModuleType_RMT:
        ;
        int startOffset = self->sourceOffset;
        int channels = self->source[startOffset + 3] - '0';
        ASAPModuleTransfer_Copy(self, 8);
        int patternLowAddr = ASAPInfo_GetWord(self->source, startOffset + 10);
        int patternHighAddr = ASAPInfo_GetWord(self->source, startOffset + 12);
        int songAddr = ASAPInfo_GetWord(self->source, startOffset + 14);
        ASAPModuleTransfer_RelocateWords(self, (patternLowAddr - startAddr - 8) >> 1);
        ASAPModuleTransfer_RelocateLowHigh(self, patternHighAddr - patternLowAddr);
        ASAPModuleTransfer_Copy(self, songAddr - startAddr + startOffset - self->sourceOffset);
        int songEnd = endAddr + 1 - startAddr + startOffset;
        while (!self->invalid && self->sourceOffset < songEnd) {
            int songLineLen = FuInt_Min(channels, songEnd - self->sourceOffset);
            if (songLineLen >= 4 && self->source[self->sourceOffset] == 0xfe) {
                ASAPModuleTransfer_Copy(self, 2);
                ASAPModuleTransfer_RelocateWords(self, 1);
                songLineLen -= 4;
            }
            ASAPModuleTransfer_Copy(self, songLineLen);
        }
        if (!rmtNames)
            return;
        if (sourceEnd >= songEnd + 5)
            ASAPModuleTransfer_RelocateWords(self, 2);
        break;
    case ASAPModuleType_TMC:
        ASAPModuleTransfer_Copy(self, 32);
        ASAPModuleTransfer_RelocateLowHigh(self, 64);
        ASAPModuleTransfer_RelocateLowHigh(self, 128);
        break;
    case ASAPModuleType_TM2:
        ASAPModuleTransfer_Copy(self, 128);
        ASAPModuleTransfer_RelocateBytes(self, 0, 0x280, 128, 0);
        ASAPModuleTransfer_RelocateLowHigh(self, 256);
        ASAPModuleTransfer_RelocateBytes(self, -640, 0, 128, 8);
        break;
    default:
        return;
    }
    ASAPModuleTransfer_Copy(self, sourceEnd - self->sourceOffset);
}

static void ASAPMptSamples_Relocate(ASAPMptSamples *self, int music, int musicLast)
{
    int start = (self->content[0] << 8) - 0x20;
    if ((musicLast < start || music >= start + self->contentLength) && start >= 0xf00)
        return;
    int h = 0xfe0 + self->contentLength <= music ? 0x10 : (0xd020 - self->contentLength) >> 8;
    h -= self->content[0];
    for (int i = 0; i < 32; i++) {
        if (self->content[i] != 0)
            self->content[i] += h;
    }
}

static int ASAP_GetFrameCycles(const ASAP *self)
{
    return self->moduleInfo.ntsc ? 29868 : 35568;
}

static int ASAP_PeekHardware(const ASAP *self, int addr)
{
    switch (addr & 0xff1f) {
    case 0xd014:
        return self->moduleInfo.ntsc ? 0xf : 1;
    case 0xd01f:
        return ~self->consol & 0xf;
    case 0xd20a:
    case 0xd21a:
    case 0xd20e:
    case 0xd21e:
        return PokeyPair_Peek(&self->pokeys, addr, self->cpu.cycle);
    case 0xd20c:
    case 0xd21c:
    case 0xd20f:
    case 0xd21f:
        return 0xff;
    case 0xd40b:
    case 0xd41b:
        ;
        int cycle = self->cpu.cycle;
        if (cycle > ASAP_GetFrameCycles(self))
            return 0;
        return cycle / 228;
    case 0xd40f:
    case 0xd41f:
        switch (self->nmist) {
        case NmiStatus_RESET:
            return 0x1f;
        case NmiStatus_WAS_V_BLANK:
            return 0x5f;
        default:
            return self->cpu.cycle < 28291 ? 0x1f : 0x5f;
        }
    default:
        return self->cpu.memory[(uint16_t) addr];
    }
}

static void ASAP_PokeHardware(ASAP *self, int addr, int data)
{
    if (addr >> 8 == 0xd2) {
        int t = PokeyPair_Poke(&self->pokeys, addr, data, self->cpu.cycle);
        if (self->nextEventCycle > t)
            self->nextEventCycle = t;
    }
    else if ((addr & 0xff0f) == 0xd40a) {
        int x = self->cpu.cycle % 114;
        self->cpu.cycle += (x <= 106 ? 106 : 220) - x;
    }
    else if ((addr & 0xff0f) == 0xd40f) {
        self->nmist = self->cpu.cycle < 28292 ? NmiStatus_ON_V_BLANK : NmiStatus_RESET;
    }
    else if ((addr & 0xff00) == self->moduleInfo.covoxAddr) {
        addr &= 3;
        Pokey *pokey = addr == 0 || addr == 3 ? &self->pokeys.basePokey : &self->pokeys.extraPokey;
        int delta = data - self->covox[addr];
        if (delta != 0) {
            Pokey_AddExternalDelta(pokey, &self->pokeys, self->cpu.cycle, delta << 17);
            self->covox[addr] = (uint8_t) data;
            self->gtiaOrCovoxPlayedThisFrame = true;
        }
    }
    else if ((addr & 0xff1f) == 0xd01f) {
        int delta = ((self->consol & 8) - (data & 8)) << 20;
        if (delta != 0) {
            int cycle = self->cpu.cycle;
            Pokey_AddExternalDelta(&self->pokeys.basePokey, &self->pokeys, cycle, delta);
            Pokey_AddExternalDelta(&self->pokeys.extraPokey, &self->pokeys, cycle, delta);
            self->gtiaOrCovoxPlayedThisFrame = true;
        }
        self->consol = data;
    }
    else
        self->cpu.memory[(uint16_t) addr] = (uint8_t) data;
}

static void ASAP_StoreJsr(ASAP *self, int addr, int target)
{
    self->cpu.memory[(uint16_t) addr] = 0x20;
    self->cpu.memory[addr + 1] = (uint8_t) target;
    self->cpu.memory[addr + 2] = (uint8_t) (target >> 8);
}

static void ASAP_Call6502(ASAP *self, int target)
{
    ASAP_StoreJsr(self, 0xd200, target);
    self->cpu.memory[53763] = 0xd2;
    self->cpu.pc = 0xd200;
}

static void ASAP_Call6502PreservingRegisters(ASAP *self, int target)
{
    Cpu6502_PushPc(&self->cpu);
    self->cpu.memory[0xd200] = 0x8;
    self->cpu.memory[53761] = 0x48;
    self->cpu.memory[53762] = 0x8a;
    self->cpu.memory[53763] = 0x48;
    self->cpu.memory[53764] = 0x98;
    self->cpu.memory[53765] = 0x48;
    ASAP_StoreJsr(self, 53766, target);
    self->cpu.memory[53769] = 0x68;
    self->cpu.memory[53770] = 0xa8;
    self->cpu.memory[53771] = 0x68;
    self->cpu.memory[53772] = 0xaa;
    self->cpu.memory[53773] = 0x68;
    self->cpu.memory[53774] = 0x40;
    self->cpu.pc = 0xd200;
}

static void ASAP_Call6502Player(ASAP *self)
{
    int player = self->moduleInfo.player;
    switch (self->moduleInfo.type) {
    case ASAPModuleType_SAP_B:
        ASAP_Call6502(self, player);
        break;
    case ASAPModuleType_SAP_C:
    case ASAPModuleType_CMC:
    case ASAPModuleType_CM3:
    case ASAPModuleType_CMR:
    case ASAPModuleType_CMS:
        ASAP_Call6502(self, player + 6);
        break;
    case ASAPModuleType_SAP_D:
        if (player >= 0)
            ASAP_Call6502PreservingRegisters(self, player);
        break;
    case ASAPModuleType_SAP_S:
        ;
        int i = self->cpu.memory[0x45] - 1;
        self->cpu.memory[0x45] = (uint8_t) i;
        if (i == 0)
            self->cpu.memory[0xb07b] = (uint8_t) (self->cpu.memory[0xb07b] + 1);
        break;
    case ASAPModuleType_DLT:
        ASAP_Call6502(self, player + 0x103);
        break;
    case ASAPModuleType_MPT:
    case ASAPModuleType_RMT:
    case ASAPModuleType_TM2:
    case ASAPModuleType_FC:
        ASAP_Call6502(self, player + 3);
        break;
    case ASAPModuleType_MD1:
    case ASAPModuleType_MD2:
        ASAP_Call6502PreservingRegisters(self, player + 3);
        break;
    case ASAPModuleType_TMC:
        if (--self->tmcPerFrameCounter <= 0) {
            self->tmcPerFrameCounter = self->cpu.memory[self->moduleInfo.music + 0x1f];
            ASAP_Call6502(self, player + 3);
        }
        else
            ASAP_Call6502(self, player + 6);
        break;
    case ASAPModuleType_D15:
        if (self->cpu.cycle < 1254 || self->mptSamplesCurrentAddress >> 8 >= self->cpu.memory[self->moduleInfo.music + 0x10 + self->currentSong])
            break;
        int b = self->cpu.memory[self->mptSamplesCurrentAddress];
        if (self->mptSamplesSecondNibble) {
            self->mptSamplesCurrentAddress++;
            self->mptSamplesSecondNibble = false;
        }
        else {
            b >>= 4;
            self->mptSamplesSecondNibble = true;
        }
        PokeyPair_Poke(&self->pokeys, 0xd201, b | 0xf0, self->cpu.cycle);
        break;
    }
}

static bool ASAP_IsIrq(const ASAP *self)
{
    return self->pokeys.basePokey.irqst != 0xff;
}

static void ASAP_HandleEvent(ASAP *self)
{
    int cycle = self->cpu.cycle;
    if (cycle >= self->nextScanlineCycle) {
        if (cycle - self->nextScanlineCycle < 50)
            self->cpu.cycle = cycle += 9;
        self->nextScanlineCycle += 114;
        if (cycle >= self->nextPlayerCycle) {
            ASAP_Call6502Player(self);
            self->nextPlayerCycle += 114 * self->moduleInfo.fastplay;
        }
    }
    int nextEventCycle = self->nextScanlineCycle;
    nextEventCycle = Pokey_CheckIrq(&self->pokeys.basePokey, cycle, nextEventCycle);
    nextEventCycle = Pokey_CheckIrq(&self->pokeys.extraPokey, cycle, nextEventCycle);
    self->nextEventCycle = nextEventCycle;
}

static void ASAP_Do6502Cycles(ASAP *self, int cycles)
{
    self->nextEventCycle = 0;
    self->nextScanlineCycle = 0;
    self->nmist = self->nmist == NmiStatus_RESET ? NmiStatus_ON_V_BLANK : NmiStatus_WAS_V_BLANK;
    Cpu6502_DoFrame(&self->cpu, cycles);
    self->cpu.cycle -= cycles;
    if (self->nextPlayerCycle != 0x800000)
        self->nextPlayerCycle -= cycles;
    for (int i = 3;; i >>= 1) {
        PokeyChannel_EndFrame(&self->pokeys.basePokey.channels[i], cycles);
        PokeyChannel_EndFrame(&self->pokeys.extraPokey.channels[i], cycles);
        if (i == 0)
            break;
    }
}

static int ASAP_Do6502Frame(ASAP *self)
{
    int cycles = ASAP_GetFrameCycles(self);
    ASAP_Do6502Cycles(self, cycles);
    return cycles;
}

static int ASAP_DoCycles(ASAP *self, int cycles)
{
    self->gtiaOrCovoxPlayedThisFrame = false;
    PokeyPair_StartFrame(&self->pokeys);
    ASAP_Do6502Cycles(self, cycles);
    PokeyPair_EndFrame(&self->pokeys, cycles);
    return cycles;
}

static int ASAP_DoFrame(ASAP *self)
{
    return ASAP_DoCycles(self, ASAP_GetFrameCycles(self));
}

static bool ASAP_Do6502Init(ASAP *self, int pc, int a, int x, int y)
{
    self->cpu.pc = (uint16_t)pc;
    self->cpu.a = a & 0xff;
    self->cpu.x = x & 0xff;
    self->cpu.y = y & 0xff;
    self->cpu.memory[0xd200] = 0xd2;
    self->cpu.memory[0x1fe] = 255;
    self->cpu.memory[0x1ff] = 209;
    self->cpu.s = 0xfd;
    for (int frame = 0; frame < 50; frame++) {
        if (rnd_cancelled()) return false;
        ASAP_Do6502Frame(self);
        if (self->cpu.pc == 0xd200)
            return true;
    }
    return false;
}

static void ASAP_MutePokeyChannels(ASAP *self, int mask)
{
    Pokey_Mute(&self->pokeys.basePokey, mask);
    Pokey_Mute(&self->pokeys.extraPokey, mask >> 4);
}

static bool ASAP_RestartSong(ASAP *self, int muteMask)
{
    self->nextPlayerCycle = 0x800000;
    self->blocksPlayed = 0;
    self->silenceCyclesCounter = self->silenceCycles;
    Cpu6502_Reset(&self->cpu);
    self->nmist = NmiStatus_ON_V_BLANK;
    self->consol = 8;
    self->covox[0] = 0x80;
    self->covox[1] = 0x80;
    self->covox[2] = 0x80;
    self->covox[3] = 0x80;
    PokeyPair_Initialize(&self->pokeys, self->moduleInfo.ntsc, self->moduleInfo.channels > 1, self->currentSampleRate);
    ASAP_MutePokeyChannels(self, 0xff);
    int player = self->moduleInfo.player;
    int music = self->moduleInfo.music;
    switch (self->moduleInfo.type) {
    case ASAPModuleType_SAP_B:
        if (!ASAP_Do6502Init(self, self->moduleInfo.init, self->currentSong, 0, 0))
            return false;
        break;
    case ASAPModuleType_SAP_C:
    case ASAPModuleType_CMC:
    case ASAPModuleType_CM3:
    case ASAPModuleType_CMR:
    case ASAPModuleType_CMS:
        if (!ASAP_Do6502Init(self, player + 3, 0x70, music, music >> 8))
            return false;
        if (!ASAP_Do6502Init(self, player + 3, 0x0, self->currentSong, 0))
            return false;
        break;
    case ASAPModuleType_SAP_D:
    case ASAPModuleType_SAP_S:
        self->cpu.pc = self->moduleInfo.init;
        self->cpu.a = self->currentSong;
        self->cpu.x = 0x0;
        self->cpu.y = 0x0;
        self->cpu.s = 0xff;
        break;
    case ASAPModuleType_DLT:
        if (!ASAP_Do6502Init(self, player + 0x100, 0x0, 0x0, self->moduleInfo.songPos[self->currentSong]))
            return false;
        break;
    case ASAPModuleType_MPT:
    case ASAPModuleType_MD1:
    case ASAPModuleType_MD2:
        if (!ASAP_Do6502Init(self, player, 0x0, music >> 8, music))
            return false;
        if (self->moduleInfo.type != ASAPModuleType_MPT) {
            if (!ASAP_Do6502Init(self, player, 0x3, self->mptSamplesPage - 1, 0xe0))
                return false;
        }
        if (!ASAP_Do6502Init(self, player, 0x2, self->moduleInfo.songPos[self->currentSong], 0))
            return false;
        if (self->moduleInfo.type == ASAPModuleType_MPT)
            break;
        self->cpu.pc = player;
        self->cpu.a = self->moduleInfo.type == ASAPModuleType_MD1 ? 0x5 : 0x6;
        self->cpu.x = self->mptSamples15kHz ? 1 : 0;
        self->cpu.s = 0xff;
        break;
    case ASAPModuleType_RMT:
        if (!ASAP_Do6502Init(self, player, self->moduleInfo.songPos[self->currentSong], music, music >> 8))
            return false;
        break;
    case ASAPModuleType_TMC:
    case ASAPModuleType_TM2:
        if (!ASAP_Do6502Init(self, player, 0x70, music >> 8, music))
            return false;
        if (!ASAP_Do6502Init(self, player, 0x0, self->currentSong, 0))
            return false;
        self->tmcPerFrameCounter = 1;
        break;
    case ASAPModuleType_FC:
        if (!ASAP_Do6502Init(self, player, self->currentSong, 0, 0))
            return false;
        break;
    case ASAPModuleType_D15:
        self->mptSamplesCurrentAddress = self->cpu.memory[self->moduleInfo.music + self->currentSong] << 8;
        self->mptSamplesSecondNibble = false;
        self->cpu.memory[0xd200] = 0xd2;
        self->cpu.pc = 0xd200;
        break;
    }
    ASAP_MutePokeyChannels(self, muteMask);
    self->nextPlayerCycle = 0;
    return true;
}

static bool ASAP_PlaySong(ASAP *self, int song, int duration)
{
    if (song < 0 || song >= self->moduleInfo.songs)
        return false;
    self->currentSong = song;
    self->currentDuration = duration;
    return ASAP_RestartSong(self, 0);
}

static int ASAP_MillisecondsToBlocks(const ASAP *self, int milliseconds)
{
    int64_t ms = milliseconds;
    return (int) (ms * self->currentSampleRate / 1000);
}

static int ASAP_GenerateAt(ASAP *self, uint8_t *buffer, int bufferOffset, int bufferLen, ASAPSampleFormat format)
{
    if (self->silenceCycles > 0 && self->silenceCyclesCounter <= 0)
        return 0;
    int blockShift = self->moduleInfo.channels - (format == ASAPSampleFormat_U8 ? 1 : 0);
    int bufferBlocks = bufferLen >> blockShift;
    if (self->currentDuration > 0) {
        int remainingBlocks = ASAP_MillisecondsToBlocks(self, self->currentDuration) - self->blocksPlayed;
        if (bufferBlocks > remainingBlocks)
            bufferBlocks = remainingBlocks;
    }
    int block = 0;
    for (;;) {
        int blocks = PokeyPair_Generate(&self->pokeys, buffer, bufferOffset + (block << blockShift), bufferBlocks - block, format);
        self->blocksPlayed += blocks;
        block += blocks;
        if (block >= bufferBlocks)
            break;
        int cycles = ASAP_DoFrame(self);
        if (self->silenceCycles > 0) {
            if (PokeyPair_IsSilent(&self->pokeys) && !self->gtiaOrCovoxPlayedThisFrame) {
                self->silenceCyclesCounter -= cycles;
                if (self->silenceCyclesCounter <= 0)
                    break;
            }
            else
                self->silenceCyclesCounter = self->silenceCycles;
        }
    }
    return block << blockShift;
}

static uint8_t const *ASAP6502_GetPlayerRoutine(const ASAPInfo *info)
{
    switch (info->type) {
    case ASAPModuleType_CMC:
        return FuResource_cmc_obx;
    case ASAPModuleType_CM3:
        return FuResource_cm3_obx;
    case ASAPModuleType_CMR:
        return FuResource_cmr_obx;
    case ASAPModuleType_CMS:
        return FuResource_cms_obx;
    case ASAPModuleType_DLT:
        return FuResource_dlt_obx;
    case ASAPModuleType_MPT:
    case ASAPModuleType_MD1:
    case ASAPModuleType_MD2:
        return FuResource_mpt_obx;
    case ASAPModuleType_RMT:
        return info->channels == 1 ? FuResource_rmt4_obx : FuResource_rmt8_obx;
    case ASAPModuleType_TMC:
        return FuResource_tmc_obx;
    case ASAPModuleType_TM2:
        return FuResource_tm2_obx;
    default:
        return NULL;
    }
}

static void Cpu6502_Reset(Cpu6502 *self)
{
    self->cycle = 0;
    self->nz = 0;
    self->c = 0;
    self->vdi = 0;
}

static int Cpu6502_Peek(const Cpu6502 *self, int addr)
{
    if ((addr & 0xf900) == 0xd000)
        return ASAP_PeekHardware(self->asap, addr);
    else
        return self->memory[(uint16_t) addr];
}

static void Cpu6502_Poke(Cpu6502 *self, int addr, int data)
{
    if ((addr & 0xf900) == 0xd000)
        ASAP_PokeHardware(self->asap, addr, data);
    else
        self->memory[(uint16_t) addr] = (uint8_t) data;
}

static int Cpu6502_PeekReadModifyWrite(Cpu6502 *self, int addr)
{
    if (addr >> 8 == 0xd2) {
        self->cycle--;
        int data = ASAP_PeekHardware(self->asap, addr);
        ASAP_PokeHardware(self->asap, addr, data);
        self->cycle++;
        return data;
    }
    return self->memory[(uint16_t) addr];
}

static int Cpu6502_Pull(Cpu6502 *self)
{
    int s = (self->s + 1) & 0xff;
    self->s = s;
    return self->memory[0x100 + s];
}

static void Cpu6502_PullFlags(Cpu6502 *self)
{
    int data = Cpu6502_Pull(self);
    self->nz = ((data & 0x80) << 1) + (~data & 0x2);
    self->c = data & 1;
    self->vdi = data & 76;
}

static void Cpu6502_Push(Cpu6502 *self, int data)
{
    int s = self->s;
    self->memory[0x100 + s] = (uint8_t) data;
    self->s = (s - 1) & 0xff;
}

static void Cpu6502_PushPc(Cpu6502 *self)
{
    Cpu6502_Push(self, self->pc >> 8);
    Cpu6502_Push(self, self->pc & 0xff);
}

static void Cpu6502_PushFlags(Cpu6502 *self, int b)
{
    int nz = self->nz;
    b += ((nz | nz >> 1) & 0x80) + self->vdi + self->c;
    if ((nz & 0xff) == 0)
        b += 0x2;
    Cpu6502_Push(self, b);
}

static void Cpu6502_AddWithCarry(Cpu6502 *self, int data)
{
    int a = self->a;
    int vdi = self->vdi;
    int tmp = a + data + self->c;
    self->nz = tmp & 0xff;
    if ((vdi & 0x8) == 0) {
        self->vdi = (vdi & 12) + ((~(data ^ a) & (a ^ tmp)) >> 1 & 0x40);
        self->c = tmp >> 8;
        self->a = self->nz;
    }
    else {
        int al = (a & 0xf) + (data & 0xf) + self->c;
        if (al >= 10) {
            tmp += al < 26 ? 6 : -10;
            if (self->nz != 0)
                self->nz = (tmp & 0x80) + 1;
        }
        self->vdi = (vdi & 12) + ((~(data ^ a) & (a ^ tmp)) >> 1 & 0x40);
        if (tmp >= 0xa0) {
            self->c = 1;
            self->a = (tmp - 0xa0) & 0xff;
        }
        else {
            self->c = 0;
            self->a = tmp;
        }
    }
}

static void Cpu6502_SubtractWithCarry(Cpu6502 *self, int data)
{
    int a = self->a;
    int vdi = self->vdi;
    int borrow = self->c - 1;
    int tmp = a - data + borrow;
    int al = (a & 0xf) - (data & 0xf) + borrow;
    self->vdi = (vdi & 12) + (((data ^ a) & (a ^ tmp)) >> 1 & 0x40);
    self->c = tmp >= 0 ? 1 : 0;
    self->nz = self->a = tmp & 0xff;
    if ((vdi & 0x8) != 0) {
        if (al < 0)
            self->a += al < -10 ? 10 : -6;
        if (self->c == 0)
            self->a = (self->a - 0x60) & 0xff;
    }
}

static int Cpu6502_ArithmeticShiftLeft(Cpu6502 *self, int addr)
{
    int data = Cpu6502_PeekReadModifyWrite(self, addr);
    self->c = data >> 7;
    data = data << 1 & 0xff;
    Cpu6502_Poke(self, addr, data);
    return data;
}

static int Cpu6502_RotateLeft(Cpu6502 *self, int addr)
{
    int data = (Cpu6502_PeekReadModifyWrite(self, addr) << 1) + self->c;
    self->c = data >> 8;
    data &= 0xff;
    Cpu6502_Poke(self, addr, data);
    return data;
}

static int Cpu6502_LogicalShiftRight(Cpu6502 *self, int addr)
{
    int data = Cpu6502_PeekReadModifyWrite(self, addr);
    self->c = data & 1;
    data >>= 1;
    Cpu6502_Poke(self, addr, data);
    return data;
}

static int Cpu6502_RotateRight(Cpu6502 *self, int addr)
{
    int data = (self->c << 8) + Cpu6502_PeekReadModifyWrite(self, addr);
    self->c = data & 1;
    data >>= 1;
    Cpu6502_Poke(self, addr, data);
    return data;
}

static int Cpu6502_Decrement(Cpu6502 *self, int addr)
{
    int data = (Cpu6502_PeekReadModifyWrite(self, addr) - 1) & 0xff;
    Cpu6502_Poke(self, addr, data);
    return data;
}

static int Cpu6502_Increment(Cpu6502 *self, int addr)
{
    int data = (Cpu6502_PeekReadModifyWrite(self, addr) + 1) & 0xff;
    Cpu6502_Poke(self, addr, data);
    return data;
}

static void Cpu6502_ExecuteIrq(Cpu6502 *self, int b)
{
    Cpu6502_PushPc(self);
    Cpu6502_PushFlags(self, b);
    self->vdi |= 0x4;
    self->pc = self->memory[0xfffe] + (self->memory[0xffff] << 8);
}

static void Cpu6502_CheckIrq(Cpu6502 *self)
{
    if ((self->vdi & 0x4) == 0 && ASAP_IsIrq(self->asap)) {
        self->cycle += 7;
        Cpu6502_ExecuteIrq(self, 0x20);
    }
}

static void Cpu6502_Shx(Cpu6502 *self, int addr, int data)
{
    addr += self->memory[self->pc++];
    int hi = self->memory[self->pc++];
    data &= hi + 1;
    if (addr >= 0x100)
        hi = data - 1;
    addr = (addr + hi * 256) & 65535;
    Cpu6502_Poke(self, addr, data);
}

static void Cpu6502_DoFrame(Cpu6502 *self, int cycleLimit)
{
    while (self->cycle < cycleLimit) {
        if (self->cycle >= self->asap->nextEventCycle) {
            ASAP_HandleEvent(self->asap);
            Cpu6502_CheckIrq(self);
        }
        int data = self->memory[self->pc++];
        static const uint8_t OPCODE_CYCLES[256] = { 7, 6, 2, 8, 3, 3, 5, 5, 3, 2, 2, 2, 4, 4, 6, 6,
            2, 5, 2, 8, 4, 4, 6, 6, 2, 4, 2, 7, 4, 4, 7, 7,
            6, 6, 2, 8, 3, 3, 5, 5, 4, 2, 2, 2, 4, 4, 6, 6,
            2, 5, 2, 8, 4, 4, 6, 6, 2, 4, 2, 7, 4, 4, 7, 7,
            6, 6, 2, 8, 3, 3, 5, 5, 3, 2, 2, 2, 3, 4, 6, 6,
            2, 5, 2, 8, 4, 4, 6, 6, 2, 4, 2, 7, 4, 4, 7, 7,
            6, 6, 2, 8, 3, 3, 5, 5, 4, 2, 2, 2, 5, 4, 6, 6,
            2, 5, 2, 8, 4, 4, 6, 6, 2, 4, 2, 7, 4, 4, 7, 7,
            2, 6, 2, 6, 3, 3, 3, 3, 2, 2, 2, 2, 4, 4, 4, 4,
            2, 6, 2, 6, 4, 4, 4, 4, 2, 5, 2, 5, 5, 5, 5, 5,
            2, 6, 2, 6, 3, 3, 3, 3, 2, 2, 2, 2, 4, 4, 4, 4,
            2, 5, 2, 5, 4, 4, 4, 4, 2, 4, 2, 4, 4, 4, 4, 4,
            2, 6, 2, 8, 3, 3, 5, 5, 2, 2, 2, 2, 4, 4, 6, 6,
            2, 5, 2, 8, 4, 4, 6, 6, 2, 4, 2, 7, 4, 4, 7, 7,
            2, 6, 2, 8, 3, 3, 5, 5, 2, 2, 2, 2, 4, 4, 6, 6,
            2, 5, 2, 8, 4, 4, 6, 6, 2, 4, 2, 7, 4, 4, 7, 7 };
        self->cycle += OPCODE_CYCLES[data];
        int addr = 0;
        switch (data) {
        case 0x0:
            self->pc++;
            Cpu6502_ExecuteIrq(self, 0x30);
            continue;
        case 0x1:
        case 0x3:
        case 0x21:
        case 0x23:
        case 0x41:
        case 0x43:
        case 0x61:
        case 0x63:
        case 0x81:
        case 0x83:
        case 0xa1:
        case 0xa3:
        case 0xc1:
        case 0xc3:
        case 0xe1:
        case 0xe3:
            addr = (self->memory[self->pc++] + self->x) & 0xff;
            addr = self->memory[(uint16_t) addr] + (self->memory[(addr + 1) & 0xff] << 8);
            break;
        case 0x2:
        case 0x12:
        case 0x22:
        case 0x32:
        case 0x42:
        case 0x52:
        case 0x62:
        case 0x72:
        case 0x92:
        case 0xb2:
        case 0xd2:
        case 0xf2:
            self->pc--;
            self->cycle = self->asap->nextEventCycle;
            continue;
        case 0x4:
        case 0x44:
        case 0x64:
        case 0x14:
        case 0x34:
        case 0x54:
        case 0x74:
        case 0xd4:
        case 0xf4:
        case 0x80:
        case 0x82:
        case 0x89:
        case 0xc2:
        case 0xe2:
            self->pc++;
            continue;
        case 0x5:
        case 0x6:
        case 0x7:
        case 0x24:
        case 0x25:
        case 0x26:
        case 0x27:
        case 0x45:
        case 0x46:
        case 0x47:
        case 0x65:
        case 0x66:
        case 0x67:
        case 0x84:
        case 0x85:
        case 0x86:
        case 0x87:
        case 0xa4:
        case 0xa5:
        case 0xa6:
        case 0xa7:
        case 0xc4:
        case 0xc5:
        case 0xc6:
        case 0xc7:
        case 0xe4:
        case 0xe5:
        case 0xe6:
        case 0xe7:
            addr = self->memory[self->pc++];
            break;
        case 0x8:
            Cpu6502_PushFlags(self, 0x30);
            continue;
        case 0x9:
        case 0x29:
        case 0x49:
        case 0x69:
        case 0xa0:
        case 0xa2:
        case 0xa9:
        case 0xc0:
        case 0xc9:
        case 0xe0:
        case 0xe9:
        case 0xeb:
            addr = self->pc++;
            break;
        case 0xa:
            self->c = self->a >> 7;
            self->nz = self->a = self->a << 1 & 0xff;
            continue;
        case 0xb:
        case 0x2b:
            self->nz = self->a &= self->memory[self->pc++];
            self->c = self->nz >> 7;
            continue;
        case 0xc:
            self->pc += 2;
            continue;
        case 0xd:
        case 0xe:
        case 0xf:
        case 0x2c:
        case 0x2d:
        case 0x2e:
        case 0x2f:
        case 0x4d:
        case 0x4e:
        case 0x4f:
        case 0x6c:
        case 0x6d:
        case 0x6e:
        case 0x6f:
        case 0x8c:
        case 0x8d:
        case 0x8e:
        case 0x8f:
        case 0xac:
        case 0xad:
        case 0xae:
        case 0xaf:
        case 0xcc:
        case 0xcd:
        case 0xce:
        case 0xcf:
        case 0xec:
        case 0xed:
        case 0xee:
        case 0xef:
            addr = self->memory[self->pc++];
            addr += self->memory[self->pc++] << 8;
            break;
        case 0x10:
            if (self->nz < 0x80)
                break;
            self->pc++;
            continue;
        case 0x11:
        case 0x31:
        case 0x51:
        case 0x71:
        case 0xb1:
        case 0xb3:
        case 0xd1:
        case 0xf1:
            ;
            int zp = self->memory[self->pc++];
            addr = self->memory[zp] + self->y;
            if (addr >= 0x100)
                self->cycle++;
            addr = (addr + (self->memory[(zp + 1) & 0xff] << 8)) & 0xffff;
            break;
        case 0x13:
        case 0x33:
        case 0x53:
        case 0x73:
        case 0x91:
        case 0xd3:
        case 0xf3:
            addr = self->memory[self->pc++];
            addr = (self->memory[(uint16_t) addr] + (self->memory[(addr + 1) & 0xff] << 8) + self->y) & 0xffff;
            break;
        case 0x15:
        case 0x16:
        case 0x17:
        case 0x35:
        case 0x36:
        case 0x37:
        case 0x55:
        case 0x56:
        case 0x57:
        case 0x75:
        case 0x76:
        case 0x77:
        case 0x94:
        case 0x95:
        case 0xb4:
        case 0xb5:
        case 0xd5:
        case 0xd6:
        case 0xd7:
        case 0xf5:
        case 0xf6:
        case 0xf7:
            addr = (self->memory[self->pc++] + self->x) & 0xff;
            break;
        case 0x18:
            self->c = 0;
            continue;
        case 0x19:
        case 0x39:
        case 0x59:
        case 0x79:
        case 0xb9:
        case 0xbb:
        case 0xbe:
        case 0xbf:
        case 0xd9:
        case 0xf9:
            addr = self->memory[self->pc++] + self->y;
            if (addr >= 0x100)
                self->cycle++;
            addr = (addr + (self->memory[self->pc++] << 8)) & 0xffff;
            break;
        case 0x1b:
        case 0x3b:
        case 0x5b:
        case 0x7b:
        case 0x99:
        case 0xdb:
        case 0xfb:
            addr = self->memory[self->pc++] + self->y;
            addr = (addr + (self->memory[self->pc++] << 8)) & 0xffff;
            break;
        case 0x1c:
        case 0x3c:
        case 0x5c:
        case 0x7c:
        case 0xdc:
        case 0xfc:
            if (self->memory[self->pc] + self->x >= 0x100)
                self->cycle++;
            self->pc += 2;
            continue;
        case 0x1d:
        case 0x3d:
        case 0x5d:
        case 0x7d:
        case 0xbc:
        case 0xbd:
        case 0xdd:
        case 0xfd:
            addr = self->memory[self->pc++] + self->x;
            if (addr >= 0x100)
                self->cycle++;
            addr = (addr + (self->memory[self->pc++] << 8)) & 0xffff;
            break;
        case 0x1e:
        case 0x1f:
        case 0x3e:
        case 0x3f:
        case 0x5e:
        case 0x5f:
        case 0x7e:
        case 0x7f:
        case 0x9d:
        case 0xde:
        case 0xdf:
        case 0xfe:
        case 0xff:
            addr = self->memory[self->pc++] + self->x;
            addr = (addr + (self->memory[self->pc++] << 8)) & 0xffff;
            break;
        case 0x20:
            addr = self->memory[self->pc++];
            Cpu6502_PushPc(self);
            self->pc = addr + (self->memory[self->pc] << 8);
            continue;
        case 0x28:
            Cpu6502_PullFlags(self);
            Cpu6502_CheckIrq(self);
            continue;
        case 0x2a:
            self->a = (self->a << 1) + self->c;
            self->c = self->a >> 8;
            self->nz = self->a &= 0xff;
            continue;
        case 0x30:
            if (self->nz >= 0x80)
                break;
            self->pc++;
            continue;
        case 0x38:
            self->c = 1;
            continue;
        case 0x40:
            Cpu6502_PullFlags(self);
            self->pc = Cpu6502_Pull(self);
            self->pc += Cpu6502_Pull(self) << 8;
            Cpu6502_CheckIrq(self);
            continue;
        case 0x48:
            Cpu6502_Push(self, self->a);
            continue;
        case 0x4a:
            self->c = self->a & 1;
            self->nz = self->a >>= 1;
            continue;
        case 0x4b:
            self->a &= self->memory[self->pc++];
            self->c = self->a & 1;
            self->nz = self->a >>= 1;
            continue;
        case 0x4c:
            addr = self->memory[self->pc++];
            self->pc = addr + (self->memory[self->pc] << 8);
            continue;
        case 0x50:
            if ((self->vdi & 0x40) == 0)
                break;
            self->pc++;
            continue;
        case 0x58:
            self->vdi &= 72;
            Cpu6502_CheckIrq(self);
            continue;
        case 0x60:
            self->pc = Cpu6502_Pull(self);
            self->pc += (Cpu6502_Pull(self) << 8) + 1;
            continue;
        case 0x68:
            self->nz = self->a = Cpu6502_Pull(self);
            continue;
        case 0x6a:
            self->nz = (self->c << 7) + (self->a >> 1);
            self->c = self->a & 1;
            self->a = self->nz;
            continue;
        case 0x6b:
            data = self->a & self->memory[self->pc++];
            self->nz = self->a = (data >> 1) + (self->c << 7);
            self->vdi = (self->vdi & 12) + ((self->a ^ data) & 0x40);
            if ((self->vdi & 0x8) == 0)
                self->c = data >> 7;
            else {
                if ((data & 0xf) >= 5)
                    self->a = (self->a & 0xf0) + ((self->a + 6) & 0xf);
                if (data >= 0x50) {
                    self->a = (self->a + 0x60) & 0xff;
                    self->c = 1;
                }
                else
                    self->c = 0;
            }
            continue;
        case 0x70:
            if ((self->vdi & 0x40) != 0)
                break;
            self->pc++;
            continue;
        case 0x78:
            self->vdi |= 0x4;
            continue;
        case 0x88:
            self->nz = self->y = (self->y - 1) & 0xff;
            continue;
        case 0x8a:
            self->nz = self->a = self->x;
            continue;
        case 0x8b:
            data = self->memory[self->pc++];
            self->a &= (data | 0xef) & self->x;
            self->nz = self->a & data;
            continue;
        case 0x90:
            if (self->c == 0)
                break;
            self->pc++;
            continue;
        case 0x93:
            {
                addr = self->memory[self->pc++];
                int hi = self->memory[(addr + 1) & 0xff];
                addr = self->memory[(uint16_t) addr];
                data = (hi + 1) & self->a & self->x;
                addr += self->y;
                if (addr >= 0x100)
                    hi = data - 1;
                addr = (addr + hi * 256) & 65535;
                Cpu6502_Poke(self, addr, data);
            }
            continue;
        case 0x96:
        case 0x97:
        case 0xb6:
        case 0xb7:
            addr = (self->memory[self->pc++] + self->y) & 0xff;
            break;
        case 0x98:
            self->nz = self->a = self->y;
            continue;
        case 0x9a:
            self->s = self->x;
            continue;
        case 0x9b:
            self->s = self->a & self->x;
            Cpu6502_Shx(self, self->y, self->s);
            continue;
        case 0x9c:
            Cpu6502_Shx(self, self->x, self->y);
            continue;
        case 0x9e:
            Cpu6502_Shx(self, self->y, self->x);
            continue;
        case 0x9f:
            Cpu6502_Shx(self, self->y, self->a & self->x);
            continue;
        case 0xa8:
            self->nz = self->y = self->a;
            continue;
        case 0xaa:
            self->nz = self->x = self->a;
            continue;
        case 0xab:
            self->nz = self->x = self->a &= self->memory[self->pc++];
            continue;
        case 0xb0:
            if (self->c != 0)
                break;
            self->pc++;
            continue;
        case 0xb8:
            self->vdi &= 12;
            continue;
        case 0xba:
            self->nz = self->x = self->s;
            continue;
        case 0xc8:
            self->nz = self->y = (self->y + 1) & 0xff;
            continue;
        case 0xca:
            self->nz = self->x = (self->x - 1) & 0xff;
            continue;
        case 0xcb:
            self->nz = self->memory[self->pc++];
            self->x &= self->a;
            self->c = self->x >= self->nz ? 1 : 0;
            self->nz = self->x = (self->x - self->nz) & 0xff;
            continue;
        case 0xd0:
            if ((self->nz & 0xff) != 0)
                break;
            self->pc++;
            continue;
        case 0xd8:
            self->vdi &= 68;
            continue;
        case 0xe8:
            self->nz = self->x = (self->x + 1) & 0xff;
            continue;
        case 0xea:
        case 0x1a:
        case 0x3a:
        case 0x5a:
        case 0x7a:
        case 0xda:
        case 0xfa:
            continue;
        case 0xf0:
            if ((self->nz & 0xff) == 0)
                break;
            self->pc++;
            continue;
        case 0xf8:
            self->vdi |= 0x8;
            continue;
        default:
            self->cycle = cycleLimit; return;
        }
        switch (data) {
        case 0x1:
        case 0x5:
        case 0x9:
        case 0xd:
        case 0x11:
        case 0x15:
        case 0x19:
        case 0x1d:
            self->nz = self->a |= Cpu6502_Peek(self, addr);
            break;
        case 0x3:
        case 0x7:
        case 0xf:
        case 0x13:
        case 0x17:
        case 0x1b:
        case 0x1f:
            self->nz = self->a |= Cpu6502_ArithmeticShiftLeft(self, addr);
            break;
        case 0x6:
        case 0xe:
        case 0x16:
        case 0x1e:
            self->nz = Cpu6502_ArithmeticShiftLeft(self, addr);
            break;
        case 0x10:
        case 0x30:
        case 0x50:
        case 0x70:
        case 0x90:
        case 0xb0:
        case 0xd0:
        case 0xf0:
            addr = (self->memory[self->pc] ^ 0x80) - 0x80;
            self->pc++;
            addr += self->pc;
            self->cycle += (addr ^ self->pc) >> 8 != 0 ? 2 : 1;
            self->pc = addr;
            break;
        case 0x21:
        case 0x25:
        case 0x29:
        case 0x2d:
        case 0x31:
        case 0x35:
        case 0x39:
        case 0x3d:
            self->nz = self->a &= Cpu6502_Peek(self, addr);
            break;
        case 0x23:
        case 0x27:
        case 0x2f:
        case 0x33:
        case 0x37:
        case 0x3b:
        case 0x3f:
            self->nz = self->a &= Cpu6502_RotateLeft(self, addr);
            break;
        case 0x24:
        case 0x2c:
            self->nz = Cpu6502_Peek(self, addr);
            self->vdi = (self->vdi & 12) + (self->nz & 0x40);
            self->nz = ((self->nz & 0x80) << 1) + (self->nz & self->a);
            break;
        case 0x26:
        case 0x2e:
        case 0x36:
        case 0x3e:
            self->nz = Cpu6502_RotateLeft(self, addr);
            break;
        case 0x41:
        case 0x45:
        case 0x49:
        case 0x4d:
        case 0x51:
        case 0x55:
        case 0x59:
        case 0x5d:
            self->nz = self->a ^= Cpu6502_Peek(self, addr);
            break;
        case 0x43:
        case 0x47:
        case 0x4f:
        case 0x53:
        case 0x57:
        case 0x5b:
        case 0x5f:
            self->nz = self->a ^= Cpu6502_LogicalShiftRight(self, addr);
            break;
        case 0x46:
        case 0x4e:
        case 0x56:
        case 0x5e:
            self->nz = Cpu6502_LogicalShiftRight(self, addr);
            break;
        case 0x61:
        case 0x65:
        case 0x69:
        case 0x6d:
        case 0x71:
        case 0x75:
        case 0x79:
        case 0x7d:
            Cpu6502_AddWithCarry(self, Cpu6502_Peek(self, addr));
            break;
        case 0x63:
        case 0x67:
        case 0x6f:
        case 0x73:
        case 0x77:
        case 0x7b:
        case 0x7f:
            Cpu6502_AddWithCarry(self, Cpu6502_RotateRight(self, addr));
            break;
        case 0x66:
        case 0x6e:
        case 0x76:
        case 0x7e:
            self->nz = Cpu6502_RotateRight(self, addr);
            break;
        case 0x6c:
            self->pc = self->memory[(uint16_t) addr];
            if ((++addr & 0xff) == 0)
                addr -= 0xff;
            self->pc += self->memory[(uint16_t) addr] << 8;
            break;
        case 0x81:
        case 0x85:
        case 0x8d:
        case 0x91:
        case 0x95:
        case 0x99:
        case 0x9d:
            Cpu6502_Poke(self, addr, self->a);
            break;
        case 0x83:
        case 0x87:
        case 0x8f:
        case 0x97:
            Cpu6502_Poke(self, addr, self->a & self->x);
            break;
        case 0x84:
        case 0x8c:
        case 0x94:
            Cpu6502_Poke(self, addr, self->y);
            break;
        case 0x86:
        case 0x8e:
        case 0x96:
            Cpu6502_Poke(self, addr, self->x);
            break;
        case 0xa0:
        case 0xa4:
        case 0xac:
        case 0xb4:
        case 0xbc:
            self->nz = self->y = Cpu6502_Peek(self, addr);
            break;
        case 0xa1:
        case 0xa5:
        case 0xa9:
        case 0xad:
        case 0xb1:
        case 0xb5:
        case 0xb9:
        case 0xbd:
            self->nz = self->a = Cpu6502_Peek(self, addr);
            break;
        case 0xa2:
        case 0xa6:
        case 0xae:
        case 0xb6:
        case 0xbe:
            self->nz = self->x = Cpu6502_Peek(self, addr);
            break;
        case 0xa3:
        case 0xa7:
        case 0xaf:
        case 0xb3:
        case 0xb7:
        case 0xbf:
            self->nz = self->x = self->a = Cpu6502_Peek(self, addr);
            break;
        case 0xbb:
            self->nz = self->x = self->a = self->s &= Cpu6502_Peek(self, addr);
            break;
        case 0xc0:
        case 0xc4:
        case 0xcc:
            self->nz = Cpu6502_Peek(self, addr);
            self->c = self->y >= self->nz ? 1 : 0;
            self->nz = (self->y - self->nz) & 0xff;
            break;
        case 0xc1:
        case 0xc5:
        case 0xc9:
        case 0xcd:
        case 0xd1:
        case 0xd5:
        case 0xd9:
        case 0xdd:
            self->nz = Cpu6502_Peek(self, addr);
            self->c = self->a >= self->nz ? 1 : 0;
            self->nz = (self->a - self->nz) & 0xff;
            break;
        case 0xc3:
        case 0xc7:
        case 0xcf:
        case 0xd3:
        case 0xd7:
        case 0xdb:
        case 0xdf:
            data = Cpu6502_Decrement(self, addr);
            self->c = self->a >= data ? 1 : 0;
            self->nz = (self->a - data) & 0xff;
            break;
        case 0xc6:
        case 0xce:
        case 0xd6:
        case 0xde:
            self->nz = Cpu6502_Decrement(self, addr);
            break;
        case 0xe0:
        case 0xe4:
        case 0xec:
            self->nz = Cpu6502_Peek(self, addr);
            self->c = self->x >= self->nz ? 1 : 0;
            self->nz = (self->x - self->nz) & 0xff;
            break;
        case 0xe1:
        case 0xe5:
        case 0xe9:
        case 0xeb:
        case 0xed:
        case 0xf1:
        case 0xf5:
        case 0xf9:
        case 0xfd:
            Cpu6502_SubtractWithCarry(self, Cpu6502_Peek(self, addr));
            break;
        case 0xe3:
        case 0xe7:
        case 0xef:
        case 0xf3:
        case 0xf7:
        case 0xfb:
        case 0xff:
            Cpu6502_SubtractWithCarry(self, Cpu6502_Increment(self, addr));
            break;
        case 0xe6:
        case 0xee:
        case 0xf6:
        case 0xfe:
            self->nz = Cpu6502_Increment(self, addr);
            break;
        default:
            self->cycle = cycleLimit; return;
        }
    }
}

static void PokeyChannel_Initialize(PokeyChannel *self)
{
    self->audf = 0;
    self->audc = 0;
    self->periodCycles = 28;
    self->tickCycle = 0x800000;
    self->timerCycle = 0x800000;
    self->mute = 0;
    self->out = 0;
    self->delta = 0;
}

static void PokeyChannel_AddDelta(const PokeyChannel *self, Pokey *pokey, const PokeyPair *pokeys, int cycle, int delta)
{
    Pokey_AddDelta(pokey, pokeys, cycle, delta, (self->mute & 2) != 0);
}

static void PokeyChannel_Slope(PokeyChannel *self, Pokey *pokey, const PokeyPair *pokeys, int cycle)
{
    self->delta = -self->delta;
    PokeyChannel_AddDelta(self, pokey, pokeys, cycle, self->delta);
}

static void PokeyChannel_DoTick(PokeyChannel *self, Pokey *pokey, const PokeyPair *pokeys, int cycle, int ch)
{
    self->tickCycle += self->periodCycles;
    int audc = self->audc;
    if ((audc & 0xb0) == 0xa0)
        self->out ^= 1;
    else if ((audc & 0x10) != 0 || pokey->init)
        return;
    else {
        int poly = cycle + pokey->polyIndex - ch;
        if (audc < 0x80 && (0x65bd44e0 & 1 << poly % 31) == 0)
            return;
        if ((audc & 0x20) != 0)
            self->out ^= 1;
        else {
            int newOut;
            if ((audc & 0x40) != 0)
                newOut = 0x5370 >> poly % 15;
            else if (pokey->audctl < 0x80) {
                poly %= 131071;
                newOut = pokey->poly17[poly >> 3] >> (poly & 7);
            }
            else
                newOut = poly9Lookup[poly % 511];
            newOut &= 1;
            if (self->out == newOut)
                return;
            self->out = newOut;
        }
    }
    PokeyChannel_Slope(self, pokey, pokeys, cycle);
}

static void PokeyChannel_SlopeDown(PokeyChannel *self, Pokey *pokey, const PokeyPair *pokeys, int cycle)
{
    if (self->delta > 0 && self->mute == 0)
        PokeyChannel_Slope(self, pokey, pokeys, cycle);
}

static void PokeyChannel_DoStimer(PokeyChannel *self, Pokey *pokey, const PokeyPair *pokeys, int cycle, int reload)
{
    if (self->tickCycle != 0x800000)
        self->tickCycle = cycle + reload;
    if (self->out != 0) {
        self->out = 0;
        PokeyChannel_Slope(self, pokey, pokeys, cycle);
    }
}

static void PokeyChannel_SetMute(PokeyChannel *self, bool enable, int mask, int cycle)
{
    if (enable) {
        self->mute |= mask;
        self->tickCycle = 0x800000;
    }
    else {
        self->mute &= ~mask;
        if (self->mute == 0 && self->tickCycle == 0x800000)
            self->tickCycle = cycle;
    }
}

static void PokeyChannel_SetAudc(PokeyChannel *self, Pokey *pokey, const PokeyPair *pokeys, int data, int cycle)
{
    if (self->audc == data)
        return;
    Pokey_GenerateUntilCycle(pokey, pokeys, cycle);
    self->audc = data;
    if ((data & 0x10) != 0) {
        data &= 0xf;
        PokeyChannel_AddDelta(self, pokey, pokeys, cycle, self->delta > 0 ? data - self->delta : data);
        self->delta = data;
    }
    else {
        data &= 0xf;
        if (self->delta > 0) {
            PokeyChannel_AddDelta(self, pokey, pokeys, cycle, data - self->delta);
            self->delta = data;
        }
        else
            self->delta = -data;
    }
}

static void PokeyChannel_EndFrame(PokeyChannel *self, int cycle)
{
    if (self->timerCycle != 0x800000)
        self->timerCycle -= cycle;
}

static void Pokey_StartFrame(Pokey *self)
{
    memmove(self->deltaBuffer, self->deltaBuffer + self->trailing, (self->deltaBufferLength - self->trailing) * sizeof(int));
    memset(self->deltaBuffer + (self->deltaBufferLength - self->trailing), 0, self->trailing * sizeof(int));
}

static void Pokey_Initialize(Pokey *self, int sampleRate)
{
    int64_t sr = sampleRate;
    self->deltaBufferLength = (int) (sr * 312 * 114 / 1773447 + 32 + 2);
    memset(self->deltaBuffer, 0, sizeof(self->deltaBuffer));
    self->trailing = self->deltaBufferLength;
    for (int c = 0; c < 4; c++)
        PokeyChannel_Initialize(self->channels + c);
    self->audctl = 0;
    self->skctl = 3;
    self->irqst = 0xff;
    self->init = false;
    self->divCycles = 28;
    self->reloadCycles1 = 28;
    self->reloadCycles3 = 28;
    self->polyIndex = 60948015;
    self->iirAcc = 0;
    self->iirRate = 264600 / sampleRate;
    self->sumDACInputs = 0;
    self->sumDACOutputs = 0;
    Pokey_StartFrame(self);
}

static void Pokey_AddDelta(Pokey *self, const PokeyPair *pokeys, int cycle, int delta, bool muted)
{
    self->sumDACInputs += delta;
    if (muted || (unsigned)self->sumDACInputs > 60)
        return;
    int newOutput = Pokey_COMPRESSED_SUMS[self->sumDACInputs] << 16;
    Pokey_AddExternalDelta(self, pokeys, cycle, newOutput - self->sumDACOutputs);
    self->sumDACOutputs = newOutput;
}

static void Pokey_AddExternalDelta(Pokey *self, const PokeyPair *pokeys, int cycle, int delta)
{
    if (delta == 0)
        return;
    int i = cycle * pokeys->sampleFactor + pokeys->sampleOffset;
    int fraction = i >> 8 & 1023;
    i >>= 18;
    if ((unsigned)i > sizeof(self->deltaBuffer) / sizeof(int) - 32) return;
    delta >>= 14;
    const int16_t *row = self->sinc[fraction];
    int *out = self->deltaBuffer + i;
    for (int j = 0; j < 32; j += 4) {
        out[j]     += delta * row[j];
        out[j + 1] += delta * row[j + 1];
        out[j + 2] += delta * row[j + 2];
        out[j + 3] += delta * row[j + 3];
    }
}

// Unlinked, unused channels often tick at the full divider rate. Keep the
// exact phase when their volume is zero. AUDC=0 samples a noise bit on each
// tick allowed by poly5. Its period is the prime 31, so inspecting at most the
// last 31 ticks finds the final output, or confirms all ticks were gated.
static void Pokey_SkipIdle(Pokey *self, int limit)
{
    if ((self->audctl & 0x1e) || (self->skctl & 8) || self->init ||
        (unsigned)self->sumDACInputs > 60 ||
        self->sumDACOutputs != (Pokey_COMPRESSED_SUMS[self->sumDACInputs] << 16))
        return;
    for (int c = 0; c < 4; ++c) {
        PokeyChannel *ch = &self->channels[c];
        int distance = limit - ch->tickCycle;
        int period = ch->periodCycles;
        if (distance < 12 * period || period <= 0) continue;
        int audc = ch->audc;
        if (!(audc & 16) && ((audc && audc != 0xa0) || ch->delta)) continue;
        int count = 1 + (distance - 1) / period;
        ch->tickCycle += count * period;
        if (audc & 16) continue;   // Volume-only mode never changes the latch.
        if (audc == 0xa0) {
            ch->out ^= count & 1;
            continue;
        }
        int poly = ch->tickCycle - period + self->polyIndex - c;
        for (int left = count < 31 ? count : 31; left; --left, poly -= period) {
            if ((0x65bd44e0u >> (poly % 31)) & 1) {
                if (self->audctl & 128) ch->out = poly9Lookup[poly % 511] & 1;
                else {
                    poly %= 131071;
                    ch->out = (self->poly17[poly >> 3] >> (poly & 7)) & 1;
                }
                break;
            }
        }
    }
}

static void Pokey_GenerateUntilCycle(Pokey *self, const PokeyPair *pokeys, int cycleLimit)
{
    Pokey_SkipIdle(self, cycleLimit);
    for (;;) {
        int cycle = cycleLimit;
        for (int c = 0; c < 4; c++) {
            int tickCycle = self->channels[c].tickCycle;
            if (cycle > tickCycle)
                cycle = tickCycle;
        }
        if (cycle == cycleLimit)
            break;
        if (cycle == self->channels[2].tickCycle) {
            if ((self->audctl & 4) != 0)
                PokeyChannel_SlopeDown(&self->channels[0], self, pokeys, cycle);
            PokeyChannel_DoTick(&self->channels[2], self, pokeys, cycle, 2);
        }
        if (cycle == self->channels[3].tickCycle) {
            if ((self->audctl & 8) != 0)
                self->channels[2].tickCycle = cycle + self->reloadCycles3;
            if ((self->audctl & 2) != 0)
                PokeyChannel_SlopeDown(&self->channels[1], self, pokeys, cycle);
            PokeyChannel_DoTick(&self->channels[3], self, pokeys, cycle, 3);
        }
        if (cycle == self->channels[0].tickCycle) {
            if ((self->skctl & 0x88) == 8)
                self->channels[1].tickCycle = cycle + self->channels[1].periodCycles;
            PokeyChannel_DoTick(&self->channels[0], self, pokeys, cycle, 0);
        }
        if (cycle == self->channels[1].tickCycle) {
            if ((self->audctl & 0x10) != 0)
                self->channels[0].tickCycle = cycle + self->reloadCycles1;
            else if ((self->skctl & 8) != 0)
                self->channels[0].tickCycle = cycle + self->channels[0].periodCycles;
            PokeyChannel_DoTick(&self->channels[1], self, pokeys, cycle, 1);
        }
    }
}

static void Pokey_EndFrame(Pokey *self, const PokeyPair *pokeys, int cycle)
{
    Pokey_GenerateUntilCycle(self, pokeys, cycle);
    self->polyIndex += cycle;
    int m = (self->audctl & 0x80) != 0 ? 237615 : 60948015;
    if (self->polyIndex >= 2 * m)
        self->polyIndex -= m;
    for (int c = 0; c < 4; c++) {
        int tickCycle = self->channels[c].tickCycle;
        if (tickCycle != 0x800000)
            self->channels[c].tickCycle = tickCycle - cycle;
    }
}

static bool Pokey_IsSilent(const Pokey *self)
{
    for (int c = 0; c < 4; c++)
        if ((self->channels[c].audc & 0xf) != 0)
            return false;
    return true;
}

static void Pokey_Mute(Pokey *self, int mask)
{
    for (int i = 0; i < 4; i++)
        PokeyChannel_SetMute(&self->channels[i], (mask & 1 << i) != 0, 2, 0);
}

static void Pokey_InitMute(Pokey *self, int cycle)
{
    bool init = self->init;
    int audctl = self->audctl;
    PokeyChannel_SetMute(&self->channels[0], init && (audctl & 0x40) == 0, 1, cycle);
    PokeyChannel_SetMute(&self->channels[1], init && (audctl & 0x50) != 0x50, 1, cycle);
    PokeyChannel_SetMute(&self->channels[2], init && (audctl & 0x20) == 0, 1, cycle);
    PokeyChannel_SetMute(&self->channels[3], init && (audctl & 0x28) != 0x28, 1, cycle);
}

static int Pokey_Poke(Pokey *self, const PokeyPair *pokeys, int addr, int data, int cycle)
{
    int nextEventCycle = 0x800000;
    switch (addr & 0xf) {
    case 0x0:
        if (data == self->channels[0].audf)
            break;
        Pokey_GenerateUntilCycle(self, pokeys, cycle);
        self->channels[0].audf = data;
        switch (self->audctl & 0x50) {
        case 0x0:
            self->channels[0].periodCycles = self->divCycles * (data + 1);
            break;
        case 0x10:
            self->channels[1].periodCycles = self->divCycles * (data + (self->channels[1].audf << 8) + 1);
            self->reloadCycles1 = self->divCycles * (data + 1);
            break;
        case 0x40:
            self->channels[0].periodCycles = data + 4;
            break;
        case 0x50:
            self->channels[1].periodCycles = data + (self->channels[1].audf << 8) + 7;
            self->reloadCycles1 = data + 4;
            break;
        default:
            return nextEventCycle;
        }
        break;
    case 0x1:
        PokeyChannel_SetAudc(&self->channels[0], self, pokeys, data, cycle);
        break;
    case 0x2:
        if (data == self->channels[1].audf)
            break;
        Pokey_GenerateUntilCycle(self, pokeys, cycle);
        self->channels[1].audf = data;
        switch (self->audctl & 0x50) {
        case 0x0:
        case 0x40:
            self->channels[1].periodCycles = self->divCycles * (data + 1);
            break;
        case 0x10:
            self->channels[1].periodCycles = self->divCycles * (self->channels[0].audf + (data << 8) + 1);
            break;
        case 0x50:
            self->channels[1].periodCycles = self->channels[0].audf + (data << 8) + 7;
            break;
        default:
            return nextEventCycle;
        }
        break;
    case 0x3:
        PokeyChannel_SetAudc(&self->channels[1], self, pokeys, data, cycle);
        break;
    case 0x4:
        if (data == self->channels[2].audf)
            break;
        Pokey_GenerateUntilCycle(self, pokeys, cycle);
        self->channels[2].audf = data;
        switch (self->audctl & 0x28) {
        case 0x0:
            self->channels[2].periodCycles = self->divCycles * (data + 1);
            break;
        case 0x8:
            self->channels[3].periodCycles = self->divCycles * (data + (self->channels[3].audf << 8) + 1);
            self->reloadCycles3 = self->divCycles * (data + 1);
            break;
        case 0x20:
            self->channels[2].periodCycles = data + 4;
            break;
        case 0x28:
            self->channels[3].periodCycles = data + (self->channels[3].audf << 8) + 7;
            self->reloadCycles3 = data + 4;
            break;
        default:
            return nextEventCycle;
        }
        break;
    case 0x5:
        PokeyChannel_SetAudc(&self->channels[2], self, pokeys, data, cycle);
        break;
    case 0x6:
        if (data == self->channels[3].audf)
            break;
        Pokey_GenerateUntilCycle(self, pokeys, cycle);
        self->channels[3].audf = data;
        switch (self->audctl & 0x28) {
        case 0x0:
        case 0x20:
            self->channels[3].periodCycles = self->divCycles * (data + 1);
            break;
        case 0x8:
            self->channels[3].periodCycles = self->divCycles * (self->channels[2].audf + (data << 8) + 1);
            break;
        case 0x28:
            self->channels[3].periodCycles = self->channels[2].audf + (data << 8) + 7;
            break;
        default:
            return nextEventCycle;
        }
        break;
    case 0x7:
        PokeyChannel_SetAudc(&self->channels[3], self, pokeys, data, cycle);
        break;
    case 0x8:
        if (data == self->audctl)
            break;
        Pokey_GenerateUntilCycle(self, pokeys, cycle);
        self->audctl = data;
        self->divCycles = (data & 1) != 0 ? 114 : 28;
        switch (data & 0x50) {
        case 0x0:
            self->channels[0].periodCycles = self->divCycles * (self->channels[0].audf + 1);
            self->channels[1].periodCycles = self->divCycles * (self->channels[1].audf + 1);
            break;
        case 0x10:
            self->channels[0].periodCycles = self->divCycles << 8;
            self->channels[1].periodCycles = self->divCycles * (self->channels[0].audf + (self->channels[1].audf << 8) + 1);
            self->reloadCycles1 = self->divCycles * (self->channels[0].audf + 1);
            break;
        case 0x40:
            self->channels[0].periodCycles = self->channels[0].audf + 4;
            self->channels[1].periodCycles = self->divCycles * (self->channels[1].audf + 1);
            break;
        case 0x50:
            self->channels[0].periodCycles = 256;
            self->channels[1].periodCycles = self->channels[0].audf + (self->channels[1].audf << 8) + 7;
            self->reloadCycles1 = self->channels[0].audf + 4;
            break;
        default:
            return nextEventCycle;
        }
        switch (data & 0x28) {
        case 0x0:
            self->channels[2].periodCycles = self->divCycles * (self->channels[2].audf + 1);
            self->channels[3].periodCycles = self->divCycles * (self->channels[3].audf + 1);
            break;
        case 0x8:
            self->channels[2].periodCycles = self->divCycles << 8;
            self->channels[3].periodCycles = self->divCycles * (self->channels[2].audf + (self->channels[3].audf << 8) + 1);
            self->reloadCycles3 = self->divCycles * (self->channels[2].audf + 1);
            break;
        case 0x20:
            self->channels[2].periodCycles = self->channels[2].audf + 4;
            self->channels[3].periodCycles = self->divCycles * (self->channels[3].audf + 1);
            break;
        case 0x28:
            self->channels[2].periodCycles = 256;
            self->channels[3].periodCycles = self->channels[2].audf + (self->channels[3].audf << 8) + 7;
            self->reloadCycles3 = self->channels[2].audf + 4;
            break;
        default:
            return nextEventCycle;
        }
        Pokey_InitMute(self, cycle);
        break;
    case 0x9:
        Pokey_GenerateUntilCycle(self, pokeys, cycle);
        PokeyChannel_DoStimer(&self->channels[0], self, pokeys, cycle, (self->audctl & 0x10) == 0 ? self->channels[0].periodCycles : self->reloadCycles1);
        PokeyChannel_DoStimer(&self->channels[1], self, pokeys, cycle, self->channels[1].periodCycles);
        PokeyChannel_DoStimer(&self->channels[2], self, pokeys, cycle, (self->audctl & 8) == 0 ? self->channels[2].periodCycles : self->reloadCycles3);
        PokeyChannel_DoStimer(&self->channels[3], self, pokeys, cycle, self->channels[3].periodCycles);
        break;
    case 0xe:
        self->irqst |= data ^ 0xff;
        for (int i = 3;; i >>= 1) {
            if ((data & self->irqst & (i + 1)) != 0) {
                if (self->channels[i].timerCycle == 0x800000) {
                    int t = self->channels[i].tickCycle;
                    while (t < cycle)
                        t += self->channels[i].periodCycles;
                    self->channels[i].timerCycle = t;
                    if (nextEventCycle > t)
                        nextEventCycle = t;
                }
            }
            else
                self->channels[i].timerCycle = 0x800000;
            if (i == 0)
                break;
        }
        break;
    case 0xf:
        if (data == self->skctl)
            break;
        Pokey_GenerateUntilCycle(self, pokeys, cycle);
        self->skctl = data;
        bool init = (data & 3) == 0;
        if (self->init && !init)
            self->polyIndex = ((self->audctl & 0x80) != 0 ? 237614 : 60948014) - cycle;
        self->init = init;
        Pokey_InitMute(self, cycle);
        PokeyChannel_SetMute(&self->channels[2], (data & 0x10) != 0, 4, cycle);
        PokeyChannel_SetMute(&self->channels[3], (data & 0x10) != 0, 4, cycle);
        break;
    default:
        break;
    }
    return nextEventCycle;
}

static int Pokey_CheckIrq(Pokey *self, int cycle, int nextEventCycle)
{
    for (int i = 3;; i >>= 1) {
        int timerCycle = self->channels[i].timerCycle;
        if (cycle >= timerCycle) {
            self->irqst &= ~(i + 1);
            self->channels[i].timerCycle = 0x800000;
        }
        else if (nextEventCycle > timerCycle)
            nextEventCycle = timerCycle;
        if (i == 0)
            break;
    }
    return nextEventCycle;
}

static int Pokey_StoreSample(Pokey *self, uint8_t *buffer, int bufferOffset, int i, ASAPSampleFormat format)
{
    self->iirAcc += self->deltaBuffer[i] - (self->iirRate * self->iirAcc >> 11);
    int sample = self->iirAcc >> 11;
    if (sample < -32767)
        sample = -32767;
    else if (sample > 32767)
        sample = 32767;
    switch (format) {
    case ASAPSampleFormat_U8:
        buffer[bufferOffset++] = (uint8_t) ((sample >> 8) + 128);
        break;
    case ASAPSampleFormat_S16_L_E:
        buffer[bufferOffset++] = (uint8_t) sample;
        buffer[bufferOffset++] = (uint8_t) (sample >> 8);
        break;
    case ASAPSampleFormat_S16_B_E:
        buffer[bufferOffset++] = (uint8_t) (sample >> 8);
        buffer[bufferOffset++] = (uint8_t) sample;
        break;
    }
    return bufferOffset;
}

static void Pokey_AccumulateTrailing(Pokey *self, int i)
{
    self->trailing = i;
}

static int PokeyPair_GetSampleFactor(const PokeyPair *self, int clock)
{
    return ((self->sampleRate << 13) + (clock >> 6)) / (clock >> 5);
}

static void PokeyPair_Initialize(PokeyPair *self, bool ntsc, bool stereo, int sampleRate)
{
    self->extraPokeyMask = stereo ? 0x10 : 0;
    self->sampleRate = sampleRate;
    Pokey_Initialize(&self->basePokey, sampleRate);
    Pokey_Initialize(&self->extraPokey, sampleRate);
    self->sampleFactor = ntsc ? PokeyPair_GetSampleFactor(self, 1789772) : PokeyPair_GetSampleFactor(self, 1773447);
    self->sampleOffset = 0;
    self->readySamplesStart = 0;
    self->readySamplesEnd = 0;
}

static int PokeyPair_Poke(PokeyPair *self, int addr, int data, int cycle)
{
    Pokey *pokey = (addr & self->extraPokeyMask) != 0 ? &self->extraPokey : &self->basePokey;
    return Pokey_Poke(pokey, self, addr, data, cycle);
}

static int PokeyPair_Peek(const PokeyPair *self, int addr, int cycle)
{
    const Pokey *pokey = (addr & self->extraPokeyMask) != 0 ? &self->extraPokey : &self->basePokey;
    switch (addr & 0xf) {
    case 0xa:
        if (pokey->init)
            return 0xff;
        int i = cycle + pokey->polyIndex;
        if ((pokey->audctl & 0x80) != 0)
            return poly9Lookup[i % 511];
        i %= 131071;
        int j = i >> 3;
        i &= 7;
        return ((pokey->poly17[j] >> i) + (pokey->poly17[j + 1] << (8 - i))) & 0xff;
    case 0xe:
        return pokey->irqst;
    default:
        return 0xff;
    }
}

static void PokeyPair_StartFrame(PokeyPair *self)
{
    Pokey_StartFrame(&self->basePokey);
    if (self->extraPokeyMask != 0)
        Pokey_StartFrame(&self->extraPokey);
}

static int PokeyPair_EndFrame(PokeyPair *self, int cycle)
{
    Pokey_EndFrame(&self->basePokey, self, cycle);
    if (self->extraPokeyMask != 0)
        Pokey_EndFrame(&self->extraPokey, self, cycle);
    self->sampleOffset += cycle * self->sampleFactor;
    self->readySamplesStart = 0;
    self->readySamplesEnd = self->sampleOffset >> 18;
    self->sampleOffset &= 262143;
    return self->readySamplesEnd;
}

static int PokeyPair_Generate(PokeyPair *self, uint8_t *buffer, int bufferOffset, int blocks, ASAPSampleFormat format)
{
    int i = self->readySamplesStart;
    int samplesEnd = self->readySamplesEnd;
    if (blocks < samplesEnd - i)
        samplesEnd = i + blocks;
    else
        blocks = samplesEnd - i;
    if (blocks > 0) {
        for (; i < samplesEnd; i++) {
            bufferOffset = Pokey_StoreSample(&self->basePokey, buffer, bufferOffset, i, format);
            if (self->extraPokeyMask != 0)
                bufferOffset = Pokey_StoreSample(&self->extraPokey, buffer, bufferOffset, i, format);
        }
        if (i == self->readySamplesEnd) {
            Pokey_AccumulateTrailing(&self->basePokey, i);
            Pokey_AccumulateTrailing(&self->extraPokey, i);
        }
        self->readySamplesStart = i;
    }
    return blocks;
}

static bool PokeyPair_IsSilent(const PokeyPair *self)
{
    return Pokey_IsSilent(&self->basePokey) && Pokey_IsSilent(&self->extraPokey);
}
