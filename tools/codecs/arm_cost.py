# SPDX-License-Identifier: GPL-3.0-only
"""Run additional decoders on ARM11 and count a slice of their steady state."""
import os, sys, struct, subprocess as sp
from pathlib import Path

T = Path(os.environ["FT_TEST_DIR"])
Q = [os.environ.get("QEMU_ARM","qemu-arm"), "-cpu", "arm11mpcore"]
u32 = lambda v: struct.pack("<I",v)

def wvblocks(b):
    blocks = []
    at = 0
    while b[at:at+4] == b"wvpk":
        n = 8+struct.unpack_from("<I",b,at+4)[0]
        frames = struct.unpack_from("<I",b,at+20)[0]
        assert 32 <= n <= len(b)-at
        if frames:
            blocks.append((b[at:at+n],frames))
        at += n
    return blocks

def packetize(path):
    data=path.read_bytes()
    packets=[]
    if path.suffix == '.wv':
        main=wvblocks(data)
        side=wvblocks(path.with_suffix(".wvc").read_bytes())
        meta=struct.unpack_from("<I",main[0][0],24)[0]
        rate=[6000,8000,9600,11025,12000,16000,22050,24000,32000,44100,48000,64000,88200,96000,192000,0][(meta>>23)&15]
        ch=1 if meta&4 else 2
        header=(2,rate,ch,0,0,0)
        assert len(main)==len(side) and rate>0
        for (a,n),(b,m) in zip(main,side):
            assert m==n
            packets.append((u32(len(a))+a+b,n))
        delay=0
    else:
        _,off,hz,_,ch,duration,ep,total=struct.unpack_from("<7HI",data)
        rate,us=hz*100,duration*10
        hr=struct.unpack_from("<H",data,18)[0] if off>=20 else 0
        each=rate*us//1000000
        delay=rate*(4000 if us==7500 else 2500)//1000000
        header=(1,rate,ch,us,hr,each)
        assert not ep
        while off<len(data):
            n=struct.unpack_from("<H",data,off)[0]
            packets.append((data[off+2:off+2+n],each))
            off+=2+n
    return header,packets,delay

def run(path):
    prefix=b""
    if path.suffix==".fpk":
        data=path.read_bytes()
        magic,codec,hz,ch,units,_,_,nasc=struct.unpack_from("<4s7I",data)
        assert magic==b"FPK1" and codec==2 and 5<=nasc<=2048
        prefix=data[32:32+nasc]
        index=(int.from_bytes(prefix[:5],"big")>>13)&7
        samples=[768,1024,2048,2048,4096][index]
        header=(3,hz,ch,nasc,0,samples)
        delay=0
        packets=[]
        i=32+nasc+(-nasc)%4
        for _ in range(units):
            size=struct.unpack_from("<I",data,i)[0]
            packets.append((data[i+4:i+4+size],samples))
            i+=4+size
        assert i==len(data)
    else:
        header,packets,delay=packetize(path)
    def body(n):
        return struct.pack("<7I",*header,n)+prefix+b"".join(u32(len(b))+b for b,_ in packets[:n])
    result=sp.run(Q+[T/"bench"],input=body(len(packets)),stdout=sp.PIPE)
    stack,rc=struct.unpack("<2I",result.stdout[-8:])
    assert rc==result.returncode==0,(path,rc)
    if prefix:
        ref=path.with_name(path.stem+"-0.s32")
        assert result.stdout[:-8]==ref.read_bytes(),(path,"ARM USAC differs")
    elif os.environ.get("FT_ARM_PCM"):
        ref=Path(os.environ["FT_ARM_PCM"])/(path.name+".pcm")
        actual=result.stdout[delay*8:-8]
        expected=ref.read_bytes()
        assert actual[:len(expected)]==expected,(path,len(expected),len(actual))
    print(f"{path.name} units={len(packets)} stack={stack} bytes",flush=True)
    if os.environ.get("FT_NO_COUNT"):return
    def count(n):
        with sp.Popen(Q+["-d","in_asm,exec,nochain",T/"bench"],stdin=sp.PIPE,
                      stderr=sp.PIPE,stdout=sp.DEVNULL) as p:
            q=sp.Popen([T/"count"],stdin=p.stderr,stdout=sp.PIPE)
            p.stderr.close()
            p.stdin.write(body(n))
            p.stdin.close()
            values=q.communicate()[0].splitlines()
            assert p.wait()==q.returncode==0
            return sum(int(row.split()[0]) for row in values)
    n=min(len(packets),2)
    while n<len(packets) and sum(k for _,k in packets[2:n])<header[1]*0.14:n+=1
    seconds=sum(k for _,k in packets[2:n])/header[1]
    if seconds:
        mi=(count(n)-count(2))/seconds/1e6
        print(f"{path.name} {mi:.2f} Minsn/s, modeled 2.4 cycles old={mi*240/268:.1f}% new={mi*240/804:.1f}%, {seconds:.3f}s",flush=True)
if __name__=="__main__":
    for arg in sys.argv[1:]:run(Path(arg))
