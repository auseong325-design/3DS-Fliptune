#!/bin/bash
# Git Bash at the project root, for a toy of the drawer.
#   bash tools/newtoy.sh <id>                 the first time: files, first block with a bevel, first pictures
#   bash tools/newtoy.sh <id> [part ...]      afterwards: art/<id>/make.py and the pictures you ask for (examples/toy.rs)
#   bash tools/newtoy.sh <id> snd             art/<id>/sounds.py
#   bash tools/newtoy.sh <id> -               only the pictures: art/<id>/make.py has not changed
set -euo pipefail
cd "$(dirname "$0")/.."; id=${1:?which toy}; shift; me=$(basename "$PWD"); rs=crates/view/src/toy/$id.rs
py=${PY:-$(bash tools/art-python.sh)}
case $id in                                     # its rules in crates/toys
  camera)   r=camera::Camera;;
  capsule)  r=capsule::Capsule;;
  cd)       r=cd::Cd;;
  floppy)   r=floppy::Floppy;;
  globe)    r=globe::Globe;;
  kaleido)  r=kaleidoscope::Kaleidoscope;;
  keys)     r=keys::Keys;;
  lying)    r=lie::Lie;;
  musicbox) r=musicbox::MusicBox;;
  phone)    r=phone::Phone;;
  pinwheel) r=pinwheel::Pinwheel;;
  rings)    r=rings::Rings;;
  spring)   r=spring::SpringToy;;
  viewer)   r=viewer::Viewer;;
  tilt)     r=card::Card;;
  *) echo "no such toy: $id" >&2; exit 1;;
esac
if [ ! -d "art/$id" ]; then
  mkdir -p "art/$id"; U=${id^^}; n=$(sed -n '2s|^//! \(.*\)\. Rules and.*|\1|p' "$rs")
  for f in make.py sounds.py; do sed "s/\bID\b/$id/g" "art/new-toy/$f" > "art/$id/$f"; done
  cp art/new-toy/{show.txt,NOTICE.md} "art/$id/"
  sed -e "s/art::NUMBER/art::$U/; s/super::NUMBER/super::$U/; s/\bID\b/$id/g; s|\bNAME\b|$n|; s/\bRULES\b/${r%%::*}/g; s/\bTYPE\b/${r##*::}/g" art/new-toy/toy.rs > "$rs"
fi
go() { bash tools/w.sh "$me" "$@" 2>&1 | { grep -v '^disk:' || true; }; }
[ "${1:-}" = snd ] && { PYTHONIOENCODING=utf-8 "$py" "art/$id/sounds.py"; exit; }
[ "${1:-}" = - ] && shift || PYTHONIOENCODING=utf-8 "$py" "art/$id/make.py"
go cargo run -q --release -p ft-view --example toy "$id" "$@"
