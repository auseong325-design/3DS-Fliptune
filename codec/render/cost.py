"""Estimated work of the test songs on the old console: ARM instructions counted by QEMU, as ../profile.py does it.
  python3 cost.py [name...]        after test.sh; names of fixtures.py
A second of music in the middle of the first blocks, and what opening the song costs once. 2.5 cycles for an instruction, which
is what decoders took on the console (docs/ARCHITECTURE.md, chapter 2), of 268 million in a second."""
import os
import struct
import subprocess as sp
import sys
from collections import Counter
from pathlib import Path

root = Path(os.environ.get("CARGO_TARGET_DIR", Path.home() / "ctr/build/t/render")) / "render"

def count(song, blocks):
    song = song[:12] + struct.pack("<I", blocks) + song[16:]
    read, write = os.pipe()
    # QEMU's messages go to a pipe of their own, so that the program can be fed at the same time.
    with sp.Popen(["qemu-arm", "-cpu", "arm11mpcore", "-d", "in_asm,exec,nochain", "-D", f"/dev/fd/{write}", root / "arm/test"],
                  stdin=sp.PIPE, stdout=sp.DEVNULL, stderr=sp.DEVNULL, pass_fds=[write]) as run:
        os.close(write)
        if not os.fork():
            os.close(read)
            run.stdin.write(song)
            run.stdin.close()
            os._exit(0)
        run.stdin.close()
        known, stats, length, name = {}, Counter(), 0, "?"
        with os.fdopen(read, "rb", 1 << 20) as log:
            for line in log:
                if line.startswith(b"Trace "):
                    key = line.split()[2]
                    if length:
                        known[key] = name, length
                        length = 0
                    name, n = known[key]
                    stats[name] += n
                elif line.startswith(b"IN:"):
                    name, length = line[3:].strip().decode() or "?", 0
                elif line.startswith(b"OBJD-T:"):
                    length += len(line.split()[1]) // 8
        os.wait()
    return stats

SECOND = 32
print("song          instructions a second   share of 268 MHz   to open it   memory")
for path in [root / "fixtures" / n for n in sys.argv[1:]] or sorted((root / "fixtures").iterdir()):
    song = path.read_bytes()
    rate = struct.unpack_from("<I", song, 8)[0]
    first = count(song, 1)
    all = count(song, 1 + SECOND)
    all.subtract(first)
    test = sp.run(["qemu-arm", "-cpu", "arm11mpcore", root / "arm/test"],
                  input=song[:12] + struct.pack("<I", 1 + SECOND) + song[16:], capture_output=True)
    memory, frames = struct.unpack("<2I", test.stderr[-8:])
    a_second = sum(all.values()) * rate / (frames - 1024)
    print(f"{path.name:12} {a_second / 1e6:12.1f} million {a_second * 2.5 / 268e6 * 100:15.0f} % {sum(first.values()) * 2.5 / 268e6:14.2f} s {memory / 1024:8.0f} KB  ",
          ", ".join(f"{n} {v * 100 // sum(all.values())}" for n, v in all.most_common(4)), flush=True)
