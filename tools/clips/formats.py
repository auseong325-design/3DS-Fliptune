"""Small test-only metadata and FLAC writers."""
import io
import os
from pathlib import Path
import struct
import subprocess as sp

import numpy as np
from PIL import Image


def syncsafe(n):
    return bytes((n >> k) & 127 for k in (21, 14, 7, 0))


def id3(tags, version=4, encoding='utf-8', cover=None):
    keys = dict(title='TIT2', artist='TPE1', album='TALB', album_artist='TPE2',
                track='TRCK', disc='TPOS', compilation='TCMP', date='TDRC', genre='TCON')

    def frame(key, data):
        n = len(data)
        if version == 2:
            return dict(TIT2=b'TT2', TPE1=b'TP1', TALB=b'TAL')[key] + n.to_bytes(3, 'big') + data
        length = syncsafe(n) if version == 4 else n.to_bytes(4, 'big')
        return key.encode() + length + b'\0\0' + data

    flag = {'cp949': 0, 'utf-16': 1, 'utf-8': 3}[encoding]
    body = b''.join(frame(keys[k], bytes([flag])+v.encode(encoding)) for k, v in tags.items())
    if cover:
        body += frame('APIC', b'\0image/jpeg\0\x03\0'+cover)
    return b'ID3' + bytes([version, 0, 0]) + syncsafe(len(body)) + body


def id3v1(tags):
    text = b''.join(tags[k].encode('cp949').ljust(30, b'\0') for k in ['title', 'artist', 'album'])
    return b'TAG'+text+bytes(34)+b'\xff'


def ape(tags):
    body = b''
    for k, v in tags.items():
        value = v.encode()
        body += struct.pack('<II', len(value), 0)+k.title().encode()+b'\0'+value

    def block(flags):
        return b'APETAGEX'+struct.pack('<4I8x', 2000, len(body)+32, len(tags), flags)
    return block(0xa0000000)+body+block(0x80000000)


def jpeg():
    im = Image.fromarray(np.random.default_rng(91).integers(0, 256, (512, 512, 3), np.uint8))
    buf = io.BytesIO()
    im.save(buf, 'JPEG', quality=92)
    data = buf.getvalue()
    pad = 300_000-len(data)
    return data[:2]+b'\xff\xfe'+(pad-2).to_bytes(2, 'big')+bytes(pad-4)+data[2:]


def he(path, x, profile):
    tools = Path.home() / 'ctr/codec/tools/usr'
    exe = tools / 'bin/fdkaac'
    env = os.environ.copy()
    if exe.exists():
        env['LD_LIBRARY_PATH'] = str(tools/'lib/x86_64-linux-gnu')
    else:
        exe = 'fdkaac'
    sp.run([exe, '-S', '-p', profile, '-b', '64000' if profile == '5' else '32000',
            '--include-sbr-delay', '-R', '-o', path, '-'],
           input=np.rint(x*32768).astype('<i2').tobytes(), env=env, check=True)
    data = path.read_bytes()
    # FDK stamps the wall clock into three version-zero boxes.
    for atom in (b'mvhd', b'tkhd', b'mdhd'):
        i = data.index(atom)+8
        data = data[:i]+bytes(8)+data[i+8:]
    at = data.index(b'iTunSMPB')+8+16
    delay, tail, length = [int(v, 16) for v in data[at:at+44].split()[1:4]]
    assert length*2 == len(x)
    return data, delay, tail


def seektable(data, path):
    rows = sp.check_output(['ffprobe', '-v', 'error', '-show_entries', 'packet=pts,duration,pos',
                            '-of', 'csv=p=0', path], text=True)
    packets = [tuple(map(int, row.split(','))) for row in rows.splitlines()]
    table = b''.join(struct.pack('>QQH', at, pos-packets[0][2], count)
                     for at, count, pos in packets[::4])
    return data[:42] + b'\3' + len(table).to_bytes(3, 'big') + table + data[42:]


def crc(data, width, poly):
    n = 0
    for v in data:
        n ^= v << (width-8)
        for _ in range(8):
            n <<= 1
            if n >> width:
                n ^= (1 << width) | poly
    return n.to_bytes(width//8, 'big')


def variable(data, x):
    # Mono, 16 bits. Sample numbers use FLAC's extended UTF-8 integer coding.
    def number(n):
        if n < 128:
            return bytes([n])
        count = 2 if n < 2048 else 3 if n < 65536 else 4
        return bytes([(256-(256 >> count)) | (n >> (6*(count-1)))]) + bytes(
            128 | ((n >> (6*j)) & 63) for j in reversed(range(count-1)))

    frames = []
    at = 0
    while at < len(x):
        n = min(len(x)-at, 2048 if len(frames)%2 else 4096)
        header = b'\xff\xf9\x70\x08'+number(at)+(n-1).to_bytes(2, 'big')
        body = header+crc(header, 8, 7)+b'\x02'+np.rint(x[at:at+n]*32768).astype('>i2').tobytes()
        frames.append(body+crc(body, 16, 0x8005))
        at += n
    # Preserve sample count, rate and MD5 of the fixed-block reference.
    return data[:4]+b'\x80'+data[5:8]+struct.pack('>HH6x', 2048, 4096)+data[18:42]+b''.join(frames)
