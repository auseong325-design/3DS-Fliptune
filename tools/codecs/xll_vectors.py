# SPDX-License-Identifier: GPL-3.0-only
"""Generate controlled non-musical DTS-HD/XLL test vectors from isolated pulses.
No input files are used. Only the optional lossy core is encoded by FFmpeg.
Pass a fresh output directory. FFmpeg and FFprobe are needed for reference
decoding. Set VERIFY to the full codec_verify example for end-to-end checks.
Syntax: ETSI TS 102 114 v1.5.1 clauses 7 and 8.
"""
from pathlib import Path
import argparse
import os
import json
import array
import binascii
import random
import struct
import subprocess
import sys
import zlib

ROOT = None
FREQ = {32_000: 2, 44_100: 6, 48_000: 12, 88_200: 7, 96_000: 13}

class Bits:
    def __init__(self):
        self.v = []

    def add(self, n, x):
        assert n >= 0 and 0 <= x < 1 << n, (n, x)
        if n:
            self.v.append(format(x, f'0{n}b'))
        return self

    def signed(self, n, value):
        return self.add(n, 2*value if value >= 0 else -2*value-1)

    def data(self, size=None):
        s=''.join(self.v)
        n=(len(s)+7)//8 if size is None else size
        assert n*8 >= len(s), (n,len(s))
        return int(s.ljust(n*8,'0'), 2).to_bytes(n,'big')

def crc(payload, skip=0):
    word=binascii.crc_hqx(payload[skip:], 0xffff)
    out=payload+struct.pack('>H',word)
    assert binascii.crc_hqx(out[skip:],0xffff)==0
    return out

def wrap_xll(payload,ch,depth,hz,core,wide=False):
    """DTS extension substream, one presentation, one selected audio asset."""
    width=20 if wide else 16
    # Coding mode 1 is exclusively XLL. Mode 0 also carries a core mask.
    asset=Bits().add(9,15).add(3,0).add(3,0)
    asset.add(5,depth-1).add(4,FREQ[hz]).add(8,ch-1)
    asset.add(1,1)
    if ch>2: asset.add(1,0)
    asset.add(1,1).add(2,0).add(4,{2:2,6:15}[ch]).add(3,0)
    asset.add(2,0)
    if core: asset.add(2,0).add(12,0x201)
    else: asset.add(2,1)
    asset.add(width,len(payload)-1).add(1,1).add(4,0)
    asset.add(5,0).add(1,0).add(width,0).add(3,0).add(2,0)
    desc=asset.data(16)
    header_size=36
    ref={32000:0,44100:1,48000:2,88200:1,96000:2}[hz]
    h=Bits().add(32,0x64582025).add(8,0).add(2,0).add(1,wide)
    h.add(12 if wide else 8,header_size-1).add(width,header_size+len(payload)-1)
    h.add(1,1).add(2,ref).add(3,0).add(1,0).add(6,0)
    h.add(1,1).add(8,1).add(1,0).add(width,len(payload)-1)
    h.add(8*len(desc),int.from_bytes(desc,'big')).add(1,int(core))
    if core: h.add(5,0)
    return crc(h.data(header_size-2),5)+payload

def channel_header(ch,depth,hz,residual,predict,split):
    # The XLL position mask has one bit per channel (C L R Ls Rs LFE).
    out=Bits().add(10,15).add(4,ch-1).add(ch,0 if residual else (1<<ch)-1)
    out.add(5,depth-1).add(5,depth-1).add(4,FREQ[hz]).add(4,0)
    out.add(1,1).add(1,0).add(1,1).add(1,1)
    out.add(6,{2:6,6:63}[ch])
    out.add(1,0).add(ch*4,0)
    for _ in range(ch): out.add(2,predict)
    if split:
        out.add(16,128*ch*split//8)
        for _ in range(ch): out.add(4,split)
        out.add(4*ch,0)
    return crc(out.data(14))

def segment(planes,depth,index,rice):
    bits=5 if depth>16 else 4
    s=Bits()
    if index: s.add(1,0)
    s.add(1,1).add(1,int(rice))
    if not index: s.add(bits,0)
    folded=[2*x if x>=0 else -2*x-1 for data in planes for x in data]
    peak=max(folded)
    n=max(2,peak.bit_length())
    if rice:
        k=max(0,n-7)
        s.add(bits,k)
        for x in folded:
            s.add((x>>k)+1,1).add(k,x&((1<<k)-1))
    else:
        s.add(bits,n-1)
        for x in folded:s.add(n,x)
    return s.data()

def xll(planes,depth,hz,residual=False,rice=False,predict=0,split=0):
    ch=len(planes)
    order={2:[0,1],6:[2,0,1,4,5,3]}[ch]
    samples=len(planes[0])
    assert samples in (512,1024)
    size=128
    nseg=samples//size
    coded=[planes[k] for k in order]
    if split:
        assert ch==2 and not residual and not predict
        low=[[x&((1<<split)-1) for x in v] for v in coded]
        coded=[[x>>split for x in v] for v in coded]
    for _ in range(predict):
        coded=[[v[0]]+[a-b for a,b in zip(v[1:],v)] for v in coded]
    band=[segment([v[i*size:(i+1)*size] for v in coded],depth,i,rice) for i in range(nseg)]
    if split:
        for i in range(nseg):
            suffix=Bits()
            for v in low:
                for x in v[i*size:(i+1)*size]: suffix.add(split,x)
            band[i]=crc(band[i])+crc(suffix.data())
    nav=crc(b''.join(struct.pack('>H',len(v)-1) for v in band))
    chdr=channel_header(ch,depth,hz,residual,predict,split)
    body=chdr+nav+b''.join(band)
    body+=bytes((-len(body))%4)
    header=Bits().add(32,0x41a29547).add(4,0).add(8,15)
    header.add(5,15).add(16,16+len(body)-1).add(4,0)
    header.add(4,nseg.bit_length()-1).add(4,size.bit_length()-1)
    header.add(5,15).add(2,2 if split else 0).add(1,int(bool(split))).add(5,5)
    if split: header.add(4,0)
    return crc(header.data(14),4)+body

def packets_file(packets,ch,hz,frames):
    return (struct.pack('<4s7I',b'FPK1',17,hz,ch,len(packets),frames,max(map(len,packets)),0)
            +b''.join(struct.pack('<I',len(p))+p for p in packets))

def interleave(channels):
    return [v for frame in zip(*channels) for v in frame]

def s32(values):
    data=array.array('i',values)
    assert data.itemsize==4
    if sys.byteorder!='little':data.byteswap()
    return data.tobytes()

def run(args,data):
    return subprocess.run(['ffmpeg','-hide_banner','-loglevel','error','-nostdin',*args],input=data,stdout=subprocess.PIPE,check=True).stdout

def make_core(planes,depth,hz):
    # Encode only our own pulses. Reconstruct the exact fixed-point core
    # so the independently generated residual can cancel its quantization.
    ch=len(planes)
    assert hz==48000 and ch in (2,6)
    pcm=s32(x<<(32-depth) for x in interleave(planes))
    layout='stereo' if ch==2 else '5.1(side)'
    raw=run(['-f','s32le','-ar',str(hz),'-ac',str(ch),'-channel_layout',layout,'-i','pipe:0',
        '-c:a','dca','-strict','-2','-b:a','768000' if ch==2 else '1536000','-f','dts','pipe:1'],pcm)
    frames=[]
    while raw:
        assert raw[:4]==b'\x7f\xfe\x80\x01'
        n=((int.from_bytes(raw[5:8],'big')>>4)&0x3fff)+1
        assert 96<=n<=len(raw)
        frames.append(raw[:n]+bytes((-n)%4))
        raw=raw[n:]
    assert len(frames)*512==len(planes[0]),len(frames)
    fixed=run(['-flags','+bitexact','-core_only','1','-f','dts','-i','pipe:0','-f','s32le','pipe:1'],b''.join(frames))
    assert len(fixed)==len(pcm)
    decoded=struct.unpack('<%di'%(len(fixed)//4),fixed)
    shift=24-depth
    rounding=(1<<(shift-1)) if shift else 0
    assert all(x%256==0 for x in decoded)
    residual=[[x-(((y>>8)+rounding)>>shift) for x,y in zip(v,decoded[c::ch])] for c,v in enumerate(planes)]
    return frames,residual,fixed

def signals(ch,n,depth):
    rng=random.Random(12434677+ch*73+depth)
    top=(1<<(depth-3))-1
    rows=[[0]*n for _ in range(ch)]
    # Pulse trains of varying intervals, positions and signed amplitudes.
    for c,row in enumerate(rows):
        p=4+c*7
        while p<n:
            row[p]=rng.randint(-top,top)
            p+=rng.randrange(17,109)
    return rows

def m4a(packets,hz,ch,depth,per_packet,core,*,forced=None,change=None):
    """One non-fragmented audio track. See ETSI TS 102 114, annex E."""
    def u32(*n):return struct.pack('>'+str(len(n))+'I',*n)
    def u16(*n):return struct.pack('>'+str(len(n))+'H',*n)
    def box(tag,*fields):
        body=b''.join(fields)
        return u32(8+len(body))+tag.encode('ascii')+body
    count=len(packets)
    total=count*per_packet
    kind=forced or ('dtsh' if core else 'dtsl')
    core_len=((int.from_bytes(packets[0][5:8],'big')>>4)&0x3fff)+1 if core else 0
    avg=sum(map(len,packets))*8*hz//total
    peak=max(map(len,packets))*8*hz//per_packet
    config=Bits().add(32,hz).add(32,peak).add(32,avg).add(8,depth)
    config.add(2,{512:0,1024:1}[per_packet]).add(5,14 if core else 17)
    config.add(1,int(core and ch==6)).add(6,{2:2,6:9}[ch] if core else 31).add(14,core_len)
    config.add(1,0).add(3,0).add(16,{2:2,6:15}[ch]).add(8,0)
    base={96000:48000,88200:44100}.get(hz,hz)
    sample=box(kind,bytes(6),u16(1),u32(0,0),u16(ch,16,0,0),u32(base<<16),box('ddts',config.data(20)))
    first=box('ftyp',b'M4A ',u32(512),b'M4A isomiso2')
    chunks=list(packets)
    if change is not None:
        which,alternate=change
        chunks[which]=alternate
    data=box('mdat',*chunks)
    stbl=box('stbl',box('stsd',u32(0,1),sample),
        box('stts',u32(0,1,count,per_packet)),box('stsc',u32(0,1,1,count,1)),
        box('stsz',u32(0,0,count,*map(len,chunks))),box('stco',u32(0,1,len(first)+8)))
    mdia=box('mdia',box('mdhd',u32(0,0,0,hz,total,0)),box('hdlr',u32(0,0),b'soun',u32(0,0,0),b'\0'),
        box('minf',box('smhd',u32(0,0)),box('dinf',box('dref',u32(0,1),box('url ',u32(1)))),stbl))
    matrix=u32(65536,0,0,0,65536,0,0,0,0x40000000)
    tkhd=box('tkhd',u32(3,0,0,1,0,total,0,0,0,0x1000000),matrix,u32(0,0))
    mvhd=box('mvhd',u32(0,0,0,hz,total,65536,0x1000000,0,0),matrix,bytes(24),u32(2))
    return first+data+box('moov',mvhd,box('trak',tkhd,mdia))


def generate(name,ch=2,depth=16,hz=48000,count=16,core=False,rice=False,predict=0,wide=False,split=0):
    span=1024 if hz>48000 else 512
    frames=count*span
    original=signals(ch,frames,depth)
    ref=s32(x<<(32-depth) for x in interleave(original))
    if core:
        lossy,sig,base=make_core(original,depth,hz)
        assert base!=ref and any(base)
        (ROOT/(name+'.core.dts')).write_bytes(b''.join(lossy))
        (ROOT/(name+'.core.fpk')).write_bytes(packets_file(lossy,ch,hz,frames))
        (ROOT/(name+'.core.ref.s32')).write_bytes(base)
    else:
        lossy=[b'']*count
        sig=original
    packets=[]
    for i in range(count):
        planes=[v[i*span:(i+1)*span] for v in sig]
        frame=xll(planes,depth,hz,core,rice,predict,split)
        packets.append(lossy[i]+wrap_xll(frame,ch,depth,hz,core,wide))
    (ROOT/(name+'.dtshd')).write_bytes(b''.join(packets))
    (ROOT/(name+'.ref.s32')).write_bytes(ref)
    (ROOT/(name+'.fpk')).write_bytes(packets_file(packets,ch,hz,frames))
    print(name,'bytes',sum(map(len,packets)),'packets',count,'frames',frames,'channels',ch,'depth',depth,'rate',hz)
    (ROOT/(name+'.m4a')).write_bytes(m4a(packets,hz,ch,depth,span,core))
    verify(name,ch,depth,hz,core,ref,b''.join(packets))
    if name in ('stereo16','residual24','split24'):
        rejection_tests(name,packets,hz,ch,depth,span,core)
    return packets,ref


def f32(v):
    return struct.unpack('<f',struct.pack('<f',v))[0]

def downmix(full):
    # Independent evaluation of the existing normalized stereo output.
    # Raw FFmpeg channels are L R C LFE Ls Rs. LFE is omitted in stereo.
    k=f32(2**-.5)
    norm=f32(1.0/f32(f32(1.0+k)+k))
    out=bytearray()
    for left,right,center,lfe,ls,rs in struct.iter_unpack('<6i',full):
        def channel(main,rear):
            mixed=f32(f32(main+f32(center*k))+f32(rear*k))
            return max(-2147483648,min(int(f32(mixed*norm)),2147483647))
        out.extend(struct.pack('<2i',channel(left,ls),channel(right,rs)))
    return bytes(out)

def compare(label,actual,expected):
    if expected==actual:return
    if len(actual)!=len(expected):raise AssertionError((label,len(actual),len(expected)))
    mismatches=[(p,x[0],y[0]) for p,(x,y) in enumerate(zip(struct.iter_unpack('<i',actual),struct.iter_unpack('<i',expected))) if x!=y]
    raise AssertionError((label,'mismatches',len(mismatches),'first',mismatches[0],'peak',max(abs(y-x) for _,x,y in mismatches)))


def verify(name,ch,depth,hz,core,original,data):
    flags=['-v','error','-err_detect','crccheck+explode','-f','dts','-i','pipe:0']
    info=subprocess.check_output(['ffprobe',*flags,'-show_entries','stream=profile,channels,sample_rate,bits_per_raw_sample','-of','json'],input=data)
    meta=json.loads(info)['streams'][0]
    assert (meta['profile'],int(meta['sample_rate']),meta['channels'],int(meta['bits_per_raw_sample']))==('DTS-HD MA',hz,ch,depth),meta
    decoded=subprocess.check_output(['ffmpeg',*flags,'-f','s32le','pipe:1'],input=data)
    compare(name+' all channels',decoded,original)
    mp4=ROOT/(name+'.m4a')
    # Use a seekable file for mdat before moov.
    compare(name+' MP4 channels',run(['-err_detect','crccheck+explode','-i',mp4,'-f','s32le','pipe:1'],b''),original)
    expected=downmix(original) if ch==6 else original
    (ROOT/(name+'.stereo.s32')).write_bytes(expected)
    if core:
        fixed=run(['-flags','+bitexact','-core_only','1','-f','dts','-i','pipe:0','-f','s32le','pipe:1'],data)
        compare(name+' separate core',fixed,(ROOT/(name+'.core.ref.s32')).read_bytes())
        assert fixed!=original
    print(f'  verified {len(original)//(ch*4)} frames, input CRC32 {zlib.crc32(original):08x}, stereo {zlib.crc32(expected):08x}',flush=True)
    exe=os.environ.get('VERIFY')
    if not exe:return
    path=ROOT/(name+'.dtshd')
    def decode(src,mark,offset=0,limit=None,old=False,lossless=True):
        dest=ROOT/(name+'.'+mark+'.pcm')
        env=dict(os.environ)
        env.pop('OLD_3DS',None)
        if old:env['OLD_3DS']='1'
        args=[exe,src,dest]
        if limit is not None:args.extend([str(offset),str(limit)])
        result=subprocess.run(args,env=env,capture_output=True,timeout=90)
        assert result.returncode==0,(args,result.stderr)
        tag=b'Xll ' if lossless else b'Dts '
        assert tag in result.stderr,result.stderr
        return dest.read_bytes()
    for src,marker in [(path,'raw'),(mp4,'mp4')]:
        compare(name+' app '+marker,decode(src,marker+'-full'),expected)
        for pos in (1,len(expected)//16,len(expected)//8-41):
            compare(name+' seek '+marker,decode(src,marker+'-at'+str(pos),pos,320),expected[pos*8:(pos+320)*8])
    if core:
        fallback=decode(ROOT/(name+'.core.dts'),'core',old=True,lossless=False)
        assert fallback!=expected
        for src,marker in [(path,'raw'),(mp4,'mp4')]:
            if ch==6:
                compare(name+' legacy stream '+marker,decode(src,'legacy-'+marker,old=True,lossless=False),fallback)
            else:
                compare(name+' legacy lossless '+marker,decode(src,'legacy-'+marker,old=True),expected)

def rejection_tests(name,packets,hz,ch,depth,span,core):
    """A DTS sample entry cannot override a bad or missing XLL payload."""
    original=packets[1]
    at=original.index(b'\x41\xa2\x95\x47')
    def corrupt(pos):
        b=bytearray(original)
        b[pos]^=1
        return bytes(b)
    variants={'header':corrupt(at+9),'navi':corrupt(at+34),'cut':original[:-1],
              'joined':original+packets[2]}
    if core:
        variants['just-core']=original[:at-36]
    else:
        variants['first-cut']=original[:36]
        other=xll(signals(ch,span,24 if depth==16 else 16),24 if depth==16 else 16,hz)
        variants['different-depth']=wrap_xll(other,ch,24 if depth==16 else 16,hz,False)
    if name=='split24':
        variants['msb-crc']=corrupt(at+58)
        variants['lsb-crc']=corrupt(len(original)-12)
    exe=os.environ.get('VERIFY')
    for label,payload in variants.items():
        index=0 if label=='first-cut' else 1
        out=ROOT/('reject-'+name+'-'+label+'.m4a')
        out.write_bytes(m4a(packets,hz,ch,depth,span,core,change=(index,payload)))
        if exe:
            env=dict(os.environ)
            env.pop('OLD_3DS',None)
            result=subprocess.run([exe,out,out.with_suffix('.pcm')],env=env,capture_output=True,timeout=90)
            assert result.returncode==1 and any(k in result.stderr for k in (b'Bad(',b'Short',b'Unsupported(')),(out,result.stderr)


def main():
    global ROOT
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory',type=Path)
    parser.add_argument('--count',type=int,default=16,help='packets per vector, 12 to 128')
    args=parser.parse_args()
    if not 12<=args.count<=128:parser.error('expected 12 to 128 packets')
    ROOT=args.directory
    ROOT.mkdir(parents=True,exist_ok=False)
    def make(name,**options):
        generate(name,count=args.count,**options)
    make('stereo16')
    make('stereo20',depth=20,hz=44100)
    make('stereo24',depth=24)
    make('surround24',ch=6,depth=24)
    make('rice24',depth=24,rice=True,predict=1,wide=True)
    make('split24',depth=24,split=4)
    make('high96',depth=24,hz=96000,wide=True)
    make('residual16',depth=16,core=True)
    make('residual24',depth=24,core=True)
    make('residual51',ch=6,depth=24,core=True)
    make('residualrice',depth=24,core=True,rice=True,predict=2)

if __name__=='__main__':
    main()
