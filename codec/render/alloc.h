#pragma once
#include <stdlib.h>
#ifdef __cplusplus
extern "C" {
#endif
void *rnd_malloc(size_t);
void *rnd_calloc(size_t, size_t);
void *rnd_realloc(void *, size_t);
void rnd_free(void *);
#ifdef __cplusplus
}
#endif
#define malloc rnd_malloc
#define calloc rnd_calloc
#define realloc rnd_realloc
#define free rnd_free
