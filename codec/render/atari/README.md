# Native Atari 8-bit music

This component reads CMC, CM3, CMR, CMS, DMC, DLT, MPT, MPD, MD1, MD2, RMT, TMC, TM8 and TM2. SAP continues to use the existing SAP player. D15 and D8 are companion sample banks and do not appear as songs. MD1 tries the matching D15 first, then D8. MD2 uses D8. A validated companion is required at playback time. Indexing analyzes only the module.

## Source and license

[ASAP 8.0.1](https://github.com/pfusik/asap/tree/466f96690aefeb09e51706b793f62a16f87644f0), Piotr Fusik and contributors. The engine is copyright 2010–2026 Piotr Fusik, licensed under GNU GPL version 2 or any later version. This directory contains modified portions of the engine as of 2026-12-30 and the license in [upstream/COPYING](upstream/COPYING). See the upstream [README](upstream/README.md) and the retained .fu sources for original notices.

- machine.inc and scan.inc adapt the native modules, 6502, POKEY and song analyzer from the generated [asap.c](https://github.com/pfusik/asap/blob/466f96690aefeb09e51706b793f62a16f87644f0/asap.c). The separate library scanner in ../../../crates/media/src/atari.rs follows the same timing rules in Rust.
- players.inc retains the 6502 replay routines embedded by the same revision, with their corresponding assembly sources and build rules in upstream/6502. Source credits include Marcin Lewandowski and Janusz Pelc (CMC), Marek Konopka (DLT), Radek Sterba, Raster/C.P.U. (RMT, 2002–2005), and Jaskier/Taquart (TMC). Different players have different header notices. Preserve them, and review the individual assembly grants before public distribution. There is no game ROM, BIOS, recording, or example song here.
- mktables.py computes tables.inc from the original POKEY formulas. Regenerate with Python 3 on the host. Fliptune stores the first four filter phases directly, then packs the remaining second differences in groups of five base-three digits. The original 17-bit noise recurrence and the integer filter reconstruction run once when a player opens.

## Scope and resource bounds

The engine accepts single native load blocks up to 65,000 bytes, plus the documented optional RMT text block or the MPT padded-track variant within that limit. Timing analysis is bounded to 32 songs, two million pattern/control operations and three hours per traversal. At least one timed song is required. Runtime follows synth.h for looping and fades. Sample pages are checked before and after relocation. The scanner does not emulate user files.

The compiled lookup data occupies 7,781 bytes before alignment. Opening a player reserves one set of 32,768 signed filter coefficients and 16,385 noise bytes inside the existing allocation. The two chips and all seek states share these immutable tables. Probing skips their construction. On 32-bit ARM the additional allocation size is 81,952 to 82,064 bytes per player, depending on the number of seek states. Closing the player releases it. The shared 511-byte noise table stays in the executable.

Audio runs at 44,100 Hz. The initialized machine and up to eight evenly spaced seek states use the renderer budget. They include the pending filter tail, envelope state and processor registers. After open, reading and seeking need no file access or allocations. A seek resumes from the closest available earlier state, can yield after each 256-frame block and honors cancellation. For independent channels with no audible output, equivalent timer and noise phase updates avoid repeatedly processing silent ticks. Coupled channels, filters and initialization retain the tick-by-tick path.

## Verification

Run from the workspace root. A C compiler, zlib and Python 3 are enough for the standalone host tests. The optional oracle requires unmodified asap.c and asap.h from the commit above. The driver verifies their hashes. No test downloads anything.

~~~sh
python3 -B codec/render/atari/mktables.py --check
python3 -B codec/render/atari/verify.py
python3 -B codec/render/atari/verify.py --sanitize
python3 -B codec/render/atari/verify.py --reference "$ASAP_SRC" --vectors "$FT_ATARI_VECTORS"
FT_CODECS=all cargo test -p ft-media --offline --lib atari::tests -- --include-ignored
~~~

Export FT_ATARI_VECTORS before generating the vectors and running Cargo. To compare the entire first song including the fade in both renderer test binaries, append --renderer-tests "$CARGO_TARGET_DIR/render" to the Python command with qemu-arm on PATH. This checks ARM11 instruction semantics. It does not establish deadline margins on a physical 3DS.

The generator pins the original 82,432 bytes with SHA-256. Its check mode compares the generated include byte for byte without rewriting it. Each standalone run also tests the C reconstruction against every original coefficient and noise byte, including the final byte used by register reads.

Only non-musical synthetic diagnostic pulses are generated. Coverage includes subsongs, speed, 4/8-channel RMT, padded and relocated MPT, companion fallback, timer phase, seek restoration, streaming, memory budgets, cancellation, incomplete files and inconsistent banks. The oracle checks PCM after applying the same fade policy and compares title, channel count, song count, loop flags and duration. A matching result does not establish compatibility with every historical module variant.
