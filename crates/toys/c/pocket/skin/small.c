#include "small.h"
#include <stdio.h>
#include <string.h>
#include "../gen/art.h"
#include "../gen/text.h"

#define WHITE 0xFAFAFA
#define DARK 0x1C2854
#define BLUE 0x3A68B0
#define PALE 0xE2EEFA
#define ROSE 0xD6466E
#define NIGHT 0x1E2854
#define GREY 0x788CAA
#define CORAL 0xE85C3A
#define DEEP 0x962C1E
#define YELLOW 0xFFDC78
#define PAPER 0xFCFAF6

enum { BAR = 14, FOOT = SMALL_TALL - 14, MIDDLE = (SMALL_LYING - SMALL_UP) / 2 };

static const ink_t *ink;
static const char *const *words;
static int W;                                               // dots across
static bool rolls;

static void fill(int x, int y, int w, int h, uint32_t c) { ink->fill(x, y, w, h, c); }
static void art(int id, int x, int y) { ink->art(id, x, y, 0, SMALL_TALL); }
static void text(int x, int y, const char *t, uint32_t c, int align) { ink->text(x, y, t, c, align, W); }
static void mid(int y, const char *t, uint32_t c) { text(W / 2, y, t, c, INK_MID); }
static void frame(int x, int y, int w, int h, uint32_t c) { fill(x, y, w, 1, c); fill(x, y + h - 1, w, 1, c); fill(x, y, 1, h, c); fill(x + w - 1, y, 1, h, c); }

// "{0} of {1}" with its places filled.
static const char *say(int word, const char *a, const char *b, const char *c, const char *d)
{
    static char out[2][80];
    static int turn;
    const char *const with[4] = {a, b, c, d};
    char *o = out[turn ^= 1], *const end = o + sizeof(out[0]) - 1, *const start = o;
    for (const char *t = words[word]; *t && o < end; )
    {
        if (t[0] == '{' && t[1] >= '0' && t[1] <= '3' && t[2] == '}')
        {
            for (const char *s = with[t[1] - '0']; s && *s && o < end; ) *o++ = *s++;
            t += 3;
        }
        else *o++ = *t++;
    }
    *o = 0;
    return start;
}
static const char *number(int v)                            // 14,630
{
    static char out[4][16];
    static int turn;
    char *o = out[turn = (turn + 1) & 3];
    if (v >= 1000) snprintf(o, sizeof(out[0]), "%d,%03d", v / 1000, v % 1000);
    else snprintf(o, sizeof(out[0]), "%d", v);
    return o;
}
static const char *won(int32_t half) { return say(W_WON, number(pocket_won(half)), NULL, NULL, NULL); }
static const char *seconds(int steps)
{
    static char out[12];
    snprintf(out, sizeof(out), "%d.%d", steps / POCKET_SECOND, steps % POCKET_SECOND * 10 / POCKET_SECOND);
    return out;
}

static void soft(uint32_t strip, const char *left, const char *right, uint32_t c)
{
    fill(0, FOOT, W, SMALL_TALL - FOOT, strip);
    text(4, FOOT, left, WHITE, INK_LEFT);               // a comma or a g reaches down to the last row
    text(W - 4, FOOT, right, c, INK_RIGHT);
}

static void bar(const pocket_t *p, uint32_t strip)
{
    fill(0, 0, W, BAR, strip);
    for (int i = 0; i < 4; i++) fill(3 + i * 3, 9 - i * 2, 2, 2 + i * 2, WHITE);
    if (pocket_online(p) || p->screen == PS_CUT)            // the two arrows that meant money
    {
        const bool up = p->since / 40 & 1;
        const uint32_t a = up ? YELLOW : 0x7C90B8, b = up ? 0x7C90B8 : 0x96DCFF;
        for (int i = 0; i < 4; i++) { fill(22 - i, 3 + i, 1 + 2 * i, 1, a); fill(30 - i, 9 - i, 1 + 2 * i, 1, b); }
        fill(21, 7, 3, 4, a);
        fill(29, 2, 3, 4, b);
    }
    else if (p->has_song && p->playing) { fill(21, 3, 7, 2, 0xFFE296); fill(21, 3, 1, 6, 0xFFE296); fill(27, 3, 1, 5, 0xFFE296); fill(19, 8, 3, 3, 0xFFE296); fill(25, 7, 3, 3, 0xFFE296); }
    frame(W - 20, 3, 15, 8, WHITE);
    fill(W - 5, 5, 2, 4, WHITE);
    for (int i = 0; i < 3; i++) fill(W - 18 + i * 4, 5, 3, 4, WHITE);
}

// ---------------------------------------------------------------------------
// The clock

static const uint8_t numeral[11][7] = {{6, 9, 9, 9, 9, 9, 6}, {2, 6, 2, 2, 2, 2, 7}, {6, 9, 1, 2, 4, 8, 15}, {14, 1, 1, 6, 1, 1, 14}, {2, 6, 10, 10, 15, 2, 2}, {15, 8, 14, 1, 1, 9, 6},
                                       {6, 8, 8, 14, 9, 9, 6}, {15, 1, 2, 2, 4, 4, 4}, {6, 9, 9, 6, 9, 9, 6}, {6, 9, 9, 7, 1, 1, 6}, {0, 0, 1, 0, 0, 1, 0}};
static int numerals(int x, int y, const char *t, int k, uint32_t c, bool draw)
{
    const int from = x;
    for (; *t; t++)
    {
        const int n = *t == ':' ? 10 : *t - '0', wide = n == 10 ? 1 : 4;
        if (n < 0 || n > 10) continue;
        if (draw)
            for (int j = 0; j < 7; j++)
                for (int i = 0; i < wide; i++)
                    if (numeral[n][j] >> (wide - 1 - i) & 1)
                    {
                        int run = 1;
                        while (i + run < wide && numeral[n][j] >> (wide - 1 - i - run) & 1) run++;
                        fill(x + i * k, y + j * k, run * k, k, c);
                        i += run;
                    }
        x += (wide + 1) * k;
    }
    return x - k - from;
}

static void line_round(const pocket_t *p, int y, const char *t, uint32_t c)     // what is longer goes round, as titles did
{
    enum { STILL = 36 };                                    // so many dots later than it came up it sets out, 1.2 s
    const int n = ink->wide(t);
    if (n <= W - 6) { mid(y, t, c); return; }
    rolls = true;
    // four dots with each picture: a player paints this eight times a second
    const int gone = (int)((p->clock - p->titled) / 32 * 4 % (unsigned)(n + 30 + STILL)), at = gone < STILL ? 0 : gone - STILL;
    text(4 - at, y, t, c, INK_LEFT);
    if (n + 34 - at < W) text(n + 34 - at, y, t, c, INK_LEFT);
}

static void idle(const pocket_t *p)
{
    char t[24];
    ink->art(ART_EVENING, (W - SMALL_LYING) / 2, BAR, BAR, FOOT);
    art(ART_MOON, W - 21, 18);
    art(ART_BUS, W / 2 - 23, FOOT - 27);
    snprintf(t, sizeof(t), "%d:%02d", p->hour % 12 ? p->hour % 12 : 12, p->minute < 0 ? 0 : p->minute);
    const int x = (W - numerals(0, 0, t, 3, 0, false)) / 2;
    numerals(x + 1, 25, t, 3, 0x141C40, true);
    numerals(x, 24, t, 3, WHITE, true);
    char mon[8], day[8];
    snprintf(mon, sizeof(mon), "%d", p->mon);
    snprintf(day, sizeof(day), "%d", p->day);
    const char *date = say(W_DATE, mon, day, words[W_DAYS + p->week], words[W_MONTHS + (p->mon + 11) % 12]);
    text(W / 2 + 1, 50, date, 0x141C40, INK_MID);
    mid(49, date, WHITE);
    fill(0, 66, W, 15, 0xFFE2EC);                           // over the mast behind it as well
    if (!p->message) line_round(p, 67, p->has_song ? p->title : words[W_QUIET], ROSE);
    else                                                    // over the strip, and nothing beside it
    {
        const char *a = words[p->message == PM_ESCAPED ? W_ESCAPED : p->message == PM_NO_ANSWER ? W_NO_ANSWER1 : W_HELP1];
        const char *b = p->message == PM_ESCAPED ? say(W_ESCAPE, seconds(p->escaped), number(pocket_won(p->escaped_money)), NULL, NULL) : words[p->message == PM_NO_ANSWER ? W_NO_ANSWER2 : W_HELP2];
        const bool more = p->message == PM_ESCAPED && p->fastest;
        const int h = more ? 51 : 36, y = 66;
        fill(W / 2 - 50, y, 100, h, WHITE);
        frame(W / 2 - 50, y, 100, h, DARK);
        mid(y + 4, a, ROSE);
        mid(y + 19, b, DARK);
        if (more) mid(y + 34, words[W_FASTEST], GREY);
    }
    bar(p, NIGHT);
    soft(NIGHT, words[W_MENU], !p->has_song ? "" : words[p->playing ? W_PAUSE : W_PLAY], WHITE);
}

static void dialled(const pocket_t *p)
{
    const bool calls = p->screen == PS_CALL;
    bar(p, BLUE);
    fill(0, BAR, W, FOOT - BAR, PALE);
    if (calls) mid(34, words[W_CALLING], BLUE);
    char t[16];
    int n = 0;
    for (const char *s = p->number; *s && n < 15; s++) t[n++] = *s;
    t[n] = 0;
    // Large while it fits; stars and hashes have no large ones.
    if (n <= 7 && !strpbrk(t, "*#")) numerals((W - numerals(0, 0, t, n < 7 ? 3 : 2, 0, false)) / 2, 58, t, n < 7 ? 3 : 2, DARK, true);
    else mid(62, t, DARK);
    if (calls) for (int i = 0; i < 3; i++) fill(W / 2 - 14 + i * 12, 96, 5, 5, (int)(p->since / 80 % 4) > i ? CORAL : 0xC4D2E6);
    soft(BLUE, calls ? "" : words[W_CALL], words[calls ? W_HANG : W_CLEAR], WHITE);
}

// ---------------------------------------------------------------------------
// The service

static void counter(const pocket_t *p, const char *left) { soft(BLUE, left, won(p->session), YELLOW); }

static void linking(const pocket_t *p)
{
    const int step = p->since / 60, on = step % 4, ground = 113;
    char t[40];
    bar(p, BLUE);
    fill(0, BAR, W, ground - BAR, 0xFAF6EC);
    art(ART_SIGN, W / 2 - 26, 26);
    if (on > 0) art(ART_ARC1, W / 2 + 12, 21);
    if (on > 1) art(ART_ARC2, W / 2 + 12, 17);
    for (int i = 0; i < 3 && i < on; i++) { const int r = pocket_art[ART_RING0 + i].w / 2; art(ART_RING0 + i, W / 2 - r, 73 - r); }
    fill(0, ground, W, FOOT - ground, 0xD6E2D0);
    fill(0, ground, W, 1, 0x96B096);
    art(ART_MAST, W / 2 - 6, 70);
    snprintf(t, sizeof(t), "%s%.*s", words[p->screen == PS_CUT ? W_CUT : W_LINK], 1 + step % 3, "...");
    text(W / 2 - ink->wide(words[p->screen == PS_CUT ? W_CUT : W_LINK]) / 2 - 4, ground + 4, t, DARK, INK_LEFT);
    char n[8];
    snprintf(n, sizeof(n), "%d", p->packets);
    counter(p, say(W_PACKETS, n, NULL, NULL, NULL));
}

static void head(const pocket_t *p, const char *t)          // the orange strip; without a title its sign
{
    bar(p, BLUE);
    fill(0, BAR, W, 21, CORAL);
    fill(0, BAR + 21, W, 1, DEEP);
    fill(0, BAR + 22, W, FOOT - BAR - 22, PAPER);
    if (t) mid(18, t, WHITE);
    else { art(ART_SIGN_WHITE, W / 2 - 26, 19); art(ART_ARC1, W / 2 + 12, 14); }
}

static void home(const pocket_t *p)
{
    head(p, NULL);
    ink->art(ART_POSTER, (W - SMALL_LYING) / 2, 36, 36, 74);
    fill(0, 74, W, 15, 0xFFF0C8);
    fill(0, 74, W, 1, DEEP);
    fill(0, 89, W, 1, 0xE6D2A0);
    mid(75, words[W_FRESH], DEEP);
    for (int i = 0; i < 2; i++)
    {
        const int y = 94 + i * 18;
        if (i == p->at) fill(3, y, W - 6, 16, CORAL);
        text(8, y + 1, words[W_HOME1 + i], i == p->at ? WHITE : DARK, INK_LEFT);
    }
    counter(p, words[W_SELECT]);
}

static void offer(const pocket_t *p)
{
    head(p, words[W_DOWNLOAD]);
    art(ART_ICON, W / 2 - 18, 41);
    mid(80, words[W_PLANE], DARK);
    if (p->owned) mid(100, words[W_YOURS], ROSE);
    else { mid(97, words[W_FEE], ROSE); mid(113, words[W_EXTRA], GREY); }
    counter(p, words[p->owned ? W_START : W_GET]);
}

static void getting(const pocket_t *p)
{
    const int kb = p->kb >> 8;
    const bool done = kb >= POCKET_KB;
    head(p, words[W_DOWNLOAD]);
    art(ART_ICON, W / 2 - 18, 41);
    mid(80, words[W_PLANE], DARK);
    frame(7, 98, W - 14, 9, GREY);
    fill(9, 100, (W - 18) * kb / POCKET_KB, 5, CORAL);
    mid(111, done ? words[W_GOT] : say(W_KB, number(kb), NULL, NULL, NULL), done ? ROSE : DARK);
    counter(p, words[done ? W_START : W_GETTING]);
}

static void bill(const pocket_t *p)
{
    const int all = pocket_won(p->money), game = p->bought ? POCKET_GAME : 0, air = all - POCKET_BASE - POCKET_NOTES * POCKET_NOTE - game;
    const int what[4] = {W_BASE, W_NOTES, W_GAMES, W_AIR}, sum[4] = {POCKET_BASE, POCKET_NOTES * POCKET_NOTE, game, air};
    char mon[8];
    bar(p, BLUE);
    fill(0, BAR, W, FOOT - BAR, 0xFFFDF4);
    snprintf(mon, sizeof(mon), "%d", p->mon);
    mid(17, say(W_BILL, mon, NULL, NULL, words[W_MONTHS + (p->mon + 11) % 12]), DARK);
    fill(5, 31, W - 10, 1, GREY);
    for (int i = 0, y = 34; i < 4; i++)
    {
        if (!sum[i]) continue;
        text(6, y, words[what[i]], DARK, INK_LEFT);
        text(W - 7, y, number(sum[i]), DARK, INK_RIGHT);
        y += 14;
    }
    for (int x = 5; x < W - 6; x += 4) fill(x, 92, 2, 1, GREY);
    text(6, 95, words[W_SUM], ROSE, INK_LEFT);
    const char *sums = won(p->money);
    if (ink->wide(sums) + ink->wide(words[W_SUM]) > W - 20) sums = number(all);
    text(W - 7, 95, sums, ROSE, INK_RIGHT);
    fill(6, 110, W - 12, 5, 0xE8E4D6);
    fill(6, 110, (W - 12) * all / POCKET_CAP, 5, 0x78BE96);
    mid(118, words[W_CAP], GREY);
    soft(BLUE, words[W_OFF], words[W_CLOSE], WHITE);
}

static void card(const pocket_t *p, const char *title, const int lines[4], const uint32_t colours[4], uint32_t top, uint32_t paper, const char *l, const char *r)
{
    const int x = W / 2 - 50, y = 31;
    bar(p, BLUE);
    fill(0, BAR, W, FOOT - BAR, paper);
    fill(x, y, 100, 84, WHITE);
    frame(x, y, 100, 84, top);
    fill(x, y, 100, 16, top);
    mid(y + 2, title, WHITE);
    for (int i = 0; i < 4; i++) mid(y + 20 + i * 15, words[lines[i]], colours[i]);
    soft(BLUE, l, r, WHITE);
}

static void mine(const pocket_t *p)
{
    char n[8];
    bar(p, BLUE);
    fill(0, BAR, W, FOOT - BAR, PALE);
    mid(18, words[W_MINE], DARK);
    fill(5, 32, W - 10, 1, GREY);
    if (!p->owned && !p->off)
    {
        mid(62, words[W_NONE1], DARK);
        mid(78, words[W_NONE2], ROSE);
        soft(BLUE, "", words[W_OFF], WHITE);
        return;
    }
    art(ART_ICON, W / 2 - 18, 38);
    fill(3, 78, W - 6, 16, BLUE);
    mid(79, words[W_PLANE], WHITE);
    const int at = W / 2 - 46, score[2] = {pocket_best(p, p->song), p->top};
    for (int i = 0; i < 2; i++)
    {
        snprintf(n, sizeof(n), "%d", score[i]);
        text(at, 98 + i * 15, words[i ? W_TOP : W_HERE], GREY, INK_LEFT);
        text(at + 92, 98 + i * 15, score[i] ? say(W_HOUSES, n, NULL, NULL, NULL) : "-", DARK, INK_RIGHT);
    }
    soft(BLUE, words[W_START], words[p->off ? W_ON : W_OFF], WHITE);
}

// ---------------------------------------------------------------------------
// The flight

static void window_(int y, int h, uint32_t edge) { fill(W / 2 - 52, y, 104, h, WHITE); frame(W / 2 - 52, y, 104, h, edge); }

int small_flight(const plane_t *g, int beat, small_piece_t out[SMALL_PARTS])
{
    _Static_assert(SMALL_PARTS >= 3 + 3 + 4 * PLANE_SEEN + 4 + 1, "flight pieces");
    _Static_assert(ART_PLANE9 - ART_CLOUD + 1 == SMALL_LINE, "flight atlas");
    // Keep the remainder of the town's 42 dots/second and the waiting sky's 40.
    // Rounding each frame to a dot makes a gate stand still, then jump.
    const int u = SMALL_UNIT, way = plane_way(g), sub = (int)(g->flown % 40) * 21 % u;
    const int extra = sub + (int)(g->waited % 6) * 20;
    const int cloud = (way % (3 * 178) * u + extra) / 3 % (178 * u);
    const int far = (way % (2 * 192) * u + extra) / 2 % (192 * u);
    int count = 0;
    for (int x = -cloud; x < SMALL_LYING * u; x += 178 * u)
        out[count++] = (small_piece_t){x, 22 * u, ART_CLOUD - ART_CLOUD, 0};
    for (int x = -far; x < SMALL_LYING * u; x += 192 * u)
        out[count++] = (small_piece_t){x, (FOOT - 25) * u, ART_FAR - ART_CLOUD, 0};
    plane_gate_t gate[PLANE_SEEN];
    const int n = plane_gates(g, gate);
    for (int i = 0; i < n; i++)
    {
        const int x = gate[i].x * u - sub, top = gate[i].y - gate[i].gap / 2, low = gate[i].y + gate[i].gap / 2;
        const int k = (gate[i].number * 7 + (int)(g->seed >> 9)) & 3;
        // The washing moves with the beat of the song.
        if (top - 17 > BAR) {
            out[count++] = (small_piece_t){x, BAR * u, SMALL_LINE, top - 17 - BAR};
            out[count++] = (small_piece_t){x + 21 * u, BAR * u, SMALL_LINE, top - 17 - BAR};
        }
        const int wash = ART_WASH0 + (gate[i].number & 1) * 2 + (beat > 90);
        out[count++] = (small_piece_t){x - 3 * u, (top - 17) * u, wash - ART_CLOUD, 0};
        out[count++] = (small_piece_t){x - 2 * u, low * u, ART_ROOF0 + k - ART_CLOUD, 0};
    }
    int y = plane_height(g) * u + (g->y & 65535) * u / 65536;
    if (g->state == PLANE_READY) {
        plane_t next = *g;
        next.waited += 24;
        y += (plane_height(&next) - plane_height(g)) * (int)(g->waited % 24) * (u / 24);
    }
    if (g->state != PLANE_OVER)
    {
        const int slow = g->state == PLANE_READY ? 0 : (int)(g->v * 240 / 65536);
        for (int i = 0; i < 4; i++)
            out[count++] = (small_piece_t){(PLANE_X - 17 - i * 7) * u, y + (2 + i * i / 2) * u - slow * 3 * (i + 1) * u / 100, SMALL_TRAIL, 2};
        out[count++] = (small_piece_t){(PLANE_X - 12) * u, y - 10 * u, ART_PLANE0 + 4 + plane_tilt(g) - ART_CLOUD, 0};
    }
    else out[count++] = (small_piece_t){(PLANE_X - 12) * u, y - 13 * u, ART_PLANE9 - ART_CLOUD, 0};
    return count;
}

static void flight(const pocket_t *p, int beat, bool all)
{
    static const uint32_t sky[12] = {0x7EBAEC, 0x89BDE8, 0x94BFE5, 0x9FC2E2, 0xAAC4DE, 0xB5C7DB, 0xC0C9D7, 0xCBCCD4, 0xD6CED1, 0xE1D1CD, 0xECD3CA, 0xF7D6C6};
    static int score = -1, state = -1;
    static unsigned fresh;
    const plane_t *g = &p->plane;
    for (int i = 0; i < 12; i++) fill(0, BAR + i * 10, W, i == 11 ? FOOT - BAR - 110 : 10, sky[i]);
    if (!ink->layers) {
        small_piece_t parts[SMALL_PARTS];
        const int n = small_flight(g, beat, parts);
        for (int i = 0; i < n; i++) {
            const small_piece_t a = parts[i];
            int x = a.x / SMALL_UNIT, y = a.y / SMALL_UNIT;
            if (a.pic == SMALL_LINE) fill(x, y, 1, a.h, 0x74686F);
            else if (a.pic == SMALL_TRAIL) fill(x, y, 2, 2, 0xFFFFFF);
            else ink->art(ART_CLOUD + a.pic, x, y, BAR, FOOT);
        }
    }
    if (g->state == PLANE_READY) { window_(92, 20, DARK); mid(96, words[W_READY], DARK); }
    if (p->paused) { window_(52, 38, DARK); mid(56, words[W_PAUSED], ROSE); mid(72, words[W_GO_ON], DARK); }
    char t[8];
    if (g->state == PLANE_OVER)
    {
        window_(44, 54, DARK);
        snprintf(t, sizeof(t), "%d", g->passed);
        mid(48, say(W_OVER, t, NULL, NULL, NULL), DARK);
        snprintf(t, sizeof(t), "%d", pocket_best(p, p->flying));
        mid(64, p->record ? words[W_RECORD] : say(W_NEAR, t, NULL, NULL, NULL), ROSE);
        mid(81, words[W_AGAIN], GREY);
    }
    // The two strips change with the score only.
    if (!all && score == g->passed && state == g->state && fresh == p->fresh) return;
    score = g->passed;
    state = g->state;
    fresh = p->fresh;
    bar(p, NIGHT);
    snprintf(t, sizeof(t), "%d", score);
    mid(1, t, WHITE);
    fill(0, FOOT, W, SMALL_TALL - FOOT, NIGHT);
    snprintf(t, sizeof(t), "%d", pocket_best(p, p->flying));
    const char *best = say(W_BEST, t, NULL, NULL, NULL);
    // the best is that of the song of this flight; another one may be playing by now
    ink->text(4, FOOT, p->has_song && p->song == p->flying ? p->title : words[W_PLANE], 0xBECEF0, INK_LEFT, W - 16 - ink->wide(best));
    text(W - 4, FOOT, best, 0xFFE296, INK_RIGHT);
}

static void upright(const pocket_t *p)                      // the game while the screen stands: the same key lays it down
{
    bar(p, NIGHT);
    fill(0, BAR, W, FOOT - BAR, 0x94BFE5);
    ink->art(ART_FAR, 0, FOOT - 25, BAR, FOOT);
    art(ART_ICON, W / 2 - 18, 28);
    if (p->pose != 1)
    {
        mid(71, words[p->paused ? W_PAUSED : W_PLANE], p->paused ? ROSE : DARK);
        mid(87, words[p->paused ? W_GO_ON : p->plane.state == PLANE_OVER ? W_AGAIN : W_READY], DARK);
    }
    fill(0, FOOT, W, SMALL_TALL - FOOT, NIGHT);
}

bool small_draw(const pocket_t *p, const ink_t *with, int language, bool lying, int beat, bool all)
{
    static const int note[4] = {W_NOTE1, W_NOTE2, W_NOTE3, W_NOTE4}, rest[4] = {W_REST1, W_REST2, W_REST3, W_REST4};
    static const uint32_t note_ink[4] = {DARK, ROSE, DARK, DARK}, rest_ink[4] = {DARK, DARK, GREY, GREY};
    ink = with;
    words = pocket_text[language & 1];
    W = lying ? SMALL_LYING : SMALL_UP;
    rolls = false;
    switch (p->screen)
    {
    case PS_IDLE: idle(p); break;
    case PS_DIAL: case PS_CALL: dialled(p); break;
    case PS_LINK: case PS_CUT: linking(p); break;
    case PS_HOME: home(p); break;
    case PS_OFFER: offer(p); break;
    case PS_GET: getting(p); break;
    case PS_BILL: bill(p); break;
    case PS_NOTICE: card(p, words[W_NOTE], note, note_ink, BLUE, PALE, words[W_OK], words[W_LOOK]); break;
    case PS_REST: card(p, words[W_REST], rest, rest_ink, CORAL, 0xFFF2E8, words[W_MINE], words[W_CLOSE]); break;
    case PS_MINE: mine(p); break;
    default: if (lying) flight(p, beat, all); else upright(p); break;
    }
    return rolls;
}
