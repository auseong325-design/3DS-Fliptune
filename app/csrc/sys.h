/* SPDX-License-Identifier: GPL-3.0-only */
/* What the console can do, as plain functions. Only sys.c, card.c, out.c, gfx.c, ear.c, eye.c and near.c call libctru; decisions are made in Rust.
 * Results are the system's own numbers: below 0 is a failure. */
#pragma once
#include <stdbool.h>
#include <stdint.h>

/* ---------------------------------------------------------------- the program and the system (sys.c) */
enum { SYS_AWAY = 1, SYS_BACK, SYS_ASLEEP, SYS_AWAKE };
/* `told` is called by the main thread, from inside sys_loop, when HOME or sleep take the console and give it back. */
bool     sys_open(void (*told)(int what));
void     sys_close(void);
/* Ends the program while something of it still hangs: no memory is given back that somebody may still use. */
void     sys_abandon(void) __attribute__((noreturn));
/* Lets the system have its say. False once the program has to end. */
bool     sys_loop(void);
bool     sys_may_draw(void);
/* Until the upper screen begins a new picture; at once if one has begun since the last call. Only with the right to draw. */
void     sys_vblank(void);
/* Pictures that did not begin within a tenth of a second. The console held everybody up, or something is wrong with the screens. */
uint32_t sys_beats_missed(void);
/* Called with every picture of the upper screen, by a thread that goes before all of ours: it has to be short and may not wait. */
void     sys_on_beat(void (*f)(void));
#ifndef NDEBUG
void     sys_stop_beat(void);                           /* for tests: they do not begin any more */
void     sys_go_away(int how);                          /* for tests: HOME (1) or sleep (2), for two seconds */
#endif
/* Shows a few words in the window that the console has for errors, until somebody presses A. */
void     sys_say(const char *words, uint8_t language);
void     sys_sleep_allowed(bool on);
/* The faster clock of the New ones. Does nothing on the others. */
void     sys_fast(bool on);
/* The lights behind the screens, 1 for the upper one, 2 for the lower one. Below 0: the service was busy or full, ask again. The
 * console only takes the order down. `sys_light_all`: both, and the screens as a whole. */
int32_t  sys_light(uint32_t on, uint32_t off);
int32_t  sys_light_all(void);
/* Bits 0/1: lights, 2: panel, 3: pending, 7: failed. A missing or incomplete answer returns -1. */
typedef struct { uint32_t request, reply; int32_t result; } SysLcdReply;
int32_t  sys_lit(SysLcdReply *reply);

/* `model`: the number of the system, 0 3DS, 1 3DS XL, 2 New 3DS, 3 2DS, 4 New 3DS XL, 5 New 2DS XL, 255 not told.
   `mono`: the owner has set the console to it, and only NDSP does something about it by itself. */
typedef struct { bool is_new, flat, lid, mono; uint8_t language, region, model; bool one_light; uint32_t heap, linear; } SysConsole;
void     sys_console(SysConsole *c);
/* Opened by its icon in the HOME menu, not by the Homebrew Launcher. The emulator always says yes. */
bool     sys_installed(void);
uint64_t sys_tick(void);
/* Milliseconds since 1970 of the console's own clock */
int64_t  sys_clock(void);
/* Ask before a service is opened. Below 0: nobody offers it, and whoever asks for it then waits for ever, even with
 * srvSetBlockingPolicy(true): that one only helps where all places are taken. */
int32_t  sys_offered(const char *name);
/* 0 to 5, or -1 */
int      sys_battery(bool *charging);
/* 1 open, 0 closed, -1 unknown */
int      sys_lid(void);
bool     sys_headset(void);
/* The volume slider, 0 to 63, or -1 */
int      sys_loud(void);

typedef struct { uint32_t keys; int16_t pad[2], stick[2]; uint16_t touch[2]; int16_t gravity[3]; float depth; } SysInput;
void     sys_input(SysInput *in);
/* 1 tilt, 2 turning. Returns the bits acknowledged by HID. */
uint32_t sys_sensors(uint32_t which);

/* ---------------------------------------------------------------- threads */
/* Who can be woken. Waking never waits and may come from anywhere; several calls before the sleeper looks count as one. */
enum { EV_VOICE, EV_FEEDER, EV_COOK, EV_MAIN, EV_WORKER, EV_OUTPUT, EV_COUNT };
void     sys_wake(int who);
/* True if woken, false when the time is over */
bool     sys_wait(int who, uint32_t us);
void     sys_pause(uint32_t us) __attribute__((noinline)); /* tools/waits/check.py knows it by its name */
/* How long the main thread has been at work, in units of 64 ticks (0.24 microseconds), up to its last wait; after 17 minutes the
 * number begins again. `sys_rests`: it begins to wait, it goes on. All of its waits say so, in sys.c and in gfx.c. */
uint32_t sys_worked(void);
uint32_t sys_worked_now(void);          /* with the work it is at. For any thread; between two words of it a moment is missing. */
void     sys_rests(bool begins);

typedef struct SysThread SysThread;
SysThread *sys_thread(void (*run)(void *), void *arg, uint32_t stack, int priority, int core);
/* True when it has really ended; its memory is given back then. */
bool     sys_thread_over(SysThread *t, uint32_t ms);
void     sys_priority(SysThread *t, int priority);
int      sys_core(void);
/* `sys_here`: this thread begins a piece of work. `sys_where`: what it is at if it does not come back from it, for the log: the
 * head of its last order to a service, then the places in the program that it has still to return to, from the outside in; below
 * the innermost follow some that are over already. Returns how many. */
void     sys_here(int who);
uint32_t sys_where(int who, uint32_t *to, uint32_t room);
/* A number that is different for every living thread, costs nothing to ask for */
uint32_t sys_thread_mark(void);
/* Least unused stack by starting rank, 0 for main. Only in builds with checks, 0 otherwise. */
uint32_t sys_stack_left(int n);

/* ---------------------------------------------------------------- after a crash */
/* `tell` gets the registers r0 to pc and cpsr, and the kind: 0 instruction, 1 data, 2 undefined, 3 floating point. It runs in
 * the thread that broke, on a small stack of its own. When it returns, the fault happens again and goes to Luma3DS. */
void     sys_on_crash(void (*tell)(const uint32_t *regs, int kind, uint32_t status, uint32_t address));
uint32_t sys_untouched(void);
#ifndef NDEBUG
/* Bytes in use, bytes in holes between them, number of holes */
void     sys_heap(uint32_t n[3]);
#endif
/* The least that was ever left of the chips' memory; 0 once something was refused */
uint32_t sys_linear_least(void);
uint32_t sys_kept_old(void);
/* For memory that a service shares with us and that is not the chips': what our cache holds of it goes there, and the next look
 * reads what is there. The kernel does it; gsp, dsp and csnd refuse such memory. Whole lines of 32 bytes. */
void     sys_clean(const void *p, uint32_t size);
void     sys_break(void) __attribute__((noreturn));

/* ---------------------------------------------------------------- the card (card.c) */
/* Paths are UTF-16 with a 0 at the end, `n` counts without it. No state is kept between calls. */
enum { CARD_READ = 1, CARD_WRITE = 2, CARD_CREATE = 4 };
void     card_stop(void);                               /* for tests: it answers nobody any more */
int32_t  card_open(const uint16_t *path, uint32_t n, uint32_t how, uint32_t *file);
int32_t  card_size(uint32_t file, uint64_t *size);
int32_t  card_set_size(uint32_t file, uint64_t size);
int32_t  card_read(uint32_t file, uint64_t at, void *to, uint32_t n, uint32_t *got);
/* `last`: everything is on the card when it returns */
int32_t  card_write(uint32_t file, uint64_t at, const void *from, uint32_t n, bool last);
int32_t  card_close(uint32_t file);
int32_t  card_make_dir(const uint16_t *path, uint32_t n);
int32_t  card_remove(const uint16_t *path, uint32_t n);
int32_t  card_rename(const uint16_t *from, uint32_t n, const uint16_t *to, uint32_t m);
int32_t  card_free(uint64_t *bytes);

typedef struct { uint64_t size; uint16_t name[0x106]; uint16_t dir; } CardEntry;
typedef struct { uint64_t card; uint32_t handle; } CardDir;
int32_t  card_dir_open(const uint16_t *path, uint32_t n, CardDir *dir);
/* Fills `e` with up to CARD_ENTRIES of them, 0 at the end */
enum { CARD_ENTRIES = 32 };
int32_t  card_dir_read(const CardDir *dir, void *room, CardEntry *e, uint32_t *got);
uint32_t card_dir_room(void);
void     card_dir_close(const CardDir *dir);

/* Files inside the program, for one thread at a time. `path` begins with a slash. ROM_LOST: the card is gone, or has not given
 * the program file back yet; any other negative number: no such file. */
enum { ROM_LOST = -2 };
bool     rom_open(void);
int      rom_file(const char *path, uint32_t *size);
int      rom_read(int file, uint32_t at, void *to, uint32_t n);
void     rom_close(int file);

/* ---------------------------------------------------------------- sound (out.c) */
/* Everything here belongs to one thread, the one of the output. Opening takes about 0.1 s for NDSP and 5 ms for CSND. */
/* NDSP with OpenDSP. `rate` in frames for each second */
int32_t  dsp_open(float rate);
void     dsp_close(void);
/* The next piece, room for DSP_PIECE frames, or NULL while all of them wait to be played */
enum { DSP_PIECES = 12, DSP_PIECE = 640 };
int16_t *dsp_room(void);
/* `end`: only silence follows */
void     dsp_send(uint32_t frames, bool end);
/* Frames that were sent and not yet played */
uint32_t dsp_waiting(void);
/* Has the DSP had nothing to play since the last time, although more was meant to follow? Known after the frame of the hole. */
bool     dsp_dry(void);
/* EV_VOICE is woken after every frame of the DSP while no more than `n` pieces wait; -1 never. */
void     dsp_low(int n);
/* While on, the output falls silent by itself within one frame of the DSP after the headphones came out, wakes EV_VOICE and
 * EV_MAIN and stays silent until dsp_heard. */
void     dsp_guard(bool on);
bool     dsp_cut(void);
void     dsp_heard(void);
/* Throws away what waits. False: the DSP does not answer, and the pieces must not be filled again. */
bool     dsp_empty(void);
/* The longest time between two frames of the DSP (4.9 ms) since dsp_open, in ms. OpenDSP does not count those that came late. */
uint32_t dsp_longest(void);

/* CSND: two channels go round in a ring of CSND_RING frames, first all of the left side, then all of the right. */
enum { CSND_RING = 8192 };
int32_t  csnd_open(void);
int16_t *csnd_memory(void);
void     csnd_flush(uint32_t from, uint32_t frames);
/* `timer` in 1/67,027,964 s for each frame. The start lies between the ticks t0 and t1. */
int32_t  csnd_start(uint32_t timer, uint64_t *t0, uint64_t *t1);
/* Do both channels go round? 1 yes, 0 no, below 0: no answer. The answer may be one list of commands old. */
int      csnd_runs(void);
void     csnd_close(void);

/* ---------------------------------------------------------------- the microphone (ear.c) */
/* 16,364 samples in a second, signed 16 bit, round and round in EAR_ROOM of them. Main thread only. `gain`: 0 to 119, half a
 * decibel each. Below 0 is a number of the system or one of these. */
enum { EAR_ROOM = 0xFFFE, EAR_BUSY = -1, EAR_NO_MEMORY = -2, EAR_BROKEN = -3 };
int32_t  ear_start(int gain);
void     ear_stop(void);
/* Inline remote, main thread only. An active recorder has priority. */
int32_t  ear_button(void);
void     ear_buttons_stop(void);
/* Where the next sample goes */
int32_t  ear_at(void);
bool     ear_copy(uint32_t at, int16_t *to, uint32_t n);

/* ---------------------------------------------------------------- the cameras (eye.c) */
/* One thread at a time; only eye_ready, eye_take, eye_forget and eye_call belong to the main thread. EYE_* below 0 stand
 * beside the numbers of the system. */
enum { EYE_W = 400, EYE_H = 240, EYE_LARGE_W = 640, EYE_LARGE_H = 480 };
enum { EYE_OUTER = 1, EYE_BOTH, EYE_INNER };
/* LOST: the port could not get rid of a picture in time and has stopped */
enum { EYE_CLOSED = -1, EYE_NO_MEMORY = -2, EYE_LATE = -3, EYE_LOST = -4 };
/* The services of cameras and colours */
int32_t  eye_power(bool on);
/* How a photograph has come about: both eyes at once, one after the other, from the last picture of the finder, not at all */
enum { EYE_AT_ONCE, EYE_APART, EYE_FINDER, EYE_NONE, EYE_WAYS };
/* How the ports have behaved since the start. `again`: how often one needed one more picture to come to rest. `shot`: the longest
 * photograph, in ms. `said` and `answer`: the last trouble of telling them to stop (or of a photograph) and of asking. */
typedef struct { uint32_t stops, longest, again, restless, lost, late, shots[EYE_WAYS], shot; int32_t said, answer, cache; } EyeStory;
void     eye_story(EyeStory *to);
uint32_t eye_clashes(void);                            /* the camera and a film asked for Y2R at once */
/* How the outer two stand to each other: where the right one shows a thing at the distance `chart` (mm), compared with the
 * left one, in points of a picture `width` wide. `angle`: how much it sees from side to side, degrees. `apart`: mm. */
typedef struct { float x, y, angle, chart, apart, width; } EyeApart;
bool     eye_apart(EyeApart *a);
/* The piece of the full 640x480 that is seen, for the left or only camera and for the right one */
typedef struct { int16_t x, y, w, h; } EyeWindow;
int32_t  eye_open(int which, const EyeWindow window[2]);
void     eye_close(void);
/* Waits for the next picture of each open camera and gives it to the chip. 0: there is one. */
int32_t  eye_look(uint32_t ms);
/* The ports begin anew after something was lost. */
int32_t  eye_again(void);
/* The picture that was looked at last, 8 bit for each point, not mirrored */
bool     eye_grey(uint8_t *to);
/* A photograph by each open camera, RGB565 row by row, to be freed with eye_shot_free. Takes about half a second, two and a half
 * at most. EYE_LARGE_W x EYE_LARGE_H, or EYE_W x EYE_H when the console could not do better: then it is what the finder has
 * shown, and both eyes are cut to the same piece already. */
typedef struct { uint16_t w, h; } EyeSize;
int32_t  eye_shoot(uint16_t *to[2], EyeSize *size);
void     eye_shot_free(uint16_t *shot, EyeSize size);
/* Is there a picture that the chip has not got? Fetches it: 512x256, RGB565 in tiles, the second one NULL if one camera looks.
 * They stay as they are until the next eye_take. */
bool     eye_ready(void);
bool     eye_take(const uint16_t *to[2]);
/* Frees them, once the chip has let go of them and no camera is open. */
void     eye_forget(void);
/* Ends eye_look at once: something else is wanted. */
void     eye_call(void);
