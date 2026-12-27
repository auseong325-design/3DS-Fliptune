"""Compare generated songs to the original ayfly players, no third-party files installed.
Pass the private directory of *Play.h headers at the revision in NOTICES.
"""
from pathlib import Path
from struct import pack, unpack_from
import os
import subprocess as sp
import sys

root = Path(os.environ["CARGO_TARGET_DIR"])/"render"
root.mkdir(exist_ok=True, parents=True)
src = Path(sys.argv[1])
host = r"""
#include <stdio.h>
#include <stdlib.h>
#include "vgm/spectrum.c"
#include "vgm/log.c"
void format_tag(track_info_t *i,const char *key,int enc,const void *s,uint32_t n){}
int main(int argc, char **argv) {
    uint8_t buf[150000];
    size_t n = fread(buf,1,sizeof(buf),stdin);
    log_t l = {0};
    if (!reserve(&l,256)) return 1;
    memset(l.data,0,256);
    l.used = 256;
    unsigned k = zx_kind(argv[1]);
    if (!(k ? zx_tracker(&l,NULL,buf,n,k) : spectrum(&l,NULL,buf,n))) return 2;
    fwrite(l.data,1,l.used,stdout);
    free(l.data);
}
"""
ref = r"""
#include <cstdio>
#include <cstdlib>
#include <cstring>
enum { AY_CHNL_A_FINE, AY_CHNL_A_COARSE, AY_CHNL_B_FINE, AY_CHNL_B_COARSE,
       AY_CHNL_C_FINE, AY_CHNL_C_COARSE, AY_NOISE_PERIOD, AY_MIXER, AY_CHNL_A_VOL,
       AY_CHNL_B_VOL, AY_CHNL_C_VOL, AY_ENV_FINE, AY_ENV_COARSE, AY_ENV_SHAPE };
struct ASC_SongInfo;
struct AYSongInfo {
    unsigned char *module, *module1, *file_data;
    unsigned long module_len, Length, Loop;
    void *data, *data1;
    bool is_ts;
    const char *Name,*Author;
};
static unsigned char reg[14];
unsigned char ay_readay(AYSongInfo*,int i) {return reg[i];}
void ay_resetay(AYSongInfo*,unsigned=0) {}
void ay_writeay(AYSongInfo*,int i,unsigned char v,unsigned=0) {reg[i]=v;}
unsigned short ay_sys_getword(const unsigned char *p) {return p[0]+256*p[1];}
const char *ay_sys_getstr(const unsigned char*,int) {return "";}
"""
main = r"""
int main(int argc, char **argv) {
    static unsigned char buffer[131072];
    AYSongInfo song = {};
    song.module = song.file_data = buffer;
    song.module_len = fread(buffer,1,65536,stdin);
    PLAYER_Init(song);
    for (int n=atoi(argv[1]);n>0;n--) {
        reg[13]=255;
        PLAYER_Play(song);
        fwrite(reg,1,14,stdout);
    }
}
"""
def header_text(name):
    header = src/(name+"Play.h")
    if not header.exists():
        header = src/(name+".h")
    return header.read_text(encoding="latin1")

def compile_player(name):
    import re
    source = header_text(name).split("unsigned long PT3_GetTime")[0].split("void "+name+"_Cleanup")[0]
    source = source.split("void SQT_GetChannelInfo")[0]
    if name=="PSC":
        source = header_text("ASC").split("void ASC_Init")[0]+source
    source = re.sub(r"void \w+_GetInfo\(.*?\n\}", "", source, flags=re.S)
    for k,dep in [("PT2","PT1"),("STP","STC")]:
        if name == k:
            source = header_text(dep).split("struct ")[0]+source
    sp.run(["c++","-O2","-x","c++","-","-o",root/name],input=(ref+source+main.replace("PLAYER",name)).encode(),check=True)

def run(name, data, *args):
    return sp.run([root/name,*map(str,args)], input=data, capture_output=True, check=True, timeout=5).stdout

def compare(label, data, refs, frames, loop, player="PT3", exported=None):
    vgm = run("zx",data,"."+player.lower())
    at = 256
    marker = 28 + unpack_from("<I",vgm,28)[0]
    channels = [bytearray(14) for _ in refs]
    checks = [exported] if exported else [run(player,x,frames) for x in refs]
    for frame in range(frames):
        if frame == loop:
            assert marker == at, (label, frame, marker, at)
        for r in channels:
            r[13] = 255
        while vgm[at] == 0xa0:
            _, addr, val = vgm[at:at+3]
            channels[addr//128][addr%128] = val
            at += 3
        assert vgm[at:at+3] == bytes([0x61,114,3])
        at += 3
        for chip,r in enumerate(channels):
            if exported and frame*14 >= len(exported):
                continue
            other = checks[chip][14*frame:14*frame+14]
            assert r == other, (label,frame,chip,r.hex(),other.hex())
    assert at == len(vgm), (label,at,len(vgm))
    print(label,len(checks[0])//14,len(refs),"AYs match")

def pt3(version, table, orders, loop, mirror=False):
    # All seven special commands, slides across a note, sustained noise and
    # envelope motion on separate channels. Two patterns have distinct pitches.
    start = 202+len(orders)
    m = bytearray(start+12)
    m[:99] = f"ProTracker 3.{version}".encode().ljust(99)
    if mirror:
        m[98] = 2
    m[99:105] = pack("<BBBBH",table,3,len(orders),loop,start)
    m[201:start] = bytes(orders+[255])
    def add(slot, values):
        m[slot:slot+2] = pack("<H",len(m))
        m.extend(values)
    add(107,[1,4, 0,0x8e,0,0, 0xc2,0xef,1,0, 0xbe,0xa8,254,255, 1,0x91,0,0])
    add(109,[0,2, 6,0x2c,4,0, 2,0x0d,0,0])
    add(169,[0,1,0])
    add(171,[1,4,0,7,254,3])
    for i in range(2):
        k = start+6*i
        n = 111+8*i
        add(k,[0xb1,1,0xd1,0x41,0xca,1,n,1,254,255, 2,n+3,1,0,0,20,0,
               3,4,n+4,2,1, 5,n,1,2, 0xc0, 9,n+1,4, 0xd0, 9,n+5,3, 0])
        add(k+2,[0xb1,2,0x27,0xf0,4,n+5, 0xcd,n+1, 0xd0, 0xc0, 0])
        add(k+4,[0xb1,2,0x1a,1,2,2,8,n,1,254,255, 0xb7,0,64,n+1, 0xb0,n, 0xd0, 0])
    return m

sp.run(["cc","-Icodec/render","-O2","-ffunction-sections","-Wl,--gc-sections","-x","c","-","-o",root/"zx"],
       input=host.encode(),check=True)
compile_player("PT3")
for v in (3,4,5,6,7):
    for table in range(4):
        a = pt3(v,table,[0,3],1)
        compare(f"PT3.{v}/{table}",a,[a],52,26)
a = pt3(7,0,[0,3],1)
b = pt3(7,2,[3],0)
pair = a+b+pack("<4sH4sH4s",b"PT3!",len(a),b"PT3!",len(b),b"02TS")
compare("unequal TS",pair,[a,b],78,52)
six = pt3(7,0,[0,3],1,True)
compare("six channels",six,[a,pt3(7,0,[3,0],1)],78,52)

from zx_fixtures import fixture
for player in ["PT1","PT2","STC","STP","ASC","PSC","SQT"]:
    compile_player(player)
    data = fixture(player.lower())
    compare(player,data,[data],40,0,player)
    if player=="ASC":
        compare("AS0",fixture("as0"),[data],40,0,player)

if len(sys.argv)>2:
    from tempfile import TemporaryDirectory
    with TemporaryDirectory(dir=root) as tmp:
        for name in ("ftc","gtr"):
            data = fixture(name)
            file = Path(tmp)/("song."+name)
            file.write_bytes(data)
            dump = file.with_suffix(".dump")
            sp.run([sys.argv[2],"--convert","mode=aydump,filename="+str(dump),str(file)],check=True,timeout=10)
            trace = dump.read_bytes()
            # r5112's dump omits the final interrupt.
            assert len(trace) in (39*14,40*14)
            compare(name,data,[data],40,0,name,trace)
            dump.unlink()
