// SPDX-License-Identifier: MIT
#include "link.h"
#include <errno.h>
#include <stdlib.h>
#include <sys/socket.h>
#include <mbedtls/constant_time.h>
#include <mbedtls/ssl.h>
#include <mbedtls/hmac_drbg.h>

struct ft_tls {
    int fd;
    ft_random random;
    mbedtls_ssl_context ssl;
    mbedtls_ssl_config conf;
    mbedtls_x509_crt leaf;
    mbedtls_hmac_drbg_context rng;
};

static int pending(void) {
    return errno == EWOULDBLOCK || errno == EAGAIN || errno == EINTR;
}
static int push(void *ctx, const unsigned char *p, size_t len) {
    int n = send(((ft_tls *)ctx)->fd, p, len, 0);
    return n < 0 && pending() ? MBEDTLS_ERR_SSL_WANT_WRITE : n;
}
static int pull(void *ctx, unsigned char *p, size_t len) {
    int n = recv(((ft_tls *)ctx)->fd, p, len, 0);
    return n < 0 && pending() ? MBEDTLS_ERR_SSL_WANT_READ : n;
}
static int entropy(void *ctx, unsigned char *p, size_t len) {
    return (*(ft_random *)ctx)(p, len);
}
static int verify(void *ctx, mbedtls_x509_crt *cert, int depth, uint32_t *flags) {
    const mbedtls_x509_buf *raw = &((ft_tls *)ctx)->leaf.raw;
    if (depth || raw->len != cert->raw.len ||
        mbedtls_ct_memcmp(raw->p, cert->raw.p, raw->len))
        *flags |= MBEDTLS_X509_BADCERT_NOT_TRUSTED;
    return 0;
}

void ft_tls_free(ft_tls *t) {
    if (!t) return;
    mbedtls_ssl_free(&t->ssl);
    mbedtls_ssl_config_free(&t->conf);
    mbedtls_x509_crt_free(&t->leaf);
    mbedtls_hmac_drbg_free(&t->rng);
    free(t);
}

ft_tls *ft_tls_open(int fd, const uint8_t *der, size_t n, ft_random random) {
    if (fd < 0 || !der || !n || n > 1536 || !random) return NULL;
    ft_tls *t = calloc(1, sizeof *t);
    if (!t) return NULL;
    t->fd = fd;
    t->random = random;
    mbedtls_ssl_init(&t->ssl);
    mbedtls_ssl_config_init(&t->conf);
    mbedtls_x509_crt_init(&t->leaf);
    mbedtls_hmac_drbg_init(&t->rng);
    mbedtls_ecp_set_max_ops(192);
    if (mbedtls_hmac_drbg_seed(&t->rng, mbedtls_md_info_from_type(MBEDTLS_MD_SHA256),
                               entropy, &t->random, NULL, 0) ||
        mbedtls_x509_crt_parse_der(&t->leaf, der, n) || t->leaf.raw.len != n ||
        mbedtls_ssl_config_defaults(&t->conf, MBEDTLS_SSL_IS_CLIENT,
                                    MBEDTLS_SSL_TRANSPORT_STREAM, MBEDTLS_SSL_PRESET_DEFAULT))
        goto fail;
    mbedtls_ssl_conf_authmode(&t->conf, MBEDTLS_SSL_VERIFY_REQUIRED);
    mbedtls_ssl_conf_ca_chain(&t->conf, &t->leaf, NULL);
    mbedtls_ssl_conf_verify(&t->conf, verify, t);
    mbedtls_ssl_conf_rng(&t->conf, mbedtls_hmac_drbg_random, &t->rng);
    if (mbedtls_ssl_setup(&t->ssl, &t->conf) ||
        mbedtls_ssl_set_hostname(&t->ssl, "dsi-music.local")) goto fail;
    mbedtls_ssl_set_bio(&t->ssl, t, push, pull, NULL);
    return t;
fail:
    ft_tls_free(t);
    return NULL;
}

static int progress(int rc) {
    if (rc == MBEDTLS_ERR_SSL_WANT_READ || rc == MBEDTLS_ERR_SSL_WANT_WRITE ||
        rc == MBEDTLS_ERR_SSL_CRYPTO_IN_PROGRESS) return 0;
    return rc ? rc : -1;
}
int ft_tls_step(ft_tls *t) {
    if (!mbedtls_ssl_is_handshake_over(&t->ssl)) {
        int rc = mbedtls_ssl_handshake_step(&t->ssl);
        if (rc) return progress(rc);
        if (!mbedtls_ssl_is_handshake_over(&t->ssl)) return 0;
    }
    return mbedtls_ssl_get_verify_result(&t->ssl) == 0 ? 1 : -1;
}
int ft_tls_send(ft_tls *t, const uint8_t *p, size_t n) {
    return progress(mbedtls_ssl_write(&t->ssl, p, n));
}
int ft_tls_recv(ft_tls *t, uint8_t *p, size_t n) {
    return progress(mbedtls_ssl_read(&t->ssl, p, n));
}
