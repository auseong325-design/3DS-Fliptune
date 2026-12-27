/* SPDX-License-Identifier: GPL-3.0-only */
#include <assert.h>
#include "../../app/csrc/near.c"

/* Exercise the driver's ownership, alignment and source checks without a radio. */
static int live, bindings, blocked, networks, stage, many;
static bool policy, host;
static const char *missing = "";
static u16 stranger;
static size_t size;
static Result sent;
int32_t sys_offered(const char *s) { return strcmp(missing, s) ? 0 : -1; }
void srvSetBlockingPolicy(bool v) { policy = v; }
Result udsInit(size_t n, const char *name)
{
    assert(!live && policy && n == 0x3000 && !strcmp(name, "Red Moon"));
    if (stage == 1) return -1;
    live++;
    return 0;
}
void udsExit(void) { assert(live && !networks && !bindings); live--; }
Result NDMU_GetExclusiveState(ndmExclusiveState *s)
{
    *s = stage == 2 ? NDM_EXCLUSIVE_STATE_INFRASTRUCTURE : NDM_EXCLUSIVE_STATE_LOCAL_COMMUNICATIONS;
    return 0;
}
void udsGenerateDefaultNetworkStruct(udsNetworkStruct *n, u32 id, u8 type, u8 max)
{
    assert(id == ID && type == 1 && max == 2);
    memset(n, 0, sizeof(*n));
    n->wlancommID = htonl(id);
    n->id8 = type;
    n->max_nodes = max;
    n->total_nodes = 1;
}
Result udsScanBeacons(void *buf, size_t bytes, udsNetworkScanInfo **list, size_t *count, u32 id, u8 type,
                      const u8 *mac, bool connected)
{
    assert(!host && !mac && !connected && !((uintptr_t)buf & 4095) && bytes == SCAN);
    if (stage == 3) return -1;
    *count = many;
    *list = calloc(many, sizeof(**list));
    for (int i = 0; i < many; i++) {
        udsNetworkStruct *n = &(*list)[i].network;
        udsGenerateDefaultNetworkStruct(n, id, type, 2);
        n->appdata_size = sizeof(mark);
        memcpy(n->appdata, mark, sizeof(mark));
    }
    return 0;
}
Result udsCreateNetwork(const udsNetworkStruct *n, const void *key, size_t len, udsBindContext *ctx, u8 ch, u32 recv)
{
    assert(n->max_nodes == 2 && key == group && len == sizeof(group));
    assert(ctx == &desk.binding && ch == 1 && recv == UDS_DEFAULT_RECVBUFSIZE);
    if (stage == 3 || stage == 4) return -1;
    networks++;
    bindings++;
    return 0;
}
Result udsConnectNetwork(const udsNetworkStruct *n, const void *key, size_t len, udsBindContext *ctx, u16 node,
                         udsConnectionType kind, u8 ch, u32 recv)
{
    assert(!host && node == 1 && kind == UDSCONTYPE_Client);
    return udsCreateNetwork(n, key, len, ctx, ch, recv);
}
Result udsSetApplicationData(const void *data, size_t len)
{
    assert(host && data == mark && len == sizeof(mark));
    return stage == 5 ? -1 : 0;
}
Result udsGetConnectionStatus(udsConnectionStatus *s)
{
    assert(live && networks && bindings);
    s->cur_NetworkNodeID = host ? 1 : 2;
    s->status = host ? 6 : 9;
    s->node_bitmask = 3;
    s->max_nodes = 2;
    s->total_nodes = stage == 7 ? 3 : stage == 8 ? 1 : 2;
    return stage == 6 ? -1 : 0;
}
Result udsSetNewConnectionsBlocked(bool block, bool clients, bool other)
{
    assert(host && block && clients && !other && !blocked);
    blocked++;
    return stage == 9 ? -1 : 0;
}
Result udsDestroyNetwork(void) { assert(host && networks); networks--; return 0; }
Result udsDisconnectNetwork(void) { assert(!host && networks); networks--; return 0; }
Result udsUnbind(udsBindContext *ctx) { assert(!networks && bindings && ctx == &desk.binding); bindings--; return 0; }
Result udsSendTo(u16 id, u8 ch, u8 flags, const void *buf, size_t n)
{
    assert(id == (host ? 2 : 1) && ch == CHANNEL && flags == UDS_SENDFLAG_Default);
    assert(!((uintptr_t)buf & 31) && n == FRAME && !((const u8*)buf)[n]);
    return sent;
}
Result udsPullPacket(const udsBindContext *ctx, void *p, size_t max, size_t *n, u16 *src)
{
    assert(ctx == &desk.binding && !((uintptr_t)p & 31) && max >= UDS_DATAFRAME_MAXSIZE);
    *n = size;
    *src = stranger ? stranger : desk.peer;
    memset(p, 7, max);
    return 0;
}
static void close_all(void)
{
    near_close();
    near_close();
    assert(!live && !bindings && !networks && !policy && !desk.open);
    blocked = 0;
}
int main(void)
{
    missing = "nwm::UDS";
    assert(near_open(true, "Red Moon") == OFF);
    missing = "ndm:u";
    assert(near_open(false, "Red Moon") == OFF);
    missing = "";
    assert(near_open(true, NULL) == OFF);
    for (int i = 0; i < 500; ++i) {
        host = i & 1;
        many = 1;
        for (stage = 1; stage <= 9; ++stage) {
            int rc = near_open(host, "Red Moon");
            if (stage <= 2) assert(rc == OFF);
            if (!rc && !near_poll()) {
                int result = near_poll();
                if (stage == 7) assert(result == BUSY);
                if (stage == 6) assert(result == OFF);
            }
            close_all();
        }
        stage = 0;
        assert(!near_open(host, "Red Moon"));
        assert(near_open(host, "Red Moon") == BUSY);
        if (!host) {
            many = 2;
            assert(near_poll() == BUSY);
            many = 0;
            assert(!near_poll() && !networks);
            many = 1;
        }
        assert(near_poll() == 0 && near_poll() == 1 && near_poll() == 1);
        u8 p[FRAME + 1] = {0};
        size = FRAME;
        stranger = 3;
        assert(near_read(p) == BUSY);
        stranger = 0;
        size++;
        assert(near_read(p) == LOST);
        size--;
        assert(near_read(p) == FRAME && p[FRAME - 1] == 7 && !p[FRAME]);
        sent = 0xC86113F0u;
        assert(!near_send(p, FRAME));
        sent = -1;
        assert(near_send(p, FRAME) == OFF);
        stage = 8;
        assert(near_poll() == LOST);
        close_all();
    }
    return 0;
}
