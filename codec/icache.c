/* What a program costs on a console, more truly than its number of instructions: reads the log of
 *   qemu-arm -cpu arm11mpcore -d in_asm,exec,nochain PROGRAM
 * and prints the instructions, and how many lines of 32 bytes the 16 KB for code (four ways) had to be filled with. A line
 * takes about 45 cycles, an instruction 2.5: estimated, see tools/count/README.md. Used by ab.sh. */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { BLOCKS = 1 << 20 };
static struct { uint32_t at, length; } blocks[BLOCKS];
static uint32_t lines[128][4];
static unsigned char next[128];

int main(void) {
    static char l[4096];
    unsigned long long instructions = 0, missed = 0;
    uint32_t length = 0;
    while (fgets(l, sizeof l, stdin)) {
        if (!strncmp(l, "IN:", 3)) {
            length = 0;
        } else if (!strncmp(l, "OBJD-T:", 7)) {
            length += strspn(l + 8, "0123456789abcdef") / 8;
        } else if (!strncmp(l, "Trace ", 6)) {
            char *p = strchr(l, '[');
            if (!p || !(p = strchr(p, '/'))) return 1;
            uint32_t at = strtoul(p + 1, NULL, 16), h = at * 2654435761u >> 12;
            while (blocks[h].at && blocks[h].at != at) h = (h + 1) % BLOCKS;
            blocks[h].at = at;
            if (length) blocks[h].length = length;
            length = 0;
            instructions += blocks[h].length;
            for (uint32_t x = at & ~31u; x < at + 4 * blocks[h].length; x += 32) {
                unsigned set = x / 32 % 128, way = 0;
                while (way < 4 && lines[set][way] != x) way++;
                if (way < 4) continue;
                missed++;
                lines[set][next[set]] = x;
                next[set] = (next[set] + 1) % 4;
            }
        }
    }
    printf("%llu %llu\n", instructions, missed);
}
