// SPDX-License-Identifier: MIT
#pragma once
#include <stddef.h>
#include <stdint.h>

typedef struct ft_tls ft_tls;
// Random returns zero after filling every byte. The socket stays with the caller.
typedef int (*ft_random)(uint8_t *, size_t);
ft_tls *ft_tls_open(int fd, const uint8_t *der, size_t n, ft_random random);
void ft_tls_free(ft_tls *t);
// 1 ready, 0 pending, negative on failure.
int ft_tls_step(ft_tls *t);
// Bytes, zero if pending, negative on EOF or error. Retry with the same buffer.
int ft_tls_send(ft_tls *t, const uint8_t *p, size_t n);
int ft_tls_recv(ft_tls *t, uint8_t *p, size_t n);

#ifdef __3DS__
// One page, one owner. Addresses are four bytes in network order.
int ft_net_open(uint8_t ip[4], uint8_t mask[4]);
int ft_net_alive(void);
uint32_t ft_net_report(void);
int ft_net_beacon(uint8_t packet[40], uint8_t from[4]);
int ft_net_offer(uint8_t *packet, size_t capacity, uint8_t from[4]);
int ft_net_ask(const uint8_t peer[4]);
int ft_net_connect(const uint8_t peer[4]);
int ft_net_poll(void); // fd + 1, 0 pending, -1 on failure
int ft_net_random(uint8_t *p, size_t n);
void ft_net_close(void);
#endif
