#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Host tests of the app's service calls with libctru headers and stand-ins for the services.
# bash tools/align/services.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
out=${CARGO_TARGET_DIR:?}/services
ctru=${CTR_LIBCTRU:-$HOME/ctr/libctru/libctru}
patch -s -F0 -o "$CARGO_TARGET_DIR/csnd_handles.c" "$ctru/source/services/csnd.c" app/csrc/csnd-handles.patch
gcc -std=gnu11 -O2 -Werror -D__3DS__ -D_GNU_SOURCE -ffunction-sections -Wl,--gc-sections -Wno-pointer-to-int-cast     -Itools/chip/csrc -I"$CARGO_TARGET_DIR" -isystem "$DEVKITPRO/libctru/include" tools/align/csnd.c -o "$out"
"$out"
gcc -std=gnu11 -O2 -Wall -Wextra -Werror -D__3DS__ -D_GNU_SOURCE -ffunction-sections -Wl,--gc-sections \
    -Itools/chip/csrc -isystem "$DEVKITPRO/libctru/include" tools/align/services.c -o "$out"
"$out"
gcc -std=gnu11 -O2 -Wall -Wextra -Werror -D__3DS__ -D_GNU_SOURCE -ffunction-sections -Wl,--gc-sections \
    -Itools/chip/csrc -isystem "$DEVKITPRO/libctru/include" tools/align/net.c -o "$out"
"$out"
gcc -std=gnu11 -O2 -g -Wall -Wextra -Werror -Wno-unused-function -D__3DS__ -D_GNU_SOURCE -ffunction-sections -Wl,--gc-sections \
    -Itools/chip/csrc -isystem "$DEVKITPRO/libctru/include" tools/align/eyes.c -o "$out"
"$out"
gcc -std=gnu11 -O2 -Wall -Wextra -Werror -D__3DS__ -D_GNU_SOURCE -ffunction-sections -Wl,--gc-sections \
    -Itools/chip/csrc -isystem "$DEVKITPRO/libctru/include" tools/align/near.c -o "$out"
"$out"
