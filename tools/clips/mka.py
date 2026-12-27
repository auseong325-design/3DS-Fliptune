#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Matroska and WebM out of FFmpeg, for crates/media: made in ~/ctr/clips/mka, then played through ft-media and ft-codec.

python3 tools/clips/mka.py
Compares every file with the signal that went in: the same length, the same place, the loudness of the difference."""
from pathlib import Path
import subprocess as sp

import numpy as np

OUT = Path.home() / 'ctr/clips/mka'
FF = ['ffmpeg', '-v', 'error', '-y']
NAMES = ('title=눈오는밤 artist=가수 album=음반 album_artist=모음 track=3/12 date=2011-05-01 genre=Rock '
         'REPLAYGAIN_TRACK_GAIN=-6.5').split()
TAGS = [x for name in NAMES for x in ('-metadata', name)]
COVER = '-attach c.png -metadata:s:t mimetype=image/png -metadata:s:t filename=cover.png'.split()
FILES = [  # name, rate, arguments, how loud the difference may be (dB below the signal)
    ('opus.webm', 48, [*TAGS, '-c:a', 'libopus', '-b:a', '160k'], -15),
    ('opus.mka', 48, [*TAGS, '-c:a', 'libopus', '-b:a', '160k', *COVER], -15),
    ('dash.webm', 48, ['-c:a', 'libopus', '-b:a', '160k', '-dash', '1'], -15),
    ('live.webm', 48, ['-c:a', 'libopus', '-b:a', '160k', '-live', '1'], -15),
    ('film.webm', 48, ['-f', 'lavfi', '-i', 'testsrc=s=64x64:d=23', '-c:v', 'libvpx', '-c:a', 'libopus'], -15),
    ('vorbis.webm', 44, ['-c:a', 'libvorbis'], -15),
    ('pipe.mka', 44, ['-c:a', 'libvorbis', '-f', 'matroska', 'pipe:1'], -15),
    ('aac.mka', 44, ['-c:a', 'aac'], -15),
    ('mp3.mka', 44, ['-c:a', 'libmp3lame'], -15),
    ('mp2.mka', 44, ['-c:a', 'mp2'], -15),
    ('ac3.mka', 48, ['-c:a', 'ac3'], -15),
    ('eac3.mka', 48, ['-c:a', 'eac3'], -15),
    ('flac.mka', 44, ['-c:a', 'flac'], -85),
    ('alac.mka', 44, ['-c:a', 'alac'], -85),
    ('s16.mka', 44, ['-c:a', 'pcm_s16le'], -85),
    ('s16be.mka', 44, ['-c:a', 'pcm_s16be'], -85),
    ('s24.mka', 44, ['-c:a', 'pcm_s24le'], -85),
    ('f32.mka', 44, ['-c:a', 'pcm_f32le'], -85),
]


def make():
    OUT.mkdir(parents=True, exist_ok=True)
    sound = 'aevalsrc=0.3*sin(2*PI*440*t)+0.2*sin(2*PI*(200+90*t)*t)|0.3*sin(2*PI*330*t):s=48000:d=23.4567'
    sp.run([*FF, '-f', 'lavfi', '-i', sound, 't48.wav'], cwd=OUT, check=True)
    sp.run([*FF, '-i', 't48.wav', '-ar', '44100', 't44.wav'], cwd=OUT, check=True)
    sp.run([*FF, '-f', 'lavfi', '-i', 'testsrc=s=64x64', '-frames:v', '1', 'c.png'], cwd=OUT, check=True)
    for name, rate, args, _ in FILES:
        piped = args[-1] == 'pipe:1'
        with open(OUT / name if piped else '/dev/null', 'wb') as f:
            sp.run([*FF, '-i', f't{rate}.wav', *args, *([] if piped else [name])], cwd=OUT, check=True, stdout=f)


def main():
    if not all((OUT / f).exists() for f in ['t44.wav', *(f[0] for f in FILES)]):
        make()
    here = Path(__file__).parent
    sp.run(['cargo', 'build', '-q', '--manifest-path', here / 'Cargo.toml'], check=True)
    import json
    meta = sp.run(['cargo', 'metadata', '--format-version', '1', '--no-deps', '--manifest-path', here / 'Cargo.toml'],
                  check=True, capture_output=True).stdout
    tool = Path(json.loads(meta)['target_directory']) / 'debug/ft-clip-read'
    want = {r: np.fromfile(OUT / f't{r}.wav', '<i2')[22:][-2 * n:].reshape(-1, 2) / 32768
            for r, n in ((44, 1_034_441), (48, 1_125_922))}
    bad = 0
    for name, rate, _, most in FILES:
        r = sp.run([tool, OUT / name], capture_output=True)
        if r.returncode:
            print(f'{name}: {r.stderr.decode().strip()}')
            bad += 1
            continue
        _, _, start, frames = r.stderr.decode().split()[-4:]
        got = np.frombuffer(r.stdout, '<i4').reshape(-1, 2) / 2**31
        w = want[rate]
        got = got[int(start):][:int(frames) or None]
        n = min(len(got), len(w))
        a, b = got[2000:n - 2000], w[2000:n - 2000]
        level = 20 * np.log10(np.sqrt(np.mean((a - b) ** 2)) / np.sqrt(np.mean(b ** 2)) + 1e-9)
        # FFmpeg leaves out the last packet of its own MP2.
        ok = level < most and len(got) >= len(w) - 481 and (not int(frames) or len(got) - len(w) < 2048)
        bad += not ok
        print(f'{name}: start {start}, {len(got) - len(w):+d} frames, difference {level:.1f} dB', '' if ok else 'BAD')
    raise SystemExit(bad > 0)


if __name__ == '__main__':
    main()
