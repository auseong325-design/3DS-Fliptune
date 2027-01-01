#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Run only on fresh synthetic vector directories made by vectors.py and usac_vectors.py.
set -euo pipefail
d=$(cd "$(dirname "$0")/../../codec" && pwd)
root=$(realpath -m "$1")
jobs=$(realpath "$(dirname "$0")")
lc3=$(realpath "$2")
wv=$(realpath "$3")
usac=$(realpath "$4")
mkdir "$root"
cd "$root"
mkdir -p lib ft licenses
flags="-O1 -g -fno-omit-frame-pointer -fno-pie -ffunction-sections -fdata-sections -fsanitize=address,undefined -fno-sanitize-recover=all"
cc=gcc
ar=ar
mode=asan
source "$d/extras/build.sh"
gcc $flags -DFT_BENCH_XAAC -Wl,--gc-sections -no-pie "$jobs/bench.c" -Llib -lextra -lxaac -lm -o bench
export FT_TEST_DIR="$root" ASAN_OPTIONS=halt_on_error=1:detect_leaks=1 UBSAN_OPTIONS=print_stacktrace=1:halt_on_error=1
export FT_NO_COUNT=1
PYTHONPATH="$jobs" python3 -B - "$lc3" "$wv" "$usac" <<'PY'
from pathlib import Path
import arm_cost as check,sys,os
check.Q=[]
for root,pattern,n in zip(map(Path,sys.argv[1:]),('[0-9]*.lc3*','wv*.wv','*.fpk'),(14,6,11)):
    vectors=sorted(p for p in root.glob(pattern) if p.suffix in {'.lc3','.lc3plus','.wv','.fpk'})
    assert len(vectors)==n,(pattern,vectors)
    os.environ['FT_ARM_PCM']=str(root/'compare')
    for p in vectors:
        check.run(p)
print('Verified all 31 complete PCM streams with the instrumented native bridges.')
PY
