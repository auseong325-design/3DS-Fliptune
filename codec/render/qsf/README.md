# QSF and miniQSF on New 3DS

Plain user-authored PSF 0x41 files may contain only Z80 program and SMP sample
sections. Other sections and reserved data return RND_UNSUPPORTED. A program
must start at zero and some sample data must exist after overlays. No external
firmware, system files or DSP program are used. A PSF header alone identifies
a candidate. See the [section layout](https://github.com/xbmc/audiodecoder.qsf/blob/Q/src/QSoundRom.h)
and [container reader](https://github.com/xbmc/audiodecoder.qsf/blob/Q/src/QSFCodec.cpp).

* The common PSF loader resolves the primary library, main file and numbered
  libraries in order. It checks the compressed CRC. The streaming sink reads
  11-byte section headers and applies patches directly to final storage, up to
  64 MiB inflated and 65,536 sections in total. The map has 32 KiB of fixed
  code, sixteen packed 16 KiB banks and two 4 KiB RAM windows. Only used 64 KiB
  pages of the 16 MiB sample space are allocated. Absent pages yield silence.
* Output is 24,038 Hz stereo. The Z80 runs at 8 MHz with a held 250 Hz IRQ.
  Each DSP sample advances the CPU to the first instruction boundary at or
  after its deadline. An accumulator carries fractional cycles and instruction
  overshoot into the next sample. HALT skips consecutive idle fetches while
  advancing the refresh counter. More than 32 consecutive index prefixes fail
  without recursion. The DSP implements two filter modes, 16 PCM voices,
  three ADPCM voices, panning, echo and delay.
* A tagged duration has no implicit fade. The fallback is 150 s plus an 8 s
  fade. A supplied fade is capped at 120 s. Volume precedes the common fade.
  The player stores up to 32 seek points, falling back to fewer under memory
  pressure. Playback and seek do not allocate or access the files. Long seeks
  advance 128 native frames per work unit until the final positioning pass.

## Source and distribution

* [superzazu/z80 at d64fe10](https://github.com/superzazu/z80/tree/d64fe10a2274e5e40019b1086bf7d8990cbc5f23)
  supplies the CPU interpreter. Copyright 2019 Nicolas Allemand, MIT, see
  [LICENSE.z80](LICENSE.z80). Changes include static memory callbacks, bounded
  index prefixes, a dedicated interrupt scheduler and omission of debug I/O.
* [ValleyBell/qsound-hle at 68e63be](https://github.com/ValleyBell/qsound-hle/tree/68e63be325ddce6288adc3f571a4647f634046fb)
  supplies the high-level DSP core, solely from its top-level qsound.c and
  qsound.h. Copyright 2018 ValleyBell and Ian Karlsson, BSD-3-Clause, see
  [LICENSE.qsound](LICENSE.qsound). Changes include sparse sample pages,
  explicit wraparound, bounds on filter selection, separate mode-two dry
  filter selection, stationary muted voice skipping and word-aligned ARM11
  dual multiply-adds. The scalar FIR uses the same wrapping sum.
* Include both notices and license texts in distributions. The FlipTune
  loader, scheduling and tests are GPL-3.0-only.

## Tests

Run from this folder with Python 3, gcc and the project renderer fixtures.
All inputs use locally generated diagnostics, bipolar impulses and test bytes.

~~~sh
python3 -B verify.py
python3 -B verify.py --sanitize --arm --reference /path/to/pinned/sources
~~~

The second command also needs arm-none-eabi-gcc and qemu-arm. The optional
reference directory has z80/z80.c, z80/z80.h, qsound-hle/qsound.c and
qsound-hle/qsound.h from the versions above. SHA-256 pins are checked before
linking those sources into a separate single-instruction diagnostic runner.
No files are downloaded. Pass --vectors OUTPUT to keep inputs for cost.py.

The host probe covers memory and callback input, overlays, metadata, volume,
fade, arbitrary reads, sample-exact seeks, cancellation and teardown. The
binary driver compares 31 cases and rejects 40 malformed or unsupported cases.
The ARM build optimizes this translation unit for size. In devkitARM GCC 16.1
that reduced the object from 61,297 to 24,242 bytes. The size-optimized build
used approximately 40 M ARM instructions/s for a single channel, 57 M for
19 voices with echo and 142 M with a busy Z80 loop in the renderer estimator.
These are synthetic QEMU estimates. Console timing and compatibility with
third-party libraries remain unmeasured.
