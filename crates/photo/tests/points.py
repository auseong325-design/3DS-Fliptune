# SPDX-License-Identifier: MIT
"""Synthetic pixel checks. Run on Linux after building the points example."""
import os
from pathlib import Path
from subprocess import check_output, run
from PIL import Image
from io import BytesIO
from struct import pack
import sys

root = Path(os.environ['CARGO_TARGET_DIR'])
folder = root / 'points'
folder.mkdir(exist_ok=True)
os.chdir(folder)
w, h = 96, 64
im = Image.new('RGB', (w,h))
im.putdata([((x*3+y)%256, y*4, (x//4 ^ y//4)*8) for y in range(h) for x in range(w)])
program = root / 'release/examples/points'
tests = {}


def encoded(fmt, **kw):
    buf = BytesIO()
    im.save(buf, fmt, **kw)
    return buf.getvalue()


def test(ext, data, expected=None, tolerance=0):
    path = Path('card.'+ext)
    path.write_bytes(data)
    tests[path] = expected if expected is not None else im.tobytes(), tolerance


def ffmpeg(path, codec=None):
    decoder = ['-c:v', codec] if codec else []
    return check_output(['ffmpeg','-loglevel','error',*decoder,'-i',path,'-frames:v','1','-pix_fmt','rgb24','-f','rawvideo','-'])


def paint():
    import zipfile
    for ext,method in [('ora',0),('kra',8)]:
        f=BytesIO()
        with zipfile.ZipFile(f,'w',compression=method) as z:
            z.writestr('mimetype','image/openraster' if ext=='ora' else 'application/x-krita')
            z.writestr('mergedimage.png',encoded('PNG'))
        test(ext,f.getvalue())
    def box(k,data):
        return pack('>I4s',8+len(data),k)+data
    jpg=encoded('JPEG',quality=94,subsampling=0)
    prev=pack('>IHHHHI',0,1,w,h,1,len(jpg))+jpg
    uuid=bytes.fromhex('eaf42b5e1c984b88b9fbb7dc406e4d16')+pack('>II',0,1)
    cr3=box(b'ftyp',b'crx '+bytes(4)+b'crx ')+box(b'mdat',bytes(256))+box(b'uuid',uuid+box(b'PRVW',prev))
    test('cr3',cr3,Image.open(BytesIO(jpg)).convert('RGB').tobytes(),4)

    # One RGB layer in two 64x64 tiles. The last tile is narrower.
    def words(*ns): return pack('>'+len(ns)*'I',*ns)
    for method in [0,1,2]:
        import zlib
        data=b'gimp xcf file\0'+words(w,h,0,17,1)+bytes([method])+words(0,0)
        data+=words(len(data)+12,0,0)
        data+=words(w,h,0,2)+b'x\0'+words(0,0)
        data+=words(len(data)+8,0)
        data+=words(w,h,3,len(data)+20,0)
        data+=words(w,h)
        tiles=[]
        for x in [0,64]:
            t=im.crop((x,0,min(w,x+64),h))
            if method==1:
                raw=b''.join(bytes([128])+pack('>H',len(c.tobytes()))+c.tobytes() for c in t.split())
            else:
                raw=t.tobytes()
                if method==2: raw=zlib.compress(raw)
            tiles.append(raw)
        p=len(data)+12
        data+=words(p,p+len(tiles[0]),0)+b''.join(tiles)
        test(str(method)+'.xcf',data)


def old():
    im.save("source.ppm")
    for mode in ("gray","rgb24","gray16le"):
        path="card."+mode+".jls"
        run(["ffmpeg","-y","-loglevel","error","-i","source.ppm","-pix_fmt",mode,"-c:v","jpegls","-f","image2",path],check=True)
        test(mode+".jls",Path(path).read_bytes(),ffmpeg(path,"jpegls"),1)
    def chunk(tag, data, order='>'):
        return tag+pack(order+'I',len(data))+data+bytes(len(data)%2)
    for mode,suffix,code,color in [(0,'ilbm',1,[240,48,32]),(128,'ehb.iff',33,[120,24,16]),(2048,'ham.lbm',31,[0,0,255])]:
        bmhd=pack('>HHhhBBBBHBBhh',w,h,0,0,6,0,1,0,0,1,1,w,h)
        pal=bytes([0,0,0,240,48,32])+bytes(90)
        row=b''.join(bytes([257-w//8,255 if code>>k&1 else 0]) for k in range(6))
        data=chunk(b'FORM',b'ILBM'+chunk(b'BMHD',bmhd)+chunk(b'CAMG',pack('>I',mode))+chunk(b'CMAP',pal)+chunk(b'BODY',row*h))
        test(suffix,data,bytes(color)*w*h)
    test('mac',bytes(512)+bytes([185,0])*720,bytes([255])*51*64*3)
    rect=pack('>4H',0,0,h,w)
    pict=bytes(514)+rect+bytes.fromhex('001102ff009a')+bytes(4)+pack('>H',32768+w*4)+rect
    pict+=pack('>HHIIIHHHH',0,1,0,0,0,16,32,3,8)+bytes(12)+rect*2+bytes(2)
    test('pict',pict+b''.join(bytes([0,*p]) for p in im.get_flattened_data())+bytes([0,255]))
    xwd=pack('>25I',101,7,2,24,w,h,0,1,32,1,32,24,3*w,4,0xff0000,0xff00,255,8,256,0,w,h,0,0,0)
    test('xwd',xwd+bytes(1)+im.tobytes())
    png=encoded('PNG')
    cur=pack('<HHHBBBBHHII',0,2,1,w,h,0,0,0,0,len(png),22)+png
    test('ani',chunk(b'RIFF',b'ACON'+chunk(b'LIST',b'fram'+chunk(b'icon',cur,'<'),'<'),'<'))
    test('hdr',f'#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {h} +X {w}\n'.encode()+
         (bytes([2,2,0,w])+b''.join(bytes([w+128,c]) for c in [128,64,0,129]))*h,bytes([128,85,0])*w*h)
    bottom=im.transpose(Image.Transpose.FLIP_TOP_BOTTOM)
    test('pfm',f'PF\n{w} {h}\n-1.0\n'.encode()+b''.join(pack('<f',v/255) for v in bottom.tobytes()))
    cards=[('SIMPLE','T'),('BITPIX',8),('NAXIS',3),('NAXIS1',w),('NAXIS2',h),('NAXIS3',3)]
    header=(''.join(f'{k:8}= {v:>20}'.ljust(80) for k,v in cards)+'END').ljust(2880)
    test('fits',header.encode()+b''.join(c.tobytes() for c in bottom.split()))
    dpx=b'SDPX'+pack('>I',2048)+b'V2.0'
    dpx=dpx.ljust(768,b'\0')+pack('>HHII',0,1,w,h)+bytes(20)+bytes([50,2,2,8])+bytes(4)+pack('>I',2048)
    test('dpx',dpx.ljust(2048,b'\0')+im.tobytes())
    pcd=bytes(2048)+b'PCD_IP'
    test('pcd',pcd.ljust(8192,b'\0')+(bytes([96])*384+bytes([156])*96+bytes([137])*96)*64,bytes([131])*w*h*3)
    ktx=bytes.fromhex('ab4b5458203131bb0d0a1a0a')+pack('<14I',0x04030201,0x1401,1,0x1908,0x8058,0x1908,w,h,0,0,1,1,0,w*h*4)
    test('ktx',ktx+im.convert('RGBA').tobytes())
    dds=b'DDS '+pack('<IIIII',124,0x81007,h,w,w*h)
    dds=dds.ljust(76,b'\0')+pack('<II4s',32,4,b'ATI2')
    test('dds',dds.ljust(128,b'\0')+(bytes([200])+bytes(7)+bytes([80])+bytes(7))*(w*h//16),bytes([80,200,96])*w*h)
    for ext in ['xwd','dpx','pfm','ilbm','dds']:
        data=ffmpeg('card.'+ext)
        expected=tests[Path('card.'+ext)][0]
        assert len(data)==len(expected)
        diff=max(abs(a-b) for a,b in zip(data,expected))
        print('ffmpeg',ext,'max to fixture',diff)
        assert diff <= int(ext=='pfm')
    # Compare linear RGB after applying the same display curve as the console.
    from struct import unpack
    raw=check_output(['ffmpeg','-loglevel','error','-i','card.hdr','-frames:v','1','-pix_fmt','gbrpf32le','-f','rawvideo','-'])
    values=unpack('<'+str(w*h*3)+'f',raw)
    hdr=bytes(int(255*v/(1+v)+0.5) for p in range(w*h) for v in (values[p+2*w*h],values[p],values[p+w*h]))
    assert hdr==tests[Path('card.hdr')][0]


def wave():
    for ext in ('jp2','j2k','jpx'):
        data = encoded('JPEG2000',no_jp2=ext=='j2k')
        if ext=='jpx':
            data=data.replace(b'jp2 ',b'jpx ',1)
        test(ext,data)
        assert ffmpeg('card.'+ext,'jpeg2000') == im.tobytes()
    if 'large' in sys.argv:
        big = im.resize((6000,4000))
        big.save('large.jp2',tile_size=(512,512))
        run([program,'400','240','6000000','0','large.jp2'],check=True)


if __name__ == '__main__':
    wave()
    paint()
    old()
    trials = sys.argv[1] if len(sys.argv)>1 else '0'
    run([program,str(w),str(h),'3000000',trials,*tests],check=True)
    for path,(target,tolerance) in tests.items():
        got = Path(str(path)+'.out').read_bytes()
        assert len(got) == len(target), path
        diffs = [abs(a-b) for a,b in zip(target,got)]
        print(path, 'max',max(diffs),'mean',sum(diffs)/len(diffs))
        assert max(diffs) <= tolerance, path
