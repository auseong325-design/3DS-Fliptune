#!/bin/bash
set -euo pipefail
cd "${CARGO_TARGET_DIR:?}"
file=mbedtls-3.6.8.tar.bz2
sha=bc54b818e87f49c0b3281dd85d24adaede0e63b4e822e3fbd49c005a38b9595b
if [[ ! -f $file ]]; then
  curl --proto '=https' --proto-redir '=https' -fsSL --retry 2 \
    "https://github.com/Mbed-TLS/mbedtls/releases/download/mbedtls-3.6.8/$file" -o "$file.part"
  echo "$sha  $file.part" | sha256sum -c -
  mv "$file.part" "$file"
fi
echo "$sha  $file" | sha256sum -c -
