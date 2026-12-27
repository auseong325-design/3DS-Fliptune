#!/bin/bash
# WMA files from the encoders in Windows, out of the test signal, into ~/ctr/songs. In Git Bash:  bash tools/songs/windows.sh <name>
# With "tone" behind the name also codec/clips/tone-*.wma. (tone.mpc is `mpcenc` of Debian's musepack-tools with the same tone.)
set -euo pipefail
cd "$(dirname "$0")/../.."
dir=target/songs; mkdir -p $dir
bash tools/w.sh "${1:?name}" bash -c "cp ~/ctr/clips/s16.wav $dir/"
here=$(cygpath -w "$PWD/$dir")
make() {
  /c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/songs/wma.ps1 \
    -src "$here\\$from" -dst "$here\\$1" -sub "$2" -rate "$3" -ch "$4" -bits 16 -bps "$5" | grep can=
}
two="{00000161-0000-0010-8000-00AA00389B71}"
pro="{00000162-0000-0010-8000-00AA00389B71}"
from=s16.wav
make win-64.wma no 44100 2 64000
make win-192.wma no 44100 2 192000
make win-20.wma no 22050 1 20000
make win-pro.wma "$pro" 44100 2 128000
make win2-128.wma "$two" 44100 2 128000
make win2-64.wma "$two" 44100 2 64000
make win2-160.wma "$two" 48000 2 160000
make win2-20.wma "$two" 22050 1 20000
make win2-8.wma "$two" 8000 1 8000
bash tools/w.sh "$1" bash -c "mkdir -p ~/ctr/songs && cp $dir/win*.wma ~/ctr/songs/"
if [ "${2:-}" = tone ]; then
  # 440 Hz, as loud at both ends as in the middle
  bash tools/w.sh "$1" python3 -c "
import math, struct, wave
w = wave.open('$dir/tone.wav', 'wb')
w.setparams((2, 2, 44100, 9000, 'NONE', ''))
w.writeframes(b''.join(struct.pack('<h', round(8000 * math.cos(2 * math.pi * 440 * i / 44100))) * 2 for i in range(9000)))"
  from=tone.wav
  make tone-2.wma "$two" 44100 2 64000
  make tone-pro.wma no 44100 2 64000
  cp $dir/tone-*.wma codec/clips/
fi
rm -r $dir
