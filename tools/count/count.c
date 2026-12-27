// SPDX-License-Identifier: GPL-3.0-only
/* Reads what `qemu-arm -d in_asm,exec,nochain` tells and counts the ARM instructions of every step of the player that
 * tools/desk/src/marks.rs puts signs around. Lines come one for each block of instructions that was run.
 *   count SYMBOLS < trace > steps        SYMBOLS: nm -n --defined-only of the same program
 * One line for each step: kind, number, instructions, lines of code that were not in the cache; then function:instructions for
 * all with more than 1 in 500. Last, a line for each kind with the sum of everything. */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { VOICE = 1, FEEDER, MAIN, COOK, WORKER, END, PLAYER, DESK, KINDS = 6 };
#define THREADS 64
#define DEEP 8
#define WORDS (1 << 22)
#define SYMS 60000
static struct { uint32_t at; char name[120]; } syms[SYMS];
static int nsyms;
static uint8_t sizes[WORDS];            /* instructions of the block that begins here */
static uint8_t signs[WORDS];
static uint16_t names[WORDS];           /* number of the function, found once for each block */
typedef struct { int kind; uint64_t n, miss; uint32_t *f; } Step;
static struct { Step s[DEEP]; int deep, player; uint32_t line[128][4]; uint8_t next[128]; } th[THREADS];
static uint64_t sum[KINDS], steps[KINDS], missed[KINDS];
static uint64_t *all[KINDS];

static int symbol(uint32_t pc)
{
    int a = 0, b = nsyms;
    while (b - a > 1) { int m = (a + b) / 2; if (syms[m].at <= pc) a = m; else b = m; }
    return a;
}
static void tell(const char *head, int kind, uint64_t number, uint64_t n, uint64_t miss, const uint32_t *f, const uint64_t *g)
{
    printf("%s %d %llu %llu %llu", head, kind, (unsigned long long)number, (unsigned long long)n, (unsigned long long)miss);
    for (int i = 0; i < nsyms; i++) {
        uint64_t v = f ? f[i] : g[i];
        if (v > n / 500) printf("\t%s:%llu", syms[i].name, (unsigned long long)v);
    }
    putchar('\n');
}
int main(int argc, char **argv)
{
    static char l[1 << 16];
    FILE *s = argc > 1 ? fopen(argv[1], "r") : NULL;
    if (!s) return 1;
    const char *sign[] = { "", "count_voice", "count_feeder", "count_main", "count_cook", "count_worker", "count_end", "count_player", "count_desk" };
    while (nsyms < SYMS && fgets(l, sizeof l, s)) {
        unsigned at; char t; int from;
        if (sscanf(l, "%x %c %n", &at, &t, &from) != 2 || !strchr("tTwW", t)) continue;
        if (l[from] == '$') continue;
        l[strcspn(l, "\n")] = 0;
        at &= ~1u;
        for (int i = 1; i <= DESK; i++) if (!strcmp(l + from, sign[i])) signs[at >> 2] = i;
        if (nsyms && syms[nsyms - 1].at == at) continue;
        syms[nsyms].at = at;
        for (char *p = l + from; *p; p++) if (*p == ' ' || *p == '\t') *p = '_';
        snprintf(syms[nsyms++].name, sizeof syms[0].name, "%s", l + from);
    }
    for (int k = 0; k < KINDS; k++) all[k] = calloc(nsyms, 8);
    uint32_t start = 0; int fresh = 0;
    while (fgets(l, sizeof l, stdin)) {
        if (l[0] == '0' && l[1] == 'x') {
            uint32_t pc = strtoul(l, NULL, 16);
            if (fresh) { start = pc; sizes[start >> 2] = 0; names[start >> 2] = symbol(pc); fresh = 0; }
            if (start >> 2 < WORDS && strchr(l + 10, ' ') && sizes[start >> 2] < 255) sizes[start >> 2]++;
        } else if (!strncmp(l, "IN:", 3)) fresh = 1;
        else if (!strncmp(l, "OBJD-T:", 7)) sizes[start >> 2] += strspn(l + 8, "0123456789abcdef") / 8;
        else if (!strncmp(l, "Trace ", 6)) {
            int t = atoi(l + 6) % THREADS;
            char *p = strchr(l, '[');
            p = p ? strchr(p, '/') : NULL;
            if (!p) continue;
            uint32_t pc = strtoul(p + 1, NULL, 16), w = pc >> 2;
            if (w >= WORDS) continue;
            Step *q = th[t].deep ? &th[t].s[th[t].deep - 1] : NULL;
            int g = signs[w];
            if (g == PLAYER || g == DESK) th[t].player = g == PLAYER;
            else if (g == END && q) {
                int k = q->kind;
                sum[k] += q->n; missed[k] += q->miss;
                for (int i = 0; i < nsyms; i++) all[k][i] += q->f[i];
                if (k == MAIN || q->n > 2000000) tell("step", k, steps[k], q->n, q->miss, q->f, NULL);
                else printf("step %d %llu %llu %llu\n", k, (unsigned long long)steps[k], (unsigned long long)q->n, (unsigned long long)q->miss);
                steps[k]++;
                th[t].deep--;
            } else if (g && th[t].deep < DEEP) {
                q = &th[t].s[th[t].deep++];
                if (!q->f) q->f = malloc(4 * nsyms);
                memset(q->f, 0, 4 * nsyms);
                q->kind = g; q->n = q->miss = 0;
            } else if (q && th[t].player) {
                q->n += sizes[w];
                q->f[names[w]] += sizes[w];
                /* 16 KB of code in four ways, lines of 32 bytes */
                for (uint32_t a = pc >> 5; a <= (pc + 4 * sizes[w] - 1) >> 5; a++) {
                    uint32_t *way = th[t].line[a & 127];
                    if (way[0] == a || way[1] == a || way[2] == a || way[3] == a) continue;
                    way[th[t].next[a & 127]++ & 3] = a;
                    q->miss++;
                }
            }
        }
    }
    for (int k = 1; k < KINDS; k++) if (steps[k]) tell("all", k, steps[k], sum[k], missed[k], NULL, all[k]);
    return 0;
}
