# Additional tracker loaders and packed modules

These 3DS renderers use the existing libxmp mixer and seek cache. They parse the file once at open. All additions except vendored components are MIT licensed. Keep the source notices, [libxmp license](libxmp/LICENSE) and [OpenMPT license](libxmp/LICENSE.openmpt) with the corresponding releases.

## Attribution

- The [libxmp source revision](https://github.com/libxmp/libxmp/tree/5c63c2f7809dc6f17342df738a3dde5ca65221c9/src/depackers) is the reference for the MMCMP tables, Pack-Ice 2.x and XPK-SQSH code. The MIT notices are in the respective files. The Pack-Ice template has an .h suffix to keep the build from compiling it separately. The XPK block reader has bounded bit fetches and a separate checked container parser. The MMCMP decoder reads directly into the final output ranges. The PowerPacker decoder follows the public-domain ppdepack.c format description.
- The [OpenMPT source revision](https://github.com/OpenMPT/openmpt/tree/e5a6854fd40728a517430372b415bbd10c38e743/soundlib) is the reference for Load_cba, Load_dsym, Load_etx, Load_ftm, Load_gmc, Load_gt2, Load_ice, Load_itp, Load_pt36, Load_puma, Load_sfx, Load_stk, Load_xm, Load_xmf and InstrumentSynth. The PumaTracker oscillator lookup tables are from Load_puma.cpp and carry their own BSD-3-Clause notice. No tracker player program, recording, sample set, module or external instrument is required.
- Embedded OggMod Vorbis uses the same compressed-read helper and decoder archive as MO3/SF3. Build the host tester with the Vorbis-capable decoder archive when testing OXM.

## Scope and limits

- STK/M15 retain the Soundtracker replay heuristics. Named inputs require full pattern and sample data. IceTracker and Soundtracker 2.6 use IT10 and MTN headers at 1464. SoundFX 2/MMS support the SO31 extension and the 31-sample SONG arrangement. PT36 reads MODL with PTDT and optional INFO. OXM uses XM 1.04-style sample sections with Ogg page, CRC, length and channel checks. A legacy mono encoding of stereo data retains its left plane.
- GTK v1–4, CBA, ETX, GMC, Astroidea XMF v2–4 and Digital Symphony v0–1 use PCM importers. The mixer quantizes some slides, timing and pan effects. XMF does not represent MIDI XMF. Digital Symphony handles stored and LZW order/track sections, both logarithmic modes, LZW differences, sigma-delta linear and uncompressed signed 8/16-bit samples.
- ITP 1.00–1.03 accepts embedded sample-mode projects, including IT214/215-compressed samples. External instruments, plugins, unsupported effect commands and missing referenced samples fail. No paths or macros execute.
- PumaTracker supports embedded PCM and the built-in waveforms. Pitch and volume programs allow at most 64 instructions per program, timing-consuming backward loops and up to 65 control steps per tick. Channel state is included in the seek snapshot.
- Face The Music v3 accepts embedded modules only. The importer expands spaced channels, nested measure repeats, bends, fades and a bounded subset of the effect language into at most 24,576 ticks. A tick allows up to 128 control steps per channel and a song up to 524,288. Dynamic sample window/offset changes, cloning a track, transport jumps and unrecognized instructions reject the file if reached. There is no FamiTracker or external sample support. Timing is quantized to integer BPM.
- Orders and instruments are limited by the existing libxmp port to 256 and 255. Individual loaders enforce format-specific lower limits. The single packed-module layer supports MMCMP, PP20, short-header XPKF/SQSH and Pack-Ice 2.x with an explicit size. Nested wrappers, encrypted PowerPacker, alternate XPK methods and Pack-Ice 1.x are outside this subset. The unpack limit on 3DS is 16 MiB, with the existing 8 MiB retained sample budget and separate cost limits.

## Reproduction

Use Python 3 with the host render tester. Run `python3 -B xmp/retro_test.py /path/to/test --vorbis --damage 128` from codec/render. Supply `--baseline /path/to/previous/test` for complete PCM comparisons on prior working cases. All fixtures consist of locally generated deterministic noise and tracker control data. The optional Vorbis test invokes local ffmpeg with libvorbis on a pipe. No fixture is downloaded.
