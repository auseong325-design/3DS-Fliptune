# 3DS Fliptune render

Local port of DSi Fliptune 0.54 player/formats.twl and player/engine memory and decoder interfaces. Original project code under GPL-3.0-only here. No Helix code or tables. zlib linked from the host or devkitPro portlibs for gzip and zlib streams.

## DS and DSi compatibility work

The later Fliptune DS/DSi format work supplies the MDX score scheduler, S98
device and tag handling, XMIDI directory and event rules, and SAP register
playback. The 3DS adapters keep their own memory budgets and render interfaces.
The GME terms below apply to SAP. The HivelyTracker-derived sources under
`hively/` retain the BSD notice in `hively/LICENSE`. See `hively/README.md`
for the replay changes. The 3DS loader is in `hively.c`.

## xmp
| Files | From | License |
| --- | --- | --- |
| `xmp.c`, `kernels.*`, `interp_tables.h`, `pitch_tables.h` | written for this player | project |
| `libxmp/` | libxmp 4.7.4+, commit 5c63c2f7809dc6f17342df738a3dde5ca65221c9, https://github.com/libxmp/libxmp | MIT, `libxmp/LICENSE` |
| emu68/ | Benjamin Gerard, 1998–2016. Instruction subset of the library (pin and changes below) | GPL-3.0-or-later |
| vgm/atari.c | New ST bus, bounded execution, MFP delay timers and SNDH / SC68 loaders | GPL-3.0-only |
| tfmx.c | New interpreter, period data from Michael Schwendt’s libtfmxaudiodecoder (see NOTICES) | GPL-3.0-only, data GPL-2.0-or-later |
| hippel.c, smod.h | New interpreter, period and SMOD wavetable data from Michael Schwendt’s libtfmxaudiodecoder (see NOTICES) | GPL-3.0-only, data GPL-2.0-or-later |
| symmod_load.c | Original Symphonie loader, OpenMPT Load_symmod.cpp format reference (BSD-3-Clause) | MIT |
| j2b_load.c | Original Galaxy loader, OpenMPT load_j2b.cpp format reference (BSD-3-Clause) | MIT |
| dosmod_load.c | Original reader, OpenMPT format references (BSD-3-Clause, see NOTICES) | MIT |
| `libxmp/loaders/mo3_load.c` | Original Fliptune reader, format reference OpenMPT Load_mo3.cpp (BSD-3-Clause, see NOTICES) | MIT |
| `libxmp/loaders/ims_load.c`, `digi_load.c`, `dt_load.c` | same commit, changes to pitch, unpacked track order, channel checks, sample index and error cleanup | MIT |
| `libxmp/loaders/itsex.c` | the same, IT sample unpacker by Olivier Lapicque | public domain |
| `libxmp/mixer.c`, `mixer.h`, `tracks.c`, `period.c`, `format.c`, `hio.*`, `load.c` | written or rewritten here behind libxmp's interfaces | MIT |
| `libxmp/loaders/dsm_load.c`, `mt2_load.c` | DSi 40b6af96, compared with OpenMPT r26447 `Load_dsm.cpp`, r26305 `Load_mt2.cpp` and MilkyTracker 1.06 `LoaderDSM.cpp` (Debian 4c983e60). See licenses/Inputs.md | BSD-3-Clause, `libxmp/LICENSE.openmpt`, `LICENSE.milky` |
| `libxmp/loaders/uni_load.c` | written here from the file layout, no code of libmikmod | MIT |

## midi

MuseScore_General.sf2 0.2, SHA-256 ee51d2c4b1525e70f19a45909c4fd7a2e26d91d115fa89dbf5a6bc413d8b9bf3,
MIT. Notices in midi/LICENSE.MuseScore_General.md. Converted with the project’s DSi gen_bank.py (40b6af96, port and reproducibility details in licenses/Inputs.md),
the result is assets/midi.bank, the app reads from it what a song needs,
TARGETS = (Target("midi.bank", 3450 * 1024, 3.7, 32728, 32, False),).
FluidSynth 2 used offline to sample the instruments. Attack and loop samples stored as ADPCM.

## sid, sdat, gsf, psf, vgm

Written for this player, from descriptions of the hardware and of the files: GBATEK, the documentation of ndspy, the PSF, NCSF
and 2SF containers, the file header by the High Voltage SID Collection. No BIOS, no driver and no program of a game is in
here. The usual driver of the GBA is recognised in the song and does its work in our `mp2k.c`.

- `sid/chip.c`: the rule of the combined waves (`share()`) and its four constants are from jsSID 0.9.1 by Mihaly Horvath
  (Hermit), 2016, WTFPL. The code is ours and the tables are computed.
- `sid/chip.c`: the counter of the envelope follows Kevin Horton's notes on the die, with Jonathan Gevaryahu.
- `sid/tables.c`, `sdat/tables.c` were made by scripts of ours. `psf/gauss.c` holds the weights of the hardware as they are
  publicly documented.
- No code of reSID, libsidplay or of players that descend from them was read or used.

## gme and shared chip implementations
| Files | From | License |
| --- | --- | --- |
| `gme.c`, `machine.h`, `parts.c` | written for this player | project |
| `Nes_Cpu.*`, `Gb_Cpu.*`, `Kss_Cpu.*`, `Hes_Cpu.*`, `Spc_Cpu.*` | Game_Music_Emu 0.6.6, commit e5088858f504c200a65b798fa9553dabff089458, https://github.com/libgme/game-music-emu, changed | LGPL 2.1 or later, `LICENSE` |
| `blargg_common.h`, `blargg_config.h`, `blargg_endian.h`, `blargg_source.h` | the same, shortened | LGPL 2.1 or later |
| `nsf.cpp`, `gbs.cpp`, `kss.cpp`, `ay.cpp`, `hes.cpp`, `sap.cpp`, `spc.cpp` | written here, memory maps and timing follow the `*_Emu` classes of the same | LGPL 2.1 or later |
| `spc_dsp.*`, `spc_mix.s` | rewritten after `Spc_Dsp` of the same | LGPL 2.1 or later |
| `cpu_6502.h`, `Nes_Cpu_arm.s`, `Hes_Cpu_arm.s` | written here, do what `Nes_Cpu` and `Hes_Cpu` do | LGPL 2.1 or later |

Third-party data: the tables in `fm_tables.c` were generated from ymfm by Aaron Giles, commit
7c14828549bcfc0fde5347aa32518eb25386d68b, BSD 3-Clause (`LICENSE`). The code is ours. It was compared with
ymfm and with libvgm as black boxes.

AdLib replay uses [AdPlug f80c114](https://github.com/adplug/adplug/tree/f80c114ed23986935e6890f0a984d5fb54b1e235/src), LGPL-2.1-or-later. vgm/rad.cpp and vgm/lds.cpp adapt rad2.cpp and lds.cpp/h. The HSC, KSM, MKJamz and IMF/WLF readers in vgm/opl.c are original GPL-3.0-only code following hsc.cpp, ksm.cpp, mkj.cpp and imf.cpp. vgm/admod.cpp uses the AdPlug Protracker player and SixPack unpacker, with checked A2M, AMD, MAD and DFM loaders under the same licence. The same revision and licence cover vgm/d00.cpp (from d00.cpp/h) vgm/rix.cpp (from rix.cpp/h) and vgm/rol.c (synthesis rules from composer.cpp and a new ROL/BNK reader). vgm/xad.c is original GPL-3.0-only code based on the XAD, Hypnosis, PSI and Flash format descriptions in the same AdPlug revision. The PC comparison uses a separately installed AdPlug 2.4. To regenerate all 300 pitch settings without a vendor SDK, use the Ubuntu libadplug-dev 2.4+dfsg-2 and libbinio 1.5+dfsg-2.1 packages described in ad_compare.py and run `python3 codec/render/ad_compare.py --write-pitch` from the root. This reads only the reference player’s OPL output. Omit the flag to compare the players.

## Atari ST

The instruction core comes from WACUP/in_sc68k 81ca7884d80b98840100f0a1f44b9988b4503bfe, libsc68/emu68. On 26 December 2026 Fliptune kept the monolithic generated lines as .inc files, made their dispatch table constant, used fixed-width integers and an explicit shared 16-register view for indexing and MOVEM, guarded signed division overflow, kept only conditional branches in inst68.c and supplied a separate byte bus, exception stop and instruction budget. Port options are in port.h. The file68 chunk definitions were a format reference. No native replay binaries are bundled.

For PC tests pass src/external/Musashi from arnaud-carre/AtariAudio c05942fb90723ad20df5eff523e8e2a76df27ea1 (Karl Stenerud, MIT) to codec/render/st_compare.py after old.sh. The generated 50 Hz pattern and 64 Hz timer handler are executed by both CPUs. The reference runs the interrupt handler directly the expected number of times, so this compares YM write order and values, not precise interrupt timing.

## Nintendo 64 USF on New systems

The pinned [lazyusf2 source](https://gitlab.com/kode54/lazyusf2/-/tree/421f00bcaa1988b8e1825e91780129f24fbd1aa0)
is included as source under `inputs/` in the source ZIP. The SHA-256 is
`05bcfdcb28b6d63ff77773253849bdae40f38a5c9b998f9edf2a2696918526b4`.
See [the component notices](../../licenses/lazyusf2.txt), the GPL-2.0-or-later and CC0 texts in the same directory
and [the USF format](https://www.hcs64.com/usf/usf.txt). `usf/core/build.sh` verifies the archive,
applies `port.patch` and builds the portable interpreters and audio HLE. Fliptune adds tracked allocation,
sparse ROM pages, cancellable execution, the PSF container bridge and streaming resampling.
The samples used for automated tests are generated by `tools/usf/fixtures.py`.

## psf2

Written for this player under GPL-3.0-only. The IOP adapter reuses this project's `psf/cpu.c`, `psf/gauss.c`, `psf/spu_mix.c` and `psf/spu_mix.s`. The three SPU register presets in `psf2/effects.c` are from the project's own DS/DSi SPU diagnostics (`player/tests/formats/test_psf.py`, `ROOMS`). The pitch tables are calculated from equal temperament. No firmware, external emulator library, game module, disc data or music is supplied.

- Container and overlay semantics follow [PSF specification 1.4, version 02](https://gist.github.com/SaxxonPike/a0b47f8579aad703b842001b24d40c00). Existing zlib handles the blocks.
- Interface and register references include [PS2SDK IRX](https://github.com/ps2dev/ps2sdk/blob/master/iop/kernel/include/irx.h), [the IOP system libraries](https://github.com/ps2dev/ps2sdk/tree/master/iop/system), [libsd](https://github.com/ps2dev/ps2sdk/blob/master/common/include/libsd-common.h), the [PCSX2 SPU2 register definitions](https://github.com/PCSX2/pcsx2/blob/master/pcsx2/SPU2/regs.h), [SPU2 mixer](https://github.com/PCSX2/pcsx2/blob/master/pcsx2/SPU2/Mixer.cpp), [effect routing](https://github.com/PCSX2/pcsx2/blob/master/pcsx2/SPU2/Reverb.cpp) and [SPU interpolation, envelope, noise and FIR documentation](https://psx-spx.consoledev.net/soundprocessingunitspu/). These were consulted for hardware behavior and ABI details. No source or binaries from these projects are distributed here.
