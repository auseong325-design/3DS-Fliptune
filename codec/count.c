// SPDX-License-Identifier: GPL-3.0-only
// Reads `qemu-arm -d in_asm,exec,nochain` and counts the instructions of each function: "number name" for all of them.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { BLOCKS = 1 << 18, NAMES = 4096 };
static struct { unsigned at, length, name; } block[BLOCKS];
static struct { char text[64]; unsigned long long n; } func[NAMES];

static unsigned find(const char *s) {
    unsigned i = 0;
    while (i < NAMES - 1 && func[i].text[0] && strncmp(func[i].text, s, 63)) ++i;
    if (!func[i].text[0]) {
        size_t n = strlen(s);
        if (n >= sizeof func[i].text) n = sizeof func[i].text - 1;
        memcpy(func[i].text, s, n);
        func[i].text[n] = 0;
    }
    return i;
}
int main(void) {
    static char l[1 << 14];
    unsigned length = 0, name = 0;
    while (fgets(l, sizeof l, stdin)) {
        if (!strncmp(l, "Trace ", 6)) {
            const char *p = strchr(l, '/');
            if (!p) continue;
            unsigned at = strtoul(p + 1, NULL, 16), i = (at >> 2) * 2654435761u >> 14, tries = 0;
            while (block[i].at && block[i].at != at && ++tries < BLOCKS) i = (i + 1) % BLOCKS;
            if (tries == BLOCKS) return 1;
            // what was translated just before is what runs now
            if (length) { block[i].at = at; block[i].length = length; block[i].name = name; length = 0; }
            func[block[i].name].n += block[i].length;
        } else if (!strncmp(l, "IN:", 3)) {
            l[strcspn(l, "\n")] = 0;
            name = find(l[3] == ' ' && l[4] ? l + 4 : "?");
            length = 0;
        } else if (!strncmp(l, "OBJD-T:", 7)) {
            length += strspn(l + 8, "0123456789abcdef") / 8;
        } else if (!strncmp(l, "0x", 2)) {
            const char *p = strchr(l + 10, ' '); // a disassembly instead of bytes
            // QEMU may precede OBJD-T raw bytes with an address-only line.
            // Count that block once, using the bytes on the following line.
            length += p && strspn(p, " \t\r\n") != strlen(p);
        }
    }
    for (unsigned i = 0; i < NAMES; ++i) if (func[i].n) printf("%llu %s\n", func[i].n, func[i].text);
}
