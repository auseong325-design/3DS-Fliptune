#!/bin/bash
# Runs one command for this project inside WSL, from Git Bash on Windows.
#   bash tools/w.sh [--heavy] <name> <command...>      (see tools/in.sh)
export MSYS_NO_PATHCONV=1
here=$(cd "$(dirname "$0")" && pwd)
source "$here/../codec/choice.sh"
export WSLENV=FT_CODECS${WSLENV:+:$WSLENV}
exec wsl.exe -e bash "/mnt$here/in.sh" "$@"
