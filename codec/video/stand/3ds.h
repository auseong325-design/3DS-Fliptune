// SPDX-License-Identifier: MIT
/* What mvd.c and libctru's own mvd.c need of the system, for a stand-in on the PC (mvd-test.c). */
#ifndef STAND_3DS_H
#define STAND_3DS_H
#include <3ds/types.h>
#include <3ds/result.h>
#include <3ds/ipc.h>
#include <3ds/services/mvd.h>
#include <stdlib.h>
#define CUR_PROCESS_HANDLE 0xFFFF8001
#define SYSCLOCK_ARM11 268111856
u32 *getThreadCommandBuffer(void);
Result svcSendSyncRequest(Handle);
Result svcCloseHandle(Handle);
void svcSleepThread(s64 ns);
u64 svcGetSystemTick(void);
Result srvGetServiceHandle(Handle *, const char *);
Result srvIsServiceRegistered(bool *, const char *);
void srvSetBlockingPolicy(bool);
u32 osConvertVirtToPhys(const void *);
void *osConvertOldLINEARMemToNew(const void *);
void *linearAlloc(size_t);
void *linearMemAlign(size_t, size_t);
void linearFree(void *);
Result GSPGPU_FlushDataCache(const void *, u32);
Result GSPGPU_InvalidateDataCache(const void *, u32);
#define AtomicPostIncrement(p) __atomic_fetch_add(p,1,__ATOMIC_SEQ_CST)
#define AtomicDecrement(p) __atomic_sub_fetch(p,1,__ATOMIC_SEQ_CST)
#endif
