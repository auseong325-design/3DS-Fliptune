// SPDX-License-Identifier: GPL-2.0-or-later
// Derived from ASAP 8.0.1 (Piotr Fusik and contributors), commit
// 466f96690aefeb09e51706b793f62a16f87644f0. See upstream/ for the
// original notices, source of the 6502 players and GPL terms.
// Adapted for Fliptune: only native 8-bit modules, fixed rate, bounded
// input and emulation, fixed storage and read-only lookup tables.
static bool ASAPInfo_ParseModule(ASAPInfo *self, uint8_t const *module, int moduleLen)
{
    if ((module[0] != 0xff || module[1] != 0xff) && (module[0] != 0 || module[1] != 0))
        return false;
    self->music = ASAPInfo_GetWord(module, 2);
    int musicLastByte = ASAPInfo_GetWord(module, 4);
    if (self->music <= 0xd7ff && musicLastByte >= 0xd000)
        return false;
    int blockLen = musicLastByte + 1 - self->music;
    if (blockLen <= 0 || moduleLen < blockLen + 6)
        return false;
    if (6 + blockLen != moduleLen) {
        if (self->type != ASAPModuleType_RMT || 11 + blockLen > moduleLen)
            return false;
        int infoAddr = ASAPInfo_GetWord(module, 6 + blockLen);
        if (infoAddr != self->music + blockLen)
            return false;
        int infoLen = ASAPInfo_GetWord(module, 8 + blockLen) + 1 - infoAddr;
        if (10 + blockLen + infoLen != moduleLen)
            return false;
    }
    return true;
}

static void ASAPInfo_AddSong(ASAPInfo *self, int playerCalls)
{
    int64_t scanlines = (int64_t)playerCalls * self->fastplay;
    if (scanlines < 0 || scanlines * 38000 / 591149 > 10800000) {
        self->remaining = -1;
        return;
    }
    self->durations[self->songs++] = (int) (scanlines * 38000 / 591149);
}

static void ASAPInfo_ParseCmcSong(ASAPInfo *self, uint8_t const *module, int pos)
{
    int tempo = module[0x19];
    int playerCalls = 0;
    int repStartPos = 0;
    int repEndPos = 0;
    int repTimes = 0;
    uint8_t seen[85] = { 0 };
    while (pos >= 0 && pos < 0x55) {
        if (!step(self)) return;
        if (playerCalls > 1100000) { self->remaining = -1; return; }
        if (pos == repEndPos && repTimes > 0) {
            for (int i = 0; i < 0x55; i++)
                if (seen[i] == 1 || seen[i] == 3)
                    seen[i] = 0;
            repTimes--;
            pos = repStartPos;
        }
        if (seen[pos] != 0) {
            if (seen[pos] != 1)
                self->loops[self->songs] = true;
            break;
        }
        seen[pos] = 1;
        int p1 = module[0x206 + pos];
        int p2 = module[0x25b + pos];
        int p3 = module[0x2b0 + pos];
        if (p1 == 0xfe || p2 == 0xfe || p3 == 0xfe) {
            pos++;
            continue;
        }
        p1 |= self->type == ASAPModuleType_CMS ? 7 : 0xf;
        switch (p1) {
        case 0x87:
        case 0xa7:
            pos++;
            break;
        case 0x8f:
            pos = -1;
            break;
        case 0x97:
            if (p2 < 128) {
                playerCalls += p2;
                if (p3 < 128)
                    playerCalls += p3 * 50;
            }
            pos++;
            break;
        case 0x9f:
            pos = p2;
            break;
        case 0xaf:
            pos -= p2;
            break;
        case 0xbf:
            pos += p2;
            break;
        case 0xcf:
            if (p2 < 128) {
                tempo = p2;
                pos++;
            }
            else
                pos = -1;
            break;
        case 0xdf:
            pos++;
            repStartPos = pos;
            repEndPos = pos + p2;
            repTimes = p3 - 1;
            break;
        case 0xef:
            self->loops[self->songs] = true;
            pos = -1;
            break;
        default:
            p2 = repTimes > 0 ? 3 : 2;
            for (p1 = 0; p1 < 0x55; p1++)
                if (seen[p1] == 1)
                    seen[p1] = (uint8_t) p2;
            playerCalls += tempo * (self->type == ASAPModuleType_CM3 ? 48 : 64);
            pos++;
            break;
        }
    }
    ASAPInfo_AddSong(self, playerCalls);
}

static bool ASAPInfo_ParseCmc(ASAPInfo *self, uint8_t const *module, int moduleLen, ASAPModuleType type)
{
    if (moduleLen < (type == ASAPModuleType_CMS ? 0x406 : 0x306))
        return false;
    self->originalType = self->type = type;
    if (!ASAPInfo_ParseModule(self, module, moduleLen))
        return false;
    int lastPos = 0x54;
    while (--lastPos >= 0) {
        if (module[0x206 + lastPos] < 0xb0 || module[0x25b + lastPos] < 0x40 || module[0x2b0 + lastPos] < 0x40)
            break;
        if (self->channels == 2) {
            if (module[0x306 + lastPos] < 0xb0 || module[0x35b + lastPos] < 0x40 || module[0x3b0 + lastPos] < 0x40)
                break;
        }
    }
    self->songs = 0;
    ASAPInfo_ParseCmcSong(self, module, 0);
    if (self->remaining < 0) return false;
    for (int pos = 0; pos < lastPos && self->songs < 32; pos++)
        if (module[0x206 + pos] == 0x8f || module[0x206 + pos] == 0xef)
            ASAPInfo_ParseCmcSong(self, module, pos + 1);
    return true;
}

static bool ASAPInfo_IsDltTrackEmpty(uint8_t const *module, int pos)
{
    return module[0x2006 + pos] >= 0x43 && module[0x2106 + pos] >= 0x40 && module[0x2206 + pos] >= 0x40 && module[0x2306 + pos] >= 0x40;
}

static bool ASAPInfo_IsDltPatternEnd(uint8_t const *module, int pos, int i)
{
    for (int ch = 0; ch < 4; ch++) {
        int pattern = module[0x2006 + (ch << 8) + pos];
        if (pattern < 64) {
            int offset = 6 + (pattern << 7) + (i << 1);
            if ((module[offset] & 0x80) == 0 && (module[offset + 1] & 0x80) != 0)
                return true;
        }
    }
    return false;
}

static void ASAPInfo_ParseDltSong(ASAPInfo *self, uint8_t const *module, bool *seen, int pos)
{
    while (pos < 128 && !seen[pos] && ASAPInfo_IsDltTrackEmpty(module, pos))
        seen[pos++] = true;
    self->songPos[self->songs] = (uint8_t) pos;
    int playerCalls = 0;
    bool loop = false;
    int tempo = 6;
    while (pos < 128) {
        if (seen[pos]) {
            loop = true;
            break;
        }
        seen[pos] = true;
        int p1 = module[0x2006 + pos];
        if (p1 == 0x40 || ASAPInfo_IsDltTrackEmpty(module, pos))
            break;
        if (p1 == 0x41)
            pos = module[0x2086 + pos];
        else if (p1 == 0x42)
            tempo = module[0x2086 + pos++];
        else {
            for (int i = 0; i < 64 && !ASAPInfo_IsDltPatternEnd(module, pos, i); i++)
                playerCalls += tempo;
            pos++;
        }
    }
    if (playerCalls > 0) {
        self->loops[self->songs] = loop;
        ASAPInfo_AddSong(self, playerCalls);
    }
}

static bool ASAPInfo_ParseDlt(ASAPInfo *self, uint8_t const *module, int moduleLen)
{
    if (moduleLen != 0x2c06 && moduleLen != 0x2c07)
        return false;
    int used = 6;
    while (used < moduleLen && !module[used]) used++;
    if (used == moduleLen) return false;
    self->originalType = self->type = ASAPModuleType_DLT;
    if (!ASAPInfo_ParseModule(self, module, moduleLen))
        return false;
    if (self->music != 0x2000)
        return false;
    bool seen[128] = { false };
    self->songs = 0;
    for (int pos = 0; pos < 128 && self->songs < 32; pos++) {
        if (!seen[pos])
            ASAPInfo_ParseDltSong(self, module, seen, pos);
    }
    if (self->songs == 0)
        return false;
    return true;
}

static int ASAPInfo_GetMptTrackAddress(uint8_t const *module, int ch)
{
    return module[0x1c6 + ch] + (module[0x1ca + ch] << 8);
}

static int ASAPInfo_GetMptFirstInstrOrPatternAddr(uint8_t const *module)
{
    for (int offset = 6; offset < 0xc6; offset += 2) {
        int addr = ASAPInfo_GetWord(module, offset);
        if (addr != 0)
            return addr;
    }
    return ASAPInfo_GetWord(module, 4) + 1;
}

static int ASAPInfo_GetMptTrackLen(uint8_t const *module, int ch)
{
    int endAddr = ch == 3 ? ASAPInfo_GetMptFirstInstrOrPatternAddr(module) : ASAPInfo_GetMptTrackAddress(module, ch + 1);
    return endAddr - ASAPInfo_GetMptTrackAddress(module, ch);
}

static int ASAPInfo_SafeGetByte(uint8_t const *module, int moduleLen, int i)
{
    if (i < 0 || i >= moduleLen)
        return -1;
    return module[i];
}

static bool ASAPInfo_ParseMptSong(ASAPInfo *self, uint8_t const *module, int moduleLen, bool *globalSeen, int songLen, int pos)
{
    int addrToOffset = ASAPInfo_GetWord(module, 2) - 6 - self->mptSongBugExtra;
    int tempo = module[0x1cf];
    int playerCalls = 0;
    uint8_t seen[256] = { 0 };
    int patternOffset[4] = { 0 };
    int blankRows[4] = { 0 };
    int blankRowsCounter[4];
    while (pos < songLen) {
        if (seen[pos] != 0) {
            if (seen[pos] != 1)
                self->loops[self->songs] = true;
            break;
        }
        seen[pos] = 1;
        globalSeen[pos] = true;
        int i = module[0x1d0 + (pos << 1)];
        if (i == 0xff) {
            pos = module[0x1d1 + (pos << 1)];
            continue;
        }
        int ch;
        for (ch = 3; ch >= 0; ch--) {
            if (self->mptSongBugExtra == 0)
                i = ASAPInfo_GetMptTrackAddress(module, ch) - addrToOffset;
            else
                i = 0x1d0 + ch * ASAPInfo_GetMptTrackLen(module, 0);
            if ((unsigned)(i + (pos << 1)) >= (unsigned)moduleLen) return false;
            i = module[i + (pos << 1)];
            if (i >= 0x40)
                break;
            i = ASAPInfo_GetWord(module, 0x46 + (i << 1));
            patternOffset[ch] = i == 0 ? 0 : i - addrToOffset;
            blankRowsCounter[ch] = 0;
        }
        if (ch >= 0)
            break;
        for (i = 0; i < songLen; i++)
            if (seen[i] == 1)
                seen[i] = 2;
        for (int patternRows = module[0x1ce]; --patternRows >= 0;) {
            for (ch = 3; ch >= 0; ch--) {
                if (patternOffset[ch] == 0)
                    continue;
                if (--blankRowsCounter[ch] >= 0)
                    continue;
                for (;;) {
                    if (!step(self)) return false;
                    if ((i = ASAPInfo_SafeGetByte(module, moduleLen, patternOffset[ch]++)) == -1)
                        return false;
                    if (i < 0x40 || i == 0xfe)
                        break;
                    if (i < 0x80)
                        continue;
                    if (i < 0xc0) {
                        blankRows[ch] = i - 0x80;
                        continue;
                    }
                    if (i < 0xd0)
                        continue;
                    if (i < 0xe0) {
                        tempo = i - 0xcf;
                        continue;
                    }
                    patternRows = 0;
                }
                blankRowsCounter[ch] = blankRows[ch];
            }
            playerCalls += tempo;
        }
        pos++;
    }
    if (playerCalls > 0)
        ASAPInfo_AddSong(self, playerCalls);
    return true;
}

static bool ASAPInfo_ParseMpt(ASAPInfo *self, uint8_t const *module, int moduleLen, ASAPModuleType type)
{
    if (moduleLen < 0x1d0)
        return false;
    self->originalType = self->type = type;
    int track0Len = ASAPInfo_GetMptTrackLen(module, 0);
    self->mptSongBugExtra = 7 + ASAPInfo_GetWord(module, 4) - ASAPInfo_GetWord(module, 2) == moduleLen ? 0 : 3 * track0Len + ASAPInfo_GetMptTrackAddress(module, 1) - ASAPInfo_GetMptFirstInstrOrPatternAddr(module);
    if (!ASAPInfo_ParseModule(self, module, moduleLen - self->mptSongBugExtra))
        return false;
    if (ASAPInfo_GetMptTrackAddress(module, 0) != ASAPInfo_GetWord(module, 2) + 0x1ca)
        return false;
    if (track0Len < 2 || (track0Len & 1)) return false;
    int offset = ASAPInfo_GetWord(module, 2) - 6;
    for (int ch = 0; ch < 4; ch++) {
        int n = ASAPInfo_GetMptTrackLen(module, ch);
        int start = ASAPInfo_GetMptTrackAddress(module, ch) - offset;
        if (n < 0 || start < 0x1d0 || start + n > moduleLen - self->mptSongBugExtra)
            return false;
    }
    if (self->mptSongBugExtra && 0x1d0 + 4 * track0Len > moduleLen) return false;
    int songLen = track0Len >> 1;
    if (songLen > 0xfe)
        return false;
    bool globalSeen[256] = { false };
    self->songs = 0;
    for (int pos = 0; pos < songLen && self->songs < 32; pos++) {
        if (!globalSeen[pos]) {
            self->songPos[self->songs] = (uint8_t) pos;
            if (!ASAPInfo_ParseMptSong(self, module, moduleLen, globalSeen, songLen, pos))
                return false;
        }
    }
    if (self->songs == 0)
        return false;
    return true;
}

static int ASAPInfo_GetRmtInstrumentFrames(uint8_t const *module, int moduleLen, int instrument, int volume, int volumeFrame, bool onExtraPokey)
{
    int addrToOffset = ASAPInfo_GetWord(module, 2) - 6;
    instrument = ASAPInfo_GetWord(module, 0xe) - addrToOffset + (instrument << 1);
    if (instrument < 6 || instrument > moduleLen - 2) return -1;
    if (module[instrument + 1] == 0)
        return 0;
    instrument = ASAPInfo_GetWord(module, instrument) - addrToOffset;
    if (instrument < 6 || instrument > moduleLen - 8) return -1;
    int perFrame = module[0xc];
    int playerCall = volumeFrame * perFrame;
    int playerCalls = playerCall;
    int index = module[instrument] + 1 + playerCall * 3;
    int indexEnd = module[instrument + 2] + 3;
    int indexLoop = module[instrument + 3];
    if (indexLoop >= indexEnd)
        return 0;
    int volumeSlideDepth = module[instrument + 6];
    int volumeMin = module[instrument + 7];
    static const uint8_t RMT_VOLUME_SILENT[16] = { 16, 8, 4, 3, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1 };
    if (index >= indexEnd)
        index = (index - indexEnd) % (indexEnd - indexLoop) + indexLoop;
    else {
        do {
            if (index < 0 || index >= moduleLen - instrument) return -1;
            int vol = module[instrument + index];
            if (onExtraPokey)
                vol >>= 4;
            if ((vol & 0xf) >= RMT_VOLUME_SILENT[volume])
                playerCalls = playerCall + 1;
            playerCall++;
            index += 3;
        }
        while (index < indexEnd);
    }
    if (volumeSlideDepth == 0)
        return playerCalls / perFrame;
    int volumeSlide = 128;
    bool silentLoop = false;
    for (;;) {
        if (index >= indexEnd) {
            if (silentLoop)
                break;
            silentLoop = true;
            index = indexLoop;
        }
        if (index < 0 || index >= moduleLen - instrument) return -1;
        int vol = module[instrument + index];
        if (onExtraPokey)
            vol >>= 4;
        if ((vol & 0xf) >= RMT_VOLUME_SILENT[volume]) {
            playerCalls = playerCall + 1;
            silentLoop = false;
        }
        playerCall++;
        index += 3;
        volumeSlide -= volumeSlideDepth;
        if (volumeSlide < 0) {
            volumeSlide += 256;
            if (--volume <= volumeMin)
                break;
        }
    }
    return playerCalls / perFrame;
}

static bool ASAPInfo_ParseRmtSong(ASAPInfo *self, uint8_t const *module, int moduleLen, bool *globalSeen, int songLen, int posShift, int pos)
{
    int addrToOffset = ASAPInfo_GetWord(module, 2) - 6;
    int tempo = module[0xb];
    int frames = 0;
    int songOffset = ASAPInfo_GetWord(module, 0x14) - addrToOffset;
    int patternLoOffset = ASAPInfo_GetWord(module, 0x10) - addrToOffset;
    int patternHiOffset = ASAPInfo_GetWord(module, 0x12) - addrToOffset;
    uint8_t seen[256] = { 0 };
    int patternBegin[8] = { 0 };
    int patternOffset[8] = { 0 };
    int blankRows[8];
    int instrumentNo[8] = { 0 };
    int instrumentFrame[8] = { 0 };
    int volumeValue[8] = { 0 };
    int volumeFrame[8] = { 0 };
    while (pos < songLen) {
        if (seen[pos] != 0) {
            if (seen[pos] != 1)
                self->loops[self->songs] = true;
            break;
        }
        seen[pos] = 1;
        globalSeen[pos] = true;
        if (module[songOffset + (pos << posShift)] == 0xfe) {
            pos = module[songOffset + (pos << posShift) + 1];
            continue;
        }
        for (int ch = 0; ch < 1 << posShift; ch++) {
            int p = module[songOffset + (pos << posShift) + ch];
            if (p == 0xff)
                blankRows[ch] = 256;
            else {
                if (patternLoOffset + p >= patternHiOffset || patternHiOffset + p >= songOffset)
                    return false;
                patternOffset[ch] = patternBegin[ch] = module[patternLoOffset + p] + (module[patternHiOffset + p] << 8) - addrToOffset;
                if (patternOffset[ch] < 6 || patternOffset[ch] >= moduleLen)
                    return false;
                blankRows[ch] = 0;
            }
        }
        for (int i = 0; i < songLen; i++)
            if (seen[i] == 1)
                seen[i] = 2;
        for (int patternRows = module[0xa]; --patternRows >= 0;) {
            for (int ch = 0; ch < 1 << posShift; ch++) {
                if (--blankRows[ch] > 0)
                    continue;
                for (;;) {
                    if (!step(self)) return false;
                    int i = ASAPInfo_SafeGetByte(module, moduleLen, patternOffset[ch]++);
                    if (i == -1)
                        return false;
                    if ((i & 0x3f) < 62) {
                        int hi = ASAPInfo_SafeGetByte(module, moduleLen, patternOffset[ch]++);
                        if (hi == -1)
                            return false;
                        i += hi << 8;
                        if ((i & 0x3f) != 61) {
                            instrumentNo[ch] = i >> 10;
                            instrumentFrame[ch] = frames;
                        }
                        volumeValue[ch] = i >> 6 & 0xf;
                        volumeFrame[ch] = frames;
                        break;
                    }
                    if (i == 62) {
                        if ((blankRows[ch] = ASAPInfo_SafeGetByte(module, moduleLen, patternOffset[ch]++)) == -1)
                            return false;
                        break;
                    }
                    if ((i & 0x3f) == 62) {
                        blankRows[ch] = i >> 6;
                        break;
                    }
                    if ((i & 0xbf) == 63) {
                        if ((tempo = ASAPInfo_SafeGetByte(module, moduleLen, patternOffset[ch]++)) == -1)
                            return false;
                        continue;
                    }
                    if (i == 0xbf) {
                        if ((i = ASAPInfo_SafeGetByte(module, moduleLen, patternOffset[ch])) == -1)
                            return false;
                        patternOffset[ch] = patternBegin[ch] + i;
                        continue;
                    }
                    patternRows = -1;
                    break;
                }
                if (patternRows < 0)
                    break;
            }
            if (patternRows >= 0)
                frames += tempo;
        }
        pos++;
    }
    int instrumentFrames = 0;
    for (int ch = 0; ch < 1 << posShift; ch++) {
        int frame = instrumentFrame[ch];
        int tail = ASAPInfo_GetRmtInstrumentFrames(module, moduleLen, instrumentNo[ch], volumeValue[ch], volumeFrame[ch] - frame, ch >= 4);
        if (tail < 0) return false;
        frame += tail;
        if (instrumentFrames < frame)
            instrumentFrames = frame;
    }
    if (frames > instrumentFrames) {
        if (frames - instrumentFrames > 100)
            self->loops[self->songs] = false;
        frames = instrumentFrames;
    }
    if (frames > 0)
        ASAPInfo_AddSong(self, frames);
    return true;
}

static bool ASAPInfo_ValidateRmt(uint8_t const *module, int moduleLen)
{
    if (moduleLen < 0x30)
        return false;
    if (module[6] != 'R' || module[7] != 'M' || module[8] != 'T' || module[0xd] != 1)
        return false;
    return true;
}

static bool ASAPInfo_ParseRmt(ASAPInfo *self, uint8_t const *module, int moduleLen)
{
    if (!ASAPInfo_ValidateRmt(module, moduleLen))
        return false;
    int posShift;
    switch (module[9]) {
    case '4':
        posShift = 2;
        break;
    case '8':
        self->channels = 2;
        posShift = 3;
        break;
    default:
        return false;
    }
    int perFrame = module[0xc];
    if (perFrame < 1 || perFrame > 4)
        return false;
    self->originalType = self->type = ASAPModuleType_RMT;
    if (!ASAPInfo_ParseModule(self, module, moduleLen))
        return false;
    int blockLen = ASAPInfo_GetWord(module, 4) + 1 - self->music;
    int last = self->music + blockLen;
    int instruments = ASAPInfo_GetWord(module, 0xe);
    int lo = ASAPInfo_GetWord(module, 0x10);
    int hi = ASAPInfo_GetWord(module, 0x12);
    int song = ASAPInfo_GetWord(module, 0x14);
    if (blockLen < 16 || instruments < self->music + 16 || lo < instruments ||
        (lo - self->music) % 2 || hi < lo || hi + (hi - lo) > song || song >= last) return false;
    int songLen = last - song;
    if (posShift == 3 && (songLen & 4) != 0 && module[6 + blockLen - 4] == 0xfe)
        songLen += 4;
    if (songLen & ((1 << posShift) - 1)) return false;
    songLen >>= posShift;
    if (songLen >= 0x100)
        return false;
    bool globalSeen[256] = { false };
    self->songs = 0;
    for (int pos = 0; pos < songLen && self->songs < 32; pos++) {
        if (!globalSeen[pos]) {
            self->songPos[self->songs] = (uint8_t) pos;
            if (!ASAPInfo_ParseRmtSong(self, module, 6 + blockLen, globalSeen, songLen, posShift, pos))
                return false;
        }
    }
    self->fastplay = 312 / perFrame;
    self->player = 0x600;
    if (self->songs == 0)
        return false;
    uint8_t title[127];
    int titleLen;
    for (titleLen = 0; titleLen < 127 && 10 + blockLen + titleLen < moduleLen; titleLen++) {
        int c = module[10 + blockLen + titleLen];
        if (c == 0)
            break;
        title[titleLen] = (uint8_t) (ASAPInfo_IsValidChar(c) ? c : ' ');
    }
    memcpy(self->title, title, titleLen);
    self->title[titleLen] = 0;
    return true;
}

static bool ASAPInfo_ParseTmcSong(ASAPInfo *self, uint8_t const *module, int moduleLen, int pos)
{
    int addrToOffset = ASAPInfo_GetWord(module, 2) - 6;
    int tempo = module[0x24] + 1;
    int frames = 0;
    int patternOffset[8] = { 0 };
    int blankRows[8];
    for (;;) {
        if (437 + pos >= moduleLen) return false;
        if (module[437 + pos] >= 0x80) break;
        for (int ch = 7; ch >= 0; ch--) {
            int pat = module[437 + pos - 2 * ch];
            if (pat >= 128) return false;
            patternOffset[ch] = module[0xa6 + pat] + (module[0x126 + pat] << 8) - addrToOffset;
            blankRows[ch] = 0;
        }
        for (int patternRows = 64; --patternRows >= 0;) {
            for (int ch = 7; ch >= 0; ch--) {
                if (--blankRows[ch] >= 0)
                    continue;
                for (;;) {
                    if (!step(self)) return false;
                    int i = ASAPInfo_SafeGetByte(module, moduleLen, patternOffset[ch]++);
                    if (i == -1)
                        return false;
                    if (i < 0x40) {
                        patternOffset[ch]++;
                        break;
                    }
                    if (i == 0x40) {
                        if ((i = ASAPInfo_SafeGetByte(module, moduleLen, patternOffset[ch]++)) == -1)
                            return false;
                        if ((i & 0x7f) == 0)
                            patternRows = 0;
                        else
                            tempo = (i & 0x7f) + 1;
                        if (i >= 0x80)
                            patternOffset[ch]++;
                        break;
                    }
                    if (i < 0x80) {
                        if ((i = ASAPInfo_SafeGetByte(module, moduleLen, patternOffset[ch]++)) == -1)
                            return false;
                        i &= 0x7f;
                        if (i == 0)
                            patternRows = 0;
                        else
                            tempo = i + 1;
                        patternOffset[ch]++;
                        break;
                    }
                    if (i < 0xc0)
                        continue;
                    blankRows[ch] = i - 0xbf;
                    break;
                }
                if ((unsigned)patternOffset[ch] > (unsigned)moduleLen) return false;
            }
            frames += tempo;
        }
        pos += 16;
    }
    if (module[436 + pos] < 0x80)
        self->loops[self->songs] = true;
    ASAPInfo_AddSong(self, frames);
    return true;
}

static int ASAPInfo_ParseTmcTitle(uint8_t *title, int titleLen, uint8_t const *module, int moduleOffset)
{
    int lastOffset = moduleOffset + 29;
    while (module[lastOffset] == ' ') {
        if (--lastOffset < moduleOffset)
            return titleLen;
    }
    if (titleLen > 0) {
        title[titleLen++] = ' ';
        title[titleLen++] = '|';
        title[titleLen++] = ' ';
    }
    while (moduleOffset <= lastOffset) {
        int c = module[moduleOffset++] & 0x7f;
        switch (c) {
        case 20:
            c = '*';
            break;
        case 1:
        case 3:
        case 5:
        case 12:
        case 14:
        case 15:
        case 19:
            c += 96;
            break;
        case 24:
        case 26:
            c = 'z';
            break;
        default:
            if (!ASAPInfo_IsValidChar(c))
                c = ' ';
            break;
        }
        title[titleLen++] = (uint8_t) c;
    }
    return titleLen;
}

static bool ASAPInfo_ParseTmc(ASAPInfo *self, uint8_t const *module, int moduleLen)
{
    if (moduleLen < 0x1d0)
        return false;
    self->originalType = self->type = ASAPModuleType_TMC;
    if (!ASAPInfo_ParseModule(self, module, moduleLen))
        return false;
    self->channels = 2;
    int i = 0;
    while (module[0x66 + i] == 0) {
        if (++i >= 64)
            return false;
    }
    int lastPos = (module[0x66 + i] << 8) + module[0x26 + i] - ASAPInfo_GetWord(module, 2) - 0x1b0;
    if (0x1b5 + lastPos >= moduleLen)
        return false;
    do {
        if (lastPos < 16)
            return false;
        lastPos -= 16;
    }
    while (module[0x1b5 + lastPos] >= 0x80);
    self->songs = 0;
    if (!ASAPInfo_ParseTmcSong(self, module, moduleLen, 0))
        return false;
    for (i = 0; i < lastPos && self->songs < 32; i += 16)
        if (module[0x1b5 + i] >= 0x80) {
            if (!ASAPInfo_ParseTmcSong(self, module, moduleLen, i + 16))
                return false;
        }
    i = module[0x25];
    if (i < 1 || i > 4)
        return false;
    self->fastplay = 312 / i;
    uint8_t title[127];
    int titleLen = ASAPInfo_ParseTmcTitle(title, 0, module, 6);
    memcpy(self->title, title, titleLen);
    self->title[titleLen] = 0;
    return true;
}

static bool ASAPInfo_ParseTm2Song(ASAPInfo *self, uint8_t const *module, int moduleLen, int pos)
{
    int addrToOffset = ASAPInfo_GetWord(module, 2) - 6;
    int tempo = module[0x24] + 1;
    int playerCalls = 0;
    int patternOffset[8] = { 0 };
    int blankRows[8];
    for (;;) {
        if (918 + pos >= moduleLen) return false;
        int patternRows = module[918 + pos];
        if (patternRows == 0)
            break;
        if (patternRows >= 0x80) {
            self->loops[self->songs] = true;
            break;
        }
        for (int ch = 7; ch >= 0; ch--) {
            int pat = module[917 + pos - 2 * ch];
            patternOffset[ch] = module[0x106 + pat] + (module[0x206 + pat] << 8) - addrToOffset;
            blankRows[ch] = 0;
        }
        while (--patternRows >= 0) {
            for (int ch = 7; ch >= 0; ch--) {
                if (--blankRows[ch] >= 0)
                    continue;
                for (;;) {
                    if (!step(self)) return false;
                    int i = ASAPInfo_SafeGetByte(module, moduleLen, patternOffset[ch]++);
                    if (i == -1)
                        return false;
                    if (i == 0) {
                        patternOffset[ch]++;
                        break;
                    }
                    if (i < 0x40) {
                        if ((unsigned)patternOffset[ch] >= (unsigned)moduleLen) return false;
                        if (module[patternOffset[ch]++] >= 0x80)
                            patternOffset[ch]++;
                        break;
                    }
                    if (i < 0x80) {
                        patternOffset[ch]++;
                        break;
                    }
                    if (i == 0x80) {
                        if ((blankRows[ch] = ASAPInfo_SafeGetByte(module, moduleLen, patternOffset[ch]++)) == -1)
                            return false;
                        break;
                    }
                    if (i < 0xc0)
                        break;
                    if (i < 0xd0) {
                        tempo = i - 0xbf;
                        continue;
                    }
                    if (i < 0xe0) {
                        patternOffset[ch]++;
                        break;
                    }
                    if (i < 0xf0) {
                        patternOffset[ch] += 2;
                        break;
                    }
                    if (i < 0xff) {
                        blankRows[ch] = i - 0xf0;
                        break;
                    }
                    blankRows[ch] = 64;
                    break;
                }
                if ((unsigned)patternOffset[ch] > (unsigned)moduleLen) return false;
            }
            playerCalls += tempo;
        }
        pos += 17;
    }
    ASAPInfo_AddSong(self, playerCalls);
    return true;
}

static bool ASAPInfo_ParseTm2(ASAPInfo *self, uint8_t const *module, int moduleLen)
{
    if (moduleLen < 0x3a4)
        return false;
    self->originalType = self->type = ASAPModuleType_TM2;
    if (!ASAPInfo_ParseModule(self, module, moduleLen))
        return false;
    int i = module[0x25];
    if (i < 1 || i > 4)
        return false;
    self->fastplay = 312 / i;
    self->player = 0x800;
    if (module[0x1f] != 0)
        self->channels = 2;
    int lastPos = 0xffff;
    for (i = 0; i < 0x80; i++) {
        int instrAddr = module[0x86 + i] + (module[0x306 + i] << 8);
        if (instrAddr != 0 && instrAddr < lastPos)
            lastPos = instrAddr;
    }
    for (i = 0; i < 0x100; i++) {
        int patternAddr = module[0x106 + i] + (module[0x206 + i] << 8);
        if (patternAddr != 0 && patternAddr < lastPos)
            lastPos = patternAddr;
    }
    lastPos -= ASAPInfo_GetWord(module, 2) + 0x380;
    if (0x386 + lastPos >= moduleLen)
        return false;
    int c;
    do {
        if (lastPos < 17)
            return false;
        lastPos -= 17;
        c = module[918 + lastPos];
    }
    while (c == 0 || c >= 0x80);
    self->songs = 0;
    if (!ASAPInfo_ParseTm2Song(self, module, moduleLen, 0))
        return false;
    for (i = 0; i < lastPos && self->songs < 32; i += 17) {
        c = module[918 + i];
        if (c == 0 || c >= 0x80) {
            if (!ASAPInfo_ParseTm2Song(self, module, moduleLen, i + 17))
                return false;
        }
    }
    uint8_t title[127];
    int titleLen = ASAPInfo_ParseTmcTitle(title, 0, module, 0x27);
    titleLen = ASAPInfo_ParseTmcTitle(title, titleLen, module, 0x47);
    titleLen = ASAPInfo_ParseTmcTitle(title, titleLen, module, 0x67);
    memcpy(self->title, title, titleLen);
    self->title[titleLen] = 0;
    return true;
}
