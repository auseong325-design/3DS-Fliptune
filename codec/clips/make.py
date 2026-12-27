"""Build and check raw access-unit packs. No container parsing in the 3DS app."""
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import zlib
os.environ.update(OMP_NUM_THREADS="1", OPENBLAS_NUM_THREADS="1")
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parent))
from tune import tune

HERE = Path(__file__).resolve().parent
ROOT = Path.home() / "ctr/codec"
TOOLS = ROOT / "tools/usr"
QEMU = os.environ.get("QEMU_ARM") or shutil.which("qemu-arm") or str(Path.home() / "qemu/root/usr/bin/qemu-arm")
CASES = [
    ("mp3", 1, 44100, ["libmp3lame", "-b:a", "320k", "-write_xing", "0"]),
    ("heaac", 2, 44100, ["5", "64000"]),
    ("heaacv2", 2, 44100, ["29", "32000"]),
    ("flac", 4, 96000, ["flac", "-sample_fmt", "s32", "-bits_per_raw_sample", "24"]),
    ("opus", 5, 48000, ["libopus", "-b:a", "128k", "-vbr", "off", "-frame_duration", "20"]),
]

def source(rate):
    # These listening tests use the original passage from tune.py.
    return np.rint(tune(rate) * (2**23-1)).astype("<i4") * 256

def run(args, data=None):
    return subprocess.run(args, input=data, stdout=subprocess.PIPE, check=True, timeout=60).stdout

def undump(s):
    return b"".join(bytes.fromhex(line.split(": ",1)[1].split("  ",1)[0])
                    for line in s.splitlines() if ": " in line)

def encode(name, cid, rate, args, src):
    path = ROOT / (name + "." + ("m4a" if cid == 2 else name))
    ff = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-f", "s32le",
          "-ar", str(rate), "-ac", "2", "-i", "pipe:0"]
    if cid == 2:
        wav = ROOT / "signal.wav"
        run(ff + ["-c:a", "pcm_s16le", wav], src.tobytes())
        env = dict(os.environ, LD_LIBRARY_PATH=str(TOOLS / "lib/x86_64-linux-gnu"))
        subprocess.run([TOOLS/"bin/fdkaac","-S","-p",args[0],"-b",args[1],"-o",path,wav],
                       env=env, check=True, timeout=60)
    else:
        run(ff + ["-c:a"] + args + [path], src.tobytes())
    info = json.loads(run(["ffprobe","-v","error","-select_streams","a:0","-show_packets",
                          "-show_streams","-show_data","-of","json",path]))
    stream = info["streams"][0]
    print(name, stream.get("profile"), stream.get("bits_per_raw_sample"), stream.get("bit_rate"), flush=True)
    assert int(stream["sample_rate"]) == rate and stream["channels"] == 2
    if cid == 2:
        assert stream["profile"] == ("HE-AAC" if args[0] == "5" else "HE-AACv2")
    if cid == 4:
        assert stream["bits_per_raw_sample"] == "24"
    extra = undump(stream.get("extradata","")) if cid in (2,4) else b""
    packets = [undump(p["data"]) for p in info["packets"]]
    assert all(len(p)==int(meta["size"])>0 for p,meta in zip(packets,info["packets"]))
    return (struct.pack("<4s7I", b"FPK1",cid,rate,2,len(packets),0,max(map(len,packets)),len(extra))
            + extra + bytes(-len(extra)%4)
            + b"".join(struct.pack("<I",len(p))+p for p in packets))

def decode(pack, arm=False):
    cmd = [QEMU,"-cpu","arm11mpcore",ROOT/"arm/test"] if arm else [ROOT/"host/test"]
    b = run(cmd,pack)
    heap, stack, code = struct.unpack("<3I",b[-12:])
    assert code == 0
    pcm = np.frombuffer(b[:-12],dtype="<i4").reshape(-1,2)
    return pcm, f"{zlib.crc32(b[:-12]):08x}", heap, stack

def quality(src, pcm):
    # Linear cross-correlation with zero padding, then both full channels.
    x, y = src.astype(float), pcm.astype(float)
    size = 1 << (len(x)+len(y)).bit_length()
    corr = np.fft.irfft(np.conj(np.fft.rfft(x[:,0],size))*np.fft.rfft(y[:,0],size))
    delay = int(np.argmax(corr[:len(y)-len(x)+1]))
    window = y[delay:delay+len(x)]
    return delay, np.sum(x*window) / np.sqrt(np.sum(x*x)*np.sum(window*window))

def check(name, pack, src):
    pcm, crc, _, _ = decode(pack)
    pack = pack[:20] + struct.pack("<I",len(pcm)) + pack[24:]
    delay, rho = quality(src,pcm)
    print(name, len(pcm), crc, delay, rho, flush=True)
    if name == "flac":
        assert np.array_equal(src,pcm)
    assert rho > .55
    arm, acrc, heap, stack = decode(pack,True)
    assert arm.shape == pcm.shape
    delta = np.abs(pcm.astype(np.int64)-arm).max()
    adelay, arho = quality(src,arm)
    assert delay == adelay and abs(rho-arho) < .001
    # MP3, AAC and FLAC must match the PC bit for bit. Opus allows its ARM arithmetic to round differently:
    # accept at most 2**11 of 2**31, which is below half a step of 16-bit sound.
    print("largest difference", delta, "changed", float((pcm != arm).mean()), flush=True)
    assert delta <= (2048 if name == "opus" else 0)
    run([ROOT/"asan/test"],pack)
    row = f"{name} {len(pcm)} {crc} {acrc} {delay} {rho:.6f} {arho:.6f} {delta} {heap} {stack}"
    print(row,flush=True)
    return pack,row

if __name__ == "__main__":
    lines = ["# clip frames host_crc32 arm_crc32 lag host_corr arm_corr max_abs_delta arm_heap_B arm_stack_B"]
    for name,cid,rate,args in CASES:
        src = source(rate)
        path = HERE / (name+".fpk")
        pack = path.read_bytes() if "--verify" in sys.argv else encode(name,cid,rate,args,src)
        pack,row = check(name,pack,src)
        lines.append(row)
        if "--verify" not in sys.argv:
            path.write_bytes(pack)
    result = "\n".join(lines)+"\n"
    if "--verify" in sys.argv:
        assert (HERE/"expected.txt").read_text() == result
    else:
        (HERE/"expected.txt").write_text(result)

