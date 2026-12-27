#!/bin/bash
# Which words of the screens lose their end, in a language with the longest words of all (tools/words.py xx): every theme, page and
# state, with small and with large letters. One line for each in shots/fits.tsv: where, state, letters, points missing, how, text.
# Another language has the longest word in the ordinary letters, in the small ones and in handwriting, so all is drawn for each of
# them; handwriting is only in the drawer.
#   bash tools/fits.sh [theme or page ...]
#   FT_ONLY=de bash tools/fits.sh ...    with the words of these languages alone, not the longest of all
# What is known and waits for its repair stands in tools/fits.tsv. Anything new ends this with an error, and with it the build.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p shots/xx
[ -d shots/photos/card ] || python3 art/photos/samples.py
python3 tools/words.py xx shots/xx ${FT_ONLY-}
cargo build -q --release -p ft-view --example tour --example toy --features ft-view/marks
cargo build -q --release -p ft-table --examples --features ft-table/marks
to=${CARGO_TARGET_DIR:-target}/release/examples
themes=$(sed -n 's/^    Entry { id: "\([a-z0-9-]*\)".*/\1/p' crates/view/src/themes/mod.rs)
pages=$(cd crates/table/examples && ls *.rs | sed 's/\.rs$//' | grep -vxE 'carry|photo|stub|kit|wireless')
wanted() { [ -z "$only" ] || [[ " $only " == *" $1 "* ]]; }
only=$*
{
  wanted leaflets && echo "FT_XX=$PWD/shots/xx/body/xx.ftw $to/toy leaflets" || true
  for f in body small pen; do
    xx="FT_XX=$PWD/shots/xx/$f/xx.ftw"
    [ $f = pen ] || for t in shop lagoon book $themes; do wanted "$t" && echo "$xx $to/tour $t lost" || true; done
    for p in $pages; do
      wanted "$p" || continue
      if [ "$p" = search ]; then echo "FT_XX=$PWD/shots/xx/$f/search.ftw $to/$p"
      else echo "$xx $to/$p"; fi
    done
  done
} | # the three alphabets of a page run beside each other and write the same pictures: on a Windows disk one of them may be refused, so
  # what has stopped is run once more by itself. What is wrong in a page stops it again.
  xargs -P "$(nproc)" -I{} sh -c '{} 2>/dev/null || { sleep 3; {} 2>/dev/null; } || printf "lost\t%s\tstopped\t-\t0\tstopped\t-\n" "$(basename "{}")"' |
  sed -n 's/^lost\t//p' | sort -u > shots/fits.tsv
python3 tools/words.py cut shots/fits.tsv ${FT_ONLY-}
