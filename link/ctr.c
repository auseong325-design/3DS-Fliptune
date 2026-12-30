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
#include "dial.h"

enum { PORT = 47731, POOL = 1024 * 1024 };
static u32 *pool;
static int udp = -1, tcp = -1;
static struct in_addr own, mask;
static bool retired;
static struct ft_dial dial;

// Read only on the worker, after the socket and SOC have been released.
uint32_t ft_net_report(void) {
    return dial.detail;
}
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
        int reason = errno;
        closesocket(fd);
        errno = reason;
        return -1;
    }
    return fd;
}

int ft_net_open(uint8_t ip[4], uint8_t net[4]) {
    dial = (struct ft_dial){.detail = ft_detail(FT_OPEN, 0)};
    if (pool || retired) return -1;
    // Nonblocking service lookup only covers a full port. acInit asks for ac:i first.
    if (sys_offered("ac:i") || sys_offered("ac:u") || sys_offered("soc:U")) return -1;
    srvSetBlockingPolicy(true);
    dial.detail = ft_detail(FT_WIFI, 0);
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
    dial.detail = ft_detail(FT_SOC, 0);
    r = socInit(pool, POOL);
    srvSetBlockingPolicy(false);
    if (r != 0) {
        acExit();
        free(pool);
        pool = NULL;
        return -1;
    }
    dial.detail = ft_detail(FT_ADDRESS, 0);
    if (SOCU_GetIPInfo(&own, &mask, NULL) || !own.s_addr || !mask.s_addr) {
        ft_net_close();
        return -1;
    }
    dial.detail = ft_detail(FT_LAN, 0);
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
    bool alive = pool && !ACU_GetWifiStatus(&status) && status && !SOCU_GetIPInfo(&ip, &net, NULL) &&
                 ip.s_addr == own.s_addr && net.s_addr == mask.s_addr;
    if (!alive) dial.detail = ft_detail(FT_LOST, 0);
    return alive;
}

int ft_net_beacon(uint8_t packet[40], uint8_t from[4]) {
    if (udp < 0) return 0;
    struct sockaddr_in source = {0};
    socklen_t len = sizeof source;
    uint8_t data[41];
    int n = recvfrom(udp, data, sizeof data, 0, (struct sockaddr *)&source, &len);
    /* A neighbouring PC may be inviting a new console on the same port. */
    if (n < 0 && errno != EWOULDBLOCK && errno != EAGAIN && errno != EINTR && errno != EMSGSIZE) return -1;
    if (n != 40 || source.sin_family != AF_INET) return 0;
    memcpy(packet, data, 40);
    memcpy(from, &source.sin_addr.s_addr, 4);
    return 1;
}

/* Invitations only. The extra byte makes a truncated or oversized packet invalid.
 * No broadcast from the console. Only a validated, scanned LAN address is queried. */
int ft_net_offer(uint8_t *packet, size_t capacity, uint8_t from[4]) {
    /* Prefix + IP, optional length and nickname, DER and a truncation sentinel. */
    if (udp < 0 || !packet || capacity != 8 + 1 + 32 + 1536 + 1) return -1;
    struct sockaddr_in source = {0};
    socklen_t len = sizeof source;
    int n = recvfrom(udp, packet, capacity, 0, (struct sockaddr *)&source, &len);
    if (n < 0) return errno == EWOULDBLOCK || errno == EAGAIN || errno == EINTR || errno == EMSGSIZE ? 0 : -1;
    if (n < 9 || (size_t)n >= capacity || source.sin_family != AF_INET) return 0;
    memcpy(from, &source.sin_addr.s_addr, 4);
    return n;
}

int ft_net_ask(const uint8_t peer[4]) {
    if (!pool) return -1;
    if (udp < 0) udp = channel(SOCK_DGRAM);
    if (udp < 0) return -1;
    struct sockaddr_in addr = {.sin_family = AF_INET, .sin_port = htons(PORT)};
    memcpy(&addr.sin_addr.s_addr, peer, 4);
    int n = sendto(udp, "DMI1", 4, 0, (struct sockaddr *)&addr, sizeof addr);
    if (n < 0 && (errno == EWOULDBLOCK || errno == EAGAIN || errno == EINTR)) return 0;
    return n == 4 ? 1 : -1;
}

int ft_net_connect(const uint8_t peer[4]) {
    if (!pool || tcp >= 0) return -1;
    struct sockaddr_in addr = {.sin_family = AF_INET, .sin_port = htons(PORT)};
    memcpy(&addr.sin_addr.s_addr, peer, 4);
    tcp = channel(SOCK_STREAM);
    if (tcp < 0) return ft_fail(&dial, FT_SOCKET, errno);
    return ft_begin(&dial, tcp, &addr);
}

int ft_net_poll(void) {
    if (tcp < 0) return -1;
    int ready = ft_ready(&dial, tcp);
    return ready == 1 ? tcp + 1 : ready;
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
