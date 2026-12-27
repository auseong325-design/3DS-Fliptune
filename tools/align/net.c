/* SPDX-License-Identifier: GPL-3.0-only */
#include <assert.h>
#include "../../link/ctr.c"

// Nothing reaches a real socket or service.
static bool nonblocking, ac, soc, wifi = true, fail_ssl, fail_close;
static const char *absent = "";
static int sockets, sessions;
Handle __sslc_servhandle;
int32_t sys_offered(const char *name) { return strcmp(name, absent) ? 0 : -1; }
void srvSetBlockingPolicy(bool value) { nonblocking = value; }
Result acInit(void) { assert(nonblocking && !ac); ac = true; return 0; }
void acExit(void) { assert(ac && !soc); ac = false; }
Result ACU_GetWifiStatus(u32 *status) { assert(ac); *status = wifi; return 0; }
Result socInit(u32 *p, u32 n)
{
    assert(ac && nonblocking && !soc && !((uintptr_t)p % 4096) && n == 1024 * 1024);
    soc = true;
    return 0;
}
Result socExit(void) { assert(soc && !sockets); soc = false; return fail_close ? -1 : 0; }
int SOCU_GetIPInfo(struct in_addr *ip, struct in_addr *net, struct in_addr *broadcast)
{
    assert(soc && !broadcast);
    ip->s_addr = 1;
    net->s_addr = 255;
    return 0;
}
int socket(int af, int type, int proto)
{
    assert(soc && af == AF_INET && (type == SOCK_DGRAM || type == SOCK_STREAM) && !proto);
    return ++sockets;
}
int fcntl(int fd, int cmd, ...) { assert(fd == sockets && cmd == F_SETFL); return 0; }
int bind(int fd, const struct sockaddr *addr, socklen_t n) { assert(fd && addr && n); return 0; }
int connect(int fd, const struct sockaddr *addr, socklen_t n) { assert(fd && addr && n); return 0; }
int closesocket(int fd) { assert(soc && fd == sockets && sockets > 0); --sockets; return 0; }
Result sslcInit(Handle h)
{
    assert(!h && nonblocking && !sessions && !__sslc_servhandle);
    __sslc_servhandle = ++sessions;
    return fail_ssl ? -1 : 0;
}
Result sslcGenerateRandomData(u8 *p, u32 n) { assert(sessions && !nonblocking); memset(p, 7, n); return 0; }
Result svcCloseHandle(Handle h) { assert(h == 1 && sessions == 1); sessions--; return 0; }
void sslcExit(void) { svcCloseHandle(__sslc_servhandle); __sslc_servhandle = 0; }

int main(void)
{
    uint8_t ip[4], net[4], p[32];
    const char *names[] = {"ac:i", "ac:u", "soc:U"};
    for (int i = 0; i < 3; i++) {
        absent = names[i];
        assert(ft_net_open(ip, net) < 0 && !ac && !soc);
    }
    absent = "ssl:C";
    assert(ft_net_random(p, sizeof p) < 0 && !sessions);
    absent = "";
    wifi = false;
    assert(ft_net_open(ip, net) < 0 && !ac);
    wifi = true;
    for (int i = 0; i < 500; i++) {
        assert(!ft_net_open(ip, net) && ft_net_open(ip, net) < 0);
        assert(!ft_net_connect(ip) && ft_net_alive());
        fail_ssl = true;
        assert(ft_net_random(p, sizeof p) < 0 && !sessions);
        fail_ssl = false;
        assert(!ft_net_random(p, sizeof p) && !sessions && p[31] == 7);
        wifi = false;
        assert(!ft_net_alive());
        ft_net_close();
        ft_net_close();
        assert(!nonblocking && !sockets && !ac && !soc && !pool);
        wifi = true;
    }
    assert(!ft_net_open(ip, net));
    fail_close = true;
    u32 *held = pool;
    ft_net_close();
    assert(retired && ft_net_open(ip, net) < 0);
    free(held); // stand-in only
    return 0;
}
