/* SPDX-License-Identifier: GPL-3.0-only */
/* One worker owns this service from open to close. No IPC from APT callbacks.
 * UDS maps ordinary page-aligned memory, not a DSP or graphics buffer. */
#include <3ds.h>
#include <arpa/inet.h>
#include <malloc.h>
#include <stdlib.h>
#include <string.h>
#include "sys.h"

enum { CHANNEL = 1, ID = 0x46545031, SCAN = 0x4000, FRAME = 1039,
       OFF = -1, LOST = -2, BUSY = -3, MEMORY = -4 };
static const char group[] = "Fliptune Paper 1"; /* group selector, public */
static const u8 mark[] = { 'F', 'T', 'P', 1 };
static struct {
    udsBindContext binding;
    bool open, host, bound, paired;
    u16 peer;
} desk;

void near_close(void)
{
    if (!desk.open) return;
    if (desk.bound) {
        if (desk.host) udsDestroyNetwork();
        else udsDisconnectNetwork();
        udsUnbind(&desk.binding);
    }
    udsExit();
    memset(&desk, 0, sizeof(desk));
}

int near_open(bool host, const char *alias)
{
    if (desk.open) return BUSY;
    if (!alias || !*alias || strlen(alias) > 10) return OFF;
    if (sys_offered("ndm:u") || sys_offered("nwm::UDS") || sys_offered("cfg:u")) return OFF;
    srvSetBlockingPolicy(true);
    Result rc = udsInit(0x3000, alias);
    srvSetBlockingPolicy(false);
    if (R_FAILED(rc)) return OFF;
    desk.open = true;
    desk.host = host;
    desk.peer = host ? 2 : UDS_HOST_NETWORKNODEID;
    /* With Rosalina networking, entering local mode can appear to succeed. */
    ndmExclusiveState state = NDM_EXCLUSIVE_STATE_NONE;
    if (R_FAILED(NDMU_GetExclusiveState(&state)) || state != NDM_EXCLUSIVE_STATE_LOCAL_COMMUNICATIONS) {
        near_close();
        return OFF;
    }
    return 0;
}

static int start(void)
{
    udsNetworkStruct n;
    udsGenerateDefaultNetworkStruct(&n, ID, 1, 2);
    n.attributes |= htons(UDSNETATTR_DisableConnectSpectators);
    if (R_FAILED(udsCreateNetwork(&n, group, sizeof(group), &desk.binding, CHANNEL, UDS_DEFAULT_RECVBUFSIZE)))
        return OFF;
    desk.bound = true;
    return R_FAILED(udsSetApplicationData(mark, sizeof(mark))) ? OFF : 0;
}

static int join(void)
{
    void *scan = memalign(0x1000, SCAN);
    if (!scan) return MEMORY;
    udsNetworkScanInfo *list = NULL;
    size_t count = 0;
    Result rc = udsScanBeacons(scan, SCAN, &list, &count, ID, 1, NULL, false);
    free(scan);
    int result = R_FAILED(rc) ? OFF : 0;
    udsNetworkStruct *found = NULL;
    if (!result) for (size_t i = 0; i < count; ++i) {
        udsNetworkStruct *n = &list[i].network;
        if (n->wlancommID != htonl(ID) || n->id8 != 1 || n->max_nodes != 2 ||
            n->appdata_size != sizeof(mark) || memcmp(n->appdata, mark, sizeof(mark))) continue;
        if (found || n->total_nodes != 1) { result = BUSY; break; }
        found = n;
    }
    if (found && !result) {
        rc = udsConnectNetwork(found, group, sizeof(group), &desk.binding, UDS_HOST_NETWORKNODEID,
                               UDSCONTYPE_Client, CHANNEL, UDS_DEFAULT_RECVBUFSIZE);
        if (R_FAILED(rc)) result = LOST;
        else desk.bound = true;
    }
    free(list);
    return result;
}

/* One discovery attempt or status query. Never replace a peer after a disconnect. */
int near_poll(void)
{
    if (!desk.open) return OFF;
    if (!desk.bound) return desk.host ? start() : join();
    udsConnectionStatus s = {0};
    if (R_FAILED(udsGetConnectionStatus(&s))) return OFF;
    if (s.status == 7 && !desk.paired) return 0;
    if (s.status != (desk.host ? 6u : 9u)) return LOST;
    if (s.max_nodes != 2 || s.total_nodes > 2 || (s.node_bitmask & ~3u)) return BUSY;
    if (s.cur_NetworkNodeID != (desk.host ? 1 : 2)) return LOST;
    if (s.node_bitmask != 3 || s.total_nodes != 2) return desk.paired ? LOST : 0;
    if (desk.host && !desk.paired && R_FAILED(udsSetNewConnectionsBlocked(true, true, false))) return BUSY;
    desk.paired = true;
    return 1;
}

int near_send(const u8 *p, size_t size)
{
    if (!desk.paired || !size || size > FRAME) return LOST;
    /* Static IPC buffers round up to a word. Never send bytes from the caller's stack. */
    _Alignas(32) u8 data[1056] = {0};
    memcpy(data, p, size);
    Result rc = udsSendTo(desk.peer, CHANNEL, UDS_SENDFLAG_Default, data, size);
    return R_FAILED(rc) && (u32)rc != 0xC86113F0u ? OFF : 0;
}

int near_read(u8 *p)
{
    if (!desk.paired) return LOST;
    _Alignas(32) u8 data[1504];
    size_t n = 0;
    u16 id = 0;
    if (R_FAILED(udsPullPacket(&desk.binding, data, sizeof(data), &n, &id))) return OFF;
    if (!n) return 0;
    if (id != desk.peer) return BUSY;
    if (n > FRAME) return LOST;
    memcpy(p, data, n);
    return (int)n;
}
