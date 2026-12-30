#!/bin/bash
# Locate the shared art environment from either checkout layout, or use PATH.
set -eu
base=$(cd "$(dirname "$0")/../.." && pwd)
if [ "$(basename "$base")" = w ]; then base=$(dirname "$base"); fi
py="$(dirname "$base")/film/venv/Scripts/python.exe"
if [ -f "$py" ]; then echo "$py"; else echo python; fi
