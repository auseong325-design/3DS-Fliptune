/* SPDX-License-Identifier: GPL-3.0-only */
#include <assert.h>
#include "../../app/csrc/ear.c"

static u8 mic[ROOM] __attribute__((aligned(4096)));
static u32 low, high;
void sys_clean(const void *p, u32 bytes)
{
    low = (const u8 *)p - mic;
    high = low + bytes;
    assert(!(low % 32) && !(high % 32) && high <= ROOM);
}

static void microphone(void)
{
    memory = mic;
    int16_t out[512];
    for (u32 i = 0; i < EAR_ROOM; i++) {
        u32 n = EAR_ROOM - i < 512 ? EAR_ROOM - i : 512;
        mic[i * 2] = i;
        assert(ear_copy(i, out, n));
        assert(low <= 2*i && 2*i - low < 32 && high >= 2*(i+n) && high - 2*(i+n) < 32);
        assert(out[0] == (u8)i);
    }
    assert(!ear_copy(EAR_ROOM, out, 1));
    memory = NULL;
}

#include "../../app/csrc/eye.c"

/* Service-level errors can leave plausible-looking values in the IPC reply. The ports of the cameras are in eyes.c. */
static int status, freed;
u64 sys_tick(void) { return 0; }
static int owners;
int32_t sys_offered(const char *name) { assert(!strcmp(name, "y2r:u")); return status == 1 ? -1 : 0; }
Result __real_y2rInit(void)
{
    assert(!owners);
    if (status == 2) return -2;
    owners++;
    return 0;
}
void __real_y2rExit(void) { assert(owners == 1); owners--; }

static void one_converter(void)
{
    for (int i = 0; i < 500; i++) {
        status = 1;
        assert(__wrap_y2rInit() == -1);
        status = 2;
        assert(__wrap_y2rInit() == -2);
        status = 0;
        assert(__wrap_y2rInit() == 0);
        assert(R_FAILED(__wrap_y2rInit()));
        __wrap_y2rExit();
    }
    assert(!owners && eye_clashes() == 500);
}
Result CAMU_StopCapture(u32 p) { assert(p == ports); return 0; }
Result CAMU_IsBusy(bool *busy, u32 p) { (void)p; *busy = false; return 0; }
Result CAMU_ClearBuffer(u32 p) { assert(p == ports); return 0; }
Result CAMU_SetReceiving(Handle *h, void *to, u32 p, u32 size, s16 n) { (void)h; (void)to; (void)p; (void)size; (void)n; assert(false); }
Result CAMU_StartCapture(u32 p) { (void)p; assert(false); }
Result CAMU_Activate(u32 which) { assert(which == SELECT_NONE); return 0; }
static int file_closes;
Result svcCloseHandle(Handle h)
{
    if (h == 13) file_closes++;
    else assert(h == 12);
    return 0;
}
void sys_pause(u32 us) { assert(us == 1000); }
void linearFree(void *p) { (void)p; freed++; }
/* The buffers still in use in these tests must not even be wiped. */
Result GSPGPU_FlushDataCache(const void *p, u32 n) { (void)p; (void)n; assert(false); }
Result Y2RU_StopConversion(void) { return 0; }

Result svcClearEvent(Handle h) { assert(h == 12); return 0; }
Result svcWaitSynchronization(Handle h, s64 ns) { assert(h == 12 && ns > 0); return 0; }
Result Y2RU_SetConversionParams(const Y2RU_ConversionParams *p) { assert(p->input_line_width == EYE_W); return 0; }
Result Y2RU_SetSendingYUYV(const void *p, u32 n, s16 bytes, s16 gap)
{
    assert(p == mic && n == RAW && bytes == EYE_W*2 && gap == 0);
    return 0;
}
static u16 tile[TILES / 2];
Result Y2RU_SetReceiving(void *p, u32 n, s16 bytes, s16 gap)
{
    assert(p == tile && n == RAW && bytes == EYE_W*16 && gap == GAP);
    return 0;
}
Result Y2RU_StartConversion(void) { return 0; }
Result Y2RU_IsDoneReceiving(bool *done) { *done = true; return status == 0 ? 0 : -1; }
Result Y2RU_IsBusyConversion(bool *busy) { *busy = status == 2; return 0; }
static void converter_test(void)
{
    armed = 0;
    fault = 0;
    turned = 12;
    tiles[0][0] = tile;
    sides = 1;
    ports = PORT_CAM1;
    side[0].raw[0] = mic;
    status = 0;
    assert(colour(mic, EYE_W, EYE_H, tile, false) == 0);
    status = 1;
    assert(colour(mic, EYE_W, EYE_H, tile, false) == EYE_LATE);
    status = 2;
    assert(colour(mic, EYE_W, EYE_H, tile, false) == Y2R_STUCK);
    eye_close();
    eye_forget();
    assert(!freed && held_input == mic && held_output == tile);
}

#include "../../app/csrc/card.c"

enum { FULL = 0x086044D2, TAKEN = 0x082044BE };
static unsigned archive_count;
void svcSleepThread(s64 ns) { (void)ns; assert(false); }
Result FSUSER_OpenArchive(FS_Archive *a, FS_ArchiveID id, FS_Path p)
{
    assert(id == ARCHIVE_SDMC && p.type == PATH_EMPTY);
    *a = 99;
    if (status == 1) return FULL;
    archive_count++;
    return 0;
}
Result FSUSER_OpenDirectory(Handle *h, FS_Archive a, FS_Path p)
{
    assert(archive_count == 1 && a == 99 && p.type == PATH_UTF16);
    *h = 0xBAD;
    return FULL;
}
Result FSUSER_CloseArchive(FS_Archive a) { assert(a == 99 && archive_count == 1); archive_count--; return 0; }
Result FSDIR_Read(Handle h, u32 *got, u32 n, FS_DirectoryEntry *entries)
{
    (void)h; (void)n; (void)entries;
    *got = 1;
    return FULL;
}
Result FSFILE_Write(Handle h, u32 *done, u64 at, const void *data, u32 n, u32 flags)
{
    (void)h; (void)at; (void)data; (void)n; (void)flags;
    *done = 0;
    return status == 3 ? TAKEN : 0;
}

Result __real_FSFILE_Close(Handle h) { return status == 1 ? -1 : svcCloseHandle(h); }

static void card_test(void)
{
    for (int i = 0; i < 500; i++) {
        status = 1;
        assert(__wrap_FSFILE_Close(13) == -1);
        status = 0;
        assert(__wrap_FSFILE_Close(13) == 0);
    }
    assert(file_closes == 1000);
    CardDir dir = {0};
    u16 path[] = {'/', 0};
    for (int i = 0; i < 500; i++) {
        status = 1;
        assert(card_dir_open(path, 1, &dir) == FULL);
        status = 2;
        assert(card_dir_open(path, 1, &dir) == FULL && !archive_count);
    }
    CardEntry e = { .size = 123 };
    FS_DirectoryEntry room = {0};
    u32 got;
    assert(card_dir_read(&dir, &room, &e, &got) == FULL && e.size == 123);
    assert(R_FAILED(card_write(1, 0, path, 2, true)));
    status = 3;
    assert(card_write(1, 0, path, 2, true) == TAKEN);
    status = 0;
}

#include "../../app/csrc/stack.h"

static void stacks_test(void)
{
    StackMark a = {0}, b = {0};
    u32 x[64], y[32];
    assert(room_left(&b) == UINT32_MAX);
    mark_room(&b, y, y + 32);
    mark_room(&a, x, x + 64);
    x[30] = 0;
    assert(room_left(&b) == 128 && room_left(&a) == 120);
    for (int i = 0; i < 500; i++) {
        y[12] = 0;
        retire_stack(&b);
        assert(!b.low);
        y[0] = 0;
        assert(room_left(&b) == 48);
        mark_room(&b, y, y + 32);
        assert(room_left(&b) == 48);
    }
    y[0] = 0;
    retire_stack(&b);
    assert(room_left(&b) == 0 && room_left(&a) == 120);
}

int main(void)
{
    stacks_test();
    card_test();
    microphone();
    one_converter();
    converter_test();
}
