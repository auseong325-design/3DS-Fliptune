# Test files

The fixtures below are project examples. The licence in each row covers the example data and the project tests unless a file carries its own notice. See Fliptune-MIT.txt for MIT and the root LICENSE for GPL-3.0-only. Generator paths are relative to the repository root or the test directory.

| Directory | Source | Licence |
|---|---|---|
| crates/image/tests | Geometric patterns, colour channels, tiles and reference pixels from make.py and older.py using Pillow and tex3ds | MIT |
| crates/photo/tests | Generated stills, stereo pairs, animations and reference crops from make.py. Additional patterns from kinds.py, points.py and modern.py | MIT |
| crates/pack/tests | Seeded text, noise and waves from tools/packed.py. Archives from tools/archives.py | MIT |
| crates/books/tests | Short invented books, comics and documents from tools/books.py, including HWP, PDF, slides and sheets from the DSi test generator make_docs.py. The CCITT G4 and JBIG2 generic PDFs show the same original 129 × 171 pattern drawn by scans.py | MIT |
| crates/media/tests | Tone and chapter marks from tools/chapters.py, miniature discs from tools/discs.py and packed albums from tools/archives.py. Container tests construct packets in Rust | MIT |
| crates/video/tests | FFmpeg test pictures in seven containers (old.rs), synthetic packets and clocks from made/mod.rs | MIT |
| crates/table/tests | In-memory cards made by kit.rs and the tests, with the photo fixtures above. Optional format tests read a separately generated card | GPL-3.0-only |
| crates/draw/tests | Font metrics from tools/font.py and multilingual typesetting examples written for the names and tongues examples | MIT |
| crates/text/tests | Made-up album and song names from names.py and short character sequences in known.rs | MIT |
| crates/qr/tests | Symbols and damaged images made in Rust and by corpus.py with OpenCV | MIT |
| crates/drawer/tests | In-memory pages, drawings, lists and generated sound samples in the tests and exchange.c | MIT |
| crates/toys/tests | Physics trace phys.bin from tools/toys/diff.sh and trace.c against the DSi simulation. The other tests supply their own inputs | MIT |
| crates/engine/src/tests | Generated packets, timing and simulated I/O failures in Rust | MIT |
| crates/shell/src/tests | In-memory library, card and power interruptions in Rust | GPL-3.0-only |
| crates/view/src/tests | Input and layout cases using the bundled artwork and fonts | MIT |
| crates/toys/c/tests | Pocket and handset simulations in C | MIT |
| crates/play/tests | Simulated playback, queue operations and memory limits built in Rust | MIT |
| crates/library/tests | Optional scan of generated playlists and a cue sheet from tools/formats/more.py | MIT |
| crates/library/src/old | Format 3 and 4 indexes of a synthetic card made by the library tests | MIT |
| crates/table/examples/fixtures | QR032, the version 3 test pattern used by the QR page and the OpenCV corpus | GPL-3.0-only |
| codec/clips | Original synthesized passage from tune.py encoded by make.py. The WMA and Musepack files contain the 440 Hz test signal described in tools/songs/windows.sh | GPL-3.0-only |
| tools/soft/tests | Random blocks and a colour ramp checked with tex3ds, and synthetic sprite sheets from tools/pack_test.py | MIT |
| tools/chip/tests | Command lists built by the tests from the application drawing routines | GPL-3.0-only |
| art/viewer/card | The kite and mug stereo pairs painted by art/viewer/photos.py for the viewer tests | MIT |
| tools/desk/scripts | Playback, input and simulated card events written for the PC player | GPL-3.0-only |
| tools/desk/books | Stories and comic pages from art/reader/samples.py | MIT |
| tools/desk/drawer | Invented pages, images and synthesized voices from tools/desk/drawer.py | MIT |
