// SPDX-License-Identifier: MIT
/* Films through the chip of the New consoles. How it behaves was learned from 3dbrew, from watching what players do that have shown
 * films on real consoles, and from the decoder whose numbers it returns (docs/VIDEO.md); no emulator has this chip.
 *   - It may write a picture while it is given a packet, or when it is asked to render. So it knows the output before each packet.
 *   - Its answers do not tell whether it has written one. Marks in the four corners do: they are gone then.
 *   - A packet can bring out none, one or several pictures. None is no error.
 *   - It takes one picture at once at most, or half of one, and says how much of the packet is left. */
#include <3ds.h>
#include <string.h>
#include "hw.h"

extern bool mvdstdIsLost(void);
extern Result mvdstdRenderRest(void);

/* Pictures that are on their way at most, milliseconds until a chip that says it is busy is left alone, and how often it may leave
 * the same packet as it is */
enum { LIMIT=1<<20, HELD=64, BUSY_MS=50, SECOND=1000000, IDLE=8 };
typedef struct { unsigned w,h,refs,held,x,y; bool full, bt709; } Shape;

static u8 *input;                       /* a packet; behind LIMIT + 128 the parameter sets of the film */
static u8 *output;
static size_t params;
static unsigned prefix, level;
static Shape shape;
static MVDSTD_Config config;
static unsigned from, till, idle;       /* what the chip has not taken yet of the packet, and how often it has taken nothing */
static bool told;                       /* the marks stand, and it knows the output */
static bool first, twice;               /* no picture has gone in since the chip was opened; it may ask for this one again */
static bool seen;                       /* a picture lies in the output and has not been handed out */
static bool ask, ended;                 /* it is asked for pictures until it has none; and for those that it keeps back, too */
static int enough;                      /* so many marks go when a picture is whole */
static int64_t stamps[HELD];            /* times of the pictures on their way, the earliest first */
static unsigned held;
static unsigned fed;                    /* packets since the last picture, and the time of the first of them */
static int64_t since;
static int leave_out;
static const char *step;                /* what went wrong last, and whether for good */
static Result why;
static bool failed;
static char said[96];

/* One place for all of its pauses, so that tools/waits finds it. */
static __attribute__((noinline)) void ftv_nap(void) { svcSleepThread(1000000); }

static int fail(const char *at, Result rc) { step=at; why=rc; failed=true; return FTV_FAILED; }
int32_t ftv_mvd_why(const char **at) { *at=step?step:"-"; return why; }
const char *ftv_mvd_said(void) { return said; }
static void note(char what, Result rc) {
    size_t n=strlen(said);
    if (n+5>sizeof said) return;
    if (n) said[n++]=' ';
    said[n++]=what;
    said[n++]=R_FAILED(rc)?'x':'0'+rc%8;
    if (seen) said[n++]='*';
    said[n]=0;
}

/* ------------------------------------------------ what the film says about itself */
typedef struct { const u8 *p; unsigned n, at, zeros; int left; unsigned byte; bool end; } Bits;
static unsigned bit(Bits *b) {
    if (!b->left) {
        /* 00 00 03 stands for 00 00 */
        if (b->zeros==2 && b->at<b->n && b->p[b->at]==3) { b->at++; b->zeros=0; }
        if (b->at>=b->n) { b->end=true; return 0; }
        b->byte=b->p[b->at++];
        b->zeros=b->byte?0:b->zeros+1;
        b->left=8;
    }
    return b->byte>>--b->left&1;
}
static unsigned bits(Bits *b, int n) { unsigned v=0; while (n--) v=v<<1|bit(b); return v; }
static unsigned ue(Bits *b) {
    int n=0;
    while (n<32 && !b->end && !bit(b)) n++;
    return n>=32 || b->end ? 0 : (1u<<n)-1+bits(b,n);
}
static int se(Bits *b) { unsigned v=ue(b); return v&1 ? (int)(v/2+1) : -(int)(v/2); }
static void hrd(Bits *b) {
    unsigned n=ue(b)+1;
    bits(b,8);
    while (n-- && !b->end) { ue(b); ue(b); bit(b); }
    bits(b,20);
}
/* By the numbers of the service: the level as it stands in the film, and how many blocks of 16 x 16 it keeps */
static const struct { u8 name; unsigned blocks; } LEVELS[]={
    {10,396},{9,396},{11,900},{12,2376},{13,2376},{20,2376},{21,4752},{22,8100},{30,8100},{31,18000},{32,20480},
    {40,32768},{41,32768},{42,34816},{50,110400},{51,184320},{52,184320}
};
enum { LEVEL_COUNT=sizeof LEVELS/sizeof *LEVELS };
static unsigned level_of(const u8 *p) {         /* profile, constraints, level */
    unsigned i=0;
    if (p[2]==11 && p[1]&16 && p[0]<100) return MVD_H264_LEVEL_1_0B;
    while (i<LEVEL_COUNT && LEVELS[i].name!=p[2]) i++;
    return i;
}
static unsigned keeps(unsigned i, const Shape *s) {
    unsigned n=LEVELS[i].blocks/(s->w*s->h/256);
    return n<16?n:16;
}
/* A parameter set of a sequence. False: broken, or nothing for this chip */
static bool sequence(const u8 *p, unsigned n, Shape *s) {
    if (n<5 || (*p&31)!=7) return false;
    Bits b={.p=p+4,.n=n-4};
    unsigned i=level_of(p+1), profile=p[1];
    if (i==LEVEL_COUNT) return false;
    ue(&b);
    if (profile>=100) {
        if (ue(&b)!=1 || ue(&b) || ue(&b)) return false;       /* 4:2:0 with eight bits */
        bit(&b);
        if (bit(&b)) for (int l=0;l<8;l++) if (bit(&b))
            for (int j=0,last=8,next=8;j<(l<6?16:64);j++) {
                if (next) next=(last+se(&b))&255;
                if (next) last=next;
            }
    }
    ue(&b);
    unsigned order=ue(&b);
    if (order==0) ue(&b);
    else if (order==1) {
        bit(&b); se(&b); se(&b);
        for (unsigned k=ue(&b);k && !b.end;k--) se(&b);
    }
    s->refs=ue(&b);
    bit(&b);
    unsigned w=ue(&b), h=ue(&b);
    if (w>=1024 || h>=1024) return false;
    bool frames=bit(&b);
    if (!frames) bit(&b);
    bit(&b);
    s->w=(w+1)*16;
    s->h=(h+1)*16*(2-frames);
    s->x=s->y=0;
    if (bit(&b)) { s->x=ue(&b); ue(&b); s->y=ue(&b); ue(&b); }
    if (b.end) return false;
    s->held=keeps(i,s);
    s->full=s->bt709=false;
    if (bit(&b)) {
        if (bit(&b) && bits(&b,8)==255) bits(&b,32);
        if (bit(&b)) bit(&b);
        if (bit(&b)) { bits(&b,3); s->full=bit(&b); if (bit(&b)) s->bt709=(bits(&b,24)&255)==1; }
        if (bit(&b)) { ue(&b); ue(&b); }
        if (bit(&b)) { bits(&b,32); bits(&b,32); bit(&b); }
        bool nal=bit(&b);
        if (nal) hrd(&b);
        bool vcl=bit(&b);
        if (vcl) hrd(&b);
        if (nal || vcl) bit(&b);
        bit(&b);
        if (bit(&b)) {
            bit(&b); ue(&b); ue(&b); ue(&b); ue(&b); ue(&b);
            unsigned most=ue(&b);
            if (!b.end && most<=16) s->held=most;
        }
    }
    if (s->held<s->refs) s->held=s->refs;
    return s->refs<=16;
}

/* ------------------------------------------------ marks */
/* Two points each, in colours that no film has beside each other: their colour is stored for 2 x 2 points at once. */
static const u32 MARKS[4]={0xf81f07e0,0x07e0f81f,0xffe0001f,0x001fffe0};
static u32 *corner(int i) {
    size_t row=config.outwidth*2, y=i&2?config.outheight-1:0;
    return (u32 *)(void *)(output+y*row+(i&1?row-4:0));
}
static bool mark(void) {
    unsigned row=config.outwidth*2;
    /* what this processor still has of the picture before must not be written over the next one */
    for (int i=0;i<4;i++) *corner(i)=MARKS[i];
    return !GSPGPU_FlushDataCache(output,row) && !GSPGPU_FlushDataCache(output+row*(config.outheight-1),row);
}
static int gone(void) {
    unsigned row=config.outwidth*2;
    GSPGPU_InvalidateDataCache(output,row);
    GSPGPU_InvalidateDataCache(output+row*(config.outheight-1),row);
    int n=0;
    for (int i=0;i<4;i++) n+=*corner(i)!=MARKS[i];
    return n;
}
/* A picture has begun to come although the chip does not say that it is busy: give it a moment. */
static bool whole(int n) {
    for (int i=0;n && n<enough;i++) {
        if (i==10) { enough=n; break; }         /* there is a corner that it does not write */
        ftv_nap();
        n=gone();
    }
    return n;
}

/* ------------------------------------------------ the chip */
/* An error of the system and not of the chip: the session with it is over. A broken packet has another number. */
static bool over(Result rc) { return R_FAILED(rc) && R_MODULE(rc)!=RM_MVD; }

/* Where the next picture belongs. It is told at each packet, and when a picture has come: not between two halves of one. */
static int tell(void) {
    if (told) return 0;
    if (!mark()) return fail("mark",-1);
    u64 end=svcGetSystemTick()+(u64)BUSY_MS*(SYSCLOCK_ARM11/1000);
    for (;;) {
        Result rc=MVDSTD_SetConfig(&config);
        if (rc==MVD_STATUS_OK) break;
        if (rc!=MVD_STATUS_BUSY || svcGetSystemTick()>=end) return fail("config",rc);
        ftv_nap();
    }
    told=true;
    return 0;
}
/* Gives the chip what is left of the packet, as much as it takes until it has a picture. */
static int feed(void) {
    while (from<till) {
        if (tell()) return FTV_FAILED;
        MVDSTD_ProcessNALUnitOut out={0};
        unsigned n=till-from;
        Result rc=mvdstdProcessVideoFrame(input+from,n,0,&out);
        if (over(rc)) return fail("packet",rc);
        ask=true;
        seen=whole(gone());
        note('p',rc);
        if (R_FAILED(rc)) {
            step="packet"; why=rc;
            from=till;
            return FTV_BROKEN;
        }
        /* what is left begins like a part; any other number means nothing */
        unsigned left=out.remaining_size<=n?out.remaining_size:0;
        const u8 *b=input+till-left;
        bool rest=left && !b[0] && !b[1] && (b[2]==1 || (!b[2] && b[3]==1));
        /* It has only made itself ready for the first picture, and does not say how much of it it wants again. */
        bool again=!rest && twice && !seen && (rc==MVD_STATUS_PARAMSET || rc==MVD_STATUS_INCOMPLETEPROCESSING);
        twice=false;
        if (rest && left<n) { from=till-left; idle=0; }
        else if ((!rest && !again) || ++idle>IDLE) from=till;
        if (seen || (rc!=MVD_STATUS_INCOMPLETEPROCESSING && rc!=MVD_STATUS_PARAMSET)) break;
    }
    return 0;
}
static int render(void) {
    if (tell()) return FTV_FAILED;
    u64 end=svcGetSystemTick()+(u64)BUSY_MS*(SYSCLOCK_ARM11/1000);
    for (;;) {
        Result rc=ended ? mvdstdRenderRest() : mvdstdRenderVideoFrame(NULL,false);
        if (over(rc)) return fail("render",rc);
        seen=whole(gone());
        note('r',rc);
        if (rc!=MVD_STATUS_OK && rc!=MVD_STATUS_BUSY) { step="render"; why=rc; }
        /* It says "busy" with each picture, and "OK" when it has none. */
        if (seen) return 0;
        if (rc!=MVD_STATUS_BUSY || svcGetSystemTick()>=end) { ask=false; return 0; }
        ftv_nap();
        /* it may have come meanwhile, and the next one would be written over it */
        seen=whole(gone());
        if (seen) return 0;
    }
}
static void begin(void) {
    from=till=idle=held=fed=0;
    seen=twice=ask=ended=told=false;
}
static int start(void) {
    MVDSTD_CalculateWorkBufSizeConfig size={0};
    size.width=shape.w;
    size.height=shape.h;
    size.level.enable=1;
    /* as the browser asks: with a sixth more than the pictures need */
    size.level.flag=MVD_CALC_WITH_LEVEL_FLAG_ENABLE_CALC|MVD_CALC_WITH_LEVEL_FLAG_ENABLE_EXTRA_OP|MVD_CALC_WITH_LEVEL_FLAG_UNK;
    u32 bytes=0;
    Result rc=0;
    /* a film may say less than it needs */
    for (unsigned i=level;i<LEVEL_COUNT && !bytes;i++) {
        if (keeps(i,&shape)<shape.held) continue;
        size.level.level=i;
        rc=mvdstdCalculateBufferSize(&size,&bytes);
        if (R_FAILED(rc)) return fail("size",rc);
    }
    if (!bytes || bytes>16*LIMIT) return fail("size",bytes);
    rc=mvdstdInit(MVDMODE_VIDEOPROCESSING,MVD_INPUT_H264,MVD_OUTPUT_BGR565,bytes,NULL);
    if (rc) return fail("open",rc);
    mvdstdGenerateDefaultConfig(&config,shape.w,shape.h,shape.w,shape.h,NULL,(u32 *)(void *)output,NULL);
    /* the values of its decoder: 1 all 256 steps; 1 the colours of BT.601, 2 those of BT.709 */
    config.unk_x08=shape.full;
    config.unk_x6c[0]=shape.bt709?2:1;
    begin();
    first=true;
    /* the parameter sets, one after the other */
    for (const u8 *p=input+LIMIT+128,*end=p+params;p<end;) {
        unsigned n=p[0]<<8|p[1];
        input[0]=input[1]=0;
        input[2]=1;
        memcpy(input+3,p+2,n);
        p+=2+n;
        if (GSPGPU_FlushDataCache(input,n+3)) rc=-1;
        else rc=mvdstdProcessVideoFrame(input,n+3,0,NULL);
        if (!MVD_CHECKNALUPROC_SUCCESS(rc)) { mvdstdExit(); config.outwidth=0; return fail("sets",rc); }
    }
    return 0;
}

void ftv_mvd_close(void) {
    if (!input) return;
    if (config.outwidth) mvdstdExit();
    config.outwidth=0;
    if (!mvdstdIsLost()) linearFree(input);
    input=output=NULL;
}
bool ftv_mvd_lost(void) { return mvdstdIsLost(); }

int ftv_mvd_open(int w, int h, const u8 *p, size_t len, void *to, size_t cap) {
    failed=false; step=NULL; why=0;
    if (input || !p || len<7 || len>65536 || *p!=1 || !to || (uintptr_t)to&127) return fail("film",-1);
    prefix=(p[4]&3)+1;
    level=level_of(p+1);
    if (level==LEVEL_COUNT) return fail("level",p[3]);
    input=linearMemAlign(LIMIT+128+len,128);
    if (!input) return fail("memory",-1);
    output=to;
    config.outwidth=0;
    leave_out=0;
    enough=4;
    *said=0;
    /* both lists of sets, one behind the other */
    const u8 *end=p+len;
    u8 *keep=input+LIMIT+128;
    bool good=false;
    p+=5;
    for (int list=0;list<2 && p<end;list++) {
        unsigned n=*p++&(list?255:31);
        if (!n) break;
        for (good=list;n;n--) {
            unsigned size=end-p<3?0:p[0]<<8|p[1];
            Shape s;
            if (!size || size>(size_t)(end-p-2) || (list && (p[2]&31)!=8)) { good=false; list=2; break; }
            if (!list) {
                /* only the pictures that the container told of, from their first corner on */
                if (!sequence(p+2,size,&s) || s.x || s.y || (int)s.w!=((w+15)&~15) || (int)s.h!=((h+15)&~15)) {
                    ftv_mvd_close();
                    return fail("shape",p[3]);
                }
                shape=s;
            }
            memcpy(keep,p,size+2);
            keep+=size+2;
            p+=size+2;
        }
    }
    params=keep-(input+LIMIT+128);
    int rc=!good ? fail("sets",-1) : shape.w<48 || shape.h<48 || shape.w>1024 || cap<shape.w*shape.h*2 ? fail("shape",-1) : start();
    if (rc) ftv_mvd_close();
    return rc;
}

/* Another place in the film. What the chip still keeps of the old one would come out before the new pictures, and nobody could
 * tell them apart: it begins anew then. */
void ftv_mvd_flush(void) {
    if (!input || failed) return;
    if (!held && !ended) { begin(); return; }
    mvdstdExit();
    config.outwidth=0;
    start();
}
void ftv_mvd_skip(int how) { leave_out=how; }

int ftv_mvd_send(const u8 *p,size_t len,int64_t pts) {
    if (!input || failed) return FTV_FAILED;
    if (seen || from<till) return FTV_BROKEN;
    if (!len || !p) {                       /* the end: whatever it keeps back still comes, and it begins anew after that */
        ask=ended=true;
        return 0;
    }
    if (ended) return FTV_BROKEN;
    unsigned n=0;
    bool slice=false, needed=false;
    while (len) {
        unsigned size=0;
        if (len<prefix) return FTV_BROKEN;
        for (unsigned i=0;i<prefix;i++) size=size<<8|*p++;
        len-=prefix;
        if (!size || size>len || size>LIMIT || n+3+size>LIMIT) return FTV_BROKEN;
        unsigned kind=*p&31;
        slice|=kind>=1 && kind<=5;
        needed|=*p&0x60;
        Shape s;
        if (kind==7 && (!sequence(p,size,&s) || s.w!=shape.w || s.h!=shape.h)) return fail("another shape",*p);
        input[n]=input[n+1]=0;
        input[n+2]=1;
        memcpy(input+n+3,p,size);
        n+=3+size;
        p+=size;
        len-=size;
    }
    if (leave_out && slice && !needed) return 0;
    if (GSPGPU_FlushDataCache(input,n)) return fail("flush",-1);
    if (slice) {
        if (!fed++) since=pts;
        /* a second of film without a picture, and more of them than any film keeps back */
        if (held==HELD || (fed>18 && pts-since>=SECOND)) return fail(step?step:"no picture",why);
        unsigned i=held++;
        while (i && stamps[i-1]>pts) { stamps[i]=stamps[i-1]; i--; }
        stamps[i]=pts;
    }
    twice=first && slice;
    if (slice) first=false;
    from=idle=0;
    till=n;
    told=false;
    int rc=feed();
    if (rc==FTV_BROKEN && slice) {          /* nothing will come of this one, what has come is an earlier one */
        unsigned i=0;
        while (i<held && stamps[i]!=pts) i++;
        if (i<held) memmove(stamps+i,stamps+i+1,(--held-i)*sizeof *stamps);
    }
    return rc==FTV_BROKEN && seen ? 0 : rc;
}

int ftv_mvd_next(int64_t *pts) {
    if (!input || failed) return FTV_FAILED;
    unsigned spare=0;
    for (;;) {
        if (!seen && ask && render()) return FTV_FAILED;
        if (seen) {
            seen=told=false;
            if (!held) {                    /* one too many: it belongs to no time */
                if (++spare>HELD) return fail("no end",0);
                continue;
            }
            /* Pictures come out in the order in which they are seen, so it is the earliest one on its way. Were one of
             * them lost inside the chip, all later ones would be late: more than the film keeps back cannot be on its way. */
            while (held>shape.held+2) memmove(stamps,stamps+1,--held*sizeof *stamps);
            *pts=stamps[0];
            memmove(stamps,stamps+1,--held*sizeof *stamps);
            fed=0;
            step=NULL;
            if (GSPGPU_InvalidateDataCache(output,shape.w*shape.h*2)) return fail("picture",-1);
            return 1;
        }
        if (from>=till) return 0;
        if (feed()==FTV_FAILED) return FTV_FAILED;
    }
}
