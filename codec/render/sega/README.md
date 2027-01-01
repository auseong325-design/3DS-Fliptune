# Saturn and Dreamcast sound emulation for New 3DS

SSF and miniSSF use PSF version 0x11. DSF and miniDSF use version 0x12.
A Dreamcast stream must have the matching PSF header. DSD audio sharing
the .dsf extension stays on the DSD path. Output is 44,100 Hz stereo.
The renderer contains no firmware, console BIOS, player driver, game image
or music data. Its input must provide the program and all referenced files.

## Source and license

The portable ARM7, Saturn and Dreamcast sound units, Yamaha SCSP/AICA
and C68K derive from the [Highly Theoretical Core at 2998a4b](https://github.com/kode54/Highly_Theoretical/tree/2998a4bf550949cd2daee249e725a64462cf15e0/Core).
The [upstream GPL v3 license](https://github.com/kode54/Highly_Theoretical/blob/2998a4bf550949cd2daee249e725a64462cf15e0/Core/COPYING.txt)
is preserved in [core/COPYING.txt](core/COPYING.txt).
The local integration uses GPL-3.0-only. C68K retains the Yabause
GPL-2.0-or-later notices of Stephane Dallongeville, Theo Berkau and
Guillaume Duhamel, including its original exception cycle table attribution.
The alternate CPU implementations and platform-specific JIT are excluded.
For any distribution, preserve the notices and provide corresponding
source for the covered build and its modifications.

## FlipTune changes (2026-12-30)

- Use the shared PSF reader for tags, CRC, inflation and ordered library
  overlays. Each section supplies its own little-endian address. Reject
  missing required bytes, programs outside guest RAM and cumulative
  inflation over 64 MiB. The Saturn uses 512 KiB of guest RAM and the
  Dreamcast 8 MiB. No host code generation is used.
- Use a fixed internal 512-frame quantum, including across seeks.
  At open time retain the original nonzero pages, then allocate space
  for at most 15 more checkpoints. Each checkpoint contains CPU and chip
  state plus at most 48 modified 4 KiB pages. When the page limit or
  memory budget binds, seek from an earlier checkpoint and replay exactly.
  Reads and seeks perform no renderer heap allocation or file I/O.
- Factor the generated 68000 dispatch into shared instruction and
  addressing-mode handlers. Validate guest instruction fetches. Fold
  side-effect-free idle branches only up to the current interrupt slice.
  Cache bounded ARM7 register and RAM instruction sequences with fallback
  for I/O, writes to code, unaligned accesses and unsupported operations.
- Skip inactive synthesis work. Advance envelopes and LFOs within ranges
  of identical quantized values. Preserve SCSP modulation dependencies and
  give tied noise generators the same order on the host as on devkitARM.
  Rebuild DSP work on program changes. Group only compatible operations
  with the same rounded products and no intermediate side effects.
  No voice limit, downsampling or disabled effects are used to meet timing.

## Verification

Run inside this directory with Python 3 and GCC on Linux.

```sh
python3 -B verify.py
python3 -B verify.py --sanitize --arm
python3 -B verify.py --sanitize --arm --reference /path/to/Highly_Theoretical/Core --vectors /tmp/ft-sega
```

The last two commands need devkitARM, 3DS portlibs headers and qemu-arm
on PATH. The reference option takes the local, unmodified upstream Core
directory at the revision above. It builds a separate ARM11 reference in
a temporary directory, checks every 68000 dispatch entry and compares
32 independent programs to the stored PCM digests. The vectors option
writes only generated diagnostic data. The suite performs no downloads.

Host, ASan/UBSan and ARM11 QEMU each passed 54 accepted and 52 rejected
inputs, with 4,811,474 stereo frames per mode. The suite covers register
and DSP edits, interrupt timing, modulation, interpolation, RAM limits,
sparse checkpoints, overlay order, cancellation, allocation limits,
fragmented reads and non-monotonic seeks. The reference subset covers
2,822,400 frames. Two-second full-RAM vectors peaked at 1,433,600 bytes
for SSF and 17,162,240 bytes for DSF on the ARM harness. Longer streams
can use additional checkpoint slots.

A separate ARM11 instruction trace estimated 40.33% for 32 SCSP voices
and 67.75% for 64 AICA voices with changing modulation and DSP operations.
The estimate models one 804 MHz core at 2.5 cycles per instruction and
45 cycles per estimated cache miss. These figures exclude the shell,
audio services and competing work. More demanding guest programs or
concurrent filters and DSP effects can exceed real time. Test on hardware
before making speed or compatibility claims. Sustained underruns should
use the player's overload warning, with no silent reduction in fidelity.
