# DOS FM tracker input

These readers run when a song is opened. They translate channel commands into the existing OPL rack's event log and do not change the FM synthesizer. The standalone Rust scanner in ../../../crates/media/src/dosfm.rs reads each file once and follows its timing and control flow without rendering PCM.

- **Composer 667** requires both .667 and the short gf marker. It checks the 64 instrument names, tempo, order list, strictly increasing pattern offsets and the compressed row streams. It keeps one expanded 32-row pattern for 18 two-operator voices. Events use the two ports of YMF262. Left and right alternate when both channel parities occur. The 60 Hz clock is exact in the rack's 44.1 kHz time base. Position jumps and breaks take effect after the current row. On an explicit loop the engine transcribes the second traversal with the carried instrument and level settings before repeating its events during the usual fade. Composer 670 (.c67) and 669 keep their own readers.
- **FM Tracker 1.1** requires the FMTracker signature and version bytes 1, 1. This is the Davey W Taylor format. Eight fixed patches target YM3812. The order list can refer to sparse pattern numbers. Runs of up to 128 empty rows, cuts at zero frequency, retriggers, the CP437 title and the previous row's speed change are handled. Timing accumulates at 18.2 Hz with an integer remainder. A different tracker sharing the .fmt ending is outside this reader.
- Both paths bound the file, output log and duration. Checkpoints and cancellation use the existing renderer. For densely synchronized voices a single track gain is selected from the simultaneous carrier levels, respecting the level scaling bits and additive instruments. The gain stays constant over the song. The maximum accepted file length is 525,274 bytes. The event log limit is 8 MiB and the duration limit is six hours. Silent files without any playable note, bad addresses, short commands and unsupported channel counts are rejected.

## Sources

Original C and Rust readers for Fliptune, 2026-12-30, GPL-3.0-only. The format, patch layout and pitch conventions were checked against OpenMPT at revision e5a6854fd40728a517430372b415bbd10c38e743. See [Composer 667](https://github.com/OpenMPT/openmpt/blob/e5a6854fd40728a517430372b415bbd10c38e743/soundlib/Load_667.cpp), [FM Tracker](https://github.com/OpenMPT/openmpt/blob/e5a6854fd40728a517430372b415bbd10c38e743/soundlib/Load_fmt.cpp), [tracker periods](https://github.com/OpenMPT/openmpt/blob/e5a6854fd40728a517430372b415bbd10c38e743/soundlib/Snd_fx.cpp) and [OPL](https://github.com/OpenMPT/openmpt/blob/e5a6854fd40728a517430372b415bbd10c38e743/soundlib/OPL.cpp).

OpenMPT Project Developers and Contributors, copyright 2004–2026. Olivier Lapicque, copyright 1997–2003. Preserve the [BSD-3-Clause notice](../xmp/libxmp/LICENSE.openmpt) with the existing renderer notices. The project's [AdPlug player list](https://github.com/adplug/adplug/blob/f80c114ed23986935e6890f0a984d5fb54b1e235/src/adplug.cpp) does not include these two loaders. No additional library, SDK, external bank or song is linked.

## Reproducing the checks

Use the project renderer test binaries and export FT_DOSFM_VECTORS to a temporary directory. The comparison flags use a local libopenmpt with 667 and FMT support and NumPy. The test builds its own diagnostic impulses and isolated constant oscillators. Nothing is downloaded.

~~~sh
python3 -B codec/render/vgm/verify_dosfm.py "$CARGO_TARGET_DIR/render" --arm --asan --keys --vectors "$FT_DOSFM_VECTORS"
FT_CODECS=all cargo test -p ft-media --offline --lib dosfm::tests -- --include-ignored
~~~

Omit --arm, --asan or --keys when the matching binary or library is unavailable. The harness validates restart and cut timing, delayed speed transitions, patch levels, both OPL3 banks, 8/18 simultaneous voices, pan, order jumps, loop duration and selected malformed streams. It compares Q31 output between the host and ARM11 QEMU and measures independent libopenmpt frequency and timing. Different OPL implementations and master gains make the latter a behavioral comparison.
