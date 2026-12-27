#!/bin/bash
# In WSL: writes the steps and builds the console program into dist/.  bash tools/pages/build.sh [release]
set -euo pipefail
B=$CARGO_TARGET_DIR/pages; ROOT=$PWD; mkdir -p "$B" dist/pages; rm -f dist/pages/*
cargo run -q -p ft-pages -- make dist/pages
cargo rustc -q -p ft-pages --lib --crate-type staticlib --target armv6k-nintendo-3ds -Z build-std=core,alloc --config 'profile.dev.panic="abort"' ${1:+--release}
cd "$B"
ARCH="-march=armv6k -mtune=mpcore -mfloat-abi=hard -mtp=soft"; CF="$ARCH -std=gnu11 -O2 -g -Wall -Wextra -Werror -mword-relocations -ffunction-sections -fdata-sections -D__3DS__ -I$DEVKITPRO/libctru/include -I."
picasso -o gfx.shbin "$ROOT"/app/shaders/{flat,solid}.v.pica; bin2s -a 4 -H gfx_shbin.h gfx.shbin > gfx_shbin.s
arm-none-eabi-gcc $CF -std=c11 ${1:+-DNDEBUG} -c "$ROOT/app/csrc/gfx.c" -o gfx.o; arm-none-eabi-gcc $CF -c "$ROOT/tools/pages/console.c" -o console.o; arm-none-eabi-gcc $ARCH -c gfx_shbin.s -o gfx_shbin.o
arm-none-eabi-gcc -specs=3dsx.specs -g $ARCH -Wl,--gc-sections,--wrap=gxCmdQueueWait -o pages.elf console.o gfx.o gfx_shbin.o "$CARGO_TARGET_DIR/armv6k-nintendo-3ds/${1:-debug}/libft_pages.a" -L$DEVKITPRO/libctru/lib -lcitro3d -lctru -lm
3dsxtool pages.elf "$ROOT/dist/pages.3dsx"; arm-none-eabi-size pages.elf
