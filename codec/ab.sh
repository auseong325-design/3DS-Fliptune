#!/bin/bash
# Two builds of the decoders against each other, on ARM under QEMU: the same sound (or pictures), and what each costs.
#   bash codec/ab.sh sound OLD/lib NEW/lib FILE.fpk...     (folders of codec/build.sh, tools/songs makes the files)
#   bash codec/ab.sh film OLD.a NEW.a FILE.bin...          (crates/video/tests.py makes the files)
# For each file: the first packets of it, millions of instructions, thousands of lines fetched into the 16 KB for code, and the
# change in cycles, estimated (icache.c).
set -euo pipefail
kind=$1 old=$2 new=$3; shift 3
d=$(cd "$(dirname "$0")" && pwd); t=${CARGO_TARGET_DIR:?see tools/in.sh}/ab; mkdir -p "$t"
gcc -O2 -o "$t/icache" "$d/icache.c"
flags="-O2 -march=armv6k -mtune=mpcore -mfloat-abi=hard -mfpu=vfp -mtp=soft -marm -nostartfiles -specs=nosys.specs -w
 -Wl,--gc-sections,-e,_start,-Ttext-segment=0x10000,--no-warnings"
if [ "$kind" = film ]; then
  sed -n '/^enum { CAP/q; /^#ifdef __arm__/,$p' "$d/test.c" >"$t/test_io.h"
  sed 's/^#ifndef __arm__$/#if 1/' "$d/video/test.c" >"$t/test.c"      # the planes, too
  for w in old new; do arm-none-eabi-gcc $flags -I"$t" -I"$d/video" "$t/test.c" "${!w}" -lm -o "$t/$w"; done
else
  for w in old new; do arm-none-eabi-gcc $flags "$d/test.c" -L"${!w}" -ldec -lavcodec -lavutil -lopus -lm -o "$t/$w"; done
fi 2>&1 | grep -v 'bin/ld: ' || true
arm-none-eabi-size "$t/old" "$t/new"
python3 - "$kind" "$t" "$@" <<'P'
import struct, subprocess as sp, sys
from pathlib import Path
kind, t, files = sys.argv[1], Path(sys.argv[2]), sys.argv[3:]
QEMU = ["qemu-arm", "-cpu", "arm11mpcore"]
bad = 0

def take(b, n):
    """The file with its first n packets"""
    if kind == "film":
        p = 16 + struct.unpack_from("<I", b, 12)[0]
        for _ in range(n):
            if p < len(b): p += 12 + struct.unpack_from("<I", b, p)[0]
        return b[:p]
    return b[:16] + struct.pack("<2I", min(n, struct.unpack_from("<I", b, 16)[0]), 0) + b[24:]

def cost(w, b):
    with sp.Popen(QEMU + ["-d", "in_asm,exec,nochain", t/w], stdin=sp.PIPE, stdout=sp.DEVNULL, stderr=sp.PIPE) as run:
        with sp.Popen([t/"icache"], stdin=run.stderr, stdout=sp.PIPE) as count:
            try: run.stdin.write(b); run.stdin.close()
            except BrokenPipeError: pass
            return [int(x) for x in count.stdout.read().split()]

for f in files:
    b = Path(f).read_bytes()
    out = [sp.run(QEMU + [t/w], input=take(b, 1 << 20), stdout=sp.PIPE) for w in ("old", "new")]
    # the last eight bytes of a sound are its stack and the end, those of a film only its memory
    same = out[0].returncode == out[1].returncode and out[0].stdout[:-12] == out[1].stdout[:-12]
    bad += not same
    a, c = [[y - x for x, y in zip(cost(w, take(b, 1)), cost(w, take(b, 12)))] for w in ("old", "new")]
    cycles = [2.5 * i + 45 * m for i, m in (a, c)]
    change = f"{100 * (cycles[1] / cycles[0] - 1):+.1f} %" if cycles[0] else "-"
    print(f"{Path(f).name:28} {'same' if same else 'DIFFERENT'}  {a[0]/1e6:7.2f} {c[0]/1e6:7.2f} M  {a[1]/1e3:7.1f} {c[1]/1e3:7.1f} k  {change}", flush=True)
sys.exit(bad > 0)
P
