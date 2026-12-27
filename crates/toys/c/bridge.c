// SPDX-License-Identifier: MIT
#include "bridge.h"
#include <string.h>

int ft_phone_flight(const void *state, int beat, small_piece_t *out)
{
    _Static_assert(sizeof(small_piece_t) == 6, "Rust ABI");
    plane_t g;
    memcpy(&g, (const uint8_t *)state + offsetof(pocket_t, plane), sizeof g);
    return small_flight(&g, beat, out);
}

int ft_phone_load(void *state, int lie, const uint8_t *data, int n, int english)
{
    if (lie) {
        pocket_t p;
        if (!data) pocket_new(&p);
        else if (n!=POCKET_SAVE || !pocket_load(&p,data,n)) return 0;
        memcpy(state,&p,sizeof p);
    } else {
        fold_t f={0};
        if (data) {
            if (n!=FOLD_SAVE || memcmp(data,"FLP1",4)) return 0;
            memcpy(&f.phone_keep,data+4,sizeof f.phone_keep);
        }
        ft_fold_init(&f,english);
        memcpy(state,&f,sizeof f);
    }
    return 1;
}
int ft_phone_save(const void *state, int lie, uint8_t *data)
{
    if (lie) {
        pocket_t p;
        memcpy(&p,state,sizeof p);
        // the drawer ends a flight as its own key does: the roofs behind it count
        p.open=true;
        if (p.screen==PS_PLAY) pocket_key(&p,PK_END,true);
        return pocket_save(&p,data);
    }
    fold_t f;
    memcpy(&f,state,sizeof f);
    memcpy(data,"FLP1",4);
    memcpy(data+4,&f.phone_keep,sizeof f.phone_keep);
    return FOLD_SAVE;
}
void ft_phone_frame(void *state, int lie, const input_t *in, view_t *v)
{
    memset(v,0,sizeof *v);
    if (!lie) {
        fold_t f;
        memcpy(&f,state,sizeof f);
        ft_fold_tick(&f,in,v);
        memcpy(state,&f,sizeof f);
        return;
    }
    pocket_t p;
    memcpy(&p,state,sizeof p);
    pocket_clock(&p,in->year,in->month,in->day,in->week,in->hour,in->minute);
    pocket_song(&p,in->valid?in->title:NULL,in->valid?in->artist:NULL,in->playing);
    if (in->command==7 && p.screen==PS_PLAY && p.plane.state==PLANE_FLIES) p.paused=true;
    if (in->command==2 || in->command==3) pocket_switch(&p,in->command==2);
    if (in->command==8) p.titled=p.clock;       // the light comes for somebody who wants to read
    if (in->open>=0 && in->lying>=0) pocket_body(&p,in->open,in->lying);
    static const int key[]={PK_1,PK_2,PK_3,PK_4,PK_5,PK_6,PK_7,PK_8,PK_9,PK_STAR,PK_0,PK_HASH,
                            PK_CALL,PK_SOFT,PK_END,PK_MENU,PK_SOFT,PK_UP,PK_OK,-1,-1,PK_LEFT,PK_RIGHT,PK_UP,PK_DOWN};
    if (in->key>=0 && in->key<25 && !(in->key==13 && p.screen==PS_IDLE)) {
        pocket_key(&p,key[in->key],true);
        pocket_key(&p,key[in->key],false);
    }
    for (int i=0;i<4;i++) pocket_step(&p);
    v->screen=p.screen;
    v->pose=p.pose;
    v->cues=(int32_t)pocket_sounds(&p);
    v->ask=pocket_ask(&p);
    v->money=pocket_won(p.money);
    v->top=p.top;
    v->score=p.plane.passed;
    v->dirty=p.fresh;
    v->selection=p.at;
    v->plane=p.plane.state;
    v->best=pocket_best(&p,p.song);
    v->kb=p.kb;
    v->packets=p.packets;
    v->session=pocket_won(p.session);
    v->escape=p.escape;
    v->message=p.message;
    v->paused=p.paused;
    v->owned=p.owned;
    v->off=p.off;
    v->lamp=p.open;
    v->tone=p.tone;
    v->idle=!p.open || (p.screen==PS_IDLE && !p.message_time && !p.playing && !p.has_song);
    memcpy(v->number,p.number,sizeof p.number);
    v->changed=p.changed;
    p.changed=false;
    memcpy(state,&p,sizeof p);
}
