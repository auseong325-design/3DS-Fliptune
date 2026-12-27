"""Make deterministic signal fixtures. All sample positions count complete PCM frames."""
import argparse
import ctypes as ct
import hashlib
import json
import formats
from pathlib import Path
import unicodedata
import subprocess as sp
import tempfile

import numpy as np

ROOT = Path.home() / 'ctr/clips'
FF = ['ffmpeg', '-nostdin', '-loglevel', 'error', '-threads', '1']


def source(rate, channels, frames, signal='sweep', offset=0):
    t = (np.arange(frames) + offset) / rate
    pulses = []
    if signal == 'sweep':
        wave = .025 * np.sin(2*np.pi*(130*t + 107*t*t))
        x = np.tile(wave[:, None], (1, channels))
        for i, at in enumerate([*range(0, frames-1, rate//2), frames-1]):
            # Alternating dominant channel and polarity, then a binary amplitude code.
            values = [(-1 if (i >> 1) & 1 else 1) * (.82 if (i+j)%2 == 0 else .46)
                      * (1 - .1*((i >> (j+2)) & 1)) for j in range(channels)]
            x[at] = values
            pulses.append(dict(at=at, heights=values))
    elif signal == 'silence':
        x = np.zeros((frames, channels))
    else:
        freq = {'sine': 437, 'tone': 1000}.get(signal)
        if freq:
            phase = freq*t
        elif signal == 'steps':
            phase = 290*t + 441*np.maximum(t-1, 0) - 180*np.maximum(t-2, 0)
        else:
            raise ValueError(signal)
        x = np.tile((.25*np.sin(2*np.pi*phase))[:, None], (1, channels))
    return x, pulses


def lame(x, rate, mode):
    lib = ct.CDLL('libmp3lame.so.0')
    lib.lame_init.restype = ct.c_void_p
    g = ct.c_void_p(lib.lame_init())
    if not g:
        raise MemoryError()

    def call(name, *args):
        n = getattr(lib, 'lame_' + name)(g, *args)
        if n < 0:
            raise RuntimeError((name, n))
        return n

    try:
        for k, v in [('num_channels', x.shape[1]), ('in_samplerate', rate),
                     ('out_samplerate', rate), ('mode', 1 if x.shape[1] == 2 else 3),
                     ('bWriteVbrTag', 1)]:
            call('set_' + k, v)
        if mode.startswith('V'):
            call('set_VBR', 4)
            call('set_VBR_q', int(mode[1:]))
        else:
            call('set_brate', int(mode))
        call('init_params')
        pcm = np.rint(x.T*32768).astype('<i2', order='C')
        buf = ct.create_string_buffer(2*len(x)+8192)
        n = call('encode_buffer', ct.c_void_p(pcm[0].ctypes.data),
                 ct.c_void_p(pcm[-1].ctypes.data), len(x), buf, len(buf))
        n += call('encode_flush', ct.byref(buf, n), len(buf)-n)
        h = call('get_lametag_frame', buf, ct.c_size_t(len(buf)))
        data = buf.raw[:n]
        tag = data.index(b'LAME', 0, h)
        bits = int.from_bytes(data[tag+21:tag+24], 'big')
        delay, padding = bits >> 12, bits & 4095
        assert (delay, padding) == (call('get_encoder_delay'), call('get_encoder_padding'))
        return data, dict(delay=delay, padding=padding, header_bytes=h)
    finally:
        call('close')


def be(n):
    return n.to_bytes(4, 'big')


def smpb(data, frames):
    def atom(name, body):
        return be(8+len(body)) + name + body

    text = f' 00000000 00000400 {(-frames)%1024:08X} {frames:016X}' + ' 00000000'*8
    field = atom(b'----', atom(b'mean', bytes(4)+b'com.apple.iTunes')
                 + atom(b'name', bytes(4)+b'iTunSMPB') + atom(b'data', be(1)+be(0)+text.encode()))
    # Append inside ilst, and relocate chunks when moov precedes mdat.
    pos = 0
    for name in (b'moov', b'udta', b'meta', b'ilst'):
        pos = data.index(name, pos)-4
        size = int.from_bytes(data[pos:pos+4], 'big')
        data[pos:pos+4] = be(size + len(field))
    pos += size
    p = data.index(b'stco') + 8
    for i in range(int.from_bytes(data[p:p+4], 'big')):
        q = p + 4*(i+1)
        old = int.from_bytes(data[q:q+4], 'big')
        if old >= pos:
            data[q:q+4] = be(old+len(field))
    data[pos:pos] = field
    return bytes(data)


def encode(path, x, rate, args, tags):
    cmd = FF + ['-f', 'f64le', '-ar', str(rate), '-ac', str(x.shape[1]), '-i', '-',
                '-bitexact', '-c:a'] + args.split()
    for k, v in tags.items():
        cmd.extend(['-metadata', f'{k}={v}'])
    sp.run(cmd+['-y', path], input=x.astype('<f8').tobytes(), check=True)
    return path.read_bytes()


def decode(path):
    decoder = ['-c:a', 'libopus'] if path.suffix == '.opus' else []
    return sp.check_output(FF + decoder + ['-i', path, '-map', '0:a:0', '-f', 'f32le', '-'])


def build(out, basic):
    files = []

    def add(name, codec, args, rate=44100, channels=2, *, frames=None, tags=None,
            signal='sweep', offset=0, group=None, itunes=False, variant=None, cover=None):
        frames = frames or rate*3 + 379
        tags = tags or {}
        path = out / name
        x, pulses = source(rate, channels, frames, signal, offset)
        item = dict(path=name, codec=codec, rate=rate, channels=channels, frames=frames,
                    pulses=pulses, tags=tags, cover=None, signal=signal,
                    gapless=group, offset=offset, start=0, end_padding=0,
                    reference_start=0, encoding=args)
        if codec == 'mp3':
            data, header = lame(x, rate, args)
            item.update(lame=header, start=header['delay']+529, end_padding=header['padding']-529)
            if variant == 'bare':
                data = data[header['header_bytes']:]
                item.update(lame=None, reference_start=item['start'])
            elif variant == 'junk':
                item.update(reference_start=item['start']+1152)
                data = (b'bad data\x00\xff\xfe'*13)+data
            elif variant == 'cut':
                data = data[:-900]
                item.update(damaged=True)
            elif variant == 'ape':
                data += formats.ape(tags)
            elif variant == 'v1':
                data += formats.id3v1(tags)
            elif tags:
                version, enc = variant or (4, 'utf-8')
                data = formats.id3(tags, version, enc, cover)+data
                if cover:
                    item.update(cover=dict(at=data.index(cover), size=len(cover), mime='image/jpeg'))
        elif args.startswith('fdk'):
            data, delay, tail = formats.he(path, x, args.split()[1])
            item.update(start=delay*2, end_padding=tail*2, reference_start=delay,
                        itunsmpb=True, timescale=rate//2)
        else:
            data = encode(path, x, rate, args, tags)
            if variant == 'seek':
                data = formats.seektable(data, path)
            if variant == 'variable':
                data = formats.variable(data, x)
            if codec == 'aac':
                if variant in ('adts', 'frag'):
                    item.update(reference_start=1024)
                if itunes:
                    data = smpb(bytearray(data), frames)
                item.update(start=1024, end_padding=(-frames)%1024, itunsmpb=itunes)
            if codec == 'vorbis':
                packets = json.loads(sp.check_output(['ffprobe', '-v', 'error', '-show_packets',
                                     '-of', 'json', path]))['packets']
                side = packets[-1].get('side_data_list', [])
                item.update(end_padding=sum(p.get('discard_padding', 0) for p in side))
            if codec == 'opus':
                skip = int.from_bytes(data[data.index(b'OpusHead')+10:][:2], 'little')
                item.update(start=skip, end_padding=(-frames-skip)%(48*int(args.split()[-1])))
        if group:
            item.update(whole=f'whole-{signal}-{rate}.wav')
        item.update(variant=variant, reference_decoder='libopus' if codec == 'opus' else 'default')
        path.write_bytes(data)
        item.update(size=len(data), sha256=hashlib.sha256(data).hexdigest())
        raw = np.frombuffer(decode(path), '<f4').reshape(-1, channels)
        item.update(reference_frames=len(raw))
        if not item.get('damaged'):
            tail = item['end_padding'] if codec == 'aac' or variant in ('bare', 'junk') else 0
            assert len(raw) == item['reference_start']+frames+tail, (name, len(raw), frames)
        for pulse in pulses:
            at = pulse['at'] + item['reference_start']
            if item.get('damaged') and at >= len(raw):
                pulse['lost'] = True
                continue
            lo = max(0, at-32)
            peak = np.argmax(np.max(np.abs(raw[lo:at+33]), axis=1))+lo
            pulse['reference_at'] = int(peak)-item['reference_start']
            pulse['reference_heights'] = raw[peak].tolist()
            if abs(peak-at) > (4 if args.startswith('fdk') else 2) or np.max(np.abs(raw[peak])) < .04:
                raise ValueError((name, at, peak, raw[peak]))
        files.append(item)
        print(name, frames, len(raw), item['start'], item['end_padding'], flush=True)

    add('cbr128.mp3', 'mp3', '128')
    add('smpb.m4a', 'aac', 'aac -b:a 160k -movie_timescale 44100', itunes=True)
    add('cd.flac', 'flac', 'flac -sample_fmt s16')
    add('s16.wav', 'pcm', 'pcm_s16le')
    add('96.opus', 'opus', 'libopus -b:a 96k -frame_duration 20', 48000)
    add('q3.ogg', 'vorbis', 'libvorbis -q:a 3')
    if basic:
        return files

    for name, mode, rate, channels in [
            ('cbr320', '320', 48000, 2), ('v0', 'V0', 44100, 2),
            ('v5', 'V5', 32000, 2), ('mono', '128', 44100, 1),
            ('mpeg2', '64', 22050, 2), ('mpeg25', '24', 8000, 1)]:
        add(name+'.mp3', 'mp3', mode, rate, channels)
    for variant in ('bare', 'junk', 'cut'):
        add(variant+'.mp3', 'mp3', '128', variant=variant)
    korean = dict(title='햇빛을 담은 종이배', artist='고요우편국', album='파도 우체통')
    for name, variant in [('v1', 'v1'), ('v22', (2, 'utf-16')), ('v23', (3, 'utf-16')),
                          ('cp949', (3, 'cp949')), ('v24', (4, 'utf-8')), ('ape', 'ape')]:
        add(name+'.mp3', 'mp3', '128', tags=korean, variant=variant)
    add('cover.mp3', 'mp3', 'V5', tags=korean, cover=formats.jpeg())
    add('x'*200+'.mp3', 'mp3', '128', tags=dict(title='바람'*100))
    add(unicodedata.normalize('NFD', '하늘의 노란 우체통')+'.mp3', 'mp3', '128')
    add('front.m4a', 'aac', 'aac -b:a 192k -movie_timescale 48000 -movflags +faststart',
        48000, tags=dict(title='紙の夕焼け', artist='夕方郵便局'), itunes=True)
    add('edit.m4a', 'aac', 'aac -b:a 128k -movie_timescale 44100')
    add('frag.m4a', 'aac', 'aac -b:a 128k -movflags +frag_keyframe+empty_moov -frag_duration 500000',
        variant='frag')
    add('adts.aac', 'aac', 'aac -b:a 160k -f adts', variant='adts')
    add('he.m4a', 'aac', 'fdk 5', frames=132680)
    add('hev2.m4a', 'aac', 'fdk 29', frames=132680)
    add('alac16.m4a', 'alac', 'alac -sample_fmt s16p')
    add('alac24.m4a', 'alac', 'alac -sample_fmt s32p', 48000)
    flac = 'flac -sample_fmt s16'
    add('seek.flac', 'flac', flac, variant='seek', tags=dict(title='黄色的信封', album='风的颜色'))
    add('variable.flac', 'flac', flac, channels=1, variant='variable')
    add('hi.flac', 'flac', 'flac -sample_fmt s32', 96000)
    add('mono.flac', 'flac', flac, channels=1)
    add('eight.flac', 'flac', flac, 48000, 8)
    for kbps in (32, 96, 160):
        for ms in (20, 60):
            if (kbps, ms) != (96, 20):
                add(f'{kbps}-{ms}.opus', 'opus', f'libopus -b:a {kbps}k -frame_duration {ms}', 48000)
    add('q8.ogg', 'vorbis', 'libvorbis -q:a 8 -page_duration 100000', tags=dict(title='Paper Skies'))
    for fmt in ('u8', 's24le', 's32le', 'f32le'):
        add(fmt+'.wav', 'pcm', 'pcm_'+fmt)
    add('s16.aiff', 'pcm', 'pcm_s16be')
    add('s16.au', 'pcm', 'pcm_s16be')
    for sig in ('tone', 'silence'):
        add(sig+'.wav', 'pcm', 'pcm_s16le', signal=sig)
    for rate in (44100, 48000):
        for sig in ('sine', 'steps'):
            add(f'whole-{sig}-{rate}.wav', 'pcm', 'pcm_s16le', rate, frames=158003, signal=sig)
    for codec, ext, args in [('mp3', 'mp3', 'V0'), ('aac', 'm4a', 'aac -b:a 192k -movie_timescale 44100'),
                             ('flac', 'flac', flac), ('opus', 'opus', 'libopus -b:a 160k -frame_duration 20'),
                             ('vorbis', 'ogg', 'libvorbis -q:a 8 -page_duration 100000'), ('pcm', 'wav', 'pcm_s16le')]:
        for sig, cuts in [('sine', [0, 62891, 158003]), ('steps', [0, 27851, 55719, 81007, 124319, 158003])]:
            group = codec+'-'+sig
            for i, (a, b) in enumerate(zip(cuts, cuts[1:]), 1):
                tags = dict(title=f'창가의 소리 {i}', album='오후의 계단 '+codec,
                            artist='구름측량소' if i%2 else '고요우편국',
                            album_artist='종이배 모임', disc='1/2' if sig == 'sine' else '2/2',
                            track=f'{i}/{len(cuts)-1}', compilation='1')
                add(f'{group}-{i}.{ext}', codec, args, 48000 if codec == 'opus' else 44100,
                    frames=b-a, signal=sig, offset=a, group=group, itunes=codec=='aac',
                    tags=tags if codec != 'pcm' else {})
    return files


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--basic', action='store_true')
    parser.add_argument('--out', type=Path, default=ROOT)
    args = parser.parse_args()
    root = args.out
    root.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=root.parent) as tmp:
        out = Path(tmp)
        files = build(out, args.basic)
        manifest = dict(files=files, ffmpeg=sp.check_output(['ffmpeg', '-version'], text=True).splitlines()[0])
        (out/'manifest.json').write_text(json.dumps(manifest, ensure_ascii=False, indent=2)+'\n',
                                         encoding='utf-8', newline='\n')
        size = sum(p.stat().st_size for p in out.iterdir())
        assert size <= 60_000_000
        for f in files:
            (out/f['path']).replace(root/f['path'])
        (out/'manifest.json').replace(root/'manifest.json')
        print(root, len(files), size)


if __name__ == '__main__':
    main()
