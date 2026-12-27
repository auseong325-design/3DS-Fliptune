# SPDX-License-Identifier: GPL-3.0-only
from struct import pack, unpack_from
import subprocess as sp
import sys

from trial import run

# Vary the texture and the amount of motion, keeping the frame rate fixed.
sources = ["testsrc2", "mandelbrot", "testsrc2"]
filters = ["null", "format=yuv420p", "noise=alls=25:allf=t:all_seed=42"]
case = int(sys.argv[1])
assert 0 <= case < len(sources)
ff = ["ffmpeg", "-v", "error", "-threads", "1", "-filter_threads", "1"]
ivf = sp.check_output(ff + [
    "-f", "lavfi", "-i", sources[case] + "=s=400x240:r=24",
    "-vf", filters[case], "-frames:v", "24", "-pix_fmt", "yuv420p",
    "-c:v", "libvpx-vp9", "-threads", "1", "-cpu-used", "3", "-auto-alt-ref", "0",
    "-lag-in-frames", "0", "-g", "24", "-b:v", "0", "-crf", "32", "-f", "ivf", "-"])
ref = sp.check_output(ff + [
    "-c:v", "vp9", "-f", "ivf", "-i", "-", "-f", "rawvideo", "-"], input=ivf)
data = bytearray()
at = 32
for _ in range(24):
    size, = unpack_from("<I", ivf, at)
    data.extend(pack("<I", size))
    data.extend(ivf[at+12:at+12+size])
    at += size + 12
assert at == len(ivf) and len(ref) == 24*400*240*3//2
trace = "--check" not in sys.argv
out, counts = run("vp9-arm" if "--arm" in sys.argv else "vp9", data, trace)
assert out[:-4] == ref
print(case, len(ivf), "bytes, all planes match, peak heap", unpack_from("<I", out, -4)[0])
if trace:
    assert len(counts) == 24
    n, misses, share = map(sum, zip(*counts))
    print(n, misses, share / 2, "percent of two cores, slowest frame ms",
          max(row[2] for row in counts) * 10)
