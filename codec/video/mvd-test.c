// SPDX-License-Identifier: MIT
/* mvd.c and libctru's calls with a stand-in for the service `mvd:STD`, which behaves as the decoder does whose numbers it returns
 * (docs/VIDEO.md), and in other ways, and worse.
 *     mvd-test film.fv [pictures that are kept back] [709] [full]      (film.fv: crates/video/examples/packets.rs)
 * The stand-in decodes nothing. Its pictures say which packet they belong to. It has its own view of the memory, as the chip has:
 * what the player forgets to flush it does not see, and the other way round. The clock only runs when somebody sleeps or asks. */
#include <3ds.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <unistd.h>
#include "hw.h"

#define CHECK(x) do { if (!(x)) { fprintf(stderr,"%s: line %d: %s\n",mode.name,__LINE__,#x); exit(1); } } while (0)

static struct Mode {
    const char *name;
    int depth;              /* pictures that it keeps back at most */
    bool early;             /* a picture comes while it takes a packet, not when it is asked */
    int busy;               /* so many times BUSY before a picture */
    bool done;              /* OK with a picture, not BUSY */
    bool ready, twice;      /* it takes the first picture at once, without a word about the parameter sets; it wants it again */
    bool silent;            /* it wants the first picture again, and does not say how much of it */
    bool part;              /* it takes one part of a packet at once and says what is left */
    bool fields;            /* it takes half a picture at once */
    bool keeps;             /* what it has kept back does not come out at the end */
    bool corners;           /* it writes only what is seen, not the border up to 16 */
    int never, dies, bad;   /* from this packet on no picture; an error of the system; one broken packet */
    bool heals;             /* the broken one is found out with the next, and something comes in its place */
    bool stuck;             /* BUSY for ever at the end */
    bool endless;           /* the same picture comes again and again */
    int holds;              /* so many times it is too busy to be told where the next picture belongs */
    int full;               /* so many times there is no room for another session */
    bool absent;
} mode;

/* ---------------------------------------------------------------- memory, seen from both sides */
enum { SPACE=64<<20 };
static u8 *mine, *its, *was;               /* the player's, the chip's, and the player's when it was last flushed or read anew */
static void *blocks[8];                    /* what is lent, the last one at the end */
static size_t used;
static int lent;
static u64 ticks;
void *linearMemAlign(size_t n, size_t align) {
    used=(used+align-1)/align*align;
    CHECK(used+n<=SPACE);
    void *p=mine+used;
    used+=n;
    CHECK(lent<8);
    return blocks[lent++]=p;
}
/* the work memory: something else lay there before */
void *linearAlloc(size_t n) { void *p=linearMemAlign(n,16); memset(p,0xAA,n); memset(was+((u8 *)p-mine),0xAA,n); return p; }
void linearFree(void *p) { CHECK(lent && blocks[--lent]==p); used=(u8 *)p-mine; }
static size_t place(const void *p, size_t n) { size_t at=(const u8 *)p-mine; CHECK(at+n<=SPACE); return at; }
Result GSPGPU_FlushDataCache(const void *p, u32 n) { size_t at=place(p,n)&~31; n=(n+63)&~31; memcpy(its+at,mine+at,n); memcpy(was+at,mine+at,n); ticks+=5000; return 0; }
Result GSPGPU_InvalidateDataCache(const void *p, u32 n) {
    size_t at=place(p,n);
    CHECK(!(at&31) && !(n&31));
    memcpy(mine+at,its+at,n);
    memcpy(was+at,its+at,n);
    ticks+=5000;
    return 0;
}
u32 osConvertVirtToPhys(const void *p) { return p ? 0x20000000+place(p,0) : 0; }
void *osConvertOldLINEARMemToNew(const void *p) { return (void *)p; }

/* ---------------------------------------------------------------- the service */
static u32 cmd[64];
static int sessions, tries, packets;
static bool ready, configured;
static MVDSTD_Config set;
static int64_t newest, now, dpb[32], out[64];      /* the packet that is being given; what it keeps; what is ready to come out */
static int kept, outs, busy;
static int holds;
static bool heads, again, half, shown;             /* what it still has to say; the picture has come already */
static int64_t hurt;                                /* a broken picture that it has not said anything about */
static u32 colours, range;                         /* as the film says */
u32 *getThreadCommandBuffer(void) { return cmd; }
void svcSleepThread(s64 ns) { ticks+=ns*SYSCLOCK_ARM11/1000000000; }
u64 svcGetSystemTick(void) { return ticks+=100; }
void srvSetBlockingPolicy(bool on) { (void)on; }
Result srvIsServiceRegistered(bool *there, const char *name) { CHECK(!strcmp(name,"mvd:STD")); *there=!mode.absent; return 0; }
Result srvGetServiceHandle(Handle *h, const char *name) {
    (void)name;
    CHECK(!sessions && !mode.absent);
    if (tries++<mode.full) return 0xD0401834;
    tries=0;
    sessions=1;
    *h=77;
    return 0;
}
Result svcCloseHandle(Handle h) { CHECK(h==77 && sessions==1); sessions=0; return 0; }

static void show(void) {
    CHECK(configured && outs);
    int64_t pts=out[0];
    memmove(out,out+1,--outs*sizeof *out);
    u8 *to=its+(set.physaddr_outdata0-0x20000000);
    size_t w=set.outwidth, h=set.outheight, wide=mode.corners?w-10:w;
    /* nothing that the player has written may still be on its way to it */
    CHECK(!memcmp(was+(to-its),mine+(to-its),w*h*2));
    for (size_t y=0;y<h;y++) for (size_t x=0;x<wide;x+=(wide/8-1)*4) memcpy(to+(y*w+x)*2,&pts,8);
    for (size_t y=0;y<h;y+=h-1) for (size_t x=0;x+4<=wide;x+=4) memcpy(to+(y*w+x)*2,&pts,8);
}
static void leaves(void) {
    int i=0;
    for (int j=1;j<kept;j++) if (dpb[j]<dpb[i]) i=j;
    /* nobody has fetched them: the oldest is lost */
    if (outs==mode.depth+1) memmove(out,out+1,--outs*sizeof *out);
    out[outs++]=dpb[i];
    dpb[i]=dpb[--kept];
}
static void decoded(int64_t pts, bool key) {
    if (key) while (kept) leaves();
    dpb[kept++]=pts;
    while (kept>mode.depth) leaves();
    if (mode.never && packets>=mode.never) outs=0;
    busy=mode.busy;
    if (mode.early && outs) { show(); shown=true; }
}
static Result process(void) {
    u8 *p=its+(cmd[2]-0x20000000);
    unsigned n=cmd[3], taken=n, slices=0, parts=0, at=0, middle=0;
    CHECK(ready && n>3 && !p[0] && !p[1] && p[2]==1);
    int kind=0;
    /* four bytes that only begin a part when one stands there; the sizes are not told */
    for (unsigned i=0;i+3<n;i++) if (!p[i] && !p[i+1] && p[i+2]==1) {
        int k=p[i+3]&31;
        if (mode.part && parts++) { taken=i; break; }
        if (k==1 || k==5) { kind=k; if (!slices++) at=i; }
    }
    if (mode.fields) for (unsigned i=0,j=0;i+3<n;i++)
        if (!p[i] && !p[i+1] && p[i+2]==1 && ((p[i+3]&31)==1 || (p[i+3]&31)==5) && j++==slices/2) middle=i;
    cmd[2]=cmd[3]=0;
    cmd[4]=n-taken;
    if (!kind) return taken<n ? MVD_STATUS_INCOMPLETEPROCESSING : MVD_STATUS_PARAMSET;
    /* a broken parameter set may look like a slice */
    if (!configured) return 0xE16170C9;
    /* the first slice tells which parameter sets count: it makes itself ready for them, and wants that slice again */
    if (heads) { heads=false; cmd[4]=mode.silent?0:n-at; return MVD_STATUS_INCOMPLETEPROCESSING; }
    if (again) { again=false; return MVD_STATUS_PARAMSET; }
    if (hurt>=0) { decoded(hurt,false); hurt=-1; cmd[4]=n; return MVD_STATUS_FRAMEREADY; }
    if (now==newest) return MVD_STATUS_FRAMEREADY;      /* another slice of the same picture */
    if (middle && slices>1 && !half) { half=true; cmd[4]=n-middle; return MVD_STATUS_FRAMEREADY; }
    half=false;
    newest=now;
    if (++packets==mode.bad) {
        if (!mode.heals) return 0xE16170C9;
        hurt=now;
        return MVD_STATUS_PARAMSET;
    }
    decoded(now,kind==5);
    return taken<n ? MVD_STATUS_INCOMPLETEPROCESSING : MVD_STATUS_FRAMEREADY;
}
/* So many bytes for a film of this size and level (3dbrew, MVDSTD:CalculateWorkBufSize). 0: the level does not allow it */
static u32 work(const MVDSTD_CalculateWorkBufSizeConfig *c) {
    static const u32 most[17]={396,396,900,2376,2376,2376,4752,8100,8100,18000,20480,32768,32768,34816,110400,184320,184320};
    u32 blocks=c->width/16*(c->height/16), refs=most[c->level.level]/blocks;
    if (!refs) return 0;
    refs=(refs<16?refs:16)+1;
    return refs*blocks*384/6*7+0xFC8;
}
Result svcSendSyncRequest(Handle h) {
    CHECK(h==77 && sessions==1);
    ticks+=20000;
    if (mode.dies && packets>=mode.dies) return 0xC920181A;
    Result rc=MVD_STATUS_OK;
    switch (cmd[0]>>16) {
    case 1:
        CHECK(!ready && cmd[2]>4096);
        /* its zeros are not still on their way when the chip begins to write there */
        CHECK(!memcmp(was+(cmd[1]-(u32)(uintptr_t)mine),(void *)(uintptr_t)cmd[1],cmd[2]));
        ready=true;
        configured=half=shown=false;
        kept=outs=0;
        newest=hurt=-1;
        again=mode.twice;
        holds=mode.holds;
        heads=!mode.twice && !mode.ready;
        rc=0;
        break;
    case 2: CHECK(ready); ready=false; rc=0; break;
    case 3: {
        MVDSTD_CalculateWorkBufSizeConfig c;
        memcpy(&c,cmd+1,sizeof c);
        CHECK(c.level.flag==7 && !(c.width&15) && !(c.height&15));
        cmd[2]=work(&c);
        rc=0;
        break;
    }
    case 8: rc=process(); break;
    case 9:
        if (mode.stuck && cmd[1]) { rc=MVD_STATUS_BUSY; break; }
        if (cmd[1] && !mode.keeps) while (kept) leaves();
        if (shown || (outs && busy-->0)) { shown=false; rc=MVD_STATUS_BUSY; break; }
        if (mode.endless && !cmd[1]) outs=1;
        if (outs) { show(); rc=mode.done?MVD_STATUS_OK:MVD_STATUS_BUSY; }
        break;
    case 0x1E:
        memcpy(&set,(void *)(uintptr_t)cmd[5],sizeof set);
        CHECK(cmd[1]==0x11C && set.output_type==MVD_OUTPUT_BGR565 && set.physaddr_outdata0 && set.outwidth==set.inwidth);
        CHECK(set.unk_x08==range && set.unk_x6c[0]==colours);
        configured=true;
        if (mode.holds && holds--) { rc=MVD_STATUS_BUSY; break; }
        holds=mode.holds;
        break;
    default: break;
    }
    cmd[1]=rc;
    return 0;
}

/* ---------------------------------------------------------------- the film */
typedef struct { int64_t pts; u32 n, at; bool key; } Packet;
static u8 *film;
static Packet *list;
static int count;
static u32 head[4];
static u8 *picture;
static size_t room;

static int by_time(const void *a, const void *b) { int64_t x=*(const int64_t *)a, y=*(const int64_t *)b; return (x>y)-(x<y); }
#define TIMED(ms,x) ({ u64 t_=ticks; int r_=(x); CHECK(ticks-t_<(u64)(ms)*(SYSCLOCK_ARM11/1000)); r_; })

/* From the packet `at` on, so many of them. Gives how many pictures came; every one has to have the time that it says. */
static int play(int at, int most, int *failed) {
    static int64_t want[1<<16];
    int n=0, seen=0, wanted=0;
    int64_t last=INT64_MIN, pts;
    for (int i=at;i<count && i<at+most;i++) want[wanted++]=list[i].pts;
    qsort(want,wanted,sizeof *want,by_time);
    *failed=0;
    for (int i=at;i<=count && i<=at+most && !*failed;i++) {
        bool end=i==count || i==at+most;
        if (!end) { now=list[i].pts; newest=-1; }
        int rc=TIMED(100,end ? ftv_mvd_send(NULL,0,0) : ftv_mvd_send(film+list[i].at,list[i].n,now));
        if (rc==FTV_FAILED) { *failed=i+1; break; }
        n++;
        while ((rc=TIMED(2000,ftv_mvd_next(&pts)))==1) {
            int64_t says;
            for (int k=0;k<4;k++) {
                size_t w=(head[1]+15)&~15, h=(head[2]+15)&~15;
                memcpy(&says,picture+(k&1?(h-1)*w*2:0)+(k&2?(((mode.corners?w-10:w)/8-1)*8):0),8);
                if (says!=pts) fprintf(stderr,"picture of %lld at %lld\n",(long long)says,(long long)pts);
                CHECK(says==pts);
            }
            CHECK(pts>last);
            if (!mode.bad) CHECK(pts==want[seen]);
            last=pts;
            seen++;
        }
        if (rc==FTV_FAILED) *failed=i+1;
    }
    return seen;
}
static int open_film(void) { return TIMED(1500,ftv_mvd_open(head[1],head[2],film,head[3],picture,room)); }
static void run(struct Mode m) {
    mode=m;
    packets=tries=0;
    CHECK(!open_film());
    int failed, all=play(0,count,&failed), fewer=(mode.keeps?mode.depth:0)+(mode.bad && !mode.heals);
    printf("%-26s %d of %d",mode.name,all,count);
    CHECK(!failed && all==count-fewer);
    /* to every key, from the last one to the first, and on from there */
    int jumps=0;
    for (int i=count-1;i>=0;i--) if (list[i].key && jumps++<40) {
        TIMED(1500,(ftv_mvd_flush(),0));
        int n=i+20<count ? 20 : count-i, got=play(i,n,&failed);
        CHECK(!failed && got>=n-fewer);
    }
    /* there again before anything has come out, and after half a picture */
    for (int i=0;i<3;i++) {
        ftv_mvd_flush();
        now=list[0].pts; newest=-1;
        CHECK(!ftv_mvd_send(film+list[0].at,list[0].n,now));
    }
    ftv_mvd_flush();
    CHECK(play(0,20,&failed)>=20-fewer && !failed);
    TIMED(1500,(ftv_mvd_close(),0));
    CHECK(!sessions && !ready && lent==1 && !ftv_mvd_lost());
    printf(", %d jumps: %s\n",jumps,ftv_mvd_said());
}
static void breaks(struct Mode m, int from, int to) {
    const char *step;
    int failed;
    mode=m;
    packets=tries=0;
    CHECK(!open_film());
    int all=play(0,count,&failed);
    u32 why=ftv_mvd_why(&step);
    CHECK(failed>=from && failed<=to);
    int64_t pts;
    CHECK(ftv_mvd_next(&pts)==FTV_FAILED && ftv_mvd_send(film,1,0)==FTV_FAILED);
    ftv_mvd_flush();
    TIMED(1500,(ftv_mvd_close(),0));
    CHECK(!sessions);
    printf("%-26s after %d pictures, at packet %d: %s %08X, %s\n",mode.name,all,failed-1,step,why,ftv_mvd_said());
}
/* Each way in a process of its own: all that go wrong are told, and what one leaves behind does not matter to the next. */
static int wrong;
#define ALONE(...) do { int left; fflush(stdout); if (!fork()) { __VA_ARGS__; exit(0); } wait(&left); wrong+=left!=0; } while (0)
int main(int argc, char **argv) {
    FILE *f=argc>1?fopen(argv[1],"rb"):NULL;
    if (!f) return 2;
    /* the numbers of the system have 32 bits */
    mine=mmap(NULL,SPACE,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS|MAP_32BIT,-1,0);
    its=mmap(NULL,SPACE,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    was=mmap(NULL,SPACE,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    CHECK(mine!=MAP_FAILED && its!=MAP_FAILED && was!=MAP_FAILED);
    fseek(f,0,SEEK_END);
    long size=ftell(f);
    rewind(f);
    CHECK(fread(head,4,4,f)==4);
    film=malloc(size);
    size=fread(film,1,size,f);
    list=calloc(size/12+1,sizeof *list);
    for (long at=head[3];at+12<=size;) {
        Packet *p=list+count++;
        memcpy(&p->n,film+at,4);
        memcpy(&p->pts,film+at+4,8);
        p->at=at+12;
        at+=12+p->n;
        for (u32 i=0;i+5<p->n;) {
            const u8 *b=film+p->at+i;
            p->key|=(b[4]&31)==5;
            i+=4+((u32)b[0]<<24|b[1]<<16|b[2]<<8|b[3]);
        }
    }
    room=((head[1]+15)&~15)*((head[2]+15)&~15)*2;
    picture=linearMemAlign(room,128);
    int keys=0;
    for (int i=0;i<count;i++) keys+=list[i].key;
    setvbuf(stdout,NULL,_IOLBF,0);
    printf("%s: %ux%u, %d packets, %d keys\n",argv[1],head[1],head[2],count,keys);
    int depth=argc>2?atoi(argv[2]):0;
    colours=1;
    for (int i=3;i<argc;i++) if (!strcmp(argv[i],"709")) colours=2; else range=1;
    ALONE(run((struct Mode){"when asked",.depth=depth}));
    ALONE(run((struct Mode){"while it takes a packet",.depth=depth,.early=true}));
    ALONE(run((struct Mode){"OK with the picture",.depth=depth,.done=true}));
    ALONE(run((struct Mode){"takes the first at once",.depth=depth,.ready=true}));
    ALONE(run((struct Mode){"half a picture at once",.depth=depth,.fields=true}));
    ALONE(run((struct Mode){"halves, early",.depth=depth,.fields=true,.early=true}));
    ALONE(run((struct Mode){"keeps the last ones",.depth=depth,.keeps=true}));
    ALONE(run((struct Mode){"busy for a while",.depth=depth,.busy=9}));
    ALONE(run((struct Mode){"early, then busy",.depth=depth,.busy=3,.early=true}));
    ALONE(run((struct Mode){"too busy to be told",.depth=depth,.holds=3}));
    ALONE(run((struct Mode){"wants the first one twice",.depth=depth,.twice=true}));
    ALONE(run((struct Mode){"the same, says no size",.depth=depth,.silent=true}));
    ALONE(run((struct Mode){"takes parts",.depth=depth,.part=true}));
    ALONE(run((struct Mode){"takes parts, early",.depth=depth,.part=true,.early=true}));
    ALONE(run((struct Mode){"no border",.depth=depth,.corners=head[1]&15,.early=true}));
    ALONE(run((struct Mode){"no session at first",.depth=depth,.full=30}));
    ALONE(run((struct Mode){"one broken packet",.depth=depth,.bad=count/2}));
    ALONE(run((struct Mode){"broken, seen by the next",.depth=depth,.bad=count/2,.heals=true}));
    ALONE(run((struct Mode){"the same, early",.depth=depth,.bad=count/2,.heals=true,.early=true}));
    ALONE(breaks((struct Mode){"no picture at all",.depth=depth,.never=1},19,70));
    ALONE(breaks((struct Mode){"no picture any more",.depth=depth,.never=30,.early=true},48,100));
    ALONE(breaks((struct Mode){"busy without end",.depth=depth,.busy=1<<30},1,70));
    ALONE(breaks((struct Mode){"pictures without end",.depth=depth,.endless=true},1,30));
    ALONE(breaks((struct Mode){"the session ends",.depth=depth,.dies=25},25,27);
          CHECK(ftv_mvd_lost() && lent>1 && open_film()==FTV_FAILED));
    mode=(struct Mode){"no such service",.absent=true};
    CHECK(open_film()==FTV_FAILED && !sessions && lent==1);
    /* a parameter set of another size, and broken ones */
    mode=(struct Mode){.name="another size"};
    head[1]+=16;
    CHECK(open_film()==FTV_FAILED);
    head[1]-=16;
    /* a film that says less than it needs: the level stands twice in it, after the profile */
    mode.name="too low a level";
    u8 level=film[3];
    film[3]=film[11]=10;
    CHECK(!open_film());
    ftv_mvd_close();
    film[3]=film[11]=level;
    mode.name="broken sets";
    for (u32 i=0;i<head[3]*8;i++) {
        film[i/8]^=1<<i%8;
        if (!open_film()) ftv_mvd_close();
        CHECK(!sessions && lent==1);
        film[i/8]^=1<<i%8;
        int whole=head[3];
        head[3]=i/8;
        if (!open_film()) ftv_mvd_close();
        head[3]=whole;
        CHECK(!sessions && lent==1);
    }
    /* the last one: nobody gets this memory again, and nobody asks the chip again */
    mode=(struct Mode){"stuck at the end",.stuck=true};
    CHECK(!open_film());
    TIMED(1500,(ftv_mvd_close(),0));
    CHECK(ftv_mvd_lost() && !sessions && lent>1 && open_film()==FTV_FAILED);
    puts(wrong?"some of them went wrong":"all of them came back");
    return wrong!=0;
}
