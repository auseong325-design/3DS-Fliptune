#!/bin/bash
# The fonts that tools/font.py takes more letters from, from fixed sources, into the folder fonts/more beside this one (about 50 MB):
#   Fusion Pixel Font 2026.11.10, 10 and 12 points   github.com/TakWolf/fusion-pixel-font   SIL OFL 1.1
#   GNU Unifont 18.0.02                              unifoundry.com/unifont                 SIL OFL 1.1 (or GPL-2.0-or-later)
#   Misc Fixed 6x13 and 8x13, 2009-04-06             cl.cam.ac.uk/~mgk25/ucs-fonts.html     public domain
#   Noto Sans Georgian and Armenian, Noto Kufi Arabic, Sarabun Light, Heebo
#                                                    github.com/google/fonts               SIL OFL 1.1
# The hands of tools/fontpen.py:
#   Xiaolai 3.126                                    github.com/lxgw/kose-font             SIL OFL 1.1
#   Mynerve, Playpen Sans, its Thai and Arabic, Gveret Levin      github.com/google/fonts  SIL OFL 1.1
#   Unihan 17.0.0, only to count which Chinese characters there are                         Unicode-3.0
#   bash tools/fonts.sh [folder]                     Git Bash or WSL
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
at=$here; while [ "$at" != / ] && [ ! -f "$at/fonts/NanumPen.ttf" ]; do at=$(dirname "$at"); done
[ "$at" != / ] || at=$(dirname "$here")
to=${1:-$at/fonts/more}
mkdir -p "$to"; cd "$to"
fetch() {   # <address> <sha256> [name]
    f=${3:-${1##*/}}
    [ -f "$f" ] || { curl --retry 3 -fLsS "$1" -o "$f.part"; mv "$f.part" "$f"; }
    echo "$2  $f" | sha256sum -c -
}
google=https://raw.githubusercontent.com/google/fonts/d50d12f162efc7bde4ce60f64b03949c56c9f317/ofl
fusion=https://github.com/TakWolf/fusion-pixel-font/releases/download/2026.11.10
unifont=https://ftp.gnu.org/gnu/unifont/unifont-18.0.02
fetch $fusion/fusion-pixel-font-10px-proportional-otb-v2026.11.10.zip ce361aa51575d5e3dbfa2bbdd80fdc69fc76aad445092b41e9d5eeb0e1cbf9ec
fetch $fusion/fusion-pixel-font-12px-proportional-otb-v2026.11.10.zip 9875ff46e7652cdeaed763c13cbc8891e2b9e7acaf071cbb3a6c227508c68aa5
fetch $unifont/unifont_all-18.0.02.hex.gz cc1e389bb3a473f7b0edca4356e5b04db5d96a997140898e35d88a49c5a4f476
fetch $unifont/unifont-combining-18.0.02.txt d2372351ad05b050b7ceb41ee894961a33e6fdd6cf0201c4896aef2e55cf1bd0
fetch https://www.unicode.org/Public/17.0.0/ucd/Unihan.zip f7a48b2b545acfaa77b2d607ae28747404ce02baefee16396c5d2d7a8ef34b5e
fetch $google/notosansgeorgian/NotoSansGeorgian%5Bwdth,wght%5D.ttf dc591156f36842d38996c4a7a17fee9bb58e45da3e2cac7a31b7d33de700adb9 NotoSansGeorgian.ttf
fetch $google/notosansarmenian/NotoSansArmenian%5Bwdth,wght%5D.ttf 0870908d8318435a5daf1cd280ae15063f990cd9ad60f3e94c734ce9e1ffef71 NotoSansArmenian.ttf
fetch $google/sarabun/Sarabun-Light.ttf 9efd75e5ebb6d7755cca3faa5906c77a4bbd39c9aac0ed23bf7f4ba33b02f688 Sarabun-Light.ttf
fetch $google/heebo/Heebo%5Bwght%5D.ttf 18f930b583fa8fe6b40b2f8263b7ac6afbac07adc91a12467874e7467d3ace30 Heebo.ttf
fetch $google/notokufiarabic/NotoKufiArabic%5Bwght%5D.ttf 494f6b61469d7a02a2d63f0fc4930bb007388d8cfe551de5eb98354e100889f3 NotoKufiArabic.ttf
fetch https://www.cl.cam.ac.uk/~mgk25/download/ucs-fonts.tar.gz 702fd1cdef9123e1871622a897727977c0933a420c50c94198f5bb22de8f0f8a
fetch https://github.com/lxgw/kose-font/releases/download/v3.126/Xiaolai-Regular.ttf e2f68daf0e72777a8cf58bc83de1b98634b251e537ddbfca24b0ae50d1802da2
fetch $google/mynerve/Mynerve-Regular.ttf 1844706b0020e74f1cc38810266f8c45741bd0d9b7beeb05a584caee11dbc63e
fetch $google/playpensans/PlaypenSans%5Bwght%5D.ttf e083f9da8be210e08ea982ab510894641aab37590e70620d6db73f8de881ec4a PlaypenSans.ttf
fetch $google/playpensansthai/PlaypenSansThai%5Bwght%5D.ttf 14ac51adb087ad8d0395e4b6c0a976d33421ecbc5fe3e3506415505da95f47ef PlaypenSansThai.ttf
fetch $google/playpensansarabic/PlaypenSansArabic%5Bwght%5D.ttf 31122f11b6aa8a36a283f95797663a575afffbe2d52b69e496f3a2440942a226 PlaypenSansArabic.ttf
fetch $google/gveretlevin/GveretLevin-Regular.ttf 05c443395d48b97f43469da4fb08772a4c612fda306348577dbc40a1267912b1
tar xzf ucs-fonts.tar.gz 6x13.bdf 8x13.bdf
