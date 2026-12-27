"""Check the reference decode, and optionally the host decoder or real demux + decoder."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess as sp

import numpy as np

from make import ROOT, decode, source


def require(ok, why):
    if not ok:
        raise ValueError(why)


def unhex(dump):
    return bytes.fromhex(''.join(row.split(': ', 1)[1].split('  ', 1)[0]
                                 for row in dump.splitlines() if ': ' in row))


def block(data):
    return struct.pack('<I', len(data))+data


def vorbis_extra(data):
    require(data[0] == 2, 'Vorbis headers')
    lengths = [0, 0]
    pos = 1
    for i in range(2):
        while True:
            lengths[i] += data[pos]
            pos += 1
            if data[pos-1] != 255:
                break
    a, b = pos+lengths[0], pos+sum(lengths)
    return block(data[pos:a])+block(data[a:b])+block(data[b:])


def probe(path, f, packets):
    cmd = ['ffprobe', '-v', 'error', '-select_streams', 'a:0', '-of', 'json',
           '-show_streams', '-show_format']
    if packets:
        cmd.extend(['-show_packets', '-show_data'])
    info = json.loads(sp.check_output(cmd+[path]))
    stream = info['streams'][0]
    rate = int(stream['sample_rate'])
    if not rate and f['variant'] == 'variable':
        # FFprobe 8 reports the last packet's rate code (0 = from STREAMINFO).
        rate = int.from_bytes(path.read_bytes()[18:21], 'big') >> 4
        require(stream['time_base'] == f'1/{rate}', 'STREAMINFO rate')
    require((rate, stream['channels']) == (f['rate'], f['channels']), 'format')
    tags = {k.lower(): v for src in [info['format'], stream] for k, v in src.get('tags', {}).items()}
    for key, value in f['tags'].items():
        if f['variant'] in ('v1', 'ape', [3, 'cp949']):
            encoding = 'utf-8' if f['variant'] == 'ape' else 'cp949'
            require(value.encode(encoding) in path.read_bytes(), key)
        else:
            require(tags.get(key) == value, (key, value, tags.get(key)))
    if f.get('itunsmpb'):
        scale = f['rate']//f.get('timescale', f['rate'])
        numbers = [int(n, 16)*scale for n in tags['itunsmpb'].split()[1:4]]
        require(numbers == [f['start'], f['end_padding'], f['frames']], numbers)
    if packets:
        extra = unhex(stream.get('extradata', ''))
        if f['codec'] == 'vorbis':
            extra = vorbis_extra(extra)
        payload = bytearray(block(extra))
        for packet in info['packets']:
            payload += block(unhex(packet['data']))
        payload += block(b'')
        return payload


def host(exe, path, f, packets):
    if packets:
        cmd = [exe, f['codec'], str(f['rate']), str(f['channels'])]
    else:
        cmd = [exe, path]
    result = sp.run(cmd, input=packets, capture_output=True, timeout=15)
    msg = result.stderr.decode(errors='replace').strip()
    require(result.returncode == 0, msg[-300:])
    _, rate, start, count = msg.splitlines()[-1].split()
    require(int(rate) == f['rate'], f'decoder rate {rate}')
    data = np.frombuffer(result.stdout, '<i4').reshape(-1, 2) / 2147483648
    if packets:
        # FFprobe includes Info as an audio packet only after the junk prefix.
        start = f['start'] + (1152 if f['variant'] == 'junk' else 0)
        if not f.get('damaged'):
            n = start+f['frames']+f['end_padding']
            require(len(data) == n, f'raw frames {len(data)}, expected {n}')
    else:
        start = int(start)
        if f['variant'] in ('bare', 'adts', 'frag'):
            require(start == 0, f'guessed trim {start}')
            start = f['start']
        else:
            require(start == f['start'], f'start {start}, expected {f["start"]}')
        if int(count) and not f.get('damaged') and f['variant'] not in ('bare', 'adts', 'frag'):
            require(int(count) == f['frames'], f'declared length {count}')
    return data[start:start+f['frames']]


def check(path, f, exe, codec):
    data = path.read_bytes()
    require(hashlib.sha256(data).hexdigest() == f['sha256'], 'file changed')
    if f['cover']:
        a, n = f['cover']['at'], f['cover']['size']
        require(data[a:a+2] == b'\xff\xd8' and data[a+n-2:a+n] == b'\xff\xd9', 'cover')
    packets = probe(path, f, codec)
    raw = np.frombuffer(decode(path), '<f4').reshape(-1, f['channels'])
    require(len(raw) == f['reference_frames'], f'reference length {len(raw)}')
    ref = raw[f['reference_start']:][:f['frames']]
    src, pulses = source(f['rate'], f['channels'], f['frames'], f['signal'], f['offset'])
    if not f.get('damaged'):
        require(len(ref) == len(src), 'incomplete reference')
    err = np.sqrt(np.mean((src[:len(ref)]-ref)**2))
    if f['codec'] in ('pcm', 'flac', 'alac'):
        tol = .004 if f['encoding'] == 'pcm_u8' else .000032
        require(np.max(np.abs(src-ref)) <= tol, 'lossless samples')
    else:
        require(err < .01, f'RMS error {err}')
    require(len(pulses) == len(f['pulses']), 'pulse count')
    for p, q in zip(f['pulses'], pulses):
        require(p['at'] == q['at'] and p['heights'] == q['heights'], 'source pulse')
        if p.get('lost'):
            require(f.get('damaged') and p['at'] >= len(ref), 'lost pulse')
            continue
        at = p['at']+f['reference_start']
        lo = max(0, at-32)
        peak = lo+np.argmax(np.max(np.abs(raw[lo:at+33]), axis=1))
        require(peak == p['reference_at']+f['reference_start'], f'peak at {peak}')
        require(np.max(np.abs(raw[peak]-p['reference_heights'])) < .001, f'height at {peak}')
    if exe:
        own = host(exe, path, f, packets)
        if f.get('damaged'):
            require(abs(len(own)-len(ref)) <= 1152, 'damaged length')
            own = own[:min(len(own), len(ref))-1152]
            ref = ref[:len(own)]
        require(len(own) == len(ref), f'host frames {len(own)}, expected {len(ref)}')
        if f['channels'] == 8:
            # 7.1: FL, FR, FC, LFE, BL, BR, SL, SR.
            k = 2**-.5
            ref = (ref[:, :2]+k*(ref[:, 2:3]+ref[:, 4:6]+ref[:, 6:]))/(1+3*k)
        diff = np.abs(own-ref)
        rms = float(np.sqrt(np.mean(diff**2)))
        require(rms < .001 and diff.max() < .025, f'host RMS {rms:.6g}, peak {diff.max():.6g}')
        if not f.get('damaged'):
            ref = own
    return err, ref


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('names', nargs='*', type=Path)
    ap.add_argument('--root', type=Path, default=ROOT)
    mode = ap.add_mutually_exclusive_group()
    mode.add_argument('--codec', action='store_true', help='FFprobe packets through ft-codec (compressed only)')
    mode.add_argument('--player', action='store_true', help='ft-media and ft-codec on the PC')
    args = ap.parse_args()
    root = args.root
    files = json.loads((root/'manifest.json').read_text(encoding='utf-8'))['files']
    lookup = {f['path']: f for f in files}
    unknown = [p for p in args.names if p.name not in lookup]
    if unknown:
        ap.error(f'unknown clips {unknown}')
    paths = [root/p if p.parent == Path('.') else p for p in args.names] or [root/p for p in lookup]
    exe = None
    if args.player or args.codec:
        env = os.environ.copy()
        target = env.setdefault('CARGO_TARGET_DIR', str(ROOT.parent/'build/t/clips'))
        manifest = Path(__file__).with_name('Cargo.toml')
        sp.run(['cargo', 'build', '--offline', '-q', '--manifest-path', manifest], check=True, env=env)
        exe = Path(target)/'debug/ft-clip-read'
    failed = done = skipped = 0
    groups = {}
    for path in paths:
        f = lookup[path.name]
        if args.codec and f['codec'] == 'pcm':
            skipped += 1
            continue
        try:
            err, pcm = check(path, f, exe, args.codec)
            if f['gapless']:
                groups.setdefault(f['gapless'], []).append((f['offset'], f['whole'], pcm))
            done += 1
            if args.names:
                print(f'{path.name} OK ({f["frames"]} source frames, RMS error {err:.6g})')
        except (ValueError, OSError, sp.SubprocessError, KeyError) as e:
            failed += 1
            print(f'{path.name} FAIL {e}', flush=True)
    joins = 0
    for name, pieces in groups.items():
        if len(pieces) < sum(f['gapless'] == name for f in files):
            continue
        pieces.sort(key=lambda row: row[0])
        whole = np.frombuffer(decode(root/pieces[0][1]), '<f4').reshape(-1, 2)
        pos = 0
        try:
            for at, original, pcm in pieces:
                require(at == pos and original == pieces[0][1], 'split offset')
                pos += len(pcm)
            require(pos == len(whole), 'joined length')
            joined = np.concatenate([x[2] for x in pieces])
            require(np.sqrt(np.mean((joined-whole)**2)) < .01, 'joined waveform')
            for at, _, _ in pieces[1:]:
                # Find the best alignment on either side of each split.
                for start in (at-4096, at):
                    part = joined[start:start+4096]
                    errors = [np.mean((part-whole[start+i:start+i+4096])**2) for i in range(-3, 4)]
                    require(np.argmin(errors) == 3, f'phase shift at {start}')
                joins += 1
        except ValueError as e:
            failed += 1
            print(f'{name} FAIL {e}')
    print(f'{joins} joins checked')
    print(f'{done} passed, {failed} failed, {skipped} skipped')
    return int(bool(failed or not done))


if __name__ == '__main__':
    raise SystemExit(main())
