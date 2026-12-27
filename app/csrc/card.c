/* SPDX-License-Identifier: GPL-3.0-only */
/* The card and the files inside the program. The card's archive is opened for every call that needs one: a card that was taken
 * out and put back needs no care then, and threads share nothing but the session with the file system, which takes one call
 * after the other. */
#include <3ds.h>
#include <fcntl.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>
#include "sys.h"

#ifndef NDEBUG
/* For tests: a card that has stopped answering. Whoever asks for something never comes back, as with a real one. */
static volatile bool silent;
void card_stop(void) { silent = true; }
static __attribute__((noinline)) void asked(void) { while (silent) svcSleepThread(1000000000); }
#else
#define asked() ((void)0)
#endif

/* Match card::ok before using any output from an IPC reply, including a handle or byte count. */
static bool failed(Result rc) { return R_FAILED(rc) || (R_MODULE(rc) == RM_FS && R_DESCRIPTION(rc) >= 100); }

static FS_Path nowhere(void) { return (FS_Path){ PATH_EMPTY, 1, "" }; }
static FS_Path wide(const uint16_t *path, uint32_t n) { return (FS_Path){ PATH_UTF16, (n + 1) * 2, path }; }
/* Runs `what`, which uses `card`, with the archive open. */
#define WITH_CARD(what) \
    FS_Archive card; \
    Result rc = FSUSER_OpenArchive(&card, ARCHIVE_SDMC, nowhere()); \
    if (!failed(rc)) { rc = (what); FSUSER_CloseArchive(card); } \
    return rc

int32_t card_open(const uint16_t *path, uint32_t n, uint32_t how, uint32_t *file)
{
    asked();
    return FSUSER_OpenFileDirectly(file, ARCHIVE_SDMC, nowhere(), wide(path, n), how, 0);
}
int32_t card_modified(const uint16_t *path, uint32_t n, uint64_t *time)
{
    WITH_CARD(FSUSER_ControlArchive(card, ARCHIVE_ACTION_GET_TIMESTAMP, (void *)path, (n + 1) * 2, time, sizeof(*time)));
}
int32_t card_size(uint32_t file, uint64_t *size) { return FSFILE_GetSize(file, size); }
int32_t card_set_size(uint32_t file, uint64_t size) { return FSFILE_SetSize(file, size); }
int32_t card_read(uint32_t file, uint64_t at, void *to, uint32_t n, uint32_t *got) { asked(); return FSFILE_Read(file, got, at, to, n); }
int32_t card_write(uint32_t file, uint64_t at, const void *from, uint32_t n, bool last)
{
    asked();
    u32 done = 0;
    Result rc = FSFILE_Write(file, &done, at, from, n, last ? FS_WRITE_FLUSH | FS_WRITE_UPDATE_TIME : 0);
    /* a short write without an error: the card is full */
    return failed(rc) || done == n ? rc : MAKERESULT(RL_PERMANENT, RS_OUTOFRESOURCE, RM_FS, 210);
}
/* libctru keeps the handle when the file system says no to the closing: the card is gone. Nobody can use it any more. */
static Result let_go(Result rc, Handle h)
{
    if (R_FAILED(rc)) svcCloseHandle(h);
    return rc;
}
/* Also covers the .3dsx itself when RomFS discards its old mount after removal. */
Result __real_FSFILE_Close(Handle file);
Result __wrap_FSFILE_Close(Handle file) { return let_go(__real_FSFILE_Close(file), file); }
int32_t card_close(uint32_t file) { return FSFILE_Close(file); }
int32_t card_make_dir(const uint16_t *path, uint32_t n) { WITH_CARD(FSUSER_CreateDirectory(card, wide(path, n), 0)); }
int32_t card_remove(const uint16_t *path, uint32_t n) { WITH_CARD(FSUSER_DeleteFile(card, wide(path, n))); }
int32_t card_rename(const uint16_t *from, uint32_t n, const uint16_t *to, uint32_t m)
{
    WITH_CARD(FSUSER_RenameFile(card, wide(from, n), card, wide(to, m)));
}
int32_t card_free(uint64_t *bytes)
{
    FS_ArchiveResource r;
    Result rc = FSUSER_GetSdmcArchiveResource(&r);
    if (!failed(rc)) *bytes = (u64)r.freeClusters * r.clusterSize;
    return rc;
}

/* A folder that is being read keeps the archive open: nothing promises that it works without. */
int32_t card_dir_open(const uint16_t *path, uint32_t n, CardDir *dir)
{
    asked();
    Result rc = FSUSER_OpenArchive(&dir->card, ARCHIVE_SDMC, nowhere());
    if (failed(rc)) return rc;
    rc = FSUSER_OpenDirectory(&dir->handle, dir->card, wide(path, n));
    if (failed(rc)) FSUSER_CloseArchive(dir->card);
    return rc;
}
uint32_t card_dir_room(void) { return CARD_ENTRIES * sizeof(FS_DirectoryEntry); }
int32_t card_dir_read(const CardDir *dir, void *room, CardEntry *e, uint32_t *got)
{
    asked();
    const FS_DirectoryEntry *d = room;
    Result rc = FSDIR_Read(dir->handle, got, CARD_ENTRIES, room);
    if (failed(rc)) return rc;
    if (*got > CARD_ENTRIES) *got = CARD_ENTRIES;
    for (u32 i = 0; i < *got; i++) {
        e[i].size = d[i].fileSize;
        e[i].dir = d[i].attributes & FS_ATTRIBUTE_DIRECTORY ? 1 : 0;
        memcpy(e[i].name, d[i].name, sizeof e[i].name);
    }
    return rc;
}
void card_dir_close(const CardDir *dir)
{
    let_go(FSDIR_Close(dir->handle), dir->handle);
    FSUSER_CloseArchive(dir->card);
}

/* The files inside the program lie on the card too when it was started as a .3dsx, in one file that libctru keeps open. A card
 * that was out has forgotten that file, so after a failed read it is opened anew, as soon as nobody reads from the old one.
 * Used by one thread at a time. */
static int rom_users;
static bool rom_lost;

bool rom_open(void) { return R_SUCCEEDED(romfsMountSelf("romfs")); }
int rom_file(const char *path, uint32_t *size)
{
    char p[128] = "romfs:";
    struct stat s;
    if (strlen(path) >= sizeof p - 6) return -1;
    if (rom_lost && rom_users == 0) {
        romfsUnmount("romfs");
        rom_lost = !rom_open();
    }
    if (rom_lost) return ROM_LOST;
    strcat(p, path);
    int f = open(p, O_RDONLY);
    if (f < 0) return -1;
    if (fstat(f, &s) != 0) { close(f); return -1; }
    *size = s.st_size;
    rom_users++;
    return f;
}
int rom_read(int file, uint32_t at, void *to, uint32_t n)
{
    asked();
    int got = lseek(file, at, SEEK_SET) == (off_t)at ? read(file, to, n) : -1;
    if (got > 0 || n == 0) return got;
    rom_lost = true;
    return -1;
}
void rom_close(int file)
{
    close(file);
    rom_users--;
}
