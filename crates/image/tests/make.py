#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Run on Linux. PIL is an independent reader, tex3ds supplies the tile oracle."""
from pathlib import Path
import os
from math import gcd
import subprocess
import struct
import zlib
from PIL import Image, ImageDraw

os.chdir(Path(__file__).parent)
base = Path("data")
base.mkdir(exist_ok=True)
cases = []

def art(w, h):
    im = Image.new('RGB',(w,h))
    im.putdata([(x*225//w+15,y*200//h+30,(x+y)*220//(w+h)) for y in range(h) for x in range(w)])
    draw = ImageDraw.Draw(im)
    draw.ellipse((w//4,h//4,3*w//4,3*h//4),fill='#1c3440')
    draw.ellipse((3*w//8,3*h//8,5*w//8,5*h//8),fill='#fcaf57')
    return im

def case(name, im=None, side=24, **kwargs):
    src=base/name
    if im is not None:
        im.save(src,**kwargs)
    with Image.open(src) as pic:
        if pic.mode.startswith('I;16'):
            rgba=Image.frombytes('L',pic.size,bytes(v>>8 for v in pic.get_flattened_data())).convert('RGBA')
        else:
            rgba=pic.convert('RGBA')
        white=Image.new('RGB',pic.size,'white')
        white.paste(rgba,mask=rgba.getchannel('A'))
        w,h=pic.size
        x,y=[max(1,(d*side+max(w,h)//2)//max(w,h)) for d in (w,h)]
        # Align source and destination edges exactly for PIL's discrete BOX.
        # Separate axes so only one line direction grows at a time.
        ref=white.resize((w*(x//gcd(w,x)),h),Image.Resampling.NEAREST).resize((x,h),Image.Resampling.BOX)
        ref=ref.resize((x,h*(y//gcd(h,y))),Image.Resampling.NEAREST).resize((x,y),Image.Resampling.BOX)
        (base/(name+'.ref')).write_bytes(ref.tobytes())
        cases.append(f'{name} {w} {h} {x} {y}')

def chunk(tag, payload):
    return struct.pack('>I',len(payload))+tag+payload+struct.pack('>I',zlib.crc32(tag+payload))

def png(name,im,mode,depth,interlace,split=False):
    w,h=im.size
    data=bytearray()
    passes=[(0,0,8,8),(4,0,8,8),(0,4,4,8),(2,0,4,4),(0,2,2,4),(1,0,2,2),(0,1,1,2)] if interlace else [(0,0,1,1)]
    for x0,y0,dx,dy in passes:
        for y in range(y0,h,dy):
            if x0>=w:
                continue
            data.append(0)
            for x in range(x0,w,dx):
                for v in im.getpixel((x,y)):
                    data.extend([v]*(depth//8))
    z=zlib.compress(data)
    n=1 if split else len(z)
    payload=b''.join(chunk(b'IDAT',z[j:j+n]) for j in range(0,len(z),n))
    (base/name).write_bytes(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',w,h,depth,mode,0,0,interlace))+payload+chunk(b'IEND',b''))
    case(name)

def constant(name, sampling, levels, adobe=None, separate=False):
    # One MCU, no AC. Each symbol is coded in four bits (DC) or one (EOB).
    def segment(n,payload):
        return bytes([255,n])+struct.pack('>H',len(payload)+2)+payload
    data=b'\xff\xd8'
    if adobe is not None:
        data+=segment(238,b'Adobe'+bytes(6)+bytes([adobe]))
    data+=segment(219,bytes(1)+bytes([1])*64)
    dc=bytes([0,0,0,0,12])+bytes(12)+bytes(range(12))
    ac=bytes([16,1])+bytes(16)
    data+=segment(196,dc+ac)
    w,h=8*max(s>>4 for s in sampling),8*max(s&15 for s in sampling)
    ids=list(range(len(sampling)))
    components=b''.join(bytes([j+1,sampling[j],0]) for j in ids)
    data+=segment(193,struct.pack('>BHHB',8,h,w,len(ids))+components)
    for scan in ([[j] for j in ids] if separate else [ids]):
        data+=segment(218,bytes([len(scan)])+b''.join(bytes([j+1,0]) for j in scan)+bytes([0,63,0]))
        bits=''
        for j in scan:
            for k in range((sampling[j]>>4)*(sampling[j]&15)):
                v=(levels[j]-128)*8 if k==0 else 0
                n=abs(v).bit_length()
                bits+=format(n,'04b')
                if n:
                    bits+=format(v if v>0 else v+(1<<n)-1,f'0{n}b')
                bits+='0'
        bits+='1'*(-len(bits)%8)
        data+=int(bits,2).to_bytes(len(bits)//8,'big').replace(b'\xff',b'\xff\x00')
    (base/name).write_bytes(data+b'\xff\xd9')
    case(name,side=max(w,h))

constant('411.jpg',[0x41,17,17],[118,100,180])
constant('440.jpg',[0x12,17,17],[170,150,96])
constant('planes.jpg',[0x22,17,17],[127,83,159],separate=True)
constant('ycck.jpg',[17,17,17,17],[151,101,164,177],adobe=2)
t=art(16,16)
t.save(base/'tile.png')
(base/'tile.rgb').write_bytes(t.tobytes())
subprocess.run(['tex3ds','--raw','-f','rgb565','-z','none','-o',str(base/'tile.bin'),str(base/'tile.png')],check=True)
im=art(192,192)
for s in range(3):
    case(f'photo{s}.jpg',im,24*(2**s),subsampling=s,quality=60+s*15)
case('restart.jpg',im,48,restart_marker_blocks=5,quality=94)
case('grey.jpg',im.convert('L'),48)
case('inks.jpg',im.convert('CMYK'),24)
case('tiny.jpg',art(1,1),1)
case('prog.jpg',im,48,progressive=True,restart_marker_blocks=11)
case('dc.jpg',im,24,progressive=True)
case('dcsmall.jpg',art(384,384),17,progressive=True)
case('prgb.jpg',im,24,keep_rgb=True)
case('podd.jpg',art(117,83),38,progressive=True)
case('pinks.jpg',art(87,83).convert('CMYK'),24,progressive=True)
case('full.jpg',art(46,31),36,progressive=True,subsampling=0)
case('odd.jpg',art(117,83),38)
case('long.png',art(3,5000))
case('tiny.png',art(1,1),1)
im=art(77,61)
case('bgr.bmp',im)
case('indexed.bmp',im.quantize(16))
case('binary.bmp',im.convert('1'))
case('inter.gif',im.quantize(64),interlace=True,transparency=10)
case('plain.gif',im,interlace=False)
case('single.gif',art(1,1),1)
case('raw.png',im,compress_level=0)
for bits in (2,4,16):
    w,h=32,25
    raw=bytearray()
    for y in range(h):
        raw.append(0)
        for k in range(w*bits//8):
            raw.append((y*7+k*3)%256)
    head=struct.pack('>IIBBBBB',w,h,bits,0,0,0,0)
    name=f'g{bits}.png'
    (base/name).write_bytes(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',head)+chunk(b'IDAT',zlib.compress(raw))+chunk(b'IEND',b''))
    case(name)
case('grey.png',im.convert('L'),transparency=85)
case('key.png',im,transparency=(28,52,64))
case('la.png',im.convert('LA'))
png('rgb16.png',art(21,17),2,16,True)
png('la16.png',art(21,17).convert('LA'),4,16,False)
case('one.png',im.convert('1'))
for bits in [1,2,4,8]:
    case(f'pal{bits}.png',im.quantize(1<<bits),bits=bits,transparency=bytes([0,127]))
im.putalpha(im.getchannel('R'))
case('rgba.png',im)
png('sixteen.png',im,6,16,False)
png('adam.png',im,6,8,True)
png('pieces.png',art(13,11),2,8,True,True)
(base/'cases.txt').write_text('\n'.join(cases)+'\n',encoding='utf-8',newline='\n')

# Large cases and the contact sheet are disposable.
tmp=Path('../../../shots')
tmp.mkdir(exist_ok=True)
for name,w in [('big.jpg',3000),('med.jpg',1400),('photo.jpg',600),('big.png',3000)]:
    large=art(200,200).resize((w,w))
    if name.endswith('.png'):
        large.putalpha(large.getchannel('R'))
        large.save(tmp/name)
    else:
        large.save(tmp/name,quality=92,progressive=w>600,subsampling=2)
    with Image.open(tmp/name) as im:
        bg=Image.new('RGB',(w,w),'white')
        rgba=im.convert('RGBA')
        bg.paste(rgba,mask=rgba.getchannel('A'))
        n=256 if w==1400 else 128
        (tmp/(name+'.ref')).write_bytes(bg.resize((n,n),Image.Resampling.BOX).tobytes())

sheet=Image.new('RGB',(768,128*((len(cases)+5)//6)),'#e4e0d7')
for j,case_info in enumerate(cases):
    name,_,_,x,y=case_info.split()
    path=tmp/(name+'.rgb')
    if not path.exists():
        break
    im=Image.frombytes('RGB',(int(x),int(y)),path.read_bytes())
    im=im.resize((max(1,int(x)*105//max(im.size)),max(1,int(y)*105//max(im.size))),Image.Resampling.NEAREST)
    u,v=(j%6)*128,j//6*128
    sheet.paste(im,(u+(128-im.width)//2,v))
    ImageDraw.Draw(sheet).text((u+8,v+106),name,fill='black')
else:
    sheet.save(tmp/'sheet.png')
