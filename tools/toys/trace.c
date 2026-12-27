// SPDX-License-Identifier: MIT
#include <stdio.h>
#include "phys.h"
#include "phys_camera.h"
#include "phys_capsule.h"
#include "phys_cd.h"
#include "phys_floppy.h"
#include "phys_globe.h"
#include "phys_lie.h"
#include "phys_musicbox.h"
#include "phys_pinwheel.h"
#include "phys_rings.h"
#include "phys_spring.h"

static uint32_t sum, block[5];
static void mix(int v) { sum = 16777619u * sum ^ (unsigned)v; }
static void keep(int k) {
    block[k] = 16777619u * block[k] ^ sum;
    sum = 0;
}
int main(void) {
    spring_t s = {0}; tank_t r = {0}; cord_t c = {0}; caps_t p = {0}; globe_t g = {0};
    int32_t a[3] = {4000,2000,0}, b[3] = {4000,-2000,0};
    int32_t m[3][4] = {{4096},{0,4096},{0,0,4096}}, half[3]={4000,2000,500};
    loose_t l={0}; sw_t sw={0}; lid_t lid={0}; cover_t cover={0}; roll_t roll={0};
    top_t top={0}; film_t film={0}; slide_t slide={0}; wheel_t w={0}; mb_move_t mb={0}; mb_tune_t t;
    spring_reset(&s,0); tank_reset(&r,123); cord_reset(&c,a,b); caps_reset(&p,3,5,2); globe_reset(&g); mb_clear(&t,48);
    const float dt = 1.f/240;
    for(int i=0;i<10000;i++) {
        int n=i%500, d=(i/500)%2?-1:1;
        if(!n) spring_go(&s,d,FX(4.5),1);
        spring_step(&s,0,FX(-490));
        int32_t hand[2]={n<45?65536:0,n>=60&&n<110?65536:0};
        tank_step(&r,(fx[]){d*FX(60),FX(-980),0},0,0,hand);
        cap_hit_t h={0};
        caps_step(&p,(int32_t[]){n<80?d*100:0,-280,0},n<100?100:0,&h);
        a[2]=n<100?d*n*6:0;
        cord_step(&c,a,b,m,half);
        globe_step(&g,(float[]){0,-1,0},(float[]){0,0,0},n<30?7:0,0);
        loose_step(&l,(float[]){d*60,-980,0},(float[]){1,1,1},.3f,dt);
        sw_step(&sw,2,n<90?110:0,dt);
        lid.held=cover.held=roll.held=n<100;
        lid.hand=cover.hand=roll.hand=d>0?135:0;
        lid_step(&lid,dt); cover_step(&cover,dt); roll_step(&roll,dt);
        if(!n) top_push(&top,d*36);
        top_step(&top,false,0,dt);
        film_step(&film,n<20,d*.08f,dt); slide.held=n<70; slide.hand=1; slide_step(&slide,0,dt);
        wheel_step(&w,n<120?2:0,0,0,dt);
        mb_hit_t hit[4]; mb_step(&mb,&t,d*9,hit,4,dt);
        for(int j=0;j<BARS;j++){mix(s.b[j].x);mix(s.b[j].y);mix(s.b[j].a);mix(s.b[j].vx);mix(s.b[j].vy);mix(s.b[j].w);}
        mix(s.landed);mix(s.hits);keep(0);
        for(int j=0;j<RINGS_N;j++)for(int k=0;k<3;k++){mix(r.ring[j].p[k]);mix(r.ring[j].v[k]);mix(r.ring[j].n[k]);mix(r.ring[j].w[k]);}
        for(int j=0;j<NODES;j++)for(int k=0;k<NODES;k++)mix(r.flow[j][k]);
        for(int j=0;j<RINGS_N;j++){mix(r.ring[j].peg);mix(r.ring[j].rest);mix(r.ring[j].side);}
        for(int j=0;j<2;j++){mix(r.pump[j].x);mix(r.pump[j].v);mix(r.pump[j].jet);}
        mix(r.hits);mix(r.awake);keep(1);
        for(int j=0;j<CAPS;j++){for(int k=0;k<3;k++){mix(p.p[j][k]);mix(p.v[j][k]);mix(p.w[j][k]);}for(int k=0;k<9;k++)mix(p.r[j][k]);mix(p.is[j]);}
        keep(2);
        for(int j=0;j<CORD;j++)for(int k=0;k<3;k++){mix(c.p[j][k]);mix(c.q[j][k]);}
        keep(3);
        for(int j=0;j<SNOW_N;j++)for(int k=0;k<3;k++){mix(g.p[j][k]);mix(g.eddy[j][k]);}
        keep(4);
        if(i%10!=9) continue;
        fwrite(block,sizeof block,1,stdout);
        float f[]={l.p[0],sw.x,sw.v,lid.a,lid.w,cover.a,cover.w,roll.a,roll.w,top.a,top.w,film.a,slide.x,w.a,w.w,mb.at,mb.speed,
            l.p[1],l.p[2],l.v[0],l.v[1],l.v[2],film.w,slide.v,top.nut,top.nut_at,top.lean_at,top.x,top.y,mb.crank,mb.crank_w,mb.lash,mb.spring,mb.fan,mb.drive,g.swirl,g.current,g.bubble[0],g.bubble[1],g.bubble[2]};
        fwrite(f,sizeof(f),1,stdout);
    }
}
