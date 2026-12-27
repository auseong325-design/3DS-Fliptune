"""Measure packet counts, delay, reset recovery, ARM memory and PC errors."""
import json
import os
import struct
import subprocess as sp
import sys
from pathlib import Path
os.environ.update(OPENBLAS_NUM_THREADS="1", OMP_NUM_THREADS="1")
import numpy as np
from verify import ROOT, QEMU, run

CLIPS = ROOT.parent/"clips"
IDS = dict(mp3=1,mp2=1,mp1=1,aac=2,flac=4,opus=5,vorbis=6,alac=7,wavpack=10,tta=9,
           wmav1=24,wmav2=25,ac3=15,adpcm_ima_wav=78,adpcm_ms=78)
SELECT = "cbr128.mp3 mpeg2.mp3 smpb.m4a adts.aac he.m4a hev2.m4a cd.flac eight.flac 96.opus q3.ogg alac24.m4a".split()

def raw(s):
    return b"".join(bytes.fromhex(line.split(": ",1)[1].split("  ",1)[0])
                    for line in s.splitlines() if ": " in line)

def field(x):
    return struct.pack("<I",len(x))+x

def pack(path):
    info=json.loads(sp.check_output(["ffprobe","-v","error","-select_streams","a:0","-show_packets",
                                    "-show_streams","-show_data","-of","json",path],timeout=45))
    stream=info["streams"][0]
    codec=IDS[stream["codec_name"]]
    x=raw(stream.get("extradata",""))
    if codec==6:
        assert x[0]==2
        pos=1
        sizes=[]
        for _ in range(2):
            n=0
            while x[pos]==255:
                pos+=1
                n+=255
            sizes.append(n+x[pos])
            pos+=1
        a,b=sizes
        x=field(x[pos:pos+a])+field(x[pos+a:pos+a+b])+field(x[pos+a+b:])
    if codec==7:
        x=x[12:]
    packets=[raw(p["data"]) for p in info["packets"]]
    assert all(len(p)==int(meta["size"]) for p,meta in zip(packets,info["packets"]))
    if codec in (24,25,78):
        align=len(packets[0])
        if codec==78:
            wav=path.read_bytes()
            align=struct.unpack_from("<H",wav,wav.index(b"fmt ")+20)[0]
            packets=[p[i:i+align] for p in packets for i in range(0,len(p),align)]
        # which of the ADPCMs stands behind the bits: the list in dec.c
        kind=stream["codec_name"]=="adpcm_ms" and 256
        x=struct.pack("<III",align,int(stream["bits_per_sample"])|kind,int(stream["bit_rate"]))+x
    rate=int(stream["sample_rate"])
    if not rate and codec==4:
        rate=int.from_bytes(x[10:13],"big")>>4
    return (struct.pack("<4s7I",b"FPK1",codec,rate,stream["channels"],
                        len(packets),0,max(map(len,packets)),len(x))+x+bytes(-len(x)%4)
            +b"".join(map(field,packets)))

def measure(data,reset=None):
    env=dict(os.environ)
    if reset is not None:
        env["RESET"]=str(reset)
    r=sp.run([ROOT/"host/time"],input=data,env=env,capture_output=True,timeout=45,check=True)
    counts=list(map(int,r.stderr.split()))
    pcm=np.frombuffer(r.stdout[:-12],"<i4").reshape(-1,2)
    assert sum(counts)==len(pcm)
    return counts,pcm

def check(path):
    data=pack(path)
    counts,pcm=measure(data)
    label=path.name
    if label not in SELECT and path.parent==CLIPS:
        print(label,len(pcm))
        return
    (ROOT/(label+".fpk")).write_bytes(data)
    arm,heap,stack=run(QEMU+[ROOT/"arm/test"],data)
    delta=np.abs(pcm.astype(np.int64)-np.frombuffer(arm,"<i4").reshape(-1,2)).max()
    assert delta<=21474,delta
    if data[4] in (9,10,7,4):
        ref=sp.check_output(["ffmpeg","-v","error","-i",path,"-f","s32le","-"])
        if int.from_bytes(data[12:16],"little")==2:
            assert pcm.tobytes()==ref, "lossless mismatch"
    # Compare every packet after a reset with the uninterrupted reference.
    # Decode three packets then jump forward, so the old overlap cannot match.
    # First Vorbis packet after reset produces nothing, hence separate offsets.
    pos=len(counts)//3
    reset,after=measure(data,pos)
    offsets=np.cumsum([0]+counts)
    offsets2=np.cumsum([0]+reset)
    errors=[]
    for i in range(pos,len(counts)):
        a=pcm[offsets[i]:offsets[i+1]].astype(float)
        b=after[offsets2[i]:offsets2[i+1]]
        errors.append(np.abs(a-b).max()/2**31 if len(a)==len(b) and len(a) else 1)
    warm=max((i+1 for i,e in enumerate(errors) if e>(1/32768 if data[4]==1 else 1e-5)),default=0)
    if warm==len(errors):
        print(label,"residual after four",float(max(errors[4:],default=0)))
    peak=int(np.abs(pcm[:9000,0].astype(float)).argmax())
    print(label,counts[:3],len(pcm),"peak",peak,"warm",warm,len(errors),"max",delta,"heap",heap,"stack",stack)

if __name__=="__main__":
    HOST=sp.check_output(["bash","build.sh","host"],text=True).strip()
    sp.run(["gcc","-DTIMELINE","-O2","test.c","-L"+HOST+"/lib","-ldec","-lavcodec","-lavutil","-lopus","-lm","-o",ROOT/"host/time"],check=True)
    if "--second" in sys.argv:
        target=ROOT/"second"
        target.mkdir(exist_ok=True)
        paths=[]
        for name in ("mp2.mp2","wmav1.wma","wmav2.wma","adpcm_ima_wav.wav","adpcm_ms.wav",
                     "tta.tta","wavpack.wv","ac3.ac3"):
            path=target/name
            sp.run(["ffmpeg","-v","error","-y","-i",CLIPS/"s16.wav","-c:a",
                    name.split(".")[0],"-threads","1",path],check=True)
            paths.append(path)
    elif "--all" in sys.argv:
        paths=[p for p in sorted(CLIPS.iterdir()) if p.suffix.lower() in (".mp3",".aac",".m4a",".flac",".ogg",".opus")]
    elif len(sys.argv)>1:
        paths=list(map(Path,sys.argv[1:]))
    else:
        paths=[CLIPS/f for f in SELECT]
    failed=[]
    for p in paths:
        try:
            check(p)
        except Exception as e:
            print("FAIL",p,e)
            failed.append(p.name)
    print("files",len(paths),"failures",failed)
    sys.exit(bool(failed))
