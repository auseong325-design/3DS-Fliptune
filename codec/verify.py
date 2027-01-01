"""Regression checks on already packed bytes. No encoders needed."""
import os
import struct
import shutil
import subprocess as sp
import zlib
from pathlib import Path

ROOT = Path.home() / "ctr/codec"
QEMU = [os.getenv("QEMU_ARM") or shutil.which("qemu-arm") or str(Path.home() / "qemu/root/usr/bin/qemu-arm"), "-cpu", "arm11mpcore"]
# The public decoder reads the AAC-LC core of the two 44.1 kHz HE-AAC clips.
# CRCs are for the entire stereo Q31 output on both host and ARM.
CORE = {"heaac": (2, 135168, "9616cbe7"), "heaacv2": (1, 136192, "dcb0f44e")}

def run(cmd, packet):
    b = sp.check_output(cmd, input=packet, timeout=90)
    heap, stack, code = struct.unpack("<3I", b[-12:])
    assert code == 0
    return b[:-12], heap, stack

if __name__ == "__main__":
    for line in Path("clips/expected.txt").read_text().splitlines()[1:]:
        name, frames, host, arm, *_ = line.split()
        packet = Path("clips", name+".fpk").read_bytes()
        if os.getenv("FT_CODECS", "free") == "free" and name in CORE:
            channels, frames, host = CORE[name]
            arm = host
            packet = bytearray(packet)
            # Supply the same stream parameters as the free MP4 reader.
            assert struct.unpack_from("<II", packet, 4) == (2, 44100)
            assert struct.unpack_from("<I", packet, 20)[0] == frames * 2
            struct.pack_into("<II", packet, 8, 22050, channels)
            struct.pack_into("<I", packet, 20, frames)
        for cmd, crc in (([ROOT/"host/test"],host), (QEMU+[ROOT/"arm/test"],arm)):
            pcm, heap, stack = run(cmd, packet)
            result = f"{zlib.crc32(pcm):08x}"
            print(name,cmd[-1],len(pcm)//8,result,heap,stack,flush=True)
            assert len(pcm) == int(frames)*8 and result == crc
        run([ROOT/"asan/test"],packet)
