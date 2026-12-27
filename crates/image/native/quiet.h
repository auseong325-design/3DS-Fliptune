// SPDX-License-Identifier: MIT
// The device has no environment, files or diagnostics for the library.
#include <stdio.h>
#include <stdlib.h>
#define getenv(s) NULL
#define fprintf(...) ((void)0)
#define printf(...) ((void)0)
#define vsnprintf(p,n,...) (*(p) = 0)
#undef stderr
#define stderr NULL
