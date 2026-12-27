/* SPDX-License-Identifier: GPL-3.0-only */
/* The same csndInit and csndExit as in the app. Fail each step of opening, and count every handle and mapping. */
#include <assert.h>
#include <3ds.h>
#include <string.h>

enum { SERVICE = 1, MUTEX = 2, BLOCK = 4 };
static int live, fail;
static bool mapped, started;
static u32 memory[4096], command[16];
Result srvGetServiceHandle(Handle *out, const char *name)
{
    assert(!live && !strcmp(name, "csnd:SND"));
    if (fail == 1) return -1;
    live = *out = SERVICE;
    return 0;
}
Result svcCloseHandle(Handle h)
{
    assert((live & h) && !(h == BLOCK && mapped));
    live &= ~h;
    return 0;
}
Result svcSendSyncRequest(Handle h)
{
    assert(h == SERVICE && (live & SERVICE));
    command[1] = 0;
    switch (command[0] >> 16) {
    case 1:
        if (fail == 2) return -1;
        started = true;
        command[3] = MUTEX;
        command[4] = BLOCK;
        live |= MUTEX | BLOCK;
        break;
    case 2: assert(started); started = false; break;
    case 3: break;
    case 5: if (fail == 5) return -1; break;
    case 6: break;
    default: assert(false);
    }
    return 0;
}
Result svcWaitSynchronizationN(s32 *out, const Handle *h, s32 n, bool all, s64 timeout)
{
    assert(*h == MUTEX && n == 1 && !all && timeout == -1);
    *out = 0;
    return 0;
}
Result svcReleaseMutex(Handle h) { assert(h == MUTEX); return 0; }
void *mappableAlloc(size_t n) { assert(n <= sizeof memory); return fail == 3 ? NULL : memory; }
void mappableFree(void *p) { assert(p == memory && !mapped); }
Result svcMapMemoryBlock(Handle h, u32 v, MemPerm a, MemPerm b)
{
    assert(h == BLOCK && !mapped && v == (u32)(uintptr_t)memory && a == MEMPERM_READWRITE && b == MEMPERM_DONTCARE);
    if (fail == 4) return -1;
    mapped = true;
    return 0;
}
Result svcUnmapMemoryBlock(Handle h, u32 v)
{
    assert(h == BLOCK && mapped && v == (u32)(uintptr_t)memory);
    mapped = false;
    return 0;
}
#define getThreadCommandBuffer() command
#include "csnd_handles.c"

int main(void)
{
    for (fail = 0; fail <= 5; fail++) {
        for (int visit = 0; visit < 500; visit++) {
            assert((csndInit() != 0) == (fail != 0));
            if (!fail) {
                assert(!csndInit());
                assert(csndAddCmd(0x300) == memory + (visit % 256) * 8 + 2);
                assert(!csndExecCmds(false));
                csndExit();
                assert(live == (SERVICE | MUTEX | BLOCK) && mapped && started);
                csndExit();
            }
            assert(!live && !started && !mapped);
        }
    }
}
