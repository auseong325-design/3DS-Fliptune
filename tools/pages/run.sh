#!/bin/bash
# In Git Bash: builds the console program, plays the steps in an emulator (Azahar) and compares the pictures with ft-soft's.
#   bash tools/pages/run.sh <name> <folder of the emulator> [release]
# The pictures lie in dist/pages: from top to bottom the console's, ft-soft's, and the difference eight times as strong.
set -uo pipefail
cd "$(dirname "$0")/../.."; mkdir -p dist; name=${1:?name}; emu=${2:?folder of the emulator}; card=$emu/user/sdmc/pages
bash tools/w.sh --heavy "$name" bash tools/pages/build.sh ${3:-} > dist/pages.log 2>&1 || { grep -E -A9 '^error|error:|cannot|Error' dist/pages.log; exit 1; }
rm -rf "$card"; mkdir -p "$card"; cp dist/pages/*.step "$card"
"$emu/azahar.exe" "$(pwd -W)/dist/pages.3dsx" > /dev/null 2>&1 & pid=$!
for i in $(seq 120); do sleep 0.5; grep -qs '^over' "$card/said.txt" && break; done
sleep 0.5; kill $pid; wait $pid 2>/dev/null
cat "$card/said.txt"; cp "$card"/* dist/pages/
bash tools/w.sh "$name" cargo run -q -p ft-pages -- compare dist/pages 2>&1 | grep -av '^warning\|^ *|\|^ *=\|^ *-->\|^[0-9 ]* |\|^help'
