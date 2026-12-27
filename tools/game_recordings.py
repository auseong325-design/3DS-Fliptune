# SPDX-License-Identifier: MIT
"""Generated comparisons. Build the ft-media record example and put vgmstream in the worker target directory."""
import os,subprocess as sp,struct,wave
from pathlib import Path
top=Path(os.environ['CARGO_TARGET_DIR'])
cli=top/'vgmstream/build/cli/vgmstream-cli'
reader=top/'debug/examples/record'
os.chdir(top)
def le(*a):return struct.pack('<%dI'%len(a),*a)
def be(*a):return struct.pack('>%dI'%len(a),*a)
def chunk(key,b):return key+le(len(b))+b
def riff(b,tag=1):
 fmt=struct.pack('<HHIIHH',tag,1,32000,64000,2 if tag==1 else 36,16 if tag==1 else 4)
 if tag==2:fmt+=bytes(8)
 return chunk(b'RIFF',b'WAVE'+chunk(b'fmt ',fmt)+chunk(b'data',b))
def compare(name,b,num=1):
 Path(name).write_bytes(b)
 ref=sp.run([cli,'-i','-s',str(num),'-o','out.wav',name],capture_output=True)
 if ref.returncode:raise ValueError((name,ref.stderr[:120]))
 with wave.open('out.wav','rb') as w:
  frame=w.getnchannels()*2;pcm=w.readframes(w.getnframes())
 for pos in (0,113,2137,len(pcm)//frame-1):
  if pos>=len(pcm)//frame:continue
  x=sp.run([reader,name+'*'+str(num),str(pos)],capture_output=True)
  if x.returncode:raise ValueError((name,x.stderr[:190]))
  want=pcm[pos*frame:]
  if x.stdout!=want:
   i=next((i for i,(a,b) in enumerate(zip(x.stdout,want)) if a!=b),min(len(want),len(x.stdout)))
   raise ValueError((name,pos,len(x.stdout),len(want),i,x.stdout[i:i+8],want[i:i+8]))
 print(name,'ok',len(pcm)//frame)
pcm=bytes((i*17+(i>>7))%256 for i in range(64000))
def banks():
 global pcm
 mode=struct.pack('<Q',14+(32000<<34))
 b=b'FSB5'+le(1,2,16,16,128000,2)+bytes(32)+mode+struct.pack('<Q',14+(2000<<7)+(32000<<34))+le(8,12)+b'One\0Two\0'+bytes(64000)+pcm
 compare('multi.fsb',b,2)
 for v,n in [(3,64),(4,80)]:
  h=struct.pack('<H',n)+b'One'+bytes(27)+le(32000,len(pcm),0,31999,0x31,32000)+bytes(6)+b'\x01\x00'+bytes(n-64)
  compare('old%d.fsb'%v,b'FSB'+str(v).encode()+le(1,n,len(pcm),v<<16,0)+bytes(24 if v==4 else 0)+h+pcm)
 w=riff(pcm)
 compare('pcm.wem',w)
 compare('ima.wem',riff((bytes([1,2,3,0])+bytes(range(32)))*500,2))
 compare('test.bnk',chunk(b'BKHD',le(120,2,0,0,0))+chunk(b'DIDX',le(7,0,len(w),9,len(w),len(w)))+chunk(b'DATA',w*2),2)
 compare('test.awb',b'AFS2'+bytes([1,4,2,0])+le(1,32)+bytes(2)+le(32,32+len(w))+bytes(6)+w)
 compare('test.sgd',b'SGXD'+le(0,88,0x80000000+len(pcm))+chunk(b'WAVE',le(0,1,0,0,0x101,32000,0,0,0,0,32000,0xffffffff,0xffffffff,len(pcm),0,len(pcm)))+pcm)
 b=b'WBND'+le(46,44,52,96,148,24,0,0,172,16,188,len(pcm))+le(0x10000,1)+b'Music'+bytes(59)+le(24,16,1,0,0,0)+le(32000<<4,0x81000004+(32000<<5),0,len(pcm),0,0)+b'Tone'+bytes(12)+pcm
 compare('test.xwb',b)
def singles():
 dsp=(b'\x02\x1F\x45\x82\x45\x66\x80\x13')*2000
 ps=(b'\x18\x00'+bytes(range(14)))*1000
 n=28000
 for v in (3,4,5):
  for ty in (2,3,4):
   b=b'\x80\x00\x00\x3c'+bytes([ty,18,4,1])+be(32000,32000)+bytes([1,244,v,0])+bytes(38)+b'(c)CRI'+(bytes([0,7])+bytes(range(16)))*1000
   compare('v%d-%d.adx'%(v,ty),b)
 b=b'IDSP'+be(0,1,28000,n,0,0,8,48,96,144,len(dsp))+be(n,32000,28000,0,2,31999,2)+bytes(35)+b'\x02'+bytes(32)+dsp
 compare('test.idsp',b)
 b=b' HALPST\0'+be(28000,1,0,2,31999,2)+bytes(96)+be(len(dsp),31999,0xffffffff)+bytes(20)+dsp
 compare('test.hps',b)
 b=b'MADP'+le(3,1+256*65536,n,28000,0,0,92,len(dsp))+bytes(56)+dsp
 compare('test.mca',b)
 b=b'KTSS'+le(128+len(dsp))+bytes(24)+le(65538,96,257,28000,n)+bytes(76)+dsp
 compare('test.ktss',b)
 b=b'BNS '+be(0xfeff0100,136+len(dsp),0x200002,32,96,128,len(dsp)+8)+b'INFO'+be(96,256,28000<<16,0,n,20,24,0,36,0)+bytes(52)+b'DATA'+be(len(dsp)+8)+dsp
 compare('test.bns',b)
 b=b'SShd'+le(24,16,28000,1,16,0xffffffff,0xffffffff)+b'SSbd'+le(len(ps))+ps
 compare('test.ads',b)
 compare('test.ss2',b)
 compare('test.msf',b'MSF\x01'+be(3,1,len(ps),28000,0)+bytes(40)+ps)
 compare('test.vgs',b'VgS!'+le(2,28000,1000)+bytes(112)+ps)
 compare('test.xvag',b'XVAG'+le(80)+bytes(24)+chunk(b'fmat',le(1,6,n,n,1,28000,len(ps)))+bytes(12)+ps)

def packets(name, encoder):
 sp.run(['ffmpeg','-v','error','-y','-f','lavfi','-i','sine=f=213:r=48000:d=6.38',
         '-ac','2','-c:a',encoder,name],check=True)
 raw=Path(name).read_bytes()
 result=[];buf=b''
 while raw:
  n=raw[26];lengths=raw[27:27+n];raw=raw[27+n:]
  for x in lengths:
   buf+=raw[:x];raw=raw[x:]
   if x<255:result.append(buf);buf=b''
 return result

def inline(setup):
 # Take the time transform out of a standard setup to make a Wwise v38 file.
 b=int.from_bytes(setup[7:],'little');pos=0
 def get(n):
  nonlocal pos
  pos+=n
  return (b>>(pos-n))&((1<<n)-1)
 for _ in range(get(8)+1):
  assert get(24)==0x564342
  dim=get(16);count=get(24)
  if get(1):
   get(5);todo=count
   while todo:todo-=get(todo.bit_length())
  elif get(1):
   for _ in range(count):
    if get(1):get(5)
  else:pos+=count*5
  mode=get(4)
  if mode:
   pos+=64;bits=get(4)+1;pos+=1
   values=count*dim if mode==2 else int(count**(1/dim)+1.e-7)
   pos+=bits*values
 cut=pos
 assert get(22)==0
 code=(b&((1<<cut)-1))|((b>>pos)<<cut)
 return code.to_bytes((code.bit_length()+7)//8,'little')

def compressed():
 frames=306240
 ps=packets('audio.opus','libopus')
 skip=int.from_bytes(ps[0][10:12],'little')
 a=ps[2:]
 nx=b''.join(be(len(p),0)+p for p in a)
 h=le(0x80000001,24,512,48000,56,0,32,skip,0x80000003,16,0,frames,0,0,0x80000004,len(nx))
 Path('test.lopus').write_bytes(h+nx)
 Path('test.nop').write_bytes(b'sadf'+le(len(nx)+len(h)+128)+b'opus'+le(1)+b'head'+le(128,2,128,len(h)+len(nx),48000,frames)+bytes(84)+h+nx)
 fmt=struct.pack('<HHIIHHHHIIIHBB',0x3041,2,48000,0,0,0,18,960,3,frames,len(a),skip,1,0)
 Path('opus.wem').write_bytes(chunk(b'RIFF',b'WAVE'+chunk(b'fmt ',fmt)+chunk(b'seek',b''.join(struct.pack('<H',len(p))for p in a))+chunk(b'data',b''.join(a))))
 Path('opus.ktss').write_bytes(b'KTSS'+le(128+len(nx))+bytes(24)+le(9,96,513,48000,frames,0,0,0,128,len(nx))+bytes(16)+le(skip)+bytes(36)+nx)
 ps=packets('audio.ogg','libvorbis')
 for wide in (True,False):
  def wrap(x):return struct.pack('<II' if wide else '<HI',len(x),0)+x
  setup=b''.join(map(wrap,ps[:3])) if wide else wrap(inline(ps[2]))
  data=setup+b''.join(map(wrap,ps[3:]))
  fmt=struct.pack('<HHIIHHH',0xffff,2,48000,0,0,0,0)
  v=le(frames)+bytes(20)+le(0,len(setup))
  v+=bytes(8) if wide else bytes(16)+bytes([ps[0][28]&15,ps[0][28]>>4,0,0])
  Path('wide.wem' if wide else 'inline.wem').write_bytes(chunk(b'RIFF',b'WAVE'+chunk(b'fmt ',fmt)+chunk(b'vorb',v)+chunk(b'data',data)))
 if (top/'debug/ft-songs').exists():
  for files in (['audio.opus','test.lopus','test.nop','opus.ktss','opus.wem'],['audio.ogg','wide.wem','inline.wem']):
   sp.run([top/'debug/ft-songs','from',*files],check=True)

def movie():
 block=be(896,896,0,880,800,1400)+bytes(72)+(bytes([3,0x21,0x67,0x48,0x87,0x12,0x45,0x43])*100)
 head=b'THP\0'+be(0x11000,len(block),1400,0x41f00000,20,len(block),20*len(block),48,0,96,96+19*len(block))
 head+=be(2,65536,0,0,0,320,240,0,1,28000,28000,1)
 name='movie.thp'
 Path(name).write_bytes(head+block*20)
 sp.run([cli,'-i','-o','movie.wav',name],check=True,stdout=sp.DEVNULL)
 if (top/'debug/ft-songs').exists():
  sp.run([top/'debug/ft-songs','from','movie.wav',name],check=True)

def more_banks():
 # Free encoder, MPEG packets without an ID3 tag or a Xing frame.
 sp.run(['ffmpeg','-v','error','-y','-f','lavfi','-i','sine=f=290:r=32000:d=1',
         '-write_xing','0','-id3v2_version','0','-b:a','128k','song.mp3'],check=True)
 mp3=Path('song.mp3').read_bytes()
 Path('testmp3.fsb').write_bytes(b'FSB5'+le(1,1,8,0,len(mp3),11)+bytes(32)+struct.pack('<Q',14+(32000<<34))+mp3)
 songs=top/'debug/ft-songs'
 if songs.exists():
  sp.run([songs,'from','song.mp3','testmp3.fsb'],check=True)
  # Optional. Generate the clear stereo input with tools/game_hca.cs.
  if Path('test.hca').exists():
   b=Path('test.hca').read_bytes()
   Path('hca.awb').write_bytes(b'AFS2'+bytes([1,4,2,0])+le(1,32)+bytes(2)+le(32,32+len(b))+bytes(6)+b)
   sp.run([cli,'-i','-o','hca.wav','test.hca'],check=True,stdout=sp.DEVNULL)
   sp.run([songs,'from','hca.wav','test.hca','hca.awb'],check=True)

if __name__=='__main__':
 banks()
 singles()
 compressed()
 movie()
 more_banks()
