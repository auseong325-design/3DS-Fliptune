# SPDX-License-Identifier: MIT
"""The films of samples.sh, and any others, through our reader and our build of FFmpeg.

    samples.py compare FILE...   every picture against the ffmpeg of this computer (REF: another one)
    samples.py asan FILE...      whole and damaged packets under the address sanitizer
    samples.py damage FILE...    many rounds of damage under it, for EACH (20) seconds, from round FIRST (1) on
    samples.py sound FILE...     the first sound track against that of the ffmpeg of this computer, after codec/video/audio.sh
    samples.py cost FILE...      instructions of an ARM11 for one point; FILE@1: decoded at half its size

On Linux, after `cargo build -p ft-video --examples` and codec/video/build.sh host, asan or arm."""
import math
import os
import struct
import subprocess as sp
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

ROOT = Path(os.environ["CARGO_TARGET_DIR"])
# some samples are cut off or damaged: a packet that is refused does not end the film
LOOSE = dict(os.environ, FTV_LOOSE="1")

class NeedsDecoder(Exception):
    pass


def packets(film):
    """What examples/packets.rs writes: codec, size, what the decoder has to know, then the pictures; and what it says"""
    with tempfile.TemporaryDirectory() as d:
        r = sp.run([ROOT/"debug/examples/packets", film, d+"/a"], capture_output=True, text=True)
        if r.returncode or not r.stdout:
            raise ValueError((r.stderr.strip().split("\n") or ["nothing to read"])[0][:150])
        data = Path(d+"/a").read_bytes()
        if data and os.environ.get("FT_CODECS", "free") == "free" and data[0] in (2, 14, 15, 45):
            raise NeedsDecoder(r.stderr.split("\n")[0])
        return data, r.stderr.split("\n")[0]

def compare(film):
    data, head = packets(film)
    w, h = (n & ~1 for n in struct.unpack_from("<2I", data, 4))
    size = w*h*3//2
    r = sp.run([ROOT/"video"/os.environ.get("FT_CODECS", "free")/"host/test"], input=data, capture_output=True, env=LOOSE, timeout=300)
    if r.returncode:
        return f"{head} decoder {r.returncode}"
    kind = sp.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=pix_fmt", "-of", "csv=p=0", film],
                  capture_output=True, text=True).stdout.split("\n")[0].strip(",\r")
    # colours of palettes and RGB use the whole range with us
    full = "yuvj" in kind or "yuv" not in kind
    ref = sp.run([os.environ.get("REF", "ffmpeg"), "-v", "quiet", "-threads", "1", "-i", film, "-map", "0:v:0", "-fps_mode",
                  "passthrough", "-vf", f"crop={w}:{h}:0:0", "-pix_fmt", "yuvj420p" if full else "yuv420p", "-t", "60",
                  "-f", "rawvideo", "-"], capture_output=True).stdout
    # where the colours have to be made smaller, only the light can be the same
    part = size if "420" in kind else w*h
    ours, theirs = (np.frombuffer(b, np.uint8)[:len(b)//size*size].reshape(-1, size)[:, :part] for b in (r.stdout, ref))
    exact, worst = 0, (99.0, -1)
    for i, (a, b) in enumerate(zip(ours, theirs)):
        e = float(np.mean((a.astype(np.float32)-b)**2))
        exact += e == 0
        if e:
            worst = min(worst, (10*math.log10(65025/e), i))
    return f"{head} {kind}: {len(ours)} pictures, FFmpeg {len(theirs)}, the same {exact}, worst {worst[0]:.0f} dB at {worst[1]}"

def asan(film):
    data, _ = packets(film)
    for more in ({}, {"FTV_DAMAGE": "1"}):
        r = sp.run([ROOT/"video"/os.environ.get("FT_CODECS", "free")/"asan/test"], input=data, stdout=sp.DEVNULL, stderr=sp.PIPE, env=LOOSE | more)
        if r.returncode:
            return f"FAILED {more} {r.returncode} {r.stderr.decode()[-1500:]}"
    return "clean"

def damage(film):
    data, _ = packets(film)
    # a console has no more memory either
    env = dict(os.environ, ASAN_OPTIONS="detect_leaks=1:allocator_may_return_null=1:max_allocation_size_mb=48")
    r = sp.run([ROOT/"video"/os.environ.get("FT_CODECS", "free")/"asan/damage", os.environ.get("EACH", "20"), os.environ.get("FIRST", "1")], input=data,
               capture_output=True, env=env)
    return f"FAILED {r.returncode} {r.stderr.decode()[-3000:]}" if r.returncode else r.stdout.decode().strip()

def sound(film):
    r = sp.run([ROOT/"debug/film-audio", "raw", film], capture_output=True, timeout=300)
    if r.returncode:
        return f"no sound: {r.stderr.decode().strip().split(chr(10))[1][:150]}"
    codec, rate, channels, bad, far = r.stderr.decode().split()[-5:]
    ref = sp.run([os.environ.get("REF", "ffmpeg"), "-v", "quiet", "-i", film, "-map", "0:a:0", "-af",
                  "pan=stereo|c0=c0|c1=c0" if channels == "1" else "anull", "-ac", "2", "-ar", rate, "-f", "s32le", "-"], capture_output=True).stdout
    a, b = (np.frombuffer(x[:len(x)//8*8], "<i4").reshape(-1, 2)/2.0**31 for x in (r.stdout, ref))
    n = 1 << 17
    if min(len(a), len(b)) < 4096:
        return f"{codec} {rate} Hz: {len(a)} values, FFmpeg {len(b)}"
    # where one lies in the other: a loud place in the middle
    p, q = (np.pad(x[:n].mean(axis=1), (0, 2*n-len(x[:n]))) for x in (a, b))
    lag = int(np.argmax(np.fft.irfft(np.fft.rfft(p)*np.conj(np.fft.rfft(q)))))
    lag = lag-2*n if lag > n else lag
    x, y = a[max(lag, 0):], b[max(-lag, 0):]
    m = min(len(x), len(y))
    x, y = x[:m], y[:m]
    size = lambda v: float(np.mean(v**2))+1e-18
    k = float((x*y).sum()/((y*y).sum()+1e-18))
    parts = [10*math.log10(size(y[i:i+4096])/size(x[i:i+4096]-y[i:i+4096])) for i in range(0, m-4095, 4096) if size(y[i:i+4096]) > 1e-8]
    low = sorted(parts)[len(parts)//20] if parts else 0
    return (f"{codec} {rate} Hz x{channels}: {len(a)/int(rate):.2f} s, FFmpeg {len(b)/int(rate):.2f} s, moved by {lag}, as loud {k:.3f}, "
            f"{10*math.log10(size(y)/size(x-y)):.0f} dB, worst twentieth {low:.0f} dB, {bad} bad packets, off by {far} s")

def count(data):
    """Instructions, pictures and the most memory"""
    with tempfile.TemporaryFile() as src:
        src.write(data)
        src.seek(0)
        with sp.Popen(["qemu-arm", "-cpu", "arm11mpcore", "-d", "in_asm,exec,nochain", ROOT/"video"/os.environ.get("FT_CODECS", "free")/"arm/test"], stdin=src,
                      stdout=sp.PIPE, stderr=sp.PIPE) as p:
            blocks, length, total = {}, 0, 0
            for line in p.stderr:
                if line.startswith(b"IN:"):
                    length = 0
                elif line.startswith(b"OBJD-T:"):
                    length += len(line.split()[1])//8
                elif line.startswith(b"Trace "):
                    k = line.split()[2]
                    if length:
                        blocks[k], length = length, 0
                    total += blocks[k]
            return total, *struct.unpack("<2I", p.stdout.read())

def cost(film):
    film, _, half = film.partition("@")
    data, head = packets(film)
    data = bytearray(data)
    data[2] |= int(half or 0)
    _, w, h, extra = struct.unpack_from("<4I", data)
    ends = [16+extra]
    while ends[-1] < len(data) and len(ends) <= int(os.environ.get("N", "16")):
        ends.append(ends[-1]+12+struct.unpack_from("<I", data, ends[-1])[0])
    # the first ones only to get over the opening and the whole picture
    a, b = count(bytes(data[:ends[len(ends)//4]])), count(bytes(data[:ends[-1]]))
    each = (b[0]-a[0])/max(1, b[1]-a[1])
    return f"{head}: {each/1000:.0f} thousand for a picture, {each/(w*h):.1f} for a point, {b[2]>>10} KB"

def main():
    what = {"compare": compare, "sound": sound, "asan": asan, "damage": damage, "cost": cost}[sys.argv[1]]
    def one(film):
        try:
            said = what(film)
        except NeedsDecoder as e:
            said = f"skip {e} (requires FT_CODECS=all)"
        except (ValueError, struct.error, sp.TimeoutExpired) as e:
            said = f"not read: {e}"
        print(f"{Path(film).name}: {said}", flush=True)
        return "FAILED" not in said
    with ThreadPoolExecutor(4) as pool:
        sys.exit(not all(list(pool.map(one, sys.argv[2:]))))
main()
