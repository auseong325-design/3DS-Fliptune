// SPDX-License-Identifier: MIT
// DSi phone.c: per-handset state. Audio requests leave as cue bits.
#include "bridge.h"
#include <stdio.h>
#include <string.h>
enum { K_RING=19, K_OK=20, LAMP=2400, SECOND=240, HOME_CALL=1 };
enum { TUNE_PAUSE=1,TUNE_NEXT,TUNE_PREV };
static const char face[] = "123456789*0#scelrmt?k";
#define TX(k,e) (ctx->language_en ? (e) : (k))
static bool ringing_own(fold_t *ctx) { return ctx->phone_keep.own && ctx->phone_keep.notes; }
bool phone_home(const char *n) { return n[0] == HOME_CALL; }
const char *phone_tone_word(int kind, bool english)
{
    static const char *const ko[TONES] = {"전화음", "또각", "삑", "피아노", "드럼", "끔"}, *const en[TONES] = {"tones", "click", "beep", "piano", "drums", "off"};
    return english ? en[kind % TONES] : ko[kind % TONES];
}

static void go_(fold_t *ctx, int s)
{
    ctx->phone.state = s;
    ctx->phone.since = 0;
    ctx->title_t = ctx->phone.clock;
    if (s == IDLE) ctx->phone.number[0] = 0;     // half a number is not kept behind the clock
    ctx->dirty = true;
}
// Locked keys still take a call, speak and hang up.
static bool barred(fold_t *ctx) { return ctx->phone.locked && ctx->phone.state != RINGING && ctx->phone.state != CALLING && ctx->phone.state != TALK; }
static void wake(fold_t *ctx) { if (!ctx->phone.lamp) ctx->title_t = ctx->phone.clock; if (ctx->phone.lamp < LAMP) ctx->phone.lamp = LAMP; ctx->phone.off = false; ctx->dirty = true; }
static void song_stop(fold_t *ctx) { if (ctx->phone.song) ctx->dirty = true; ctx->phone.song = false; }
static void song_start(fold_t *ctx, bool own) { ctx->own_song = own; ctx->phone.song = true; ctx->song_step = -1; ctx->song_time = 0; ctx->dirty = true; }
static void ring_stop(fold_t *ctx) { song_stop(ctx); ctx->buzz_t = 0;  }
static void enter(fold_t *ctx)
{
    phone_keep_t *k = &ctx->phone_keep;
    k->tone %= TONES;
    k->charm %= CHARMS;
    k->manner &= 1;
    k->own &= 1;
    k->whip &= 1;
    if (k->notes > NOTES) k->notes = 0;
    for (int i = 0; i < k->notes; i++) if ((k->tune[i] & 31) > NOTE_HIGH) k->tune[i] = NOTE_REST;
    k->redial[sizeof(k->redial) - 1] = 0;
    for (char *p = k->redial; *p; p++) if ((*p < '0' || *p > '9') && *p != '*' && *p != '#') { *p = 0; break; }

    ctx->phone = (phone_t){.lamp = LAMP, .open = true, .whip = k->whip ? 3.2f : 0};

    ctx->under=-1;
    sms_start(&ctx->phone.sms, ctx->language_en ? SMS_ABC : SMS_KOREAN);
}
static void quiet(fold_t *ctx) { ctx->tone_end=0; }
static void key_tone(fold_t *ctx, int i)
{
    if (ctx->phone.state == TALK && i < 12) ctx->cues |= 1u<<TONE_DTMF;        // on the line a digit is its two tones, whatever the keys sound like
    else if (!ctx->phone_keep.manner && ctx->phone_keep.tone!=TONE_OFF) ctx->cues |= 1u<<ctx->phone_keep.tone;
}
static void hear_note(fold_t *ctx, int v, float loud) { (void)loud; if (v&31) { ctx->note=v; ctx->cues|=32; } }
static void notice(fold_t *ctx, const char *a, const char *c)
{
    wake(ctx);
    snprintf(ctx->phone.line1, sizeof(ctx->phone.line1), "%s", a);
    snprintf(ctx->phone.line2, sizeof(ctx->phone.line2), "%s", c);
    go_(ctx, NOTICE);
}
static void dial(fold_t *ctx)
{
    char *n = ctx->phone.number;
    if (!n[0]) { if (!ctx->phone_keep.redial[0]) return; strcpy(n, ctx->phone_keep.redial); }
    if (!strcmp(n, "119") || !strcmp(n, "112") || !strcmp(n, "911") || !strcmp(n, "999"))
    {
        notice(ctx, TX("긴급 번호는", "Emergency calls"), TX("걸지 않아요", "are not made"));
        n[0] = 0;
        return;
    }
    if (strcmp(ctx->phone_keep.redial, n)) { snprintf(ctx->phone_keep.redial, sizeof(ctx->phone_keep.redial), "%.12s", n); ctx->dirty=true; }
    go_(ctx, CALLING);
    ctx->phone.hold = false;
}
static void home_number(fold_t *ctx) { ctx->phone.number[0] = HOME_CALL; ctx->phone.number[1] = 0; }
static void hang(fold_t *ctx) { quiet(ctx); ring_stop(ctx); ctx->phone.number[0] = 0; go_(ctx, IDLE); }
static void answer(fold_t *ctx) { wake(ctx); ring_stop(ctx); home_number(ctx); go_(ctx, TALK); ctx->phone.hold = false; }
static void manner(fold_t *ctx)
{
    const bool on = !ctx->phone_keep.manner;
    ctx->phone_keep.manner = on;
    quiet(ctx);
    ring_stop(ctx);
    notice(ctx, on ? TX("매너 모드", "Silent mode") : TX("매너 모드 해제", "Sound on"), on ? TX("진동으로 바뀝니다", "It will vibrate") : TX("소리가 납니다", "It will ring"));
    if (on) { ctx->cues |= 128; ctx->buzz_t = 60; }
    else ctx->cues |= 256;
    ctx->dirty=true;
}
static void music(fold_t *ctx, int what) { if (ctx->valid) ctx->ask=what;  ctx->dirty = true; }
static void next_tone(fold_t *ctx) { ctx->phone_keep.tone = (ctx->phone_keep.tone + 1) % TONES; key_tone(ctx, 4); ctx->dirty = true; }
static void writing(fold_t *ctx) { ring_stop(ctx); sms_start(&ctx->phone.sms, ctx->phone.sms.mode); go_(ctx, WRITE);  }
static void menu_pick(fold_t *ctx, int i)
{
    ctx->phone.menu_at = i;
    switch (i)
    {
    case MENU_TONE: next_tone(ctx); break;
    case MENU_RING: if (ctx->phone.song) song_stop(ctx); else song_start(ctx, ringing_own(ctx)); break;
    case MENU_WRITE: writing(ctx); break;
    case MENU_MANNER: manner(ctx); break;
    case MENU_MUSIC: ring_stop(ctx); go_(ctx, MUSIC); break;
    default: ring_stop(ctx); ctx->phone.caret = ctx->phone_keep.notes; go_(ctx, MAKE);  break;
    }
}

static void make_key(fold_t *ctx, char c)
{
    static const uint8_t white[7] = {1, 3, 5, 6, 8, 10, 12};
    phone_keep_t *k = &ctx->phone_keep;
    uint8_t *at = ctx->phone.caret ? &k->tune[ctx->phone.caret - 1] : NULL;
    song_stop(ctx);
    if (c >= '0' && c <= '7')                               // a note as long as the one before it, in its octave
    {
        if (k->notes >= NOTES) { ctx->cues |= 128; return; }
        int length = at ? *at >> 5 & 3 : 2, high = 0;
        for (int i = ctx->phone.caret; i-- > 0; ) if (k->tune[i] & 31) { high = (k->tune[i] & 31) > 12 ? 12 : 0; break; }
        memmove(k->tune + ctx->phone.caret + 1, k->tune + ctx->phone.caret, k->notes - ctx->phone.caret);
        at = &k->tune[ctx->phone.caret++];
        *at = (uint8_t)((c == '0' ? NOTE_REST : white[c - '1'] + high) | length << 5);
        k->notes++;
    }
    else if (!at) return;
    else
    {
        int n = *at & 31, length = *at >> 5 & 3;
        if (c == '8') length = length ? length - 1 : 0;
        if (c == '9') length = length < 3 ? length + 1 : 3;
        if (c == '*' && n) n = n > 12 ? n - 12 : n + 12;
        if (c == '#' && n) n = n < NOTE_HIGH ? n + 1 : 13;
        *at = (uint8_t)(n | length << 5);
    }
    hear_note(ctx, *at, .9f);
    ctx->dirty=true;
}
static void make_erase(fold_t *ctx)
{
    phone_keep_t *k = &ctx->phone_keep;
    song_stop(ctx);
    if (!ctx->phone.caret) return;
    memmove(k->tune + ctx->phone.caret - 1, k->tune + ctx->phone.caret, k->notes - ctx->phone.caret);
    ctx->phone.caret--;
    if (--k->notes == 0) k->own = 0;
    ctx->dirty=true;
}

static void nav(fold_t *ctx, int dx, int dy)
{
    if (ctx->phone.state == MENU)
    {
        ctx->phone.menu_at = (ctx->phone.menu_at + dy + MENU_LINES) % MENU_LINES;
        if (dx) menu_pick(ctx, ctx->phone.menu_at);
    }
    else if (ctx->phone.state == WRITE && dx) { type_step(&ctx->phone.sms.e, dx); ctx->phone.sms.strokes[0] = 0; ctx->phone.sms.key = -1; }
    else if (ctx->phone.state == MAKE && dx)
    {
        ctx->phone.caret = (int)(ctx->phone.caret+dx < 0 ? 0 : ctx->phone.caret+dx > ctx->phone_keep.notes ? ctx->phone_keep.notes : ctx->phone.caret+dx);
        if (ctx->phone.caret) hear_note(ctx, ctx->phone_keep.tune[ctx->phone.caret - 1], .7f);
    }
    else if (ctx->phone.state == MUSIC && dx) music(ctx, dx > 0 ? TUNE_NEXT : TUNE_PREV);
    else if (ctx->phone.state == IDLE && dy) { ctx->phone.menu_at = 0; go_(ctx, MENU); }
    ctx->dirty = true;
}

static void work_long(fold_t *ctx, char k)
{
    if (barred(ctx)) { ctx->phone.locked = false; ctx->phone.number[0] = 0; notice(ctx, TX("잠금을 풀었어요", "Keys unlocked"), ""); return; }
    if (ctx->phone.state == IDLE || ctx->phone.state == DIAL)
    {
        if (k == '*') { ctx->phone.number[0] = 0; manner(ctx); }
        else if (k == '#') { ctx->phone.locked = true; ctx->phone.number[0] = 0; notice(ctx, TX("글쇠를 잠갔어요", "Keys locked"), ""); }
        else if (k == '1' && strlen(ctx->phone.number) <= 1) { home_number(ctx); go_(ctx, CALLING); ctx->phone.hold = false; }
        else if (k == 'c') { ctx->phone.number[0] = 0; go_(ctx, IDLE); }
        else if (k == 'm') { if (ctx->phone.song) song_stop(ctx); else song_start(ctx, ringing_own(ctx)); }
    }
    else if (ctx->phone.state == WRITE)
    {
        if (k == 'c') sms_start(&ctx->phone.sms, ctx->phone.sms.mode);
        if (k == '#') { sms_erase(&ctx->phone.sms); sms_mode(&ctx->phone.sms, ctx->phone.sms.mode + 1); }      // the space its press made goes again
    }
    else if (ctx->phone.state == MAKE && k == 'c') { ctx->phone_keep.notes = ctx->phone_keep.own = 0; ctx->phone.caret = 0; song_stop(ctx); ctx->dirty=true; }
    ctx->dirty = true;
    if (k == 'e') { hang(ctx); ctx->phone.off = true; ctx->phone.lamp = 0; }
}

static void work(fold_t *ctx, char k)
{
    const bool yes = k == 's' || k == 'k' || k == 'l', no = k == 'e' || k == 'c' || k == 'r', digit = (k >= '0' && k <= '9') || k == '*' || k == '#';
    ctx->dirty = true;
    if (barred(ctx)) { notice(ctx, TX("잠겨 있어요", "The keys are locked"), TX("#을 길게 누르면 풀림", "Hold # to unlock")); return; }
    switch (ctx->phone.state)
    {
    case RINGING: if (yes) answer(ctx); else if (no) hang(ctx); return;
    case WRITE:
        if (digit) { if (!sms_key(&ctx->phone.sms, k)) ctx->cues |= 128; }
        else if (k == 'c' || k == 'r') { if (!ctx->phone.sms.text[0]) go_(ctx, IDLE); else sms_erase(&ctx->phone.sms); }
        else if (yes) { if (ctx->phone.sms.text[0]) { type_commit(&ctx->phone.sms.e); go_(ctx, SENDING); } }
        else if (k == 'e') go_(ctx, IDLE);
        return;
    case MENU:
        if (k >= '1' && k < '1' + MENU_LINES) menu_pick(ctx, k - '1');
        else if (k == 'k' || k == 'l') menu_pick(ctx, ctx->phone.menu_at);
        else if (no) { ring_stop(ctx); go_(ctx, IDLE); }
        return;
    case MAKE:
        if (digit) make_key(ctx, k);
        else if (k == 'c' || k == 'r') make_erase(ctx);
        else if (k == 'l') { if (ctx->phone.song) song_stop(ctx); else if (ctx->phone_keep.notes) song_start(ctx, true); }
        else if (k == 'k') { if (ctx->phone_keep.notes) { ctx->phone_keep.own = !ctx->phone_keep.own; ctx->dirty=true; ctx->cues |= 256; } }
        else if (k == 'e') { ring_stop(ctx); go_(ctx, IDLE); }
        return;
    case CALLING: case TALK:
        if (no) { hang(ctx); ctx->cues |= 512; ctx->tone_end = ctx->phone.clock + 60; }
        return;
    case MUSIC:
        if (k == 'l' || k == 'k') { music(ctx, TUNE_PAUSE); return; }
        if (k == 'r') { if (ctx->valid) music(ctx, TUNE_NEXT); else go_(ctx, IDLE); return; }
        go_(ctx, IDLE);
        if (!digit) return;
        break;
    case NOTICE: case SENDING:
        go_(ctx, IDLE);
        if (!digit) return;
        break;
    default: break;
    }
    // At rest, or a number half dialled.
    char *n = ctx->phone.number;
    const size_t len = strlen(n);
    if (digit) { if (len < 12) { n[len] = k; n[len + 1] = 0; } go_(ctx, DIAL); }
    else if (k == 'c' || (k == 'r' && ctx->phone.state == DIAL)) { if (len) n[len - 1] = 0; go_(ctx, len > 1 ? DIAL : IDLE); }
    else if (k == 's') dial(ctx);
    else if (k == 'e') hang(ctx);
    else if (k == 'l' || k == 'k') { ctx->phone.menu_at = 0; go_(ctx, MENU); }
    else if (k == 'r') writing(ctx);
    else if (k == 'm') go_(ctx, MUSIC);
    else if (k == 't')
    {
        char t[40];
        next_tone(ctx);
        snprintf(t, sizeof(t), TX("버튼음: %s", "Keys: %s"), phone_tone_word(ctx->phone_keep.tone,ctx->language_en));
        if (ctx->phone.state != DIAL) notice(ctx, t, "");             // half a number stays where it is
    }
}

static void press(fold_t *ctx, int i, float lx, float ly, bool again)
{
    (void)again;
    const bool was_off = ctx->phone.off;
    ctx->under = i;
    ctx->press_t = ctx->phone.clock;
    ctx->long_done = 0;

    wake(ctx);

    if (was_off) { ctx->long_done = 2; return; }                 // the first touch only wakes it
    if (barred(ctx) && face[i] != '#' && i != K_RING) { work(ctx, face[i]); return; }
    if (ctx->phone.state != MAKE || i >= 12) key_tone(ctx, i);        // there the key is the note
    if (i != K_RING) { if (!barred(ctx)) work(ctx, face[i]); }
    else if (!barred(ctx)) { if (lx!=0) nav(ctx, lx > 0 ? 1 : -1, 0); else nav(ctx, 0, ly > 0 ? -1 : 1); }
}

static void release(fold_t *ctx)
{
    if (ctx->under < 0) return;

    ctx->under=-1;
}
static void incoming(fold_t *ctx)
{

    if (ctx->phone.state == RINGING) { hang(ctx); return; }
    quiet(ctx);
    ring_stop(ctx);
    go_(ctx, RINGING);
    wake(ctx);
    if (!ctx->phone_keep.manner) song_start(ctx, ringing_own(ctx));
}
static void sing(fold_t *ctx)
{
    if (!ctx->phone.song) return;
    ctx->song_time++;
    if (ctx->own_song)
    {
        // A sixteenth at 132 beats a minute is 27.3 steps. Round again after a pause; heard on its own, once.

        if (ctx->song_step < 0) { ctx->song_step = 0; ctx->until = 1; }
        if (ctx->song_time < ctx->until) return;
        if (ctx->song_step >= ctx->phone_keep.notes)
        {
            if (ctx->phone.state == RINGING && ctx->phone_keep.notes) { ctx->song_step = -1; ctx->song_time = -200; ctx->until = 0; return; }
            song_stop(ctx);
            return;
        }
        const int v = ctx->phone_keep.tune[ctx->song_step++];
        hear_note(ctx, v, .8f);
        ctx->song_time = 0;
        ctx->until = (300 << (v >> 5 & 3)) / 11;
        return;
    }
    const int t = ctx->song_time * 11 / 300;
    if (t == ctx->song_step) return;
    ctx->song_step = t;
    if (t >= 64) {
        if (ctx->phone.state != RINGING) { song_stop(ctx); return; }
        ctx->song_time = ctx->song_step = 0;
    }
    ctx->cues |= 64;
}
static void call_goes_on(fold_t *ctx)
{
    const int s = ctx->phone.since;
    const bool timed = !strcmp(ctx->phone.number, "116");
    const int answered = timed ? 2 * SECOND : 9 * SECOND;
    if (s > 120 && s < answered)                            // a tone for one second in three
    {
        const int t = s % (3 * SECOND);
        if (t == 121) ctx->cues |= 512;
        if (t == 361) quiet(ctx);
    }
    if (s == answered) { quiet(ctx); if (timed) go_(ctx, TALK); wake(ctx); ctx->phone.hold = true; }
    if (phone_home(ctx->phone.number) && s == 7 * SECOND) { quiet(ctx); answer(ctx); return; }
    if (ctx->phone.hold && ctx->phone.state == CALLING)
    {
        if (s == 13 * SECOND) { ctx->cues |= 512; ctx->tone_end = ctx->phone.clock + 120; }
        if (s > 15 * SECOND) { hang(ctx); notice(ctx, TX("통화가 끊겼습니다", "The call has ended"), ""); }
    }
}


static void tick(fold_t *ctx) {
    ctx->phone.clock++;
    ctx->phone.since++;
    if (ctx->phone.lamp > 0 && --ctx->phone.lamp==0) ctx->dirty=true;
    if (ctx->under >= 0)
    {

        if (!ctx->long_done && ctx->phone.clock - ctx->press_t > 216) { ctx->long_done = 1; if (ctx->under != K_RING && (!barred(ctx) || face[ctx->under] == '#')) work_long(ctx, face[ctx->under]); }
    }
    if (ctx->tone_end && ctx->phone.clock >= ctx->tone_end) quiet(ctx);
    sing(ctx);
    if (ctx->buzz_t > 0)
    {
        ctx->buzz_t--;


    }
    const int s = ctx->phone.since;
    switch (ctx->phone.state)
    {
    case RINGING:
        ctx->phone.lamp = LAMP;
        if (ctx->phone_keep.manner && s % (2 * SECOND) == 1) ctx->buzz_t = 270;       // one second on, one off
        if (s % 60 == 0) ctx->dirty = true;
        if (s > 24 * SECOND) { hang(ctx); notice(ctx, TX("부재중 전화 1통", "1 missed call"), TX("집", "Home")); }
        break;
    case CALLING: call_goes_on(ctx); if (s % 80 == 0) ctx->dirty = true; break;
    case TALK:
        if (s % SECOND == 0) ctx->dirty = true;
        if (ctx->phone.hold && s % 24 == 0)                      // the speaking clock: a pip every second, a long one on the ten
        {
            int sec=ctx->second;
            if (sec != ctx->last_second)
            {
                ctx->last_second = sec;
                ctx->cues |= 512;
                ctx->tone_end = ctx->phone.clock + (sec % 10 ? 20 : 180);
                ctx->dirty = true;
            }
        }
        if (ctx->phone.hold && s == 60 * SECOND) { hang(ctx); notice(ctx, TX("통화 시간", "Call time"), "1:00"); }
        else if (!ctx->phone.hold && s == 11 * SECOND) { hang(ctx); notice(ctx, TX("통화 시간", "Call time"), "0:11"); }
        break;
    case NOTICE: if (s > 420) go_(ctx, IDLE); break;
    case SENDING:
        if (s % 24 == 0) ctx->dirty = true;
        if (s == 400) { ctx->cues |= 256; notice(ctx, TX("쪽지를 보냈습니다", "Memo sent"), ""); }
        break;
    default: break;
    }
}

void ft_fold_init(fold_t *ctx, bool english)
{
    ctx->language_en=english;
    ctx->last_second=-1;
    enter(ctx);
    ctx->phone.sms.e.text=ctx->phone.sms.e0.text=NULL;
}
void ft_fold_tick(fold_t *ctx, const input_t *in, view_t *v)
{
    phone_t *p=&ctx->phone;
    // The Rust owner can move between frames. Rebind both editors.
    p->sms.e.text=p->sms.e0.text=p->sms.text;
    if (ctx->language_en!=!!in->english && p->state!=WRITE)
        sms_start(&p->sms,in->english?SMS_ABC:SMS_KOREAN);
    ctx->language_en=in->english;
    ctx->valid=in->valid;
    if (ctx->id!=in->id) { ctx->id=in->id; ctx->title_t=p->clock; }
    ctx->second=in->second;
    ctx->cues=ctx->ask=ctx->note=0;
    ctx->dirty=false;
    phone_keep_t was=ctx->phone_keep;
    if (in->command==7) {
        if (p->state==TALK || p->state==CALLING) hang(ctx);
        release(ctx);
        wake(ctx);
        p->open=false;
    }
    if (in->command==8) wake(ctx);
    if (in->command==1) incoming(ctx);
    if (in->command>=4 && in->command<=6) ctx->phone_keep.charm=in->command-4;
    if (in->antenna>=0) ctx->phone_keep.whip=in->antenna;
    if (in->open==0 && p->open) {
        release(ctx);
        if (p->state!=RINGING) hang(ctx);
        p->lamp=3*SECOND;
        p->locked=false;
        p->open=false;
    } else if (in->open==1 && !p->open) {
        p->open=true;
        wake(ctx);
        if (p->state==RINGING) answer(ctx);
    }
    if (in->key==-2) release(ctx);
    if (p->open && in->key>=0 && in->key<25) {
        release(ctx);
        const int k=in->key;
        press(ctx,k>=21 ? K_RING : k,(k==22)-(k==21),(k==23)-(k==24),false);
    }
    for (int i=0;i<4;i++) tick(ctx);
    if (p->state==WRITE) sms_tick(&p->sms);
    p->blink=!p->lamp || ((p->clock/120)&1);        // with the light out it sleeps, and the caret stands
    p->whip=ctx->phone_keep.whip ? 3.2f : 0;
    v->screen=p->state;
    v->pose=-1;
    v->cues=ctx->cues;
    v->ask=ctx->ask;
    v->lamp=p->lamp;
    v->mode=p->sms.mode;
    v->off=p->off;
    v->charm=ctx->phone_keep.charm;
    v->tone=ctx->phone_keep.tone;
    v->manner=ctx->phone_keep.manner;
    v->note=ctx->note;
    v->changed=memcmp(&was,&ctx->phone_keep,sizeof was)!=0;
    v->dirty=ctx->dirty;
    v->buzz=ctx->buzz_t;
    v->locked=p->locked;
    v->selection=p->menu_at;
    v->caret=p->state==WRITE?p->sms.e.caret:p->caret;
    memcpy(v->memo,p->sms.text,sizeof v->memo);
    // With its light out the titles stand still, so the display can sleep while a song plays.
    v->idle=(p->state==IDLE || p->state==DIAL || p->state==MENU || p->state==MUSIC || p->state==WRITE || p->state==MAKE) && !p->lamp && !p->song;
    memcpy(v->number,p->number,sizeof p->number);
    p->sms.e.text=p->sms.e0.text=NULL;
}
