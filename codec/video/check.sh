#!/bin/bash
# SPDX-License-Identifier: MIT
set -euo pipefail
source "$(dirname "$0")/../choice.sh"
d=$(cd "$(dirname "$0")" && pwd)
cd "${CARGO_TARGET_DIR:?}/films"
trap 'rm -f compare.yuv' EXIT
# First byte of examples/packets.rs is the stable Video number.
without_decoder() {
 [[ $FT_CODECS == free ]] || return 1
 case $(od -An -tu1 -N1 "$1" | tr -d ' ') in
    2|14|15|45) echo "skip $1 (software H.264, WMV3, VC-1 or Mobiclip needs FT_CODECS=all)" ;;
    *) return 1 ;;
 esac
}
for f in *.bin; do
 without_decoder "$f" && continue
 echo "$f"
 if [[ ${1:-host} == asan ]]; then
    "$CARGO_TARGET_DIR/video/$FT_CODECS/asan/test" < "$f" >/dev/null
    FTV_DAMAGE=1 "$CARGO_TARGET_DIR/video/$FT_CODECS/asan/test" < "$f"
 else
    "$CARGO_TARGET_DIR/video/$FT_CODECS/host/test" < "$f" > compare.yuv
    python3 "$d/compare.py" "${f%.bin}"
 fi
done
# more than eight bits: a no (packet refused or picture refused), never a picture and never the end of the program
for f in refused/*.bin; do
 without_decoder "$f" && continue
 rc=0; "$CARGO_TARGET_DIR/video/$FT_CODECS/${1:-host}/test" < "$f" > compare.yuv || rc=$?
 [[ ( $rc == 4 || $rc == 6 ) && ! -s compare.yuv ]] || { echo "$f: not refused ($rc)" >&2; exit 1; }
 echo "$f refused"
done
