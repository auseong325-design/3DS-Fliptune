#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# In Git Bash, from the hub or an isolated worker: bash tools/release.sh
set -euo pipefail
cd "$(dirname "$0")/.."
export FT_RELEASE=1
source codec/choice.sh
mkdir -p dist shots
mkdir dist/.release-lock || { echo "A release is already running here" >&2; exit 1; }
trap 'rmdir dist/.release-lock' EXIT
git diff --exit-code --quiet HEAD -- || { echo "Commit tracked changes first" >&2; exit 1; }
rev=$(git rev-parse HEAD)
worker=$(basename "$PWD")
[ "$worker" != fliptune-3ds ] || worker=release
stage=$(mktemp -d shots/release.XXXXXXXX)
mkdir "$stage/out"
echo "Release $rev in $stage"
git archive "$rev" > "$stage/tree.tar"
bash tools/w.sh "$worker" bash link/fetch.sh
build() {
    bash tools/w.sh --heavy "$worker" bash tools/release-build.sh "$stage" "$1" > "$stage/$1.log" 2>&1 ||
        { tail -25 "$stage/$1.log" >&2; return 1; }
    tail -6 "$stage/$1.log"
}
smoke() {
    local out="$stage/$1" app="$stage/binary/$2" i
    for i in {1..600}; do
        if PYTHONIOENCODING=utf-8 "$py" tools/emu/emu.py run tools/emu/smoke.txt "$3" --card '~/ctr/card' \
            --app "$app" --elf "$stage/app.elf" --out "$out-$i" > "$out.txt" 2>&1; then
            for image in "$out-$i"/{start,after}-{top,bottom}.png; do test -s "$image" || return 1; done
            test ! -s "$out-$i/trouble.log" || return 1
            echo "$1 started from $app"
            return 0
        fi
        grep -q 'Permission denied: others are using the emulators' "$out.txt" || { tail "$out.txt" >&2; return 1; }
        sleep 1
    done
    echo "No emulator became free" >&2
    return 1
}
# Build the fresh checkout and the extracted source concurrently, each in its own slot.
build second & second=$!
if ! build first; then
    wait "$second" || true
    exit 1
fi
py=${FT_PYTHON:-$(bash tools/art-python.sh)}
smoke launcher 3ds/fliptune/fliptune.3dsx --old & old=$!
smoke installed fliptune.cia --new & new=$!
failed=0
for pid in "$old" "$new" "$second"; do wait "$pid" || failed=1; done
[ "$failed" = 0 ] || { echo "Release failed. See $stage" >&2; exit 1; }
cmp "$stage/fliptune.3dsx" "$stage/binary/3ds/fliptune/fliptune.3dsx"
cmp "$stage/fliptune.cia" "$stage/binary/fliptune.cia"
echo "Both executable formats match byte for byte"
bash tools/w.sh "$worker" python3 tools/release.py sums "$stage/out"
(cd "$stage/out" && sha256sum -c SHA256SUMS)
[ "$(git rev-parse HEAD)" = "$rev" ] || echo "Hub advanced during the build. Archives are for $rev"
if [ -e dist/release ]; then mv dist/release "$stage/previous"; fi
mv "$stage/out" dist/release
rm -f -- "$stage/tree.tar" "$stage/fliptune.3dsx" "$stage/fliptune.cia"
echo "Verified release for $rev in dist/release"
