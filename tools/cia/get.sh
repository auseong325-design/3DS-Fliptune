#!/bin/bash
# The programs that make and read the installed version, from fixed sources, into ~/ctr/tools/bin:
#   makerom 0.19.0 and ctrtool 1.3.0   github.com/3DSGuy/Project_CTR        commit e8f5f529c54ff9b22a2491a480ffa69206bf7b19   MIT
#   bannertool 1.2.3                   github.com/carstene1ns/3ds-bannertool  commit da573b13418acd0ac1803b43b30e8a155e5f83e2   MIT
# (the second is a living copy of Steveice10's, whose own place is gone)      bash tools/cia/get.sh
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
d=${CTR_TOOLS:-$HOME/ctr/tools}
mkdir -p "$d/bin"; cd "$d"
fetch() {   # <address> <sha256> <file>
    [ -f "$3" ] || { curl --retry 3 -fLsS "$1" -o "$3.part"; mv "$3.part" "$3"; }
    echo "$2  $3" | sha256sum -c -
    tar xf "$3"
}
fetch https://github.com/3DSGuy/Project_CTR/archive/refs/tags/makerom-v0.19.0.tar.gz \
    446bd23919b7e9fa10540a784202d388a0b93ef4d7165f3990481edd2aa2f946 makerom-0.19.0.tar.gz
fetch https://github.com/carstene1ns/3ds-bannertool/archive/refs/tags/1.2.3.tar.gz \
    f3d0a83e9691bf425c0ff8a55d633df420c35b70e0309a11a877ad234b238a31 bannertool-1.2.3.tar.gz

# makerom lays files down in the order in which the disk names them and takes the numbers of ticket and content from the clock:
# sorted, and with SOURCE_DATE_EPOCH set, every computer makes the same bytes. Version 0.19.0 also loses the middle part of the
# version of the title: its own version.h gives VER_MINOR a second meaning, 19.
patch -s -p1 -d Project_CTR-makerom-v0.19.0 < "$here/makerom.patch"
for p in makerom ctrtool; do
    for what in deps program; do    # not in one call: the second needs what the first has made
        make -s -j2 -C "Project_CTR-makerom-v0.19.0/$p" $what > "$p.log" 2>&1 || { tail -20 "$p.log"; exit 1; }
    done
    cp "Project_CTR-makerom-v0.19.0/$p/bin/$p" bin/
done
cmake -S 3ds-bannertool-1.2.3 -B bannertool-build -DCMAKE_BUILD_TYPE=Release > bannertool.log
cmake --build bannertool-build -j2 >> bannertool.log
cp bannertool-build/bannertool bin/
# the sources stay packed; what was built from them is not needed any more
rm -rf Project_CTR-makerom-v0.19.0 3ds-bannertool-1.2.3 bannertool-build ./*.log
ls -l bin
