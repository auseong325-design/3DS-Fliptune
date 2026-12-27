// SPDX-License-Identifier: MIT
#include <3ds.h>
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <malloc.h>
#include <poll.h>
#include <string.h>
#include <unistd.h>
#include "link.h"

enum { PORT = 47731, POOL = 1024 * 1024 };
static u32 *pool;
static int udp = -1, tcp = -1;
static struct in_addr own, mask;
static bool retired;
extern int32_t sys_offered(const char *name);

void ft_net_close(void) {
    if (!pool) return;
    if (tcp >= 0) closesocket(tcp);
    if (udp >= 0) closesocket(udp);
    tcp = udp = -1;
    // The shared block is inaccessible while SOC owns it.
    if (socExit() == 0) free(pool);
    else retired = true;
    pool = NULL;
    acExit();
}

static int channel(int type) {
    int fd = socket(AF_INET, type, 0);
    if (fd < 0) return -1;
    if (fcntl(fd, F_SETFL, O_NONBLOCK) < 0) {
        closesocket(fd);
        return -1;
    }
    return fd;
}

int ft_net_open(uint8_t ip[4], uint8_t net[4]) {
    if (pool || retired) return -1;
    // Nonblocking service lookup only covers a full port. acInit asks for ac:i first.
    if (sys_offered("ac:i") || sys_offered("ac:u") || sys_offered("soc:U")) return -1;
    srvSetBlockingPolicy(true);
    Result r = acInit();
    srvSetBlockingPolicy(false);
    if (R_FAILED(r)) return -1;
    u32 status = 0;
    if (r != 0 || ACU_GetWifiStatus(&status) != 0 || !status) {
        acExit();
        return -1;
    }
    if (!(pool = memalign(4096, POOL))) {
        acExit();
        return -2;
    }
    srvSetBlockingPolicy(true);
    r = socInit(pool, POOL);
    srvSetBlockingPolicy(false);
    if (r != 0) {
        acExit();
        free(pool);
        pool = NULL;
        return -1;
    }
    if (SOCU_GetIPInfo(&own, &mask, NULL) || !own.s_addr || !mask.s_addr) {
        ft_net_close();
        return -1;
    }
    memcpy(ip, &own.s_addr, 4);
    memcpy(net, &mask.s_addr, 4);
    udp = channel(SOCK_DGRAM);
    struct sockaddr_in addr = {.sin_family = AF_INET, .sin_port = htons(PORT)};
    if (udp >= 0 && bind(udp, (struct sockaddr *)&addr, sizeof addr)) {
        closesocket(udp);
        udp = -1;
    }
    return udp < 0 ? 1 : 0; // Manual entry still works.
}

int ft_net_alive(void) {
    struct in_addr ip, net;
    u32 status = 0;
    return pool && !ACU_GetWifiStatus(&status) && status && !SOCU_GetIPInfo(&ip, &net, NULL) &&
           ip.s_addr == own.s_addr && net.s_addr == mask.s_addr;
}

int ft_net_beacon(uint8_t packet[40], uint8_t from[4]) {
    if (udp < 0) return 0;
    struct sockaddr_in source = {0};
    socklen_t len = sizeof source;
    uint8_t data[41];
    int n = recvfrom(udp, data, sizeof data, 0, (struct sockaddr *)&source, &len);
    if (n < 0 && errno != EWOULDBLOCK && errno != EAGAIN && errno != EINTR) return -1;
    if (n != 40 || source.sin_family != AF_INET) return 0;
    memcpy(packet, data, 40);
    memcpy(from, &source.sin_addr.s_addr, 4);
    return 1;
}

int ft_net_connect(const uint8_t peer[4]) {
    if (!pool || tcp >= 0) return -1;
    struct sockaddr_in addr = {.sin_family = AF_INET, .sin_port = htons(PORT)};
    memcpy(&addr.sin_addr.s_addr, peer, 4);
    tcp = channel(SOCK_STREAM);
    if (tcp < 0) return -1;
    if (connect(tcp, (struct sockaddr *)&addr, sizeof addr) &&
        errno != EINPROGRESS && errno != EWOULDBLOCK) return -1;
    return 0;
}

int ft_net_poll(void) {
    if (tcp < 0) return -1;
    struct pollfd p = {.fd = tcp, .events = POLLOUT};
    int ready = poll(&p, 1, 0);
    if (!ready) return 0;
    if (ready < 0 || !(p.revents & POLLOUT) || (p.revents & (POLLHUP|POLLERR|POLLNVAL))) return -1;
    int err = 0;
    socklen_t len = sizeof err;
    if (getsockopt(tcp, SOL_SOCKET, SO_ERROR, &err, &len) || err) return -1;
    return tcp + 1;
}

int ft_net_random(uint8_t *p, size_t n) {
    if (sys_offered("ssl:C")) return -1;
    srvSetBlockingPolicy(true);
    // Luma HBL lists ssl:C but not ps:ps. SSLC calls PS for random bytes.
    Result r = sslcInit(0);
    srvSetBlockingPolicy(false);
    if (R_FAILED(r)) {
        // libctru 2.7.0 drops its reference on failed Initialize, but leaves the session open.
        extern Handle __sslc_servhandle;
        if (__sslc_servhandle) svcCloseHandle(__sslc_servhandle);
        __sslc_servhandle = 0;
        return -1;
    }
    if (r == 0) r = sslcGenerateRandomData(p, n);
    sslcExit();
    return r == 0 ? 0 : -1;
}
