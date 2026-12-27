#!/bin/bash
# Compare the optimized link with the unmodified libavcodec.a at libctru FPSCR.
set -euo pipefail
cd "$(dirname "$0")"
r=$HOME/ctr/codec; lib=$(bash build.sh arm)
mkdir -p "$r"/{scalar,vector}
flags=(-O2 -march=armv6k -mtune=mpcore -mfloat-abi=hard -mfpu=vfp -mtp=soft -marm
       -nostartfiles -specs=nosys.specs -Wl,--gc-sections,-e,_start,-Ttext-segment=0x10000)
for mode in scalar vector; do
    opt=()
    if [[ $mode == scalar ]]; then opt=(-DFT_SCALAR -L"$lib/ff/libavcodec" -L"$lib/ff/libavutil"); fi
    arm-none-eabi-gcc "${flags[@]}" -DCTR_FPSCR "${opt[@]}" -I"$lib/include" test.c dec.c -L"$lib/lib" \
        -lavcodec -lavutil -lopus -lm -o "$r/$mode/test"
done
python3 - <<'PY'
from pathlib import Path
from verify import run, QEMU, ROOT
for path in [*Path("clips").glob("*.fpk"),*ROOT.glob("*.m4a.fpk"),*ROOT.glob("*.mp3.fpk"),ROOT/"mp1.fpk"]:
    p=path.read_bytes()
    a,b=[run(QEMU+[ROOT/m/"test"],p)[0] for m in ("scalar","vector")]
    print(path.name,len(a)//8, "equal" if a==b else "mismatch")
    assert a==b
PY
python3 profile.py scalar vector
