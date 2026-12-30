// SPDX-License-Identifier: MIT
// cc -std=c11 -O2 -Wall -Wextra -Werror tools/test_dial.c -o /tmp/fliptune-dial
// Host only. Exercise the worker's real state machine with scripted SOC
// replies, then with nonblocking TCP over the local loopback interface.
#define _POSIX_C_SOURCE 200809L
#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>

static struct sockaddr_in destination;
static struct {
    int fd, dial, events, pending, peer, flag, polls, connects, names, status;
} reply;
static int stub(int e) {
    if (e == 0) return 0;
    errno = e;
    return -1;
}
static int dial_connect(int fd, const struct sockaddr *addr, socklen_t len) {
    if (reply.fd < 0) return connect(fd, addr, len);
    assert(fd == reply.fd && len == sizeof destination);
    assert(memcmp(addr, &destination, len) == 0);
    ++reply.connects;
    return stub(reply.dial);
}
static int dial_poll(struct pollfd *p, nfds_t count, int timeout) {
    assert(count == 1 && p->events == POLLOUT && timeout == 0);
    if (reply.fd < 0) return poll(p, count, timeout);
    ++reply.polls;
    assert(p->fd == reply.fd);
    if (reply.events < 0) return stub(-reply.events);
    p->revents = (short)reply.events;
    return reply.events != 0;
}
static int dial_status(int fd, int level, int key, void *value, socklen_t *size) {
    assert(level == SOL_SOCKET && key == SO_ERROR && *size == sizeof(int));
    if (reply.fd < 0) return getsockopt(fd, level, key, value, size);
    assert(fd == reply.fd);
    if (reply.status) return stub(reply.status);
    memcpy(value, &reply.pending, *size);
    if (reply.flag == 8) *size = 0;
    reply.pending = 0; // a read can clear a transient code
    return 0;
}
static int dial_peer(int fd, struct sockaddr *addr, socklen_t *size) {
    if (reply.fd < 0) return getpeername(fd, addr, size);
    assert(fd == reply.fd && *size == sizeof destination);
    ++reply.names;
    if (reply.peer) return stub(reply.peer);
    struct sockaddr_in result = destination;
    if (reply.flag == 1) result.sin_addr.s_addr ^= 1;
    if (reply.flag == 2) result.sin_port ^= 1;
    if (reply.flag == 3) result.sin_family = AF_UNSPEC;
    if (reply.flag == 4) *size = 4;
    memcpy(addr, &result, sizeof result);
    return 0;
}
#define connect dial_connect
#define poll dial_poll
#define getsockopt dial_status
#define getpeername dial_peer
#include "../link/dial.h"
#undef connect
#undef poll
#undef getsockopt
#undef getpeername

static struct ft_dial start(int initial, int status) {
    memset(&reply, 0, sizeof reply);
    reply.fd = 19;
    reply.dial = initial;
    reply.events = POLLOUT;
    reply.pending = status;
    struct ft_dial d;
    assert(ft_begin(&d, reply.fd, &destination) == 0);
    return d;
}

static void scripted(void) {
    struct ft_dial d = start(0, 0);
    assert(ft_ready(&d, 19) == 1 && !reply.polls);
    d = start(EISCONN, 0);
    assert(ft_ready(&d, 19) == 1 && !reply.polls);
    reply.dial = ECONNREFUSED;
    assert(ft_begin(&d, 19, &destination) < 0 && d.detail == ft_detail(FT_CONNECT, ECONNREFUSED));
    d = start(EINPROGRESS, 0);
    reply.events = 0;
    assert(ft_ready(&d, 19) == 0 && !d.connected);
    reply.events = -EINTR;
    assert(ft_ready(&d, 19) == 0);
    reply.events = POLLOUT;
    reply.status = EINTR;
    assert(ft_ready(&d, 19) == 0);
    reply.status = 0;
    assert(ft_ready(&d, 19) == 1 && !reply.names);
    // The original poller rejected any nonzero SO_ERROR here.
    int pending[] = {-26, EINPROGRESS, EALREADY};
    for (unsigned i = 0; i < sizeof pending / sizeof pending[0]; ++i) {
        d = start(EINPROGRESS, pending[i]);
        assert(ft_ready(&d, 19) == 1 && reply.connects == 1 && reply.names == 1);
        assert(ft_ready(&d, 19) == 1 && reply.names == 1 && reply.polls == 1);
        d = start(EWOULDBLOCK, pending[i]);
        reply.peer = ENOTCONN;
        reply.dial = EALREADY;
        assert(ft_ready(&d, 19) == 0 && !d.connected);
        assert(ft_ready(&d, 19) == 0 && !d.connected);
        reply.dial = EISCONN;
        assert(ft_ready(&d, 19) == 1 && reply.connects == 4);
        d = start(EINPROGRESS, pending[i]);
        reply.peer = ENOSYS;
        reply.dial = 0;
        assert(ft_ready(&d, 19) == 1 && reply.connects == 2);
        d = start(EINPROGRESS, pending[i]);
        reply.peer = ENOTCONN;
        reply.dial = ECONNREFUSED;
        assert(ft_ready(&d, 19) < 0 && !d.connected && d.detail == ft_detail(FT_CONFIRM, ECONNREFUSED));
    }
    for (int flag = 1; flag <= 4; ++flag) {
        d = start(EINPROGRESS, -26);
        reply.flag = flag;
        assert(ft_ready(&d, 19) < 0 && d.detail == ft_detail(FT_CONFIRM, EINVAL));
    }
    int errors[] = {-14, ECONNREFUSED, ETIMEDOUT, EHOSTUNREACH};
    for (unsigned i = 0; i < sizeof errors / sizeof errors[0]; ++i) {
        d = start(EINPROGRESS, errors[i]);
        assert(ft_ready(&d, 19) < 0 && !reply.names && d.detail == ft_detail(FT_STATUS, errors[i]));
    }
    int events[] = {POLLIN, POLLNVAL, POLLOUT | POLLHUP, POLLERR, -EBADF, POLLERR | POLLOUT};
    for (unsigned i = 0; i < sizeof events / sizeof events[0]; ++i) {
        d = start(EINPROGRESS, 0);
        reply.events = events[i];
        assert(ft_ready(&d, 19) < 0 && !d.connected);
    }
    d = start(EINPROGRESS, 0);
    reply.flag = 8;
    assert(ft_ready(&d, 19) < 0);
    d = start(EINPROGRESS, 0);
    reply.status = EIO;
    assert(ft_ready(&d, 19) < 0 && d.detail == ft_detail(FT_STATUS, EIO));
}

static void local(int accept_connection) {
    reply.fd = -1;
    struct sockaddr_in host = {.sin_family = AF_INET, .sin_addr = {htonl(INADDR_LOOPBACK)}};
    int server = socket(AF_INET, SOCK_STREAM, 0);
    assert(server >= 0 && !bind(server, (struct sockaddr *)&host, sizeof host));
    if (accept_connection) assert(!listen(server, 1));
    socklen_t size = sizeof host;
    assert(!getsockname(server, (struct sockaddr *)&host, &size));
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    assert(fd >= 0 && !fcntl(fd, F_SETFL, O_NONBLOCK));
    struct ft_dial d;
    int state = ft_begin(&d, fd, &host);
    for (int step = 0; !state && step < 12; ++step) {
        struct pollfd p = {.fd=fd, .events=POLLOUT};
        assert(poll(&p, 1, 200) >= 0);
        state = ft_ready(&d, fd);
    }
    if (accept_connection) {
        assert(state == 1);
        int peer = accept(server, NULL, NULL);
        char byte;
        assert(peer >= 0 && send(fd, "x", 1, 0) == 1 && recv(peer, &byte, 1, 0) == 1 && byte == 'x');
        close(peer);
    } else assert(state < 0);
    close(fd);
    close(server);
}

int main(void) {
    alarm(8);
    destination.sin_family = AF_INET;
    destination.sin_port = htons(47731);
    destination.sin_addr.s_addr = htonl(0xac1e0123u);
    scripted();
    local(1);
    local(0);
    puts("OK: SOC -26, pending/cleared, cancellation points, peer errors, refusal, loopback TCP.");
    return 0;
}
