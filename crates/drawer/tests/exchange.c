// SPDX-License-Identifier: MIT
// Host only. The DSi tests produce the input; here the DSi readers check our output.
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "pack.h"
#include "notes.h"
#include "adpcm.h"
size_t music_inflate_work(void);
size_t music_inflate(void *, const uint8_t *, size_t, uint8_t *, size_t, bool);
static size_t inflate_page(void *work, const uint8_t *src, size_t len, uint8_t *dst, size_t cap, bool z) {
    memset(work, 0, music_inflate_work());
    return music_inflate(work, src, len, dst, cap, z);
}
static size_t load(const char *name, uint8_t **data) {
    FILE *f = fopen(name, "rb");
    assert(f && !fseek(f, 0, SEEK_END));
    long n = ftell(f);
    assert(n > 0 && n < 16000000);
    rewind(f);
    *data = malloc(n);
    assert(*data && fread(*data, 1, n, f) == (size_t)n);
    fclose(f);
    return n;
}
static void page(void) {
    uint8_t *p;
    size_t n = load("ctr.png", &p);
    png_info_t i;
    assert(png_info(p, n, &i) && i.w == 400 && i.h == 240 && i.layers == 2 && i.active == 1);
    assert(png_find_thumb(p, n));
    void *work = malloc(music_inflate_work());
    uint8_t *raw = malloc(png_raw_bytes(&i)), trail[32];
    uint16_t *out = malloc(i.w * i.h * 4);
    assert(png_read(p, n, &i, inflate_page, work, raw, out) && out[0] == 0x83e0);
    free(p);
    n = load("ctr.png", &p);
    assert(png_read_layers(p, n, &i, inflate_page, work, out) && out[i.w*i.h] == 0x83e0);
    assert(png_read_trail(p, n, &i, inflate_page, work, trail, sizeof(trail)) == 10);
    assert(!memcmp(trail, "fake trail", 10));
    free(work); free(raw); free(out); free(p);
}
#include "flip.h"
#include "qr_read.h"
static void qr(void) {
    uint8_t *gray;
    size_t n = load("ctr.gray", &gray);
    assert(n==400*240);
    void *room=malloc(qr_read_room(400,240));
    qr_code_t result;
    assert(qr_read(room,gray,400,240,&result,NULL)==QR_READ);
    assert(!strcmp(result.text,"paper windmill"));
    free(room); free(gray);
}
static bool fetch(void *ctx, uint32_t at, void *out, uint32_t n) {
    memcpy(out,(uint8_t*)ctx+at,n); return true;
}
static void flip(void) {
    uint8_t *p;
    size_t n=load("ctr.gif",&p);
    flip_t *b=calloc(1,sizeof(*b));
    size_t pool=512*1024;
    void *mem=malloc(flip_bytes(pool)), *work=malloc(FLIP_FRAMES_WORK);
    flip_init(b,mem,pool,0);
    assert(flip_load(b,n,fetch,p,false,NULL)==FLIP_OK);
    assert(flip_count(b)==4 && b->head->speed==120);
    flip_bits_t first;
    flip_read(b,0,&first);
    assert(first.layer[0][0][0]==1 && first.layer[1][0][0]==3);
    assert(flip_load_frames(b,p,n,work,false,NULL) && flip_count(b)==4);
    free(p); free(b); free(mem); free(work);
}
#include "studio/tape_list.h"
#include "studio/desk_core.h"
static bool put(void *to, const void *b, size_t n) { return fwrite(b,1,n,to)==n; }
static void lists(int prepare) {
    assert(notes_open("./"));
    note_t note = {.file="2026-12/1225-0900.txt", .kind=NOTE_STICKY, .pin=PIN_SONG, .at=555,
                   .song="Music/1.wav", .title="Snow", .artist="Sky", .len=230};
    if (prepare) {
        FILE *f=fopen("Drawer/2026-12/1225-0900.txt","wb");
        assert(f && put(f,"abc",3)); fclose(f);
        assert(notes_put(&note));
    } else {
        note_t n;
        assert(notes_info(note.file,&n) && n.pin==PIN_SONG && n.at==556 && n.kind==NOTE_STICKY && n.len==230);
    }
    notes_close();
    for (int i=0;i<2;i++) {
        char data[2048]={0};
        const char *name=i?"Days.txt":"Todo.txt";
        lines_t lines;
        FILE *f=fopen(name,prepare?"wb":"rb");
        assert(f);
        size_t n=prepare?0:fread(data,1,2047,f);
        lines_open(&lines,data,sizeof data,n,i,desk_day(2026,12,25));
        if(prepare){
            assert(lines_add(&lines,"Snow",desk_day(2026,12,27),i));
            assert(put(f,data,lines.len));
        }else{
            line_entry_t e;
            assert(lines_get(&lines,0,&e) && e.day==desk_day(2026,12,27) && (i?e.yearly:e.done));
        }
        fclose(f);
    }
    tape_t t={0};
    if(prepare) {
        const char text[]="#EXTM3U\n#PLAYLIST:Snow\n#DSI-TAPE:kind=C90,side=B,color=2,date=Dec\n#EXTINF:10,Sun\n/1.mp3\n#DSI-SIDE:B\n/2.mp3\n";
        assert(tape_read(&t,text,sizeof(text)-1,NULL));
        FILE *f=fopen("sample.m3u8","wb");
        assert(f && tape_write(&t,put,f)); fclose(f);
    } else {
        uint8_t *p;
        size_t n=load("sample.m3u8",&p);
        assert(tape_read(&t,(char*)p,n,NULL) && t.count==2 && t.split==1 && t.kind==TAPE_C90 && t.song[0].sec==11);
        free(p);
    }
    tape_free(&t);
}
int main(int argc, char **argv) {
    (void)argv;
    lists(argc>1);
    if(argc>1)return 0;
    qr();
    flip();
    page();
    uint8_t *b, *raw;
    size_t n = load("ctr.wav",&b);
    wav_t w;
    assert(wav_read(b, 512, n, &w) && w.rate == 32728 && w.frames == 17678);
    assert(load("ctr.raw", &raw) == 2*w.frames);
    for (unsigned i=0; i<w.frames; i+=505) {
        int16_t block[505];
        assert(ima_decode(b+w.start+i/505*256, 256, block)==505);
        assert(!memcmp(raw+2*i,block,2*(w.frames-i < 505 ? w.frames-i : 505)));
    }
    free(b); free(raw);
    puts("DSi readers passed");
}
