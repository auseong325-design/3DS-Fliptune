# AHX and HivelyTracker on 3DS

The 3DS player shares its sequencer and integer mixer with the DS and DSi
player in `src/player/formats.twl/hvl`. The source reference is Pete Gordon's
[HivelyTracker 1.9 replayer](https://github.com/pete-gordon/hivelytracker/tree/f393ca7c6416f00bcb574b334a7e8b57dcb19eb2/Replayer_Windows).
Copyright (c) 2006-2018, Pete Gordon. Keep the BSD-3-Clause notice in
`codec/render/hively/LICENSE` with the source. Binary distributions include
the same text in [HivelyTracker.txt](../../../licenses/HivelyTracker.txt).

- `hively.c` validates the module, indexes rows, selects a song
  and implements the 3DS decoder interface. It borrows the input buffer from
  the renderer until close. The title is read through the common tag helper.
- `replay.c` adapts `hvl_replay.c`. Timing and playback use the same
  row traversal for tempo, note delays, breaks, jumps and song endings.
- `waves.c`, `periods.h` and `tables.h` adapt
  `hvl_tables.c` for the oscillators, PAL periods, vibrato, pan and filter
  states. Pulse width, filters, ring modulation, envelopes and noise run with
  integer arithmetic. A filter sweep uses noise cached at open time.
- Each instance owns its voices, phase, random state and waveform caches.
  Reads and seeks allocate nothing. A seek advances the voices without mixing.
  Up to 48 KiB of saved states accelerate rewinds when the memory is available.

## Supported files

Uncompressed THX versions 0–2 use four voices. HVL versions 0–1 use 4–16
voices. Both run at 50, 100, 150 or 200 ticks per second, with a carried
fraction for exact frame counts. AHX uses stereo 2 and 76% gain. HVL reads
both settings from the module. Song 1 starts at position 0 and each extra
song uses its own starting position. F00 ends playback before that row.
A loop plays twice before the shared eight-second fade. The body is limited
to 30 minutes.

The score must fit before the 16-bit title offset. Metadata after it shares
the application input limit. The loader accepts 1,000 positions, 64 rows per track,
256 tracks and 64 instruments. The title must be NUL-terminated at the
declared offset after the instrument section. CRI's unrelated AHX audio
format is outside this player.

## Regression tests

Run `python3 test_hvl.py /path/to/decode` with an existing 3DS renderer
host test executable. The script uses only the Python standard library.
It checks versions, stopping and loop times, both songs, exact seeks,
16 voices at four tick rates and rejection of malformed inputs.

The synthetic data and PCM checksums come from the DS/DSi format tests
in `src/player/tests/formats/test_hvl.py`. To reproduce the reference, use
the pinned replayer at 32,728 or 47,605 Hz, stereo 2, subsong 0 or 1.
Call `hvl_play_irq` every tick, then `hvl_mixchunk` for the difference
between consecutive values of `floor(tick * rate / 150)`. Hash interleaved
little-endian signed 16-bit stereo before the fade for 320 or 240 ticks,
respectively. The stored reference used signed plain char, 32-bit integer
wrapping and `-fcommon`.
