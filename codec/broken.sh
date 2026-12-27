#!/bin/bash
# Broken packets of all rare codecs under ASan: broken.sh [N]   (real files: samples.sh)
set -u
n=${1:-2000}; here=$(cd "$(dirname "$0")" && pwd); cd "$here/.."
songs=${CARGO_TARGET_DIR:-target}/release/ft-songs; out=$HOME/ctr/codec/broken
rm -rf "$out"; mkdir -p "$out/made"
RARE=$out/made cargo test -q --release -p ft-media --lib write_them_down -- --ignored >/dev/null || exit 1
cd "$HOME/ctr/codec/samples"
for f in "$out"/made/* made.dts made51.dts made.thd made.mlp *.aea *.oma SND0.AT3 mc_sich_at3_066_small.wav *.xma *.xwma als_00*.mp4 am05*.mp4 \
    ap05*.mp4 er_eld2100*.mp4 *.shn *.osq *.rka banjo*.qoa *.vqf FUN_RM_32.rm Hey*.rm Wonder*.rm sp_sample1.rm sipr_*.rm ra_288.rm ra3.ra \
    *MAC3.mov *MAC6.mov *QDM2.mov rumcoke.mov *ms11.mov g723_1.wav g726-test1.wav format-0x*.wav CW3.g728 msnsiren2.wav \
    sample.gsm made-gsmms.wav made-dfpwm.wav *.tco *.dss made-sbc.sbc made.aptx* *.VOC *.qcp *.aud *.adp *.str *.XA *.iss \
    sanyo*4bit*.wav citrix-stereo*.wav rhetorex*.wav a6.wav ciao.wav test.wav intro-partial.wav made.g722; do
    [ -f "$f" ] && "$songs" pack "$f" "$out/$(basename "$f").fpk" 40 >/dev/null 2>&1 || echo "not packed: $f"
done
cd "$here"; bash damage.sh 1 "$(ls "$out"/*.fpk | head -1)" >"$out/log" 2>&1 || cat "$out/log" # makes the program
export ASAN_OPTIONS=quarantine_size_mb=16:detect_leaks=1
for f in "$out"/*.fpk; do "$HOME/ctr/codec/asan/damage" "$n" <"$f" >"$out/log" 2>&1 || { echo "BROKEN: $f"; tail -25 "$out/log"; }; done
echo "$(ls "$out"/*.fpk | wc -l) files, $n changes each"; rm -rf "$out"
