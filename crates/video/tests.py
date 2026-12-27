"""Run on Linux after cargo build -p ft-video --examples."""
import json
import os
from pathlib import Path
import struct
import subprocess as sp

root = Path(os.environ["CARGO_TARGET_DIR"])
exe = root/"debug/examples/packets"
old = Path(__file__).resolve().parent/"tests"/"old"
here = root/"films"
here.mkdir(exist_ok=True)
os.chdir(here)
ff = ["ffmpeg","-v","error","-nostdin","-y","-filter_threads","1"]

def make(name, video, audio, size="176x144", rate=24, duration=1):
    args = ["-f","lavfi","-i",f"testsrc2=s={size}:r={rate}"]
    if audio:
        args += ["-f","lavfi","-i","anullsrc=r=48000:cl=stereo","-c:a",*audio.split()]
    sp.run(ff+args+["-t",str(duration),"-vf","drawtext=text='%{n}':fontsize=25:fontcolor=white",
           "-threads","2","-g","8","-c:v"]+video.split()+[name],check=True)

def tones():
    """The same tone in every kind of sound, and in the pieces that real files have. codec/video/audio.sh listens to it."""
    tone=["-f","lavfi","-i","testsrc2=s=128x96:r=10","-f","lavfi","-i","sine=440:r=44100","-t","4","-c:v"]
    for name,codec in [("a.avi","pcm_u8"),("b.avi","pcm_s16le"),("c.avi","pcm_f32le"),("d.avi","pcm_alaw"),("e.avi","adpcm_ima_wav"),
                       ("f.avi","adpcm_ms"),("g.avi","ac3"),("h.avi","libmp3lame"),("a.mov","pcm_s16be"),("b.mov","pcm_s24le"),
                       ("c.mov","pcm_mulaw"),("d.mov","pcm_f32be"),("e.mov","pcm_u8"),("f.mov","aac"),("g.mov","pcm_f64le"),("h.mov","ac3"),("a.flv","libmp3lame"),("b.flv","aac"),("c.flv","pcm_s16le"),("a.mkv","flac"),("b.mkv","eac3"),("c.mkv","ac3"),
                       ("d.mkv","pcm_s16be"),("e.mkv","mp2"),("f.mkv","aac"),("a.mp4","eac3"),("b.mp4","aac"),("c.mp4","libmp3lame")]:
        sp.run(ff+tone+["flv" if name.endswith("flv") else "mpeg4","-c:a"]+codec.split()+["tone-"+name],check=True)
    # Programs of old cut the sound where the time was up, not where a frame ends; cameras write a second at once.
    for name,codec,cut in [("i.avi","libmp3lame",7001),("j.avi","ac3",5000),("k.avi","pcm_s16le",88200)]:
        sp.run(ff+tone+["mpeg4","-c:a"]+codec.split()+["cut.avi"],check=True)
        Path("tone-"+name).write_bytes(recut(Path("cut.avi").read_bytes(),cut))

def recut(b,cut):
    """The same AVI, with its sound in pieces of so many bytes, counted in bytes"""
    i=b.index(b"movi")
    p,sound,pictures=i+4,b"",[]
    while p+8<=len(b) and b[p+2:p+4] in (b"dc",b"wb"):
        n=struct.unpack_from("<I",b,p+4)[0]
        if b[p+2:p+4]==b"wb": sound+=b[p+8:p+8+n]
        else: pictures.append(b[p+8:p+8+n])
        p+=8+n+n%2
    chunk=lambda t,d: t+struct.pack("<I",len(d))+d+b"\0"*(len(d)%2)
    pieces=[sound[k:k+cut] for k in range(0,len(sound),cut)]
    body=b""
    for k in range(max(len(pictures),len(pieces))):
        body+=chunk(b"01wb",pieces[k]) if k<len(pieces) else b""
        body+=chunk(b"00dc",pictures[k]) if k<len(pictures) else b""
    head=bytearray(b[:i-8])
    h=head.index(b"auds")
    struct.pack_into("<2I",head,h+20,1,len(sound)//4) # one byte is one step, so many of them in a second
    struct.pack_into("<2I",head,h+32,len(sound),0)
    struct.pack_into("<I",head,h+44,1)
    return bytes(head)+chunk(b"LIST",b"movi"+body)

def check(name):
    data=sp.check_output([exe,name,name+".bin"]).decode().splitlines()
    expect=json.loads(sp.check_output(["ffprobe","-v","error","-show_packets","-of","json",name]))["packets"]
    # these clocks begin anywhere; the reader counts from the first picture
    base=0
    if name.endswith((".ts",".mpg")):
        base=round(float(next(x for x in expect if x["codec_type"]=="video")["pts_time"])*1e6)
    for track in range(2):
        a=[list(map(int,x.split())) for x in data if int(x.split()[0])==track]
        if name=="m4.mov" and track==1:
            assert sum(row[3] for row in a)==sum(int(x["size"]) for x in expect if x["codec_type"]=="audio")
            continue # plain values: everybody takes as many at once as he likes
        b=[x for x in expect if x["codec_type"]==("video","audio")[track]]
        assert len(a)==len(b),(name,track,len(a),len(b))
        for row,ref in zip(a,b):
            assert row[3]==int(ref["size"]),(row,ref)
            if "pts_time" in ref:
                assert abs(row[1]+base-round(float(ref["pts_time"])*1e6))<=2,(row,ref)
            if track==0:
                assert row[4]==int("K" in ref["flags"]),(row,ref)
    print(name,len(data),flush=True)

if __name__=="__main__":
    tones()
    # Real packets for codec/video/check.sh. On tiny pictures the padded edges need more room than the image.
    for name in ["rv20.rm", "wmv2.wmv"]:
        Path(name).write_bytes((old/name).read_bytes())
        sp.run([exe, name, name+".bin"], stdout=sp.DEVNULL, check=True)
    # as flat as a banner: codec/video/video.c, max_pixels
    for name,v,size in [("flat.avi","mpeg4","320x64"),("flat.flv","flv","640x96"),("flat.rm","rv20","128x64"),("flat.wmv","wmv2","1024x64")]:
        make(name,v,None,size)
        check(name)
    for name,v,a in [("e.ts","mpeg2video","mp2"),("t.ts","libx264 -bf 0","aac"),("p.mpg","mpeg1video","mp2"),("a.mkv","libx264","aac"),("o.webm","libvpx","libopus"),("v.webm","libvpx","libvorbis"),("x.mkv","mpeg4","libmp3lame"),("h.3gp","h263","aac"),("b.mp4","libx264 -bf 2","aac"),("x.avi","mpeg4 -vtag XVID","libmp3lame"),
                     ("d.avi","mpeg4 -vtag DIVX","ac3"),("p.avi","msmpeg4","pcm_s16le"),
                     ("v.mov","mpeg4","aac"),("s.m4v","libx264","aac"),
                     ("m.avi","mjpeg -pix_fmt yuvj420p -q:v 4","pcm_u8"),("m2.avi","mjpeg -pix_fmt yuvj422p -q:v 4","adpcm_ima_wav"),
                     ("m4.mov","mjpeg -pix_fmt yuvj444p -q:v 4","pcm_mulaw"),("m.mkv","mjpeg -pix_fmt yuvj420p -q:v 4","flac"),
                     ("2.mkv","mpeg2video","ac3"),("1.mkv","mpeg1video","mp2"),("3.mkv","msmpeg4","eac3"),
                     ("a.flv","libx264 -bf 2","aac"),("s.flv","flv","libmp3lame -ar 44100"),("f.avi","flv","pcm_s16le"),
                     ("v.ivf","libvpx",None)]:
        make(name,v,a,rate=25 if name.endswith(('.ts','.mpg')) else 24)
        check(name)
    # ten bits are no film for a console: codec/video/check.sh wants a no for it
    Path("refused").mkdir(exist_ok=True)
    make("refused/ten.mp4","libx264 -pix_fmt yuv420p10le",None)
    check("refused/ten.mp4")
    # as the camera of the console films: a stream for each eye
    sp.run(ff+["-f","lavfi","-i","testsrc2=s=480x240:r=20","-f","lavfi","-i","sine=r=16000","-t","2","-map","0:v","-map","0:v","-map","1:a","-c:v","mjpeg","-c:a","adpcm_ima_wav","own.avi"],check=True)
    rows=[x.split() for x in sp.check_output([exe,"own.avi"]).decode().splitlines()]
    left,right=([x[1:] for x in rows if x[0]==str(i)] for i in range(2))
    assert len(left)==40 and left==right
    for codec,ext in [("video","m1v"),("audio","mp2")]:
        sp.run(ff+["-i","p.mpg","-map","0:"+codec[0],"-c","copy","es."+ext],check=True)
    audio=Path("es.mp2").read_bytes()
    video=Path("es.m1v").read_bytes()
    Path("ds.dpg").write_bytes(struct.pack("<4s11I",b"DPG4",25,25*256,48000,0,48,len(audio),
                              48+len(audio),len(video),0,0,3)+audio+video)
    data=sp.check_output([exe,"ds.dpg","es.m1v.bin"]).decode().splitlines()
    assert len(data)==67
    for tag in ["gone","bad"]:
        src=Path("x.avi").read_bytes()
        k=src.rindex(b"idx1")
        Path(tag+".avi").write_bytes(src[:k] if tag=="gone" else src[:k]+b"junk"*10)
        assert sp.check_output([exe,tag+".avi"])==sp.check_output([exe,"x.avi"])
    # jumps in films without an index: found by halving, or in the list that a DPG carries
    jumps=root/"debug/examples/jumps"
    for name,v,a,more in [("j.ts","mpeg2video","mp2",[]),("k.ts","libx264","aac",[]),("j.mpg","mpeg1video","mp2",[]),("j.vob","mpeg2video","mp2",["-f","vob"])]:
        sp.run(ff+["-f","lavfi","-i","testsrc2=s=320x240:r=25","-f","lavfi","-i","sine=r=44100","-t","90","-c:v",*v.split(),"-g","40","-b:v","900k","-c:a",a]+more+[name],check=True)
        size=Path(name).stat().st_size
        keys,most=map(int,sp.check_output([jumps,name]).split()[1:])
        assert keys>50 and most<size//4,(name,keys,most,size)
        print(name,keys,most,size,flush=True)
    for codec,ext in [("video","m1v"),("audio","mp2")]:
        sp.run(ff+["-i","j.mpg","-map","0:"+codec[0],"-c","copy","el."+ext],check=True)
    audio,video=Path("el.mp2").read_bytes(),Path("el.m1v").read_bytes()
    gops,n,p=[],0,video.find(b"\0\0\1")
    head=0
    while p>=0:
        if video[p+3]==0xb3: head=p
        if video[p+3]==0:
            if video[p+5]>>3&7==1: gops.append((n,head))
            n+=1
        p=video.find(b"\0\0\1",p+3)
    table=b"".join(struct.pack("<2I",*g) for g in gops)
    body=48+len(audio)+len(video)
    Path("list.dpg").write_bytes(struct.pack("<4s11I",b"DPG4",n,25*256,44100,0,48,len(audio),48+len(audio),len(video),body,len(table),3)+audio+video+table)
    keys,most=map(int,sp.check_output([jumps,"list.dpg"]).split()[1:])
    assert keys==len(gops) and most<400000,(keys,len(gops),most)
