# 3DS Fliptune · 이용 조건과 출처 / Credits and terms

© 2026 the 3DS Fliptune contributors. The program as a whole is [GPL-3.0-only](LICENSE), without warranty. You may modify and redistribute it under that licence. The components below retain their own notices. Nintendo has no connection with this project.

프로그램 전체에는 [GPL 3판](LICENSE)만 적용됩니다. 보증은 없으며 이 조건에 따라 수정하고 재배포할 수 있습니다. 아래 자료는 각각의 이용 조건을 따릅니다. 닌텐도와 무관한 프로그램입니다.

**Keyboard sounds from Mechvibes (https://mechvibes.com)** © Hai Nguyen, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). For the key tester we cut the blue, brown and black PBT recordings at the contacts, changed pitch and tone, mixed them with synthetic sounds and recompressed them. See [the original notice and terms](licenses/Mechvibes.txt) and [input hashes](licenses/Inputs.md). 글쇠 소리는 녹음에서 짧게 잘라 음높이와 음색을 바꾸고 합성음과 섞어 다시 압축했습니다.

## Program

Versions of project files follow the workspace version in `Cargo.toml`. The source paths below refer to the matching source archive. Licence filenames refer to [licenses](licenses/) unless a path is given. The native archive member inventory is in tools/rights-objects.txt. A plus after a licence version means “or later”.

| Component and source | Holder and changes | Terms and text |
|---|---|---|
| fliptune-app, ft-shell, ft-table, ft-codec | Fliptune contributors. Console, player, drawer and decoder interfaces in app, crates and codec/rs | GPL-3.0-only · LICENSE |
| ft-base ft-books ft-draw ft-drawer ft-dsp ft-engine ft-image ft-library ft-link ft-media ft-pack ft-photo ft-play ft-qr ft-text ft-toys ft-video ft-view | Fliptune contributors. Reusable project code in crates, including the C and ARM routines. Exceptions below | MIT · Fliptune-MIT.txt |
| Pocket, fold phone and LCD, DSi port in crates/toys/c | DSi Music authors listed in the original notice. Separated clocks, drawing, state and input. Includes generated art.bin and wall.bin. art/lying/make.py also converts the town and paper plane sprites from pocket/gen/art.bin for the LCD | MIT · crates/toys/c/pocket/LICENSE (include unchanged with binaries), Fliptune-MIT.txt |
| [FFmpeg 9.1](https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz), libavcodec and libavutil | © FFmpeg developers. Logging and ARM enum fixes, AAC and AC-3 changes in codec/free.py for the public and audio editions, SBR windows for the audio and full editions, lossless filters, WMA tails, tables of rare codecs on the heap, DTS core only, separate film symbols. See codec/SOURCES.md and codec/video/build.sh | LGPL-2.1+ · FFmpeg-LGPL-2.1.txt |
| FFmpeg 9.1 file notices | This software is based in part on the work of the Independent JPEG Group. Speex, iLBC (WebRTC), Interplay ACM, VP8/libvpx, MIPS fixed-point DSP/SBR, IJG and ARM IDCT, musl scanning, Boost math. Per-file authors and terms reproduced with the Opus ARM notice | BSD, MIT, IJG, Boost-1.0 · Codec-notices.txt |
| [Opus 1.6.1](https://downloads.xiph.org/releases/opus/opus-1.6.1.tar.gz) | Xiph.Org and coauthors in Opus.txt. Fixed-point products and FFT selection changed | BSD-3-Clause, ARM BSD-2-Clause · Opus.txt, Codec-notices.txt |
| [Game_Music_Emu 0.6.6](https://github.com/libgme/game-music-emu/tree/e5088858f504c200a65b798fa9553dabff089458) | © 2003–2007 Shay Green. Shortened CPU cores, timing and sound adapted, ARM paths added | LGPL-2.1+ · FFmpeg-LGPL-2.1.txt |
| [libxmp 4.7.4+](https://github.com/libxmp/libxmp/tree/5c63c2f7809dc6f17342df738a3dde5ca65221c9) | Claudio Matsuoka and Hipolito Carraro Jr. The original GPL-3.0-only SF3 bank support in codec/render/midi (sf2.c, midi.c, msynth.h) reuses the SoundFont 2 synthesizer. The original Fliptune GPL-3.0-only sample reader (codec/render/compressed.c and compressed.h) uses the same FFmpeg decoders as recorded music. The original MIT Symphonie reader symmod_load.c follows the Load_symmod.cpp format and tuning reference from OpenMPT. The original MIT Galaxy loader j2b_load.c follows load_j2b.cpp from OpenMPT and uses the existing zlib inflater. The original MIT loader dosmod_load.c uses Load_plm.cpp, Load_c67.cpp, Load_dmf.cpp, Load_gt2.cpp and Load_ams.cpp as format references from the same OpenMPT revision. The original MIT loader mo3_load.c follows the [OpenMPT MO3 format reference](https://github.com/OpenMPT/openmpt/blob/e5a6854fd40728a517430372b415bbd10c38e743/soundlib/Load_mo3.cpp) by OpenMPT contributors (BSD-3-Clause), with no OpenMPT source linked. The original Fliptune MIT reader in crates/media/src/umx.rs follows the package layout documented in umx_load.c. Selected loaders including IMS (pitch), DIGI (channel bounds and unpacked track order) and DTM (sample index and allocation cleanup), new mixer, input and period code. IT unpacker by Olivier Lapicque, public domain | MIT · libxmp.txt |
| [OpenMPT](https://github.com/OpenMPT/openmpt) and [MilkyTracker](https://github.com/milkytracker/MilkyTracker) | Olivier Lapicque, OpenMPT contributors and MilkyTracker Team. DSM and MT2 file layouts and effects reimplemented in C for libxmp. OpenMPT r26447 and r26305, MilkyTracker 1.06. [Compared revisions, changes and hashes](licenses/Inputs.md#adaptations-after-openmpt-and-milkytracker) | BSD-3-Clause · OpenMPT.txt, MilkyTracker.txt |
| [ymfm 7c14828](https://github.com/aaronsgiles/ymfm/tree/7c14828549bcfc0fde5347aa32518eb25386d68b) | Aaron Giles. Generated FM tables only | BSD-3-Clause · ymfm.txt |
| jsSID 0.9.1 (2016), codec/render/sid/chip.c | Mihaly Horvath (Hermit). Combined-wave rule and four constants, reimplemented | WTFPL · WTFPL.txt |
| MuseScore_General.sf2 0.2, [bank recipe](licenses/Inputs.md#midi-bank) | Frank Wen, Michael Cowgill, S. Christian Collins, Ethan Winer and Michael Schorsch. FluidSynth 2 sampled attacks and loops, converted to ADPCM in midi.bank | MIT · MuseScore_General.md |
| [jxl-color 0.11.0](https://github.com/tirr-c/jxl-oxide/tree/main/crates/jxl-color) | Choi Wonwoo and contributors. Reference for JPEG XL ICC reconstruction and tag codes. | MIT · jxl-oxide.txt |
| [J40 2270](https://github.com/lifthrasiir/j40) | Kang Seonghoon. Modified allocation, invariants, independent frames, low-frequency output, alpha and colour conversion. | MIT-0 · J40.txt |
| [dav1d 1.5.5](https://github.com/videolan/dav1d/tree/1.5.5) | VideoLAN and dav1d authors. Portable C, key frames only, no assembly, threading, grain or inter prediction. Fliptune allocation callbacks. | BSD-2-Clause · dav1d.txt |
| [hayro-ccitt 0.6.0](https://crates.io/crates/hayro-ccitt/0.6.0), [hayro-jbig2 0.5.0](https://crates.io/crates/hayro-jbig2/0.5.0) | The Hayro Authors. Rust, no default features. Vendored under crates/books/vendor with row output and allocation limits for the console. | MIT · Hayro.txt |
| [OpenJPEG 2.5.4](https://deb.debian.org/debian/pool/main/o/openjpeg2/openjpeg2_2.5.4.orig.tar.xz) | UCL and contributors. Selected openjp2 sources, single threaded, Fliptune allocation and stream callbacks. Archive SHA-256 `6f6cf917e9587bc2df83aee5b51aa22dd56111640b3bad290b93443b6a4682b7` | BSD-2-Clause · OpenJPEG.txt |
| [Wuffs 0.4.0-alpha.13+4116.20261212](https://github.com/google/wuffs) | Wuffs Authors. Selected GIF, PNG, WebP and support modules, bounded VP8L groups. Exact input hash in crates/photo/native/modules.py, edited C included | MIT · Wuffs.txt |
| [libm 0.2.16](https://crates.io/crates/libm/0.2.16) | Rust libm contributors, unchanged | MIT with upstream notices · libm.txt |
| [Rust nightly 2026-12-04](https://github.com/rust-lang/rust) core, alloc, panic_abort | Rust Project contributors, rebuilt for ARM | MIT option · Rust.txt |
| compiler_builtins 0.1.160, same rust-src | Rust and LLVM contributors, rebuilt for ARM | MIT **and** Apache-2.0 WITH LLVM-exception, MIT option for dual-licensed code · compiler-builtins.txt |

Audio decoder symbols in all editions. The default AAC decoder contains only Main, LC and LTP.

`audio: aac ac3 adpcm_4xm adpcm_adx adpcm_afc adpcm_aica adpcm_ct adpcm_dtk adpcm_ea adpcm_ea_maxis_xa adpcm_ea_r1 adpcm_ea_r2 adpcm_ea_r3 adpcm_ea_xas adpcm_g722 adpcm_g726 adpcm_g726le adpcm_ima_amv adpcm_ima_apc adpcm_ima_citrix adpcm_ima_dk3 adpcm_ima_dk4 adpcm_ima_ea_eacs adpcm_ima_ea_sead adpcm_ima_iss adpcm_ima_moflex adpcm_ima_oki adpcm_ima_qt adpcm_ima_rad adpcm_ima_wav adpcm_ima_ws adpcm_ima_xbox adpcm_ms adpcm_mtaf adpcm_psx adpcm_rhetorex adpcm_sanyo adpcm_sbpro_2 adpcm_sbpro_3 adpcm_sbpro_4 adpcm_swf adpcm_thp adpcm_thp_le adpcm_vima adpcm_xa adpcm_yamaha alac amrnb amrwb ape aptx aptx_hd atrac1 atrac3 atrac3p binkaudio_dct binkaudio_rdft bonk cook dca dfpwm dsicinaudio dss_sp evrc flac g723_1 g728 g729 gsm gsm_ms hca iac ilbc imc interplay_acm interplay_dpcm mace3 mace6 mlp mp3 mpc7 mpc8 msnsiren nellymoser osq qcelp qdm2 qdmc qoa ra_144 ra_288 ralf rka roq_dpcm sbc shorten sipr siren smackaud speex tak truehd truespeech tta twinvq vmdaudio vorbis wavarc wavpack wmav1 wmav2 wmavoice xan_dpcm`

Additional symbols with `FT_CODECS=audio` or `FT_CODECS=all`

`audio-extended: wmalossless wmapro`

Additional symbols with `FT_CODECS=all` only

`audio-all: als atrac9 eac3 fastaudio xma1 xma2`

Film decoder symbols in all editions. The New model’s MVD service is separate.

`video: amv anm bink cdxl cinepak cscd dsicinvideo dvvideo eacmv eamad eatgq eatgv eatqi eightbps escape124 escape130 ffvhuff flashsv flashsv2 flic flv fourxm h261 h263 huffyuv idcin indeo2 indeo3 indeo4 indeo5 interplay_video mdec mjpeg mjpegb mpeg1video mpeg2video mpeg4 msmpeg4v1 msmpeg4v2 msmpeg4v3 msrle msvideo1 mszh qtrle roq rpza rv10 rv20 rv30 rv40 smacker smc sp5x svq1 svq3 theora thp truemotion1 truemotion2 tscc vmdvideo vp3 vp4 vp5 vp6 vp6a vp6f vp7 vp8 vqa wmv1 wmv2 xan_wc4 zlib zmbv`

Additional symbols with `FT_CODECS=all`

`video-all: h264 mobiclip vc1 wmv3`

YM tags use the [Atari ST character mapping](https://www.unicode.org/Public/MAPPINGS/VENDORS/MISC/ATARIST.TXT), Unicode, Inc., 1998–2015, table 1.3, Philippe Verdy and Bruno Haible. Its notice permits use of the information in products supporting Unicode. VTX uses the DOS CP866 mapping via Python. See Unicode.txt. The original mapping file is not distributed.

[ayumi](https://github.com/true-grue/ayumi/tree/07c08b4874c359169e4a028edf73f046d8b763e2) by Peter Sovietov, MIT, LICENSE. Optional PC reference for a synthetic tone. Neither the code nor its output is shipped.

[Highly Theoretical](https://github.com/kode54/Highly_Theoretical/tree/2998a4bf550949cd2daee249e725a64462cf15e0/Core), GPLv3 per Core/COPYING.txt. The PC-only sega_trial.sh measures arm, dcsound and yam from a separate copy. No part of this core is bundled or linked to the player.

[emu68](https://github.com/WACUP/in_sc68k/tree/81ca7884d80b98840100f0a1f44b9988b4503bfe/libsc68/emu68) © 1998–2016 Benjamin Gerard, GPL-3.0-or-later, distributed under GPLv3 (LICENSE). Fliptune changed the instruction core on 26 December 2026 for bounded embedded replay, including register storage, division overflow, stack and memory callbacks, and a read-only dispatch table. See codec/render/SOURCES.md. The original GPL-3.0-only atari.c replays self-contained Atari ST input. AtariAudio’s Musashi is a PC test reference only and is not distributed.

TFMX in tfmx.c is a new GPL-3.0-only interpreter. Period values and file layout follow [Michael Schwendt’s Chris player](https://github.com/mschwendt/libtfmxaudiodecoder/tree/84022f5d14e5593d31dec1e835e24dd91f7ef96b/src/Chris), GPL-2.0-or-later, distributed here under GPLv3 (LICENSE). Fliptune compacted repeated octaves on 26 December 2026.

[libtfmxaudiodecoder](https://github.com/mschwendt/libtfmxaudiodecoder/tree/84022f5d14e5593d31dec1e835e24dd91f7ef96b/src/Jochen) by Michael Schwendt, GPL-2.0-or-later, distributed here under GPLv3 (LICENSE). On 26 December 2026 Fliptune extracted the 47 SMOD oscillator waves and descriptors from SMOD.cpp into smod.h, and used the period values and format layout from the Jochen player for a new bounded GPL-3.0-only four-channel interpreter in hippel.c. The full reference player is used for PC comparison only.

[HivelyTracker](https://github.com/pete-gordon/hivelytracker/tree/f393ca7c6416f00bcb574b334a7e8b57dcb19eb2/Replayer_Windows) by Pete Gordon, BSD-3-Clause, HivelyTracker.txt. The AHX and HVL adapter in codec/render/hively.c uses the DS/DSi replayer in codec/render/hively, with the original notice in hively/LICENSE. Adaptations include the sequencer, filter state tables, oscillators, mixer and seek snapshots. The upstream player also serves as a PC reference.

DOS MIDI readers (codec/render/midi/dos.c), Fliptune contributors, GPL-3.0-only. New code from [MUS](https://moddingwiki.shikadi.net/wiki/MUS_Format) and [XMI](https://www.vgmpf.com/Wiki/index.php?title=XMI) layouts. HMI and HMP field offsets checked against [WildMIDI](https://github.com/Mindwerks/wildmidi/tree/master/src) library documentation and implementation (LGPLv3), no copied code.

Creative Music File (codec/render/vgm/cmf.c), Fliptune contributors, GPL-3.0-only. Written from the [CMF layout](https://moddingwiki.shikadi.net/wiki/CMF_Format) with a new fallback patch. No instrument bank from Creative is included.

[AdPlug](https://github.com/adplug/adplug/tree/f80c114ed23986935e6890f0a984d5fb54b1e235/src), Simon Peter et al., 1999–2007, LGPL-2.1-or-later. The modified Reality player (codec/render/vgm/rad.cpp from rad2.cpp) builds on the public domain replay by Shayde/Reality. LOUDNESS (codec/render/vgm/lds.cpp from lds.cpp and lds.h) uses a new checked loader. Both convert to a bounded register log. The HSC, Ken Silverman KSM, MKJamz and WLF readers in codec/render/vgm/opl.c are original Fliptune code, GPL-3.0-only, with AdPlug hsc.cpp, ksm.cpp, mkj.cpp and imf.cpp as references. The XAD readers in codec/render/vgm/xad.c are original Fliptune code under GPL-3.0-only, following the AdPlug xad.cpp, hyp.cpp, psi.cpp and flash.cpp format and pitch references by Riven the Mage. The PC test uses a separate AdPlug installation. Fliptune modified the six AdPlug ports listed here on 26 December 2026.

codec/render/vgm/admod.cpp adapts AdPlug protrack.cpp/h, sixdepack.cpp/h (based on Philip G. Gage’s SixPack), amd.cpp and a2m.cpp from the revision above. Simon Peter and contributors, 1999–2007, LGPL-2.1-or-later. The bounded loader uses the MAD and DFM layouts from mad.cpp and dfm.cpp. The fixture encoder in codec/render/ad_fixtures.py follows the SixPack tree update. The licence text is in codec/render/gme/LICENSE.

codec/render/vgm/d00.cpp adapts AdPlug d00.cpp/h by Simon Peter et al., 1999–2008, with checked byte references and an operation limit. codec/render/vgm/rol.c uses the synthesis rules of AdPlug composer.cpp by OPLx, Stas’M and Jepael with a new ROL and BNK parser following rol.cpp. On 27 December 2026 we regenerated rol_pitch.h from AdPlug 2.4 register output with codec/render/ad_compare.py. No AdLib SDK is needed. codec/render/vgm/rix.cpp adapts Softstar RIX by palxex and BSPAL (rix.cpp/h) to validated MKF song ranges. These use the AdPlug revision above, LGPL-2.1-or-later.

DOSBox DRO and id IMF (codec/render/vgm/opl.c), Fliptune contributors, GPL-3.0-only. Written from the [DRO](https://moddingwiki.shikadi.net/wiki/DRO_Format) and [IMF](https://moddingwiki.shikadi.net/wiki/IMF_Format) file descriptions.

The SAP additions for D, R, S and COVOX playback in codec/render/gme/sap.cpp follow the [ASAP specification](https://asap.sourceforge.net/sap-format.html). The legacy type M entry points follow the [Atariki SAP description](https://atariki.krap.pl/index.php/SAP_%28format_pliku%29). Same LGPL-2.1-or-later as the Game_Music_Emu port. HES uses the existing MSM5205 implementation in gme/parts.c.

ZX Spectrum PT3, dual PT3 and PSG reader (codec/render/vgm/spectrum.c), Fliptune contributors, GPL-3.0-only. Original code. Format references: [ACNews 12](https://zxpress.ru/en/ezines/acnews/12/technical-description-of-the-pro-tracker-v3-x-music-module-format-for-zx-spectrum-file-structure), [Turbo Sound and PSG layouts](https://github.com/vitamin-caig/zxtune/tree/develop/src/formats/chiptune/aym).

The tuning and level data in codec/render/vgm/zx_tables.h are packed by codec/render/zx_tables.py from S.V. Bulba’s Pro Tracker 3 tables in [ayfly PT3Play.h](https://github.com/l29ah/ayfly/blob/c1ff6d559edc24ec43c7df0bf23a4531b976133d/src/libayfly/players/PT3Play.h), Andrew Deryabin, 2008, [GPL-2.0-or-later](https://github.com/l29ah/ayfly/blob/c1ff6d559edc24ec43c7df0bf23a4531b976133d/src/libayfly/ayfly.h), used here under GPL-3.0. The PC comparison builds the original player routines privately. No ayfly executable or songs are included.

Additional original ZX readers (PT1, PT2, STC, STP, ASC, AS0, PSC, SQT, FTC, GTR), Fliptune contributors, GPL-3.0-only. The SQT and ASM tuning values are packed from SQTPlay.h and ASCPlay.h of the same ayfly revision and licence as above. Fliptune adapted these tables on 26 December 2026. The Fast Tracker octave follows [ZXTune](https://github.com/vitamin-caig/zxtune/tree/53eee15a53bf51785c717de580d75ce7972f8d77/src/module/players/aym), vitamin.caig, LGPL-3.0, used under GPL-3.0. Format references are the corresponding ayfly and ZXTune readers.

YM and VTX readers (codec/render/vgm/ym.c), Fliptune contributors, GPL-3.0-only, original code. LHA and LH5 unpacked by the existing ft-pack crate.

MDX and PDX (codec/render/vgm/mdx.c), Fliptune contributors, GPL-3.0-only. Written from the [MXDRV file description](https://github.com/vampirefrog/mdxtools/blob/master/docs/MDX.md). Uses the existing YM2151 and up to two OKIM6258 channels for PDX samples.

S98 reader for v1, v3 and a subset of uncompressed v2 logs (codec/render/vgm/log.c and log.h) by Fliptune contributors, GPL-3.0-only. Original implementation from the [S98 layout](https://hed0rah.github.io/audio_files_anatomy/s98-anatomy.html), using the existing rack. No external code or music.

Console stream readers in crates/media/src/stream (including console.rs, single.rs, hps.rs and nx.rs) are Fliptune code. IDSP, HPS, BNS, MCA, RWSD/BRWSD, ADS/SS2, VGS, MSF, XVAG, KTSS and the LOPUS/NOP paths share the stream and packet machinery. Thanks to the [vgmstream project](https://github.com/vgmstream/vgmstream) for format references and a comparison tool used in development. The application does not link the comparison tool. Opus paths use the Opus decoder credited above.

Monkey's Audio (APE, MAC) uses Fliptune's reader in crates/media/src/ape.rs and FFmpeg's APE decoder with the lossless filtering changes described above. The APE reader and packet limits are separate from the APEv2 tag parser. The WMA Pro and Lossless decoders belong to the optional audio and full builds only. See docs/FORMATS.md for the file variants and device limits.

The New-family USF decoder uses [lazyusf2](https://gitlab.com/kode54/lazyusf2/-/tree/421f00bcaa1988b8e1825e91780129f24fbd1aa0) by Christopher Snowhill (kode54) and Mupen64Plus contributors, GPL-2.0-or-later, with CC0 RSP code and the X-Scale notice. The source archive includes the original snapshot and the Fliptune changes under codec/render/usf/core. See [lazyusf2.txt](licenses/lazyusf2.txt), [lazyusf2-GPL-2.0.txt](licenses/lazyusf2-GPL-2.0.txt) and [lazyusf2-CC0-1.0.txt](licenses/lazyusf2-CC0-1.0.txt).

These are registrations, not a list of playable files. Other readers and renderers including SID, SDAT, GSF, PSF, VGM, MIDI, PCM and DSD are project code except as specified here and in codec/render/SOURCES.md. No DSi Helix code or tables, game BIOS, Nintendo firmware, FDK encoder or survey build is part of this distribution.

ft-pack implements RAR 4/5 from the format descriptions in libarchive, LH0 and LH4–7 in lzh.rs, ZIP, 7z, bzip2, LZMA and Zstandard (RFC 8878) in Rust. It includes no UnRAR, LHA program or non-commercial decoder. The GSF mixer uses offsets in a running song’s driver. It does not supply that driver.

Disc images including CHD, archives, and recorded game banks (BCSAR, FSB, ACB/AWB, WEM/BNK and XWB) use project readers in ft-media and ft-pack, MIT. The older Wwise Vorbis reader uses the stream’s own codebooks. JPEG XL uses J40. AVIF uses dav1d including 10/12-bit templates. Recognizing HEIC does not include an HEVC decoder.

## 1.1.27 additional audio sources

The [source and license inventory](licenses/Codec-127.md) covers the ASAP player routines, Highly Theoretical and C68K, Z80, QSound HLE, the new tracker loaders and the full profile's liblc3, WavPack, libxaac and libmpegh. Keep all notices and source changes together. See also codec/rights-objects.txt. A matched inventory records inputs and does not establish distribution rights.

## Console libraries and packaging

| Component and source | Holder and changes | Terms and text |
|---|---|---|
| [Mbed TLS 3.6.8](https://github.com/Mbed-TLS/mbedtls/releases/tag/mbedtls-3.6.8) | Mbed TLS contributors. TLS, X.509 and crypto for the PC link, configured in link/config.h and built by link/build.sh. Source digest in link/fetch.sh | Apache-2.0 option · MbedTLS.txt |
| [OpenDSP v1.3.1 + 7 commits](https://github.com/Cellenseres/OpenDSP/tree/7302b7a75719ccf7ef915547a0d2a41a9becc17b) | Cellenseres. Banked firmware and ARM library. The 1.0.1 link discards the separate codec banks and AAC and MP3 table sections. The source package includes them and their generators. app/csrc/ndsp-waits.patch bounds waits in the libctru-derived NDSP code and notifies the player of sleep, wake and cancellation | BSD-2-Clause and zlib · OpenDSP.txt, libctru.txt |
| OpenDSP source bundle, third_party, [Xiph](https://xiph.org/) libogg 1.3.5, Tremor 820fb32 and nobyte f946f9a | Xiph.Org Foundation. OpenDSP allocation, callbacks, seek and DSP changes. See third_party/README.md and tremor_dsp/UPSTREAM | BSD-3-Clause · libogg.txt, Tremor.txt |
| OpenDSP source bundle, Opus 1.6.1 and opusfile 0.12 | Xiph.Org and coauthors. Teak kernels, decoder storage and generation callbacks | BSD-3-Clause · Opus.txt, opusfile.txt |
| [minimp3 ea99364](https://github.com/lieff/minimp3/tree/ea99364f61c14656440e8d77e9c233ccf3124633) | lieff and contributors. OpenDSP MP3 tables and transforms | CC0-1.0 · CC0.txt |
| [libctru 2.7.0-1](https://github.com/devkitPro/libctru) and [citro3d 1.7.1-2](https://github.com/devkitPro/citro3d) | devkitPro contributors and fincs. App wraps waits and patches libctru CSND handle cleanup and command results (app/csrc/csnd-handles.patch), and ends the waits of its MVD calls and flushes the memory that they lend (codec/video/mvdstd.patch). The optional wireless test build patches UDS shutdown handling (app/csrc/uds.patch) | zlib · libctru.txt, citro3d.txt |
| [zlib 1.3.1-1](https://zlib.net/) | Jean-loup Gailly and Mark Adler. devkitPro port unchanged | zlib · zlib.txt |
| [devkitarm-crtls 1.2.6-1](https://github.com/devkitPro/devkitarm-crtls/blob/v1.2.6/3dsx_crt0.s) | devkitPro contributors. Unchanged 3dsx_crt0 startup code. Source available at that link under MPL 2.0 | MPL-2.0 · MPL-2.0.txt |
| [devkitARM r68-1](https://github.com/devkitPro/buildscripts), newlib 4.6.0.20260123-5 | Per-file authors in newlib.txt. C runtime, libg, libm and libsysbase from the port. tools/build_paths.py anonymizes diagnostic paths after linking | Mixed, including BSD · newlib.txt |
| [GCC 16.1.0-1](https://gcc.gnu.org/), libgcc and startup objects | Free Software Foundation and contributors, as packaged | GPL-3.0+ with GCC runtime exception 3.1 · LICENSE, GCC-exception.txt |
| [picasso 2.7.2-3](https://github.com/devkitPro/picasso), [3dstools 1.3.1-3](https://github.com/devkitPro/3dstools) | fincs and devkitPro contributors. Assemble project shader, package executable. general-tools 1.4.4-1 bin2s wraps project bytes. Tools run on the build host | MIT · picasso.txt, installed COPYING files show GPLv3 · LICENSE (tools only, package metadata says ISC) |
| [bannertool 1.2.3](https://github.com/carstene1ns/3ds-bannertool/tree/1.2.3) | Steveice10 and carstene1ns. CIA banner packaging and optional static plate template | MIT · bannertool.txt |
| [pycgfx](https://github.com/skyfloogle/pycgfx/tree/6c2e0cd53a5f4c3265b9aa9a1f30806f8291116e) | External authoring tool for the original Smoke 90 and R1 record meshes and motion. The D selection cue mixes original synthesis and mechanical effects made with Sound. | Tool not bundled |
| [makerom 0.19.0](https://github.com/3DSGuy/Project_CTR/tree/makerom-v0.19.0) | 3DSGuy, applestash and Jakcron. CIA Homebrew logo. tools/cia/makerom.patch fixes ordering, timestamps and version | MIT · makerom.txt |

## Pictures, sound and data

The six recordings in `assets/credits` use Fliptune's music-box credits theme. A–D are alternate arrangements, E is a new ensemble arrangement and F is the unaccompanied music box. The local arrangement sessions and original recording are retained separately.

Groups below name folders in art. The drawing scripts supply the corresponding .ftg pictures or models. tools/thumbs.py reduces the player's own upper-screen previews and packs art/thumbs. Each sounds.py supplies the .fts sound pack. The sound scripts are MIT except film, pc and voice under GPL-3.0-only. The recordings retain the separate terms below. The packers in tools use project code. Where present, each group's NOTICE.md gives the individual cuts and uses.

| Source groups | Work of the Fliptune contributors | Terms |
|---|---|---|
| `art: encore` | Credits Room. The articulated opening music box, the six drawer models, the shop, booklet, street, logos and the two synthesized latch sounds are from the Fliptune contributors | MIT · Fliptune-MIT.txt |
| `art: book crates face lagoon matte savers shop things thumbs` | Themes, album sleeves, opening, savers, drawer pictures and previews. face supplies the music-box icons, hand-drawn wordmark, banner and original synthetic opening sound | MIT · Fliptune-MIT.txt |
| `art: amp berry clear folder ion orbit pop prism pulse soda stride tube` | Twelve themes by Fliptune contributors. Procedural graphics and synthesized contacts from tools/strike.py | MIT · Fliptune-MIT.txt |
| `art: booth diary flip note sticky` | Photo booth, picture diary, flipbook, notepad and sticky notes by Fliptune contributors. Drawn parts, plus synthetic effects for booth and flip | GPL-3.0-only · LICENSE, sound scripts MIT · Fliptune-MIT.txt |
| `art: aero canyon catcher koi leopard seven snowleo` | Fliptune Time Capsule theme art and synthetic controls. Each folder supplies its own make.py and sounds.py. | MIT · Fliptune-MIT.txt |
| `art: arcade crystal jukebox luna matrix metro silver studio tape wheel wheelblack` | Theme artwork drawn by each group's make.py and local helpers. Each sounds.py synthesizes 14 control effects with tools/strike.py from tones and noise, without recorded samples | MIT · Fliptune-MIT.txt |
| `art: records` | Original record racks, panel artwork and instrument markings by Fliptune contributors. Packed with each theme and in `panels: rack_shop rack_book rack_lagoon rack_year2027 rack_year2027n` for large themes. No additional sound | MIT · Fliptune-MIT.txt |
| `art: year2027 year2027n` | Original sunrise postcard and winter railway prints, keys, glass and animation layers. Shared drawing helpers in tools/art/edition include paint.py from this project's DS edition. Separate paper and metal control effects synthesized by tools/strike.py, with no recordings | MIT · Fliptune-MIT.txt |
| `art: camera capsule cassette cd floppy globe kaleido keys lying musicbox phone pinwheel rings spring tilt viewer` | Toy models, textures, controls and effects | MIT · Fliptune-MIT.txt |
| `art: chart film mix paint photos qr reader table top` | Drawer pages, labels and stationery. mix reuses cassette print and sound. Paint stamps come from this project's DSi edition | GPL-3.0-only · LICENSE |
| `art: pc` | Netbook, the six consoles drawn from this project's own measures (assets/pocket_*.ftg), small router with its tag and four synthetic connector sounds, made here | GPL-3.0-only · LICENSE |
| `art: voice` | Pocket recorder, tape, paper clips and synthetic key sounds, made here | GPL-3.0-only · LICENSE |
| `art: demo new new-toy` | Test covers and templates, excluded from the player | MIT · Fliptune-MIT.txt |

The guide pictures in docs/images use the project’s own examples (GPL-3.0-only). tools/guide_card.py sets the invented names, lyrics and test tones, art/demo/covers.py draws the covers, art/reader/samples.py supplies the story and tools/guide.py assembles the screen captures. The public tree omits the optional PC cards for the globe and music box.

| Input | Holder and changes | Terms and text |
|---|---|---|
| [Freesound recordings](licenses/Inputs.md), 21 IDs | Artists, source URLs, hashes and groups listed there. Includes measured partials and short attacks in globe and musicbox | CC0-1.0 · CC0.txt |
| [Old book.ogg](https://commons.wikimedia.org/wiki/File:Old_book.ogg) | cori, pdsounds.org. Edited rustle for pinwheel | Public domain per source |
| Mechvibes, three packs identified above | Hai Nguyen, key tester recordings | CC BY 4.0 · Mechvibes.txt |
| Music box and snow globe | Project settings of Brahms, Beethoven, Gruber, Pierpont, Pachelbel, Bishop and traditional melodies, plus an original tune. See crates/view/src/toy/musicbox/tunes.txt and globe.rs | Public-domain melodies, project arrangements MIT · Fliptune-MIT.txt |
| [Galmuri 2.403](https://github.com/quiple/galmuri) 9, 11, 11 Bold and 14 | Lee Minseo. Rasterized and subset | OFL-1.1 · Galmuri-OFL.txt |
| [Gowun Batang](https://github.com/google/fonts/tree/main/ofl/gowunbatang), [Noto Serif](https://github.com/notofonts/noto-fonts), [Noto Serif CJK KR](https://github.com/notofonts/noto-cjk) | The Gowun Batang Project Authors, The Noto Project Authors, Adobe. Rasterized and subset for reading | OFL-1.1 · Reading-OFL.txt |
| [Nanum Pen 1.10](https://github.com/google/fonts/tree/main/ofl/nanumpenscript) | NHN Corporation. Rasterized, thickened and subset | OFL-1.1 · NanumPen-OFL.txt |
| [Fusion Pixel 2026.11.10](https://github.com/TakWolf/fusion-pixel-font) 10 and 12 px | TakWolf and upstream authors including Ark Pixel, Cubic 11, BoutiqueBitmap9x9 and Galmuri. Fallback bitmaps | OFL-1.1 and upstream grants · FusionPixel-OFL.txt |
| [GNU Unifont 18.0.02](https://unifoundry.com/unifont/) | Roman Czyborra, Paul Hardy and others named in the notice. Fallback bitmaps, Greek and Cyrillic adjustments | OFL-1.1 option · Unifont-OFL.txt |
| [Noto Sans Georgian 2.005](https://github.com/notofonts/georgian), [Noto Sans Armenian 2.008](https://github.com/notofonts/armenian), [Noto Kufi Arabic 2.109](https://github.com/notofonts/arabic) | The Noto Project Authors, Google LLC. Rasterized, corrected and subset | OFL-1.1 · WorldFonts-OFL.txt |
| [Sarabun Light 1.000](https://github.com/cadsondemak/Sarabun), [Heebo 3.100](https://github.com/OdedEzer/heebo) | The Sarabun and Heebo Project Authors. Thai and Hebrew letters, rasterized, corrected and subset | OFL-1.1 · WorldFonts-OFL.txt |
| [Misc Fixed 6x13 and 8x13](https://www.cl.cam.ac.uk/~mgk25/ucs-fonts.html), 2009-04-06 | Markus Kuhn and others. Small Thai and Hebrew letters | Public domain · WorldFonts-OFL.txt |
| [Xiaolai 3.126](https://github.com/lxgw/kose-font) | LXGW, Nozomi Seto. Handwritten Chinese characters and kana, rasterized and subset | OFL-1.1 · WorldFonts-OFL.txt |
| [Playpen Sans 2.000](https://github.com/TypeTogether/Playpen-Sans) with Thai and Arabic, [Mynerve 1.000](https://github.com/carolinashort/MyNerve), [Gveret Levin 2.000](https://github.com/AlefAlefAlef/gveret-levin) | The Playpen Sans, Mynerve and Gveret Levin Project Authors. Handwritten letters, rasterized, bent and subset | OFL-1.1 · WorldFonts-OFL.txt |
| `words: af ar az be bg ca cs cy da de el eo es et eu fa fi fil fr ga gl he hr hu hy id is it ja ka kk lt lv mk mn ms nb nl pl pt-BR pt-PT ro ru sk sl sq sr sv sw th tr uk uz vi zh-Hans zh-Hant` | Fliptune contributors. Translations packed from lang/*.tsv by tools/words.py. Korean and English in code | GPL-3.0-only · LICENSE |
| [CLDR 48](https://cldr.unicode.org/downloads/cldr-48) | Unicode, Inc. Integer plurals, weeks, number punctuation and alphabet reference. The 58 locales are checked against ICU 78.3 by tools/cldr.mjs. Local shelf choices and check procedure in licenses/Inputs.md | Unicode-3.0 · Unicode.txt |
| [Unicode](https://www.unicode.org/) 18.0 (Rust), 15.0 (Python 3.12), Unihan 17.0 (coverage checks), Unihan 16.0 (tables) | Unicode, Inc. Folding, composition and legacy CP932, CP949 and GBK mappings via Python codecs, see crates/text/tables/make.py. Readings, stroke counts and JIS X 0208 order of Chinese characters in assets/han.bin, assets/kana.bin and assets/strokes.bin, see crates/text/tables/han.py | Unicode-3.0 · Unicode.txt |
| [Wikidata](https://www.wikidata.org/) | Contributors. Aggregate character frequencies plus manual edits, snapshot in common.bin | CC0-1.0 · CC0.txt |
| [HYG 4.4](https://codeberg.org/astronexus/hyg/src/branch/main/data/hyg/CURRENT), [compressed CSV](https://codeberg.org/astronexus/hyg/media/branch/main/data/hyg/CURRENT/hyg_v44.csv.gz) | David Nash (Astronexus). Selected five columns for 1,033 objects in art/savers/hyg.csv. On 27 December 2026 we converted coordinates, adjusted visibility, brightness and colour and drew eight doubles as two points each in stars.rs. | [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) · HYG-CC-BY-SA.txt. Our contributions to the adaptation use [GPL-3.0-only](https://creativecommons.org/compatible-licenses/). |

The HYG extract retains CC BY-SA 4.0. Rebuild the 1,041 lights with `python3 art/savers/stars.py` or pass the upstream hyg_v44.csv.gz (SHA-256 `00b349893b9a53106dd488d8371e8d2fa586043e500bb3cdb8bff3931682197d`) to recreate the extract too. The generated table is an exception to ft-view’s MIT licence. Keep the attribution, changes and terms with it. Neither the catalogue nor the adaptations come with a warranty.

The modified fonts are separate assets under the OFL and the upstream grants above. Their new names are batang, small, body, bold, title, pen, more-small, more-body, more-title and more-pen. The family names above identify sources only. See tools/fonts.sh, tools/font.py and [input hashes](licenses/Inputs.md). The three reading outlines are identified by SHA-256 in tools/batang.py. See [the reading font sources](docs/FONTS.md#책의-바탕-글씨) for the original files if fonts/reading is absent from the source ZIP.

## Source and redistribution

Give recipients this file, LICENSE and the complete licenses directory. Include the **unaltered Pocket MIT notice** from crates/toys/c/pocket/LICENSE with every binary distribution. Keep the attribution, licence links and indications of edits with the sounds. Do not impose restrictions on redistribution, modification, relinking or reverse engineering to debug modifications.

For downloads, provide equivalent access at no extra charge to the complete matching source alongside both binaries (GPL §6, LGPL 2.1 §6). Include the project tree, exact library sources, data and editable inputs, generated files, interface definitions, configuration, patches and scripts to build, modify, relink and install both forms. A checkout with download links alone is incomplete.

- Use the pins and hashes in Cargo.lock, rust-toolchain.toml, codec/SOURCES.md, codec/render/SOURCES.md, tools/fonts.sh and tools/cia/get.sh. Include the OpenDSP revision above with its firmware sources, third_party and build tools, and the matching devkitPro port sources and patches.
- Changes by Fliptune contributors, 24–28 December 2026. Preserve dated change notices with the affected sources. codec/fetch.sh and opus-exact.sed prepare the libraries. codec/build.sh arm runs wma.sh with wma.patch and arm.sh with qmf.S and taps.S. codec/video/build.sh builds the second FFmpeg configuration. codec/render/build.sh builds the included ports. Rebuild all archives from clean directories, including the film cache, before running `FT_RELEASE=1 bash build-app.sh cia`. Do not use FT_SURVEY or --clips for distribution.
- Source-only or diagnostic components include fliptune-core 0.1.0 and ft-soft (MIT), fliptune-probe 0.2.1, ft-chip ft-desk ft-ears ft-hostile ft-pages ft-songs and ft-clip-read 0.1.0 (GPL-3.0-only). Project licences as above. [qrcodegen-no-heap 1.8.1](https://crates.io/crates/qrcodegen-no-heap/1.8.1) by Project Nayuki is MIT (qrcodegen.txt).

The source ZIP has no project history. Start with BUILD.md. It contains the edited Game_Music_Emu and libxmp sources in w/fliptune/codec/render, Wuffs, the original screen font and recording inputs, and hash-pinned FFmpeg, Opus and packaging sources. inputs/opendsp.tar contains the ARM library, firmware source and banks, Teak compiler recipe and third-party codecs from the commit above. The SoundLab application, Opus training scripts and libogg documentation are omitted. The separate MIDI sampling script is from this project's DSi edition, retargeted to a single 3DS bank on 27 December 2026. It is an original project tool used here under GPL-3.0-only. No Helix implementation is used in that script. The SDK supplies the system libraries and compiler. The attached libctru and citro3d source snapshots are 36fe1ada5b7ebe53ba4decda36d764a55f8fefb6 and 9f21cf7b380ce6f9e01a0420f19f0763e5443ca7 respectively.

Before distribution run `python tools/rights.py --public DIR` on each unpacked export (Python 3.11+ and Pillow). Use the matching map and ELF in dist. This checks file names, metadata, path patterns, binary notices and registered inputs. Review the source offer and all new artwork separately.
