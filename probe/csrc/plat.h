/* SPDX-License-Identifier: GPL-3.0-only */
/* The thin C edge: everything that talks to libctru. Decisions are made in Rust. */
#pragma once
#include <stdint.h>
#include <stdbool.h>

typedef struct {
    int32_t model, region, language, is_new, homebrew, memtype;
    uint32_t kernel, luma, runflags;
    uint32_t app_total, app_free, linear_free, vram_free, heap_block, linear_block;
    int32_t battery, charging, wifi;
} SysInfo;

typedef struct { uint32_t suspend, restore, sleep, wakeup, exit; uint64_t t_restore, t_wakeup, t_suspend, t_sleep; } AptLog;

bool     p_init(void (*leaving)(void));     /* `leaving` is called just before the console sleeps or shows the HOME menu */
void     p_exit(void);
void     p_abandon(void);                     /* ends the program without giving memory back; does not return */
bool     p_loop(void);                        /* false once the system wants the app to end; stays false, and nothing is drawn after that */
bool     p_gone(void);
#ifdef SIM
void     p_sim_gone(void);
#endif
uint32_t p_thread_id(void);
void     p_sysinfo(SysInfo *s);
void     p_aptlog(AptLog *a);
uint64_t p_tick(void);
void     p_sleep_us(uint32_t us);
uint32_t p_keys(void);
bool     p_touch(int *x, int *y);
int      p_headset(void);
int      p_lid(void);
int      p_volume(void);
float    p_slider(void);
void     p_speedup(bool on);
void     p_allow_sleep(bool on);
void     p_allow_home(bool on);

bool     p_light(bool on);
int      p_core1(int percent);
int      p_core_id(void);
void     p_clock(char out[20]);

void    *p_thread(void (*fn)(void *), void *arg, uint32_t stack, int prio, int core);
bool     p_join(void *t, uint32_t ms);
int      p_prio(void);
void     p_set_prio(int prio);

void    *p_linear(uint32_t size);
void     p_linear_free(void *p);
void     p_flush(const void *p, uint32_t size);

/* files: plain newlib, kept here so that Rust needs no FILE layout */
void    *p_open(const char *path, const char *mode);
int      p_read(void *f, void *buf, uint32_t n);
int      p_write(void *f, const void *buf, uint32_t n);
bool     p_seek(void *f, uint32_t pos);
bool     p_close(void *f);
bool     p_mkdir(const char *path);
bool     p_remove(const char *path);
bool     p_rename(const char *from, const char *to);
bool     p_exists(const char *path);

/* pictures drawn by the program itself (RGB565, one row after another) */
void     p_blit(int screen, const uint16_t *px, int w, int h);

/* sound out: NDSP with OpenDSP, and CSND */
int32_t  p_ndsp_open(void);
bool     p_ndsp_start(int frames, int count);
int      p_ndsp_free(void);                   /* index of a buffer that can be filled, or -1 */
int16_t *p_ndsp_buf(int i);
void     p_ndsp_queue(int i, int frames);
int      p_ndsp_waiting(void);                /* buffers still queued or playing */
bool     p_ndsp_wait(uint32_t us);            /* sleep until the DSP has made a frame */
uint32_t p_ndsp_frames(void);
uint32_t p_ndsp_dropped(void);                /* since it was opened */
bool     p_ndsp_stop(void);                   /* returns when the DSP has made two frames without it */
void     p_ndsp_close(void);
int32_t  p_ndsp_load(float *now, float *peak);

int32_t  p_csnd_open(uint32_t *channels);
int32_t  p_csnd_start(const int16_t *left, const int16_t *right, uint32_t frames, uint32_t timer, uint64_t *t0, uint64_t *t1);
int      p_csnd_playing(void);                /* 1, 0, or -1: no answer */
bool     p_csnd_stop(void);                   /* true: both channels are known to be still, their memory may be used again */
void     p_csnd_close(void);

int32_t  p_mic_open(uint32_t size, int gain);
int32_t  p_mic_start(void);
int      p_mic_stop(const int16_t **data);    /* returns samples, or less than 0 when what it recorded cannot be trusted */
void     p_mic_close(void);

/* the picture chip */
typedef struct { int views, copies, layers, wide; } GpuJob;   /* views: 1 or 2 eyes; layers: extra see-through sheets */
bool     g_open(const void *mesh, uint32_t mesh_len);
void     g_mode(int stereo, int wide, int half);
void     g_bottom(const uint16_t *px);         /* 320x240 picture shown below while the top is measured; read when the next frame begins */
void     g_frame(const GpuJob *j, float turn, float *cpu_ms, float *gpu_ms);
int      g_tris(const GpuJob *j);
void     g_close(void);
