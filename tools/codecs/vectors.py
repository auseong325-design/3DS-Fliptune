# SPDX-License-Identifier: GPL-3.0-only
"""Synthetic transport + native decoder checks. Use an empty disposable output directory.
FT_TEST_DIR contains elc3 and dlc3 from Google's liblc3 1.1.3 and WavPack's wavpack.
VERIFY is the ft-codec example codec_verify built with the full native/render libraries.
"""
import math, os, random, shutil, struct, subprocess as sp, sys, wave
from array import array
from pathlib import Path

T=Path(os.environ["FT_TEST_DIR"])
V=Path(os.environ["VERIFY"])
root=Path(sys.argv[1]).resolve()
root.mkdir(parents=True,exist_ok=False)
compare=root/'compare'
compare.mkdir()
def cmd(*args,ok=True,env=None):
    p=sp.run(list(map(str,args)),capture_output=True,env=env)
    if bool(p.returncode)==ok or p.returncode not in (0,1):
        raise AssertionError((args,p.returncode,p.stderr.decode(errors="replace")[-1400:]))
    return p.stdout
def ff(src,*more):
    return cmd("ffmpeg","-v","error","-nostdin","-i",src,*more)
def pcm(src):
    return ff(src,"-ac","2","-f","s32le","-")
def dual(wav):
    # Do not let the reference downmix matrix change mono gain.
    with wave.open(str(wav),"rb") as w:
        if w.getnchannels()==2:return pcm(wav)
    return ff(wav,"-af","pan=stereo|c0=c0|c1=c0","-f","s32le","-")

def source(hz,channels=2,depth=16,dense=False):
    p=root/f"p{hz}-{channels}-{depth}-{int(dense)}.wav"
    if p.exists():return p
    n=hz*2+197
    r=random.Random(hz+channels+depth)
    width=depth//8
    peak=1<<(depth-1)
    with wave.open(str(p),"wb") as out:
        out.setparams((channels,width,hz,0,"NONE",""))
        data=bytearray()
        for i in range(n):
            for c in range(channels):
                x=r.randrange(-peak,peak) if dense or i%2017 < 892 else 0
                if i==0:x=-peak+c
                if i==1:x=peak-1-c
                data+=(x+(128 if depth==8 else 0)).to_bytes(width,"little",signed=depth!=8)
        out.writeframes(bytes(data))
    return p

def check(p, reference=None, arm=False, exact_seek=True):
    raw=compare/(p.name+".pcm")
    cmd(V,p,raw)
    full=raw.read_bytes()
    assert full and len(full)%8==0 and any(full),p
    if reference is not None:
        if full!=reference:
            x=array('i',full)
            y=array('i',reference)
            raise AssertionError((p,len(full),len(reference),max(abs(a-b) for a,b in zip(x,y))))
    if exact_seek:
        for pos in (3,len(full)//17,len(full)//8-31):
            out=root/(p.name+f'.seek{pos}')
            cmd(V,p,out,pos,2897)
            assert full[pos*8:8*(pos+2897)]==out.read_bytes(),(p,pos)
    print("OK",p.name,len(full)//8,"frames",flush=True)
    return full

def reject(p,data):
    p.write_bytes(data)
    cmd(V,p,root/(p.name+".bad"),ok=False)

def lc3():
    for rate,ch,hr,d,br in [
        (8000,1,0,10,32000),(16000,1,0,7.5,40000),(24000,2,0,10,96000),
        (32000,2,0,7.5,160000),(48000,2,0,7.5,320000),(48000,2,0,10,640000),
        (48000,2,0,5,320000),(48000,2,0,2.5,352000),
        (48000,2,1,2.5,416000),(48000,2,1,5,512000),(48000,2,1,10,768000),
        (96000,2,1,2.5,1056000),(96000,2,1,5,1104000),(96000,2,1,10,992000),
    ]:
        x=source(rate,ch,24,True)
        p=root/f"{rate}_{d}_{br}.{'lc3plus' if hr or d<7.5 else 'lc3'}"
        cmd(T/'elc3','-b',br,'-m',d,*(["-H"] if hr else []),x,p)
        gold=p.with_suffix(".ref.wav")
        cmd(T/'dlc3','-b',24,p,gold)
        check(p,dual(gold),arm=True)
    b=p.read_bytes()
    reject(root/'empty.lc3',b[:18])
    reject(root/'mode.lc3',b[:12]+b'\1\0'+b[14:])
    reject(root/'packet.lc3',b[:20]+b'\xff\xff'+b[22:])
    reject(root/'rate.lc3',b[:4]+b'\x01\x01'+b[6:])

def wv():
    for hz,ch,depth,level in [(44100,1,8,'-f'),(48000,2,16,'-f'),(44100,1,24,'-h'),
                                (48000,2,24,'-hh'),(96000,2,24,'-h'),(48000,2,32,'-h')]:
        x=source(hz,ch,depth,True)
        p=root/f"wv{hz}_{ch}_{depth}.wv"
        cmd(T/'wavpack','-q','-b4','-c',level,x,'-o',p)
        original=dual(x)
        check(p,original,arm=True)
        # A single SD card may be used in both machines. Only the old model
        # should switch to the uncorrected stream for costly stereo files.
        old=root/(p.name+'.old')
        cmd(V,p,old,env={**os.environ,'OLD_3DS':'1'})
        if ch==2 and depth>16:
            bare=root/('plain-'+p.name)
            shutil.copyfile(p,bare)
            plain=check(bare)
            assert plain!=original and old.read_bytes()==plain,p
        else:
            assert old.read_bytes()==original,p
        if depth==16:
            alone=root/'alone.wv'
            shutil.copyfile(p,alone)
            hybrid=check(alone)
            assert hybrid!=original
            a=p.with_suffix('.wvc').read_bytes()
            reject(root/'orphan.wvc',a)
            upper=root/'upper.WV'
            shutil.copyfile(p,upper)
            upper.with_suffix('.WVC').write_bytes(a)
            check(upper,original)
            for k in [16,20,24,80]:
                bad=root/f'wrong{k}.wv'
                shutil.copyfile(p,bad)
                bad.with_suffix('.wvc').write_bytes(a[:k]+bytes([a[k]^1])+a[k+1:])
                cmd(V,bad,root/(bad.name+'.pcm'),ok=False)
            partial=root/'cut.wv'
            shutil.copyfile(p,partial)
            partial.with_suffix('.wvc').write_bytes(a[:-24])
            cmd(V,partial,root/'partial.pcm',ok=False)

def transport():
    x=source(48000)
    loas=root/'sync.loas'
    ff(x,'-b:a','160k','-c:a','aac','-f','latm',loas)
    raw=check(loas)
    ref=pcm(loas)
    a,b=array('i',raw),array('i',ref)
    assert len(a)==len(b)
    snr=10*math.log10(sum(v*v for v in b)/max(1,sum((l-r)**2 for l,r in zip(a,b))))
    print('LOAS decoder agreement',round(snr,1),'dB',flush=True)
    assert snr>107
    data=loas.read_bytes()
    pieces=[]
    while data:
        n=int.from_bytes(data[1:3],'big')&8191
        pieces.append(data[3:3+n])
        data=data[3+n:]
    latm=root/'payload.latm'
    latm.write_bytes(b''.join(pieces))
    check(latm,raw)
    reject(root/'reuse.latm',pieces[1])
    reject(root/'truncated.loas',loas.read_bytes()[:20])
    reject(root/'unsafe.latm',b'\xff'*65535)
    for ext,dialect in [('3gp','3gp'),('3ga','3gp'),('3g2','3g2')]:
        p=root/('recording.'+ext)
        ff(x,'-c:a','aac','-b:a','144k','-f',dialect,p)
        check(p)
    mmf=root/'recording.mmf'
    ff(source(16000),'-ar','11025','-ac','1','-c:a','adpcm_yamaha','-f','mmf',mmf)
    check(mmf,ff(mmf,'-af','pan=stereo|c0=c0|c1=c0','-f','s32le','-'))
    df=root/'literal.dfpwm'
    ff(x,'-ac','1','-c:a','dfpwm','-f','dfpwm',df)
    check(df)
for group in sys.argv[2:] or ['lc3','wv','transport']:
    {'lc3':lc3,'wv':wv,'transport':transport}[group]()
