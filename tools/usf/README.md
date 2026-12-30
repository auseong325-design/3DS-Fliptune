# New 3DS USF renderer checks

Run these commands in the extracted source tree at `w/fliptune`. The fixtures contain only small synthetic test programs and calibration signals. Keep listening volume low. Nothing is fetched. The default input archive lives under `inputs` alongside `w`. For a development checkout, set `USF_ARCHIVE` to the absolute path of the pinned lazyusf2 source archive.

## Host

Use a little-endian Linux host with Python 3.10 or later, GNU Make, GCC, G++, patch and the zlib development package. Python uses only its standard library.

```sh
work=$(mktemp -d)
make -j3 -C codec/render MODE=host OUT="$work/host" "$work/host/decode" "$work/host/test"
python3 -B tools/usf/check.py "$work/host/decode" --host-test "$work/host/test"
```

Run the same cases with address and undefined behavior checking.

```sh
make -j3 -C codec/render MODE=asan OUT="$work/asan" "$work/asan/decode" "$work/asan/test"
python3 -B tools/usf/check.py "$work/asan/decode" --host-test "$work/asan/test"
```

## ARM

Put devkitARM and qemu-arm on PATH. The cross-build uses the 3DS portlibs from the app's build environment. Supply `--qemu /path/to/qemu-arm` to select a particular binary. Omit `--long` to skip rendering the full 158 seconds of the untagged test.

```sh
make -j3 -C codec/render MODE=arm OUT="$work/arm" "$work/arm/test"
python3 -B tools/usf/check.py "$work/host/decode" --host-test "$work/host/test" --arm-test "$work/arm/test" --long
```

The host and ARM programs each render full stereo Q31 output at the original rate, 32,728 Hz and 48,000 Hz. The verifier calculates each expected sample independently, including gain, clipping, fade and interpolation. It covers nested overlays, flag presence, sparse cartridge addresses, changes of DAC rate, scalar and vector RSP instructions, SP DMA, and an ABI1 audio list with up to 32 voices. The optional long check renders at 32,728 Hz. The ARM heap figure includes the C library allocator's overhead. A QEMU run does not measure physical console speed.

The host guard exercises memory limits, a failed allocation at each step of selected opens and rewinds, interruptions, stalled programs, and starting a good song after a failure in the same process. Files close right after opening. Separate seek checks compare repeated jumps with uninterrupted playback.

## On a test card

Choose new folders. Only copy the contents of these card folders to a music directory. Shared library files must stay next to the tracks that reference them.

```sh
python3 -B tools/usf/fixtures.py "$work/card" --card
python3 -B tools/usf/fixtures.py "$work/rsp" --rsp-card
```

- `card` contains Alpha (standalone) and Bravo and Charlie (miniUSF using the same USFlib), each six seconds. Three track names should appear on a New system. The library itself has no entry.
- `rsp` contains Delta (RSP vector and DMA), Echo (CPU filters) and Foxtrot (32 HLE voices), each eight seconds.
- In a fresh library on a system outside the New family, none of these files should appear as playable songs.

Running `fixtures.py` without a card switch also writes intentionally incomplete and stalled test inputs for the automated checks. Keep that output off the music card.
