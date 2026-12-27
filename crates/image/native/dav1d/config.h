#pragma once
#define CONFIG_8BPC 1
#ifndef CONFIG_16BPC
#define CONFIG_16BPC 0
#endif
#define CONFIG_LOG 0
#define CONFIG_DEBUG 0
#define HAVE_ASM 0
#define HAVE_STDUNISTD_H 0
#define HAVE_C11_GENERIC 1
#define HAVE_BUILTIN_CLZ 1
#define HAVE_BUILTIN_CTZ 1
#define HAVE_BUILTIN_POPCOUNT 1
#define HAVE_BUILTIN_BSWAP32 1
#define HAVE_BUILTIN_BSWAP64 1
#include <stdlib.h>
#include "../room.h"
#define malloc ft_malloc
#define calloc ft_calloc
#define free ft_free
#define realloc ft_realloc
