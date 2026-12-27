#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# bash tools/guide.sh [dist/fliptune.3dsx]
# With a program and its matching .elf, also take the ten pairs of pictures in Azahar.
set -euo pipefail
cd "$(dirname "$0")/.."
if (( $# > 1 )); then echo "usage: tools/guide.sh [program.3dsx]" >&2; exit 2; fi
if (( $# )); then
    [[ $1 == *.3dsx && -f $1 && -f ${1%.3dsx}.elf ]] || { echo "need $1 and its matching .elf" >&2; exit 1; }
    app=$(wslpath -w "$(realpath "$1")")
fi
mkdir -p shots
work=$(mktemp -d shots/guide.XXXXXXXX)
trap 'rm -rf -- "$work"' EXIT

pages() {
    names=(memo diary flip booth sticky words)
    poses=(written marked riffle glitter both three)
    args=()
    for p in "${names[@]}"; do args+=(--example "$p"); done
    mkdir "$work/pages-ko" "$work/pages-en"
    # The examples are host tools. Keep compilation short on a first run.
    CARGO_PROFILE_RELEASE_OPT_LEVEL=1 cargo build -q --release -p ft-table "${args[@]}"
    for i in "${!names[@]}"; do
        for lang in ko en; do
            FT_GUIDE_SHOT="$work/pages-$lang/${poses[i]}.png" \
                "${CARGO_TARGET_DIR:-target}/release/examples/${names[i]}" "$lang" >/dev/null
        done
    done
    echo "guide: page examples ready in ${SECONDS}s"
}

screens() {
    python3 tools/guide_card.py "$work"
    py=$(bash tools/art-python.sh)
    for lang in ko en; do
        echo "guide: taking $lang pictures"
        while ! "$py" -X utf8 tools/emu/emu.py run "$work/$lang.txt" --app "$app" --lang "$lang" \
            --card "$work/card-$lang" --out "$work/$lang" 2>"$work/emu.log"; do
            cat "$work/emu.log" >&2
            if ! grep -q 'others are using the emulators' "$work/emu.log"; then
                echo "guide: $lang walk failed after $(tail -1 "$work/$lang/events.jsonl" 2>/dev/null)" >&2
                exit 1
            fi
            # emu.py writes run.json even if it fails to get a turn.
            rm -f "$work/$lang/run.json"
            sleep 5
        done
    done
    echo "guide: both walks complete in ${SECONDS}s"
}

# Let the two walks share the time of a cold host build. Only one emulator at a time.
if (( $# )); then
    pages & build=$!
    screens & walk=$!
    failed=0
    wait "$build" || failed=1
    wait "$walk" || failed=1
    (( failed == 0 )) || exit 1
    python3 tools/guide.py "$work" --screens
else
    pages
    python3 tools/guide.py "$work"
fi
echo "guide: updated docs/images/{ko,en} in ${SECONDS}s"
