// SPDX-License-Identifier: GPL-3.0-only
/* Reads qemu's log (-d in_asm,exec,nochain) and says how many ARM instructions were executed. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>

enum { SLOTS = 1 << 20 };
static struct { uint64_t at; unsigned n; } known[SLOTS];
int main(void) {
    static char line[1 << 16];
    uint64_t sum = 0;
    unsigned fresh = 0;
    while (fgets(line, sizeof line, stdin)) {
        if (!strncmp(line, "IN:", 3)) {
            fresh = 0;
        } else if (!strncmp(line, "OBJD-T:", 7)) {
            fresh += strspn(line + 8, "0123456789abcdef") / 8;
        } else if (!strncmp(line, "Trace ", 6)) {
            char *p = strstr(line, "0x");
            uint64_t at = p ? strtoull(p, 0, 16) : 0;
            unsigned i = (at * 0x9E3779B97F4A7C15ull) >> 44;
            while (known[i].at && known[i].at != at)
                i = (i + 1) % SLOTS;
            if (fresh) {
                known[i].at = at;
                known[i].n = fresh;
                fresh = 0;
            }
            if (!known[i].at)
                return 1;
            sum += known[i].n;
        }
    }
    printf("%llu\n", (unsigned long long)sum);
}
