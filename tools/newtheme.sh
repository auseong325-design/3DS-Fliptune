#!/bin/bash
# Begins a theme: a complete plain one under a free id of `crates/view/src/themes/mod.rs`, with its pictures and sounds, to replace
# piece by piece.   bash tools/newtheme.sh <id> [rays]
# Run it again to draw and pack everything again; it never writes over files that are there.
set -euo pipefail
cd "$(dirname "$0")/.."; id=${1:?id of the theme}; rays=${2:-60}
python=${FT_PYTHON:-$(bash tools/art-python.sh)}; export PYTHONIOENCODING=utf-8
line=$(grep -F "id: \"$id\"" crates/view/src/themes/mod.rs) || { echo "no theme \"$id\" in crates/view/src/themes/mod.rs" >&2; exit 1; }
korean=$(sed -E 's/.*name: \["([^"]*)", "([^"]*)"\].*/\1/' <<< "$line"); title=$(sed -E 's/.*name: \["([^"]*)", "([^"]*)"\].*/\2/' <<< "$line")
fill() { sed -e "s/NEWTYPE/${id^}/g; s/NEWGROUP/${id^^}/g; s/NEWID/$id/g; s/NEWKOREAN/$korean/g; s/NEWTITLE/$title/g" "$1" > "$2"; echo "made: $2"; }
rs=crates/view/src/themes/$id.rs
grep -q "impl Theme for" "$rs" || fill crates/view/src/themes/new.rs.txt "$rs"
mkdir -p "art/$id"
[ -e "art/$id/make.py" ] || fill art/new/make.py "art/$id/make.py"
[ -e "art/$id/sounds.py" ] || fill art/new/sounds.py "art/$id/sounds.py"
"$python" "art/$id/make.py" "$rays"
"$python" "art/$id/sounds.py" | tail -1
