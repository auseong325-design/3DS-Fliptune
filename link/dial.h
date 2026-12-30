// SPDX-License-Identifier: MIT
// Sole owner: the link worker. All operations are nonblocking. The Rust page
// owns the deadline, cancellation and socket lifetime, even after a failure.
#pragma once
#include <errno.h>
#include <stdbool.h>
#include <stdint.h>
#include <poll.h>
#include <sys/socket.h>
#include <netinet/in.h>

struct ft_dial {
    struct sockaddr_in destination;
    bool connected;
    bool confirming;
    uint32_t detail;
};

// The execution log only records a stage and a signed error, never an endpoint.
enum ft_net_stage {
    FT_OPEN = 1, FT_WIFI, FT_SOC, FT_ADDRESS, FT_LAN, FT_LOST,
    FT_SOCKET, FT_CONNECT, FT_POLL, FT_STATUS, FT_CONFIRM, FT_READY,
};
static inline uint32_t ft_detail(enum ft_net_stage stage, int error) {
    return ((uint32_t)stage << 16) | (uint16_t)error;
}
static inline int ft_fail(struct ft_dial *d, enum ft_net_stage stage, int error) {
    d->detail = ft_detail(stage, error);
    return -1;
}
static inline bool ft_pending(int error) {
    return error == EINPROGRESS || error == EALREADY || error == EAGAIN ||
           error == EWOULDBLOCK || error == EINTR;
}
static inline int ft_begin(struct ft_dial *d, int fd, const struct sockaddr_in *destination) {
    *d = (struct ft_dial){.destination = *destination, .detail = ft_detail(FT_CONNECT, 0)};
    if (connect(fd, (const struct sockaddr *)&d->destination, sizeof d->destination) == 0 ||
        errno == EISCONN) {
        d->connected = true;
        return 0;
    }
    int error = errno;
    if (!ft_pending(error)) return ft_fail(d, FT_CONNECT, error);
    d->detail = ft_detail(FT_CONNECT, error);
    return 0;
}

// On physical 3DS systems SO_ERROR can retain SOC's raw -26 (EINPROGRESS)
// after POLLOUT. libctru translates connect's return code but not optval.
// https://github.com/devkitPro/libctru/issues/412
// Confirm the established peer instead of accepting -26 as success. Some
// SOC implementations cannot report the peer yet. In that case connect on
// this SAME nonblocking fd/destination must return success or EISCONN.
static inline int ft_confirm(struct ft_dial *d, int fd) {
    struct sockaddr_in peer = {0};
    socklen_t len = sizeof peer;
    if (!getpeername(fd, (struct sockaddr *)&peer, &len)) {
        if (len < 8 || peer.sin_family != AF_INET || peer.sin_port != d->destination.sin_port ||
            peer.sin_addr.s_addr != d->destination.sin_addr.s_addr) return ft_fail(d, FT_CONFIRM, EINVAL);
    } else {
        int error = errno;
        if (error == EINTR) return 0;
        if (error != ENOTCONN && error != ENOSYS && error != EOPNOTSUPP &&
            error != EINVAL && !ft_pending(error)) return ft_fail(d, FT_CONFIRM, error);
        if (connect(fd, (const struct sockaddr *)&d->destination, sizeof d->destination)) {
            error = errno;
            if (ft_pending(error)) return 0;
            if (error != EISCONN) return ft_fail(d, FT_CONFIRM, error);
        }
    }
    d->connected = true;
    d->detail = ft_detail(FT_READY, 0);
    return 1;
}

// 1 established, 0 still pending, -1 failed. No loop or blocking wait here.
static inline int ft_ready(struct ft_dial *d, int fd) {
    if (d->connected) {
        d->detail = ft_detail(FT_READY, 0);
        return 1;
    }
    struct pollfd p = {.fd = fd, .events = POLLOUT};
    int ready = poll(&p, 1, 0);
    if (!ready) return 0;
    if (ready < 0) {
        int error = errno;
        return ft_pending(error) ? 0 : ft_fail(d, FT_POLL, error);
    }
    if ((p.revents & (POLLHUP | POLLNVAL)) || !(p.revents & (POLLOUT | POLLERR)))
        return ft_fail(d, FT_POLL, p.revents);
    int error = 0;
    socklen_t len = sizeof error;
    if (getsockopt(fd, SOL_SOCKET, SO_ERROR, &error, &len)) {
        int reason = errno;
        return ft_pending(reason) ? 0 : ft_fail(d, FT_STATUS, reason);
    }
    if (len != sizeof error) return ft_fail(d, FT_STATUS, EINVAL);
    if (error) {
        if (error != -26 && error != EINPROGRESS && error != EALREADY)
            return ft_fail(d, FT_STATUS, error);
        d->confirming = true;
        d->detail = ft_detail(FT_CONFIRM, error);
    }
    if (!(p.revents & POLLOUT) || ((p.revents & POLLERR) && !d->confirming))
        return ft_fail(d, FT_POLL, p.revents);
    // SO_ERROR may have been cleared by the previous call. Do not infer
    // completion from that after a pending result.
    if (d->confirming) return ft_confirm(d, fd);
    d->connected = true;
    d->detail = ft_detail(FT_READY, 0);
    return 1;
}
