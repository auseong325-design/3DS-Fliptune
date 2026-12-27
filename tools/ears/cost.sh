#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# How many ARM instructions the decoders need for a frame of each song.
#   bash tools/ears/cost.sh FOLDER|FILE.fpk...
# Prints: song, codec, rate, instructions for a frame, and share of the time of an old 3DS at 2.5 cycles for an instruction
# (estimated; measured decoders took 2.4 to 3.0). Reading, changing the rate and the output come on top.
set -euo pipefail
export PATH=/opt/devkitpro/devkitARM/bin:$PATH
t=${CARGO_TARGET_DIR:?see tools/in.sh}/cost; lib=${FT_CODEC_ARM:-$(bash codec/build.sh arm)/lib}; mkdir -p "$t"
gcc -O2 -o "$t/count" tools/ears/cost.c
arm-none-eabi-gcc -O2 -march=armv6k -mtune=mpcore -mfloat-abi=hard -mfpu=vfp -mtp=soft -marm -nostartfiles -specs=nosys.specs \
    -Wl,--gc-sections,-e,_start,-Ttext-segment=0x10000 -Icodec codec/test.c -L"$lib" -ldec -lavcodec -lavutil -lopus -lm -o "$t/test" 2>/dev/null
if [ -d "$1" ]; then
    rm -rf "$t/fpk"; mkdir "$t/fpk"
    cargo run -q --profile desk -p ft-ears -- packets "$1" --to "$t/fpk"
    set -- $(ls "$t"/fpk/*.fpk | sort -V)
fi
run() { { qemu-arm -cpu arm11mpcore -d in_asm,exec,nochain "$t/test" 2>&1 >"$t/out" || true; } | "$t/count"; }
for f; do
    python3 - "$f" "$t/none" <<'P'
import sys, struct
b = bytearray(open(sys.argv[1], 'rb').read()); b[16:24] = bytes(8); open(sys.argv[2], 'wb').write(b)
P
    before=$(run < "$t/none"); all=$(run < "$f")
    # what came out: eight bytes for a frame, and three numbers at the end, the last of them 0 if all went well
    python3 - "$f" "$t/out" "$before" "$all" <<'P'
import sys, struct, os
name, out, before, all_ = sys.argv[1:]
codec, rate = struct.unpack_from('<II', open(name, 'rb').read(12), 4)
frames = (os.path.getsize(out) - 12) // 8; bad, = struct.unpack('<I', open(out, 'rb').read()[-4:])
each = (int(all_) - int(before)) / max(frames, 1)
print(os.path.basename(name)[:-4], codec, rate, round(each), f'{each * 2.5 * rate / 268111856 * 100:.1f} %', f'error {bad}' if bad else '')
P
done
