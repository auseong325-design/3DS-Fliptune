#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Build the same fixed, portable core for Fliptune and the host verifier.
set -euo pipefail
export LC_ALL=C
here=$(cd -- "$(dirname -- "$0")" && pwd)
target=${1:?arm or host}
archive=$(realpath "${2:?path to lazyusf2 source archive}")
dest=${3:?output directory}
hash=05bcfdcb28b6d63ff77773253849bdae40f38a5c9b998f9edf2a2696918526b4
test "$(sha256sum < "$archive" | cut -d' ' -f1)" = "$hash" ||
    { echo 'USF source digest does not match the pinned archive' >&2; exit 1; }
case $target in
    arm)
        prefix=arm-none-eabi-
        # Unroll the RSP interpreter's fixed eight-lane vector operations.
        # Other objects retain -O2 for the ARM11 instruction cache.
        rsp=-O3
        arm=(-march=armv6k -mtune=mpcore -mfloat-abi=hard -mfpu=vfp -mtp=soft -marm -mword-relocations
            -I"${DEVKITPRO:-/opt/devkitpro}/portlibs/3ds/include")
        ;;
    host) prefix=; arm=(); rsp= ;;
    *) echo 'expected arm or host' >&2; exit 1 ;;
esac
mkdir -p -- "$dest/include/usf"
dest=$(realpath "$dest")
temp=$(mktemp -d "$dest/usf-src.XXXXXXXX")
cleanup() {
    # Only the fresh extraction created by mktemp belongs to this invocation.
    [[ -d $temp && ! -L $temp && $(realpath "$temp") == "$temp" &&
       $(dirname "$temp") == "$dest" && $(basename "$temp") == usf-src.???????? ]] ||
        return 1
    rm -rf -- "$temp"
}
trap cleanup EXIT
tar -xzf "$archive" --strip-components=1 -C "$temp"
cd "$temp"
patch -p1 --batch -s --fuzz=0 < "$here/port.patch"
cp "$here/core.c" usf/usf.c
cp "$here/limits.h.in" usf/ft_limits.h
cp "$here/fliptune.h" usf/
cp "$here/../../alloc.h" .
# Linux and ARM builds use no recompiler and no executable mappings.
mkdir -p sys
: > sys/mman.h
flags=(-O2 -std=gnu11 -DNDEBUG -I. -ffunction-sections -fdata-sections -fno-strict-aliasing
    -fwrapv -fno-common -fstack-usage -ffile-prefix-map="$temp"=lazyusf2 -fdebug-prefix-map="$temp"=lazyusf2)
if [[ ${USF_STANDALONE:-0} == 1 ]]; then flags+=(-DFTUSF_STANDALONE); fi
read -ra extra <<< "${USF_CFLAGS:-}"
# Ignore an inherited jobserver. Bound the separate per-platform build to a
# small number of workers even when rendering is built with a large -j value.
MAKEFLAGS= make -s -j"${USF_JOBS:-3}" liblazyusf.a CPU=arm ARCH=arm ROPTS="$rsp" \
    CC="${prefix}gcc" AR="${prefix}ar" OBJS_RECOMPILER_arm=r4300/empty_dynarec.o \
    CFLAGS="-c ${flags[*]} ${arm[*]} ${extra[*]}"
cp usf/usf.h usf/fliptune.h "$dest/include/usf/"
find . -name '*.su' -print0 | sort -z | xargs -0 cat > "$dest/stack.su"
mv liblazyusf.a "$dest/liblazyusf.a"
