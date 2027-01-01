# SPDX-License-Identifier: GPL-3.0-only
"""Non-musical random DSD bit patterns in both time orders and layouts. Run in a fresh scratch directory."""
import os, random, struct, subprocess as sp, sys
from pathlib import Path

def files(folder):
    folder.mkdir(exist_ok=False)
    flip=bytes(int(f"{i:08b}"[::-1],2) for i in range(256))
    for multiple in [64,128,256,512]:
        for ch in ([1,2] if multiple>=256 else [2]):
            rate=44100*multiple
            n=4096*86+113
            data=[random.Random(6000+c).randbytes(n) for c in range(ch)]
            name=f"bits{multiple}-{ch}"
            payload=b"".join(plane[i:i+4096].translate(flip).ljust(4096,b'\0')
                                 for i in range(0,n,4096) for plane in data)
            header=b'DSD '+struct.pack('<3Q',28,92+len(payload),0)
            header+=b'fmt '+struct.pack('<Q6IQ2I',52,1,0,ch,ch,rate,1,n*8,4096,0)
            header+=b'data'+struct.pack('<Q',12+len(payload))
            (folder/(name+'.dsf')).write_bytes(header+payload)
            def block(tag,b):return tag+struct.pack('>Q',len(b))+b+bytes(len(b)%2)
            ids=b"SLFTSRGT" if ch==2 else b"C   "
            prop=b"SND "+block(b'FS  ',struct.pack('>I',rate))+block(b'CHNL',struct.pack('>H',ch)+ids)
            prop+=block(b'CMPR',b'DSD \x00')
            body=b'DSD '+block(b'FVER',b'\x01\x05\0\0')+block(b'PROP',prop)
            interleaved=bytearray(n*ch)
            for i,plane in enumerate(data):interleaved[i::ch]=plane
            body+=block(b'DSD ',interleaved)
            (folder/(name+'.dff')).write_bytes(block(b'FRM8',body))

def verify(folder):
    v=os.environ['VERIFY']
    for dsf in sorted(folder.glob('*.dsf')):
        first=None
        for f in (dsf,dsf.with_suffix('.dff')):
            new_only='256' in f.name or '512' in f.name
            stereo512='512-2' in f.name
            pcm=folder/(f.name+'.pcm')
            r=sp.run([v,f,pcm],capture_output=True)
            if stereo512:
                assert b'TooHeavy' in r.stderr and r.returncode==1,(f,r)
                continue
            assert not r.returncode,(f,r.stderr)
            b=pcm.read_bytes()
            assert len(b)>0 and (first is None or b==first),f
            first=b
            if new_only:
                r=sp.run([v,f,folder/'old.pcm'],capture_output=True,env={**os.environ,'OLD_3DS':'1'})
                assert b'TooHeavy' in r.stderr and r.returncode==1,r
            for pos in (1,len(b)//16,len(b)//8-41):
                out=folder/(f.name+str(pos))
                sp.run([v,f,out,str(pos),'320'],check=True,capture_output=True)
                assert b[pos*8:8*(pos+320)]==out.read_bytes(),(f,pos)
        print(dsf.stem,len(first)//8 if first else 'budget gate',flush=True)

if __name__=='__main__':
    d=Path(sys.argv[1])
    files(d)
    if os.environ.get('VERIFY'):verify(d)
