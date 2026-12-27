"""Open remaining decoders for ASan with minimal parameters and invalid payloads.
These are not valid audio fixtures or playback tests.
"""
import random
import struct
from verify import ROOT

def params(align):
    return struct.pack("<III",align,16,128000)

def write(cid,x,n):
    rng=random.Random(cid)
    packets=b"".join(struct.pack("<I",n)+rng.randbytes(n) for _ in range(16))
    header=struct.pack("<4s7I",b"FPK1",cid,44100,2,16,0,n,len(x))
    (ROOT/f"bad-{cid}.fpk").write_bytes(header+x+bytes(-len(x)%4)+packets)

if __name__=="__main__":
    write(11,params(0)+struct.pack("<HHH",3990,2000,0),128)
    for codec in (26,27):
        write(codec,params(256)+struct.pack("<HI",16,3)+bytes(12),256)
    write(12,bytes(16),128)
    write(13,bytes([12,16]),128)
    write(32,params(192)+struct.pack("<HIHHHH",1,1024,0,0,1,0),192)
    # MPEG-1 Layer I: 128 kb/s at 44.1 kHz, every bit allocation zero.
    frame=bytes.fromhex("ff ff 40 00")+bytes(132)
    packet=struct.pack("<I",len(frame))+frame
    (ROOT/"mp1.fpk").write_bytes(struct.pack("<4s7I",b"FPK1",1,44100,2,4,1536,len(frame),0)+packet*4)
