# New 3DS decoder trials

Run from the project root on Linux with CARGO_TARGET_DIR set. Only generated data goes to QEMU.
No decoder or sample is vendored or linked into the app by these tools.

## Saturn and Dreamcast

Use [Highly Theoretical](https://github.com/kode54/Highly_Theoretical/tree/2998a4bf550949cd2daee249e725a64462cf15e0/Core)
(2016, GPLv3, Core/COPYING.txt). Select the C68K interpreter (2003–06,
GPL-2.0-or-later). Leave out Starscream and the bundled Musashi with
non-commercial terms. No BIOS, JIT or external driver.

```sh
bash -c 'bash tools/new-only/build.sh sega "$CARGO_TARGET_DIR"/Highly_Theoretical-master/Core'
python3 tools/new-only/trial.py ssf 0
```

Point the first command at the pinned Core directory. Repeat the second
command with cases 0, 1, 2 for both ssf and dsf. Add `--check` for PCM alone.

The input is the in-memory program after unpacking, including the four-byte
load address. A generated 68000 or ARM7 program writes register changes for
8, 16 or 32 voices playing a looped triangle wave. Only these fixed programs
are suitable for this trial. Each second must return 44,100 stereo frames,
both polarities and some sound in every tenth of a second.

Each output line gives the format, case, second (zero-based), minimum and
maximum sample, then ARM instructions, simulated L1 instruction line fills
and estimated share of one 804 MHz core in percent. As in
[tools/count](../count/README.md), charge 2.5 cycles per instruction and 45
per missing 32-byte line. No data cache, scheduling or hardware measurement.
Use the busier second per case and compare the median and maximum against
60% and 85%. Unpacking, loading, output conversion and playback are outside
the markers.

## Results

QEMU arm11mpcore, devkitARM GCC -O2. Seconds start at zero. Both seconds
are shown as instructions / line fills. The last column uses the heavier one.

| System | Voices | Second 0 | Second 1 | Estimated core load |
|---|---:|---:|---:|---:|
| Saturn | 8 | 127387577 / 715 | 132597573 / 476 | 41.2% |
| Saturn | 16 | 223056440 / 715 | 238310861 / 476 | 74.1% |
| Saturn | 32 | 409694065 / 715 | 418186733 / 476 | 130.0% |
| Dreamcast | 8 | 255078229 / 1087 | 260250523 / 865 | 80.9% |
| Dreamcast | 16 | 349059255 / 1087 | 360421473 / 865 | 112.1% |
| Dreamcast | 32 | 523490043 / 1087 | 530497891 / 865 | 165.0% |

Both systems exceeded both speed limits. No subsequent memory or size trial.

## Nintendo 64

Use a fresh, disposable copy of [lazyusf2](https://gitlab.com/kode54/lazyusf2/-/tree/421f00bcaa1988b8e1825e91780129f24fbd1aa0)
(2022, GPL-2.0-or-later per [Cog](https://cog.losno.co/acknowledgements/)
and the Mupen64Plus headers, CC0 RSP LLE). No dynamic recompiler. The
library's Makefile writes objects in that source directory.

```sh
bash -c 'bash tools/new-only/build.sh usf "$CARGO_TARGET_DIR"/lazyusf2-421f00bcaa1988b8e1825e91780129f24fbd1aa0'
python3 -B tools/new-only/usf.py
```

A generated sparse save state starts a MIPS program with 4 MiB of emulated
RAM. It writes stereo ramps and pulses to the audio interface in blocks of
512 frames. No ROM, RSP tasks or resampling. After opening and priming the
decoder we counted two seconds and checked every sample against Python.
These light programs say little about games that use the signal processor.

| Rate (Hz) | Second 0 | Second 1 | Estimated core load |
|---:|---:|---:|---:|
| 22047 | 7621667 / 360 | 7621539 / 232 | 2.37% |
| 32006 | 11020367 / 455 | 11197617 / 340 | 3.48% |
| 44095 | 15151580 / 575 | 15151500 / 455 | 4.71% |

Each run needed 24,279,896 bytes for the decoder state alone
(`usf_get_state_size`). Peak newlib heap expansion, including that state
and opening the track, was 36,888,576 bytes. The 8 MB limit failed before
the program size trial.

## VP9

[libvpx 1.15.2](https://github.com/webmproject/libvpx/tree/v1.15.2)
(BSD-3-Clause, WebM Project 2010). The release archive from
[upstream](https://codeload.github.com/webmproject/libvpx/tar.gz/refs/tags/v1.15.2)
has SHA-256 `26fcd3db88045dee380e581862a6ef106f49b74b6396ee95c2993a260b4636aa`.

```sh
bash -c 'bash tools/new-only/build.sh vp9 "$CARGO_TARGET_DIR"/libvpx-1.15.2'
python3 -B tools/new-only/vp9.py 0
python3 -B tools/new-only/vp9.py 0 --arm
```

Repeat for 1 and 2. FFmpeg 8.0.1 encodes a second of 400×240 I420 video
at 24 fps with libvpx-vp9, CRF 32, no lookahead. Check every output byte
against FFmpeg's native VP9 decoder. Case 2 adds seeded temporal noise to
the moving test pattern to stress the decoder. Encoded sizes include IVF.

Both builds target ARM11. The first uses only generic C. The second replaces
the unscaled horizontal eight-tap filter with paired halfword operations.
Count only decode and frame retrieval, excluding packet reads, comparison,
sound, conversion and display. Divide estimated cycles by 1,608 million for
the most optimistic two-core load. This is work counted on a single thread.
Actual parallelism, cache stalls and frame pacing remain unmeasured.

| Case | IVF bytes | Generic instructions / line fills | Two cores | ARMv6 instructions / line fills | Two cores |
|---|---:|---:|---:|---:|---:|
| Pattern | 57104 | 269809900 / 680873 | 43.9% | 246999595 / 686172 | 40.3% |
| Fractal | 71315 | 603323794 / 765047 | 95.9% | 442524846 / 831183 | 71.1% |
| Pattern with noise | 821385 | 955055085 / 2834524 | 156.4% | 802233555 / 3378451 | 134.2% |

The stress clip exceeds the 1.5× reference cutoff. The ARMv6 trial for the
closer fractal also ran on both patterns for comparison. Even with ideal
sharing it misses real time on the noisy clip. All six decodes matched.
The harness also reported 1,216,512 bytes of peak heap expansion each time.
This excludes input storage, stack, display buffers and any parallel workers.
Stopped at speed, without a program size trial.
