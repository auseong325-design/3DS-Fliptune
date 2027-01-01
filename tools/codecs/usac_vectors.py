#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Generate deterministic pulsed noise with the upstream libxaac encoder.
Compare full playback and four seeks to 24-bit reference output. Usage:
  VERIFY=.../codec_verify python3 usac_vectors.py PATH_TO_XAAC_TOOLS FRESH_DIRECTORY [--long]
Requires xaacenc and xaacdec in PATH_TO_XAAC_TOOLS. Creates no files outside the fresh directory.
"""
from pathlib import Path
import os, random, re, struct, subprocess as sp, sys, wave


def u32(*v):return struct.pack('>'+'I'*len(v),*v)
def u16(*v):return struct.pack('>'+'H'*len(v),*v)
def box(what,*fields):
    raw=b''.join(fields)
    return u32(len(raw)+8)+what.encode()+raw
def dsc(tag,data):
    n=len(data)
    return bytes([tag,128,128,128|n>>7,n&127])+data
def m4a(rate,ch,asc,packets,n):
    first=box('ftyp',b'M4A ',u32(512),b'M4A isomiso2')
    data=box('mdat',*packets)
    total=len(packets)*n
    d=dsc(5,asc)
    d=dsc(4,b'\x40\x15\0\0\0'+u32(96000,96000)+d)
    d=dsc(3,b'\x00\x01\x00'+d+dsc(6,b'\x02'))
    mp4a=box('mp4a',bytes(6),u16(1),u32(0,0),u16(ch,16,0,0),u32(rate<<16),box('esds',u32(0),d))
    stbl=box('stbl',box('stsd',u32(0,1),mp4a),
        box('stts',u32(0,1,len(packets),n)),box('stsc',u32(0,1,1,len(packets),1)),
        box('stsz',u32(0,0,len(packets),*map(len,packets))),box('stco',u32(0,1,len(first)+8)))
    mdia=box('mdia',box('mdhd',u32(0,0,0,rate,total,0)),box('hdlr',u32(0,0),b'soun',u32(0,0,0),b'\0'),
             box('minf',box('smhd',u32(0,0)),box('dinf',box('dref',u32(0,1),box('url ',u32(1)))),stbl))
    unity=u32(0x10000,0,0,0,0x10000,0,0,0,0x40000000)
    tkhd=box('tkhd',u32(3,0,0,1,0,total,0,0,0,0x1000000),unity,u32(0,0))
    mvhd=box('mvhd',u32(0,0,0,rate,total,65536,0x1000000,0,0),unity,bytes(24),u32(2))
    return first+data+box('moov',mvhd,box('trak',tkhd,mdia))
def fpk(codec,hz,ch,asc,pk):
    return struct.pack('<4s7I',b'FPK1',codec,hz,ch,len(pk),0,max(map(len,pk)),len(asc))+asc+bytes(-len(asc)%4)+b''.join(struct.pack('<I',len(x))+x for x in pk)
def run(label,hz,ch,cc,br,mode=1,rap=1300,seconds=4):
    src=f'{hz}-{ch}-{seconds}.wav'
    if not Path(src).exists():
        with wave.open(src,'wb') as w:
            w.setparams((ch,2,hz,0,'NONE',''))
            rnd=random.Random(hz+ch)
            for _ in range(seconds):
                w.writeframes(b''.join(struct.pack('<h',rnd.randrange(-6000,6001) if (i//ch)%(hz//10)>325 else 0) for i in range(hz*ch)))
    fn=f'{label}.bin'
    if not Path(fn).exists():
        cmd=[tools/'xaacenc',f'-ifile:{src}',f'-ofile:{fn}','-aot:42',f'-usac:{mode}',f'-ccfl_idx:{cc}',f'-br:{br}',f'-rap:{rap}','-drc:0','-tns:1']
        Path(f'{label}.log').write_bytes(sp.run(cmd,check=True,capture_output=True,timeout=max(35,3*seconds)).stdout)
    b=Path(fn).read_bytes()
    assert b,(label,'encoder output')
    hdr=Path(label+'.txt').read_text()
    extra=int(re.search(r'dec_info_init:(\d+)',hdr)[1])
    asc=b[:extra]
    pk=[]
    pos=extra
    for v in re.findall(r'stsz_size:(\d+)',hdr):
        size=int(v);pk.append(b[pos:pos+size]);pos+=size
    index=(int.from_bytes(asc[:5],'big')>>13)&7
    # The encoder can switch to a permitted ratio at this bitrate.
    assert index in range(5),(label,index,cc)
    n=[768,1024,2048,2048,4096][index]
    assert len(b)==pos
    Path(label+'.m4a').write_bytes(m4a(hz,ch,asc,pk,n))
    Path(label+'.fpk').write_bytes(fpk(2,hz,ch,asc,pk))
    ref=Path(label+'.ref.wav')
    sp.run([tools/'xaacdec','-ifile:'+fn,'-imeta:'+label+'.txt','-ofile:'+str(ref),'-mp4:1','-pcmsz:24'],
           capture_output=True,timeout=30,check=True)
    with wave.open(str(ref),'rb') as w:
        assert (w.getnchannels(),w.getsampwidth(),w.getframerate())==(ch,3,hz)
        raw=w.readframes(w.getnframes())
    expected=bytearray(len(raw)//(3*ch)*8)
    for channel in (0,1):
        for b in range(3):
            expected[channel*4+b+1::8]=raw[(channel%ch)*3+b::ch*3]
    assert len(expected)==len(pk)*n*8 and any(expected),label
    song=Path(label+'.m4a')
    for pos in (0,1,n*len(pk)//3,2*n*len(pk)//3,n*len(pk)-37):
        out=Path(label+f'-{pos}.s32')
        r=sp.run([verify,song,out,str(pos)],capture_output=True,timeout=35)
        assert r.returncode==0 and b'Usac ' in r.stderr,(label,pos,r.stderr)
        assert out.read_bytes()==expected[8*pos:],(label,pos)
    r=sp.run([verify,song,label+'.old'],env={**os.environ,'OLD_3DS':'1'},capture_output=True,timeout=12)
    assert r.returncode==1 and b'TooHeavy' in r.stderr,r.stderr
    for suffix,broken in [
        ('invalid',m4a(hz,ch,asc[:3],pk,n)),
        ('zero',m4a(hz,ch,asc,pk[:2]+[b'']+pk[3:],n)),
        ('limit',m4a(hz,ch,asc,pk[:2]+[bytes(8193)]+pk[3:],n)),
        ('short',song.read_bytes()[:-12]),
    ]:
        name=Path(label+'-'+suffix+'.m4a')
        name.write_bytes(broken)
        r=sp.run([verify,name,str(name)+'.s32'],capture_output=True,timeout=12)
        assert r.returncode==1,(label,suffix,r.stderr)
    print(label,hz,ch,'actual ccfl',index,'frame',n,'samples',len(expected)//8,'exact 24-bit and 4 seeks, old model + 4 invalid inputs rejected',flush=True)


CASES=[
    ('mid48',48000,2,3,64000),('m48',48000,1,3,48000),
    ('low24',24000,1,1,48000),('low32',32000,2,1,64000),
    ('st44',44100,2,3,96000),('low16',16000,1,0,24000),
    ('mixed',48000,2,3,48000,0),('voice',24000,1,1,24000,2),
    ('no-rap',48000,2,3,96000,1,-1),
    ('frac48',48000,2,2,48000),('esbr4',48000,2,4,32000),
]
if __name__=='__main__':
    tools=Path(sys.argv[1]).resolve(strict=True)
    verify=Path(os.environ['VERIFY']).resolve(strict=True)
    folder=Path(sys.argv[2])
    folder.mkdir()
    os.chdir(folder)
    os.environ.pop('OLD_3DS',None)
    if len(sys.argv)==4 and sys.argv[3]=='--long':
        run('long-rap',48000,2,3,96000,seconds=120)
        run('long-linear',44100,2,3,96000,rap=-1,seconds=120)
    elif len(sys.argv)==3:
        for case in CASES:
            run(*case)
    else:
        sys.exit(__doc__)
