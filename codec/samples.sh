#!/bin/bash
# Test files of rare kinds of sound for codec/broken.sh and `ft-songs check`, about 80 MB into ~/ctr/codec/samples: from the
# test suite of FFmpeg and the collection beside it. They are for tests only and never go into the repository or the app.
mkdir -p ~/ctr/codec/samples; cd ~/ctr/codec/samples || exit 1
get() { for p in "$@"; do f=$(basename "$p"); [ -s "$f" ] || curl -sSf -m 100 -o "$f" "https://fate-suite.ffmpeg.org/$p" || echo "no $p"; done; }
get atrac1/test_tones_small.aea aea/chirp.aea atrac3/mc_sich_at3_066_small.wav atrac3/mc_sich_at3_105_small.wav atrac3/mc_sich_at3_132_small.wav atrac3p/at3p_sample1.oma atrac3p/sonicstage_at3p_352_small.wav \
 dst/dst-64fs44-2ch.dff dts/dcadec-suite/core_51_24_48_768_1.dtshd dts/dcadec-suite/x96_xxch_71_24_96_3840.dtshd dts/dcadec-suite/xch_61_24_48_768.dtshd dts/dcadec-suite/xll_51_24_48_768.dtshd dts/dts_es.dts dts/master_audio_7.1_24bit.dts \
 truehd/atmos.thd truehd/ticket-1726-monocut.thd lossless-audio/luckynight-partial.mlp lossless-audio/luckynight-partial.osq lossless-audio/luckynight-partial.rka lossless-audio/luckynight-partial.rmvb lossless-audio/luckynight-partial.shn lossless-audio/truehd_5.1.raw \
 lossless-audio/als_00_2ch48k16b.mp4 lossless-audio/als_01_2ch48k16b.mp4 lossless-audio/als_02_2ch48k16b.mp4 lossless-audio/als_03_2ch48k16b.mp4 lossless-audio/als_04_2ch48k16b.mp4 lossless-audio/als_05_2ch48k16b.mp4 lossless-audio/als_07_2ch192k32bF.mp4 \
 dss/lp.dss dss/sp.dss g722/conf-adminmenu-162.g722 g723_1/dtx63b.tco g723_1/ineqd53.tco g723_1/pathd63p.tco g728/CW3.g728 gsm/ciao.wav gsm/sample-gsm-8000.mov nistsphere/nist-ulaw.nist qcp/0036580847.QCP \
 qoa/banjo_48_2_303.qoa qoa/coin_48_1_152.qoa qoa/vibra_44_2_278.qoa \
 qt-surge-suite/surge-1-16-B-{alaw,ima4,ulaw,QDM2}.mov qt-surge-suite/surge-1-8-{MAC3,MAC6,raw}.mov qt-surge-suite/surge-2-16-B-{QDM2,QDMC,alaw,ima4,twos,ulaw}.mov qt-surge-suite/surge-2-16-L-{ms02,ms11,sowt}.mov qt-surge-suite/surge-2-8-{MAC3,MAC6,raw}.mov \
 real/ra3_in_rm_file.rm real/ra_288.rm real/ra_cook.rm realaudio/ra3.ra realaudio/ra4_288.ra sipr/sipr_16k.rm sipr/sipr_5k0.rm sipr/sipr_6k5.rm sipr/sipr_8k5.rm \
 truespeech/a6.wav msnsiren/msnsiren2.wav nellymoser/nellymoser.flv oki/test.wav rhetorex/rhetorex-mono-4bit-8000.wav sanyo/sanyo-mono-{3,4,5}bit-8000.wav citrix/citrix-{mono,stereo}-2bit-8000.wav creative/BBC_{2,3,4}BIT.VOC creative/intro-partial.wav \
 w64/w64-pcm16.w64 wav/200828-005.wav westwood-aud/excellent.aud xwma/ergon.xwma iff/Bells iff-anim/Hammer2.sndanim aac/al04_44.mp4 aac/al05_44.mp4 aac/al15_44.mp4 aac/al17_44.mp4 aac/al18_44.mp4 aac/am00_88.mp4 aac/am05_44.mp4 aac/ap05_48.mp4 aac/er_ad6000np_44_ep0.mp4 aac/er_eld1001np_44_ep0.mp4 aac/er_eld2000np_48_ep0.mp4 aac/er_eld2100np_48_ep0.mp4 aac/aac-sce-in-stereo.mp4 \
 vqf/achterba.vqf maxis-xa/SC2KBUG.XA adp/shakespr_partial.adp psx-str/abc000_cut.str funcom-iss/0004010100.iss brstm/lozswd_partial.brstm paf/hod1-partial.paf
B=https://samples.ffmpeg.org
g() { d=$1; shift; for p in "$@"; do f=$(printf %b "${p//%/\\x}" | tr ' ' _); [ -s "$f" ] || curl -sSf -m 90 -o "$f" "$B/$d$p" || echo "no $d$p"; done; }
all() { curl -s -m 20 "$B/$1" | grep -oE 'href="[^"?/][^"]*"' | cut -d'"' -f2 | grep -v '/$\|md5sum\|\.txt$\|html$'; }
g game-formats/xma/ M02_bvo01_14.xma Title_Call.xma U02_bvo01_08.xma st000.xma
g game-formats/xbox-adpcm-wav/ Global%20Progress%20Bar.wav
g A-codecs/DTS/ Fire__VooDoo_Studio_30_sec.wav; g A-codecs/QDMC/ rumcoke.mov; g A-codecs/MACE/ Bach1-1.aiff
g A-codecs/caf/ ChaiseLoungeShort.caf Chimpanzee+Calls.caf ComputerData05.caf PerspectivesShort.caf Sound.Explode.caf Techno%20Synth%2006.caf cameraclick.caf testcaf3.caf waterfall.caf
g A-codecs/qcp/ 0047704457.qcp When_I_Need_You_Celine_Dion.qcp for474.qcp gumanoidi.qcp Mariah.qcp
g A-codecs/GSM/ sample.gsm; g A-codecs/DSS/ DS230002.DSS; g A-codecs/ATRAC3/ SND0.AT3 sample.ATRAC3.66kbps.44100Hz.Stereo.wav
g A-codecs/ATRAC3+/ at3p_sample2.oma at3p_sample4.oma; g fate-suite/atrac3p/ sonateno14op27-2-cut.aa3
g A-codecs/ format-0x100.wav format-0x1500.wav format-0x1501.wav g723_1.wav g726-test1.wav format-0x20-laughpcm.wav
g real/AC-atrc/ FUN_RM_132.rm; g real/AC-cook/ FUN_RM_32.rm FUN_RM_64.rm FUN_RM_96.rm mc_sich_ra8_20.rm; g real/AC-sipr/ intro.rm autahi-vox.rm; g real/AC-dnet/ sp_sample1.rm; g real/AC-raac/ HeyYa_RA10_AAC_128K_30s.rm; g real/AC-ralf/ Wonderful_RA10_Lossless_706K_30s.rm
g vqf/ song_96k_high.vqf automati.vqf KakOsennij.vqf
# More kinds, in a folder of their own. FFmpeg can only tell the sound of most of them; docs/FORMATS.md names what else was asked.
mkdir -p more; cd more
get cryo-apc/cine007.APC iff/8svx_fib.iff iff/dasboot-in-compressed wavpack/lossless/dsd.wv \
 dts/dcadec-suite/{x96_51_24_96_1509,xbr_51_24_48_3840,xll_51_16_192_768_0,xll_51_24_48_none,xll_71_24_96_768,xxch_71_24_48_2046}.dtshd
g A-codecs/suite/EVRC/ 01_ENTERSANDMAN_evrc_.qcp 01_Sign_Of_The_Cross_evrc.qcp 02_Lord_Of_The_Flies_evrc.qcp
g game-formats/cryo/ cine017.APC; g A-codecs/suite/3G2/ 3gpp2_50k_mpeg4_qcelp_o.3g2
# the ADPCMs of Duck lie in films there
for f in sop salsa; do [ -s duck-$f.wav ] || { get duck/$f-audio-only.avi; ffmpeg -nostdin -v error -i $f-audio-only.avi -c copy duck-$f.wav; }; done
[ -s dts51.mp4 ] || ffmpeg -nostdin -v error -i ../made51.dts -c copy -strict -2 dts51.mp4
cd ..
mkdir -p sf; cd sf; for f in $(all A-codecs/libsndfile-samples/); do g A-codecs/libsndfile-samples/ $f; done
make() { [ -s "$1" ] || ffmpeg -v error -y -i ~/ctr/clips/s16.wav -strict -2 "${@:2}" "$1"; }
make made.dts -c:a dca -b:a 768k; make made51.dts -c:a dca -ac 6 -b:a 1509k
make made.mlp -c:a mlp; make made.thd -c:a truehd
make made-sbc.sbc -c:a sbc; make made.aptx -c:a aptx -ar 48000; make made.aptxhd -c:a aptx_hd -ar 48000
make made-gsm.gsm -c:a libgsm -ar 8000 -ac 1; make made-gsmms.wav -c:a libgsm_ms -ar 8000 -ac 1
make made.g722 -c:a g722 -ar 16000 -ac 1; make made-g722.wav -c:a g722 -ar 16000 -ac 1
make made-g723.wav -c:a g723_1 -ar 8000 -ac 1 -b:a 6.3k; make made-g726.wav -c:a g726 -ar 8000 -ac 1 -b:a 32k
make made-dfpwm.wav -c:a dfpwm -ar 48000 -ac 1; make made-ima4.caf -c:a adpcm_ima_qt
make made-yam.wav -c:a adpcm_yamaha; make made-swf.wav -c:a adpcm_swf; make made-ra144.rm -c:a real_144 -ar 8000 -ac 1
