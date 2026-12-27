#!/bin/bash
# From the project root: bash crates/drawer/tests/exchange.sh
set -euo pipefail
d=$(realpath ../../../release-054/src/player)
b="$CARGO_TARGET_DIR/c"
mkdir -p "$b"/{notes,studio,voice,photo,tape,flip,qr}
cargo build --manifest-path "$d/rust/queue/Cargo.toml" --locked --release
make -s -C "$d/tests" BUILD="$b" QUEUE="$CARGO_TARGET_DIR/release/libmusic_queue.a" SAN=-ffunction-sections "$b"/test_{notes,studio,voice,photo,flip,tape,qr_read,qr_text}
pushd "$b" >/dev/null
(cd "$(mktemp -d "$b/notes.XXXXXX")" && ../test_notes)
./test_studio studio >studio.log; tail -1 studio.log
(cd tape && ../test_tape)
./test_voice voice | tail -4
./test_photo photo | tail -3
./test_qr_text
./test_qr_read fuzz 10 | tail -4
./test_qr_read codes qr/modules
./test_flip flip 3 | tail -3
popd >/dev/null
(
d=$(realpath ../../../release-054/src/player)
b="$CARGO_TARGET_DIR/c"
make -s -C "$d/tests" BUILD="$b" QUEUE="$CARGO_TARGET_DIR/release/libmusic_queue.a" SAN=-ffunction-sections "$b/test_memo_ppm"
mkdir -p "$b/memos"
cd "$b/memos"
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH="$d/tests" python3 -c 'import make_memo as m; a=m.memo(18,24,6,6); open("draw.ppm","wb").write(a);open("draw.ref","wb").write(m.reference(a))'
../test_memo_ppm draw.ppm
)
d=$(realpath ../../../release-054/src/player)
b="$CARGO_TARGET_DIR/c"
s="$d/studio.twl"
a="$d/arm9/source"
gcc -O2 -ffunction-sections -Wl,--gc-sections -I"$s" -I"$a" -I"$d/engine" -I"$d/common" -I"$d/tests/nds_mock" crates/drawer/tests/exchange.c "$s"/{pack,adpcm,flip,flip_view,flip_file,qr_read}.c "$a"/storage.c "$d"/engine/cp949_table.c "$d"/formats.twl/common/sjis.c "$s"/notes.c "$a"/studio/{tape_list,desk_core}.twl.c "$CARGO_TARGET_DIR/release/libmusic_queue.a" -lm -ldl -lpthread -o "$b/exchange"
(cd "$b" && mkdir -p Drawer/2026-12 && ./exchange prepare)
FT_EXCHANGE="$b" cargo test -q -p ft-drawer
(cd "$b" && ./exchange)
