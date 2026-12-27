#!/bin/bash
# Windows Git Bash: build in WSL, run in the private emulator, take pictures.  usage: tools/try.sh kind name seconds [lines]
set -o pipefail
export MSYS_NO_PATHCONV=1; D=$(cd "$(dirname "$0")/.." && pwd -W); N=fliptune-3ds-check; [ "$1" = sim ] && N=$N-sim
wsl.exe --cd "$D" -e bash -lc "bash build.sh $1 > ~/ctr/build/$1.log 2>&1; r=\$?; grep -v 'Used lz11\|Assembler mess\|end of file in\|GNU-stack\|deprecated and' ~/ctr/build/$1.log | tail -${4:-40}; exit \$r" || exit 1
if [ -n "$3" ]; then powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$D/tools/shot.ps1" -App "$D/dist/$N.3dsx" -Out "$D/../out/$2" -At "$3"; fi
