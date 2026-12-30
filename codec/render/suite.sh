#!/bin/bash
# The tests of the earlier edition with the decoders of this one: some hundred songs, for each of which the test knows by theory,
# by a model or by another player what has to come out.
#   suite.sh vgm sid sdat gsf psf gme midi xmp mdx sap_more s98 xmi hvl    no names: all of these; sid:filter: only the tests that are called so
#   HERE=1 suite.sh vgm                             at the rate of this console. The tests are made for that of the DSi:
#                                                   some then ask for more than the rate allows
set -euo pipefail
cd "$(dirname "$0")"
root="${CARGO_TARGET_DIR:-$HOME/ctr/build/t/render}/render"
tests=$(cd "${FT_DS_TESTS:-../../../../release-054/src/player/tests/formats}" && pwd)
[ "${HERE:-}" ] || export FLAGS="-DSYNTH_RATE=47605 -DOUT_RATE_DEN=704"
work=$root/suite${HERE:+-here}
for mode in host asan; do OUT="$work/$mode" bash build.sh "$mode" "$work/$mode/decode"; done
export DECODE="$work/host/decode" DECODE_SAN="$work/asan/decode" FORMAT_WORK="$work/songs" BANK="$PWD/../../assets/midi.bank"
export PYTHONDONTWRITEBYTECODE=1 PYTHONPYCACHEPREFIX="$work" PATH=$PATH:/opt/devkitpro/devkitARM/bin
[ $# -gt 0 ] || set -- vgm sid sdat gsf psf gme midi xmp mdx sap_more s98 xmi hvl
python3 suite.py "$tests" "$@"
