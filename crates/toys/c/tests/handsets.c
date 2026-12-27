// SPDX-License-Identifier: MIT
// Portable parts of tests/toys/phone.c and lie.c. Hinge tests are in phones.rs.
#include "../bridge.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>
static uint32_t seed=9;
static uint32_t pick(unsigned n)
{
    seed=1664525*seed+1013904223;
    return (seed>>8)%n;
}
static int measure(void *font, const char *s, size_t n, int size, int x, int y, int room, uint16_t ink, uint16_t *px)
{
    (void)font; (void)s; (void)x; (void)y; (void)room; (void)ink; (void)px;
    return (int)n*size/2;
}
static uint16_t pixels[256*162];
static uint8_t wall[16896], art[70789];
static void read_art(const char *path, void *buf, size_t n)
{
    FILE *f=fopen(path,"rb");
    assert(f && fread(buf,1,n,f)==n && fgetc(f)==EOF);
    fclose(f);
}
static void child(int lie)
{
    uint8_t state[STORAGE], save[POCKET_SAVE];
    input_t in={.year=2026,.month=12,.day=25,.open=1,.key=-1,.antenna=-1};
    view_t v;
    memset(save,255,sizeof save);
    memcpy(save,lie ? "PCKT" : "FLP1",4);
    int n=lie ? POCKET_SAVE : FOLD_SAVE;
    assert(ft_phone_load(state,lie,save,n,0));
    for (int i=0;i<120000;i++) {
        if (!pick(100)) in.open=!in.open;
        if (!pick(50)) in.lying=!in.lying;
        if (!pick(8)) in.key=(int)pick(27)-2;
        else in.key=-1;
        in.command=!pick(400) ? 7 : !pick(200) ? 1 : 0;
        in.english=pick(2);
        in.second=i/60%60;
        ft_phone_frame(state,lie,&in,&v);
        assert(v.screen>=0 && v.screen<(lie ? PS_SCREENS : MAKE+1));
        assert(memchr(v.number,0,sizeof v.number));
        assert(memchr(v.memo,0,sizeof v.memo));
        assert(v.money<=POCKET_CAP);
        if (i%32==0) ft_phone_lcd(state,lie,&in,pixels,lie?art:wall,NULL,measure,NULL,0);
        assert(ft_phone_save(state,lie,save)==n);
        if (!lie) {
            assert(save[9]<=NOTES);
            assert(save[62]==0);
            assert(v.charm<CHARMS && v.tone<TONES);
        }
    }
}
int main(void)
{
    read_art("c/wall.bin",wall,sizeof wall);
    read_art("c/pocket/gen/art.bin",art,sizeof art);
    child(0);
    child(1);
    puts("Handsets PASS (120000 frames each)");
}
