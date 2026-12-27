"""ARM11 instruction estimate for the first GOP, with process overhead subtracted."""
import sys
import os
sys.dont_write_bytecode=True
from pathlib import Path
import struct
import subprocess as sp
import tempfile
sys.path.insert(0, str(Path(__file__).resolve().parents[2]/"crates/video"))
from tests import root, make, exe

test=root/"video"/os.environ.get("FT_CODECS", "free")/"arm/test"
qemu=["qemu-arm","-cpu","arm11mpcore"]
def count(b):
    # A file avoids deadlock on a full stdin pipe when trace output is busy.
    with tempfile.TemporaryFile() as src:
        src.write(b)
        src.seek(0)
        with sp.Popen(qemu+["-d","in_asm,exec,nochain",test],stdin=src,stdout=sp.PIPE,stderr=sp.PIPE) as p:
            blocks={}
            length=total=0
            for line in p.stderr:
                if line.startswith(b"IN:"):
                    length=0
                elif line.startswith(b"OBJD-T:"):
                    length+=len(line.split()[1])//8
                elif line.startswith(b"Trace "):
                    k=line.split()[2]
                    if length:
                        blocks[k]=length
                        length=0
                    total+=blocks[k]
            result=p.stdout.read()
            assert p.wait()==0
            return (total,*struct.unpack("<II",result))

for size,fps,codec in [("320x240",24,"mpeg4"),("320x240",30,"mpeg4"),("400x240",24,"mpeg4"),("400x240",30,"mpeg4"),("800x240",24,"mpeg4"),("400x480",24,"mpeg4"),
                       ("256x144",24,"libx264"),("400x224",24,"libx264"),("400x240",24,"libx264"),("320x240",30,"libx264"),("256x192",15,"mjpeg"),("320x240",24,"mjpeg"),
                       ("400x240",24,"mjpeg"),("320x240",24,"flv")]:
    if codec == "libx264" and os.environ.get("FT_CODECS", "free") == "free":
        print("skip software H.264", size, fps, "(requires FT_CODECS=all)")
        continue
    opt={"mpeg4":" -q:v 5","flv":" -q:v 5","mjpeg":" -pix_fmt yuvj422p -q:v 4","libx264":" -profile:v baseline -refs 1 -crf 21"}[codec]
    name="speed.mp4" if codec in ("mpeg4","libx264") else "speed.avi"
    make(name,codec+opt,None,size,fps,0.5)
    sp.run([exe,name,"speed.fv"],check=True,stdout=sp.DEVNULL)
    b=Path("speed.fv").read_bytes()
    p=16+struct.unpack_from("<I",b,12)[0]
    n,unused,_=count(b[:p])
    assert unused==0
    for i in range(5):
        p+=12+struct.unpack_from("<I",b,p)[0]
    m,frames,peak=count(b[:p])
    assert frames==5
    print(codec,size,fps,(m-n)//frames,peak,flush=True)
