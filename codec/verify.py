"""Regression checks on already packed bytes. No encoders needed."""
import os
import struct
import subprocess as sp
import zlib
from pathlib import Path

ROOT = Path.home() / "ctr/codec"
QEMU = [os.getenv("QEMU_ARM", "qemu-arm"), "-cpu", "arm11mpcore"]

def run(cmd, packet):
    b = sp.check_output(cmd, input=packet, timeout=90)
    heap, stack, code = struct.unpack("<3I", b[-12:])
    assert code == 0
    return b[:-12], heap, stack

if __name__ == "__main__":
    for line in Path("clips/expected.txt").read_text().splitlines()[1:]:
        name, frames, host, arm, *_ = line.split()
        packet = Path("clips", name+".fpk").read_bytes()
        for cmd, crc in (([ROOT/"host/test"],host), (QEMU+[ROOT/"arm/test"],arm)):
            pcm, heap, stack = run(cmd, packet)
            result = f"{zlib.crc32(pcm):08x}"
            print(name,cmd[-1],len(pcm)//8,result,heap,stack,flush=True)
            assert len(pcm) == int(frames)*8 and result == crc
        run([ROOT/"asan/test"],packet)
