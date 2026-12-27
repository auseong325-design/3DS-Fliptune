#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
bash "$here/fetch.sh"
cd "$CARGO_TARGET_DIR"
flags=(-O2 -ffunction-sections -fdata-sections -fstack-usage -fno-strict-aliasing)
prefix=
case ${1:?host or arm} in
  arm) prefix=arm-none-eabi-
       flags+=(-march=armv6k -mtune=mpcore -mfloat-abi=hard -mfpu=vfp -mtp=soft -marm -mword-relocations -D__3DS__ -I"$DEVKITPRO/libctru/include") ;;
  host) ;;
  *) exit 2 ;;
esac
mkdir -p "link-$1"
cd "link-$1"
if ! cmp -s "$here/config.h" include/mbedtls/mbedtls_config.h || [[ ! -f version ]] || ! grep -Fqx "3.6.8 ${flags[*]}" version; then
  tar -xjf ../mbedtls-3.6.8.tar.bz2 --strip-components=1
  cp "$here/config.h" include/mbedtls/mbedtls_config.h
  make -s -C library clean
  echo "3.6.8 ${flags[*]}" >version
fi
make -s -C library -j2 static CC="${prefix}gcc" AR="${prefix}ar" CFLAGS="${flags[*]}" >make.log
src=("$here/tls.c")
objs=(tls.o)
if [[ $1 == arm ]]; then src+=("$here/ctr.c"); objs+=(ctr.o); fi
"${prefix}gcc" "${flags[@]}" -Wall -Wextra -Werror -Iinclude -c "${src[@]}"
# A single archive for the final application.
archive=$(mktemp -d "$PWD/ar.XXXXXXXX")
trap 'rm -f "$archive/libftlink.a"; rmdir "$archive"' EXIT
"${prefix}ar" rcs "$archive/libftlink.a" "${objs[@]}" library/*.o
mv "$archive/libftlink.a" libftlink.a
echo "$PWD/libftlink.a"
