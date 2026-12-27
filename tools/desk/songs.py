#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Twelve long songs, one for each kind of file, that say where they are (see src/coded.rs).

  python3 tools/desk/songs.py ~/ctr/build/t/desk/songs

Needs numpy, ffmpeg with libmp3lame, libopus and libvorbis, and fdkaac for HE-AAC. About 120 MB. Twelve covers too.
Left and right are a tone of 5 turns in 160 frames of the 3DS output, louder and softer with the sine and the cosine of an
angle that turns once in 1.15^k seconds for song k, beside an even one of 6 turns."""
import os, subprocess, sys
import numpy as np

OUT = 32728
FDK = os.path.expanduser('~/ctr/codec/tools/usr')
# file, rate, bits, seconds, arguments for ffmpeg
SONGS = [
    ('0.mp3', 44100, 16, 211, '-c:a libmp3lame -b:a 128k'),
    ('1.flac', 44100, 16, 187, '-c:a flac'),
    ('2.m4a', 44100, 16, 243, '-c:a aac -b:a 192k -movflags +faststart'),
    ('3.opus', 48000, 16, 203, '-c:a libopus -b:a 128k'),
    ('4.ogg', 44100, 16, 178, '-c:a libvorbis -q:a 5'),
    ('5.mp3', 48000, 16, 265, '-c:a libmp3lame -q:a 0'),
    ('6.m4a', 44100, 16, 229, 'fdk'),
    ('7.flac', 96000, 24, 121, '-c:a flac -sample_fmt s32 -bits_per_raw_sample 24'),
    ('8.m4a', 44100, 16, 152, '-c:a alac'),
    ('9.mp3', 44100, 16, 196, '-c:a libmp3lame -b:a 320k'),
    ('10.wav', 48000, 16, 113, '-c:a pcm_s16le'),
    ('11.mp3', 44100, 16, 158, '-c:a libmp3lame -b:a 64k -ar 22050'),
]


def sound(voice, rate, frames, bits):
    t = np.arange(frames) / rate
    turn = 2 * np.pi * t / 1.15 ** voice
    moving, even = (np.sin(2 * np.pi * OUT * k / 160 * t) for k in (5, 6))
    noise = np.random.default_rng(voice).normal(0, 3e-4, (frames, 2))
    x = 0.3 * np.stack([(1 + 0.6 * f(turn)) * moving + even for f in (np.sin, np.cos)], 1) + noise
    full = 2 ** (bits - 1) - 1
    x = np.round(x * full).astype(np.int32)
    return (x << 32 - bits).tobytes() if bits > 16 else x.astype(np.int16).tobytes()


def main():
    folder = sys.argv[1]
    os.makedirs(folder, exist_ok=True)
    lines = []
    for voice, (name, rate, bits, secs, args) in enumerate(SONGS):
        frames, path = secs * rate + voice * 777, os.path.join(folder, name)
        x = sound(voice, rate, frames, bits)
        raw = f'-f {"s32le" if bits > 16 else "s16le"} -ar {rate} -ac 2 -i -'
        if args == 'fdk':
            head = subprocess.run(f'ffmpeg -v error {raw} -f wav -'.split(), input=x, capture_output=True, check=True)
            env = dict(os.environ, LD_LIBRARY_PATH=f'{FDK}/lib/x86_64-linux-gnu:{FDK}/lib')
            words = f'{FDK}/bin/fdkaac -S -I -p 5 -b 64000 -o {path} -'
            subprocess.run(words.split(), input=head.stdout, check=True, env=env)
        else:
            subprocess.run(f'ffmpeg -v error -y {raw} {args} {path}'.split(), input=x, check=True)
        lines.append(f'{name} {frames / rate:.6f}\n')
    for i, side in enumerate([300, 500, 600, 500, 1000, 240, 500, 1400, 640, 500, 800, 500]):
        look = f'gradients=s={side}x{side}:seed={i + 1}:n=6'
        subprocess.run(f'ffmpeg -v error -y -f lavfi -i {look} -frames:v 1 -q:v 3 {folder}/{i}.jpg'.split(), check=True)
    with open(os.path.join(folder, 'list.txt'), 'w') as f:
        f.writelines(lines)


if __name__ == '__main__':
    main()
