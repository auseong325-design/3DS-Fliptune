# SPDX-License-Identifier: GPL-3.0-only
"""Generate small, original USF test signals. No game, recording, ROM or BIOS needed."""
import argparse
from dataclasses import dataclass, replace
from pathlib import Path
from struct import pack
from zlib import crc32, compress


def words(*values):
    return pack(f"<{len(values)}I", *values)


def section(patches):
    if not patches:
        return words(0)
    return b"SR64" + b"".join(words(len(data), at) + data for at, data in patches) + words(0)


def reserved(ram=(), rom=()):
    return section(rom) + section(ram)


def container(data=b"", tags="", packed=b""):
    header = b"PSF\x21" + words(len(data), len(packed), crc32(packed))
    return header + data + packed + (b"[TAG]" + tags.encode() if tags else b"")


# Project64 state offsets, the same sparse boot image as tools/new-only/usf.c.
CODE = 0x75C + 0x1000
STEP = CODE + 7 * 4
CART = 0x2001234
SEED = 0x6193


@dataclass(frozen=True)
class Signal:
    step: int = 389
    divider: int = 1521
    duration: int = 6000  # milliseconds before fade
    fade: int = 0
    shift: int = 4  # quiet by default, also before applying the tag gain
    gain: int = 4096
    filters: int = 0
    sparse: bool = False
    shape: str = "ramp"
    voices: int = 0

    @property
    def rate(self):
        return 48681812 // self.divider

    @property
    def body(self):
        return self.duration * self.rate // 1000

    @property
    def frames(self):
        return self.body + self.fade * self.rate // 1000

    def program(self):
        # MIPS. Set the AI DAC rate, then emit a pair of linear ramps.
        # In the stress test the right signal passes through cascaded integer
        # one-pole filters. No floating point, fixed clock, no sample data.
        code = [0x3C08A450, 0x24090000 | (self.divider - 1), 0xAD090010, 0x240A0000]
        if self.sparse:
            code += [0x3C0BB200, 0x8D6A1234]  # seed = cart[0x2001234]
        block = len(code)
        code += [0x3C0B8000, 0x356B4000, 0x240C0200]  # 512 frames at 0x80004000
        frame = len(code)
        code += [0x254A0000 | self.step, 0x000A6C00, 0x000D6C03 | self.shift << 6,
                 0x000D6C00, 0x000A8440, 0x00108403 | self.shift << 6]
        for reg in range(17, 17 + self.filters):
            # history += (right - history) >> 2; right = history
            code += [0x0200C023 | reg << 16, 0x0018C083, 0x00180021 | reg << 21 | reg << 11,
                     0x00008021 | reg << 21]
        code += [0x320EFFFF, 0x01AE6825, 0xAD6D0000, 0x258CFFFF]
        code += [0x15800000 | ((frame - len(code) - 1) & 65535), 0x256B0004]
        code += [0x240F4000, 0xAD0F0000, 0x240F0800, 0xAD0F0004]
        if self.shape in ("switch", "slow"):
            # After the first transfer, switch to exactly twice or half
            # the original DAC rate. The host timeline must stay fixed.
            divider = 1521 if self.shape == "switch" else 3042
            code += [0x24090000 | (divider - 1), 0xAD090010]
        code += [0x10000000 | ((block - len(code) - 1) & 65535), 0]
        return words(*code)

    def state(self, mib=4):
        if self.voices:
            return hle(self.voices, mib)
        if self.shape == "dma":
            return dma()
        if self.shape in ("fifo", "burst"):
            return burst()
        if self.shape == "vector":
            return vector()
        return reserved(boot(self.program(), mib), [(CART, words(SEED))] if self.sparse else [])


def boot(program, mib=4):
    return [(0, words(0x23D8A6C8, mib << 20)), (0x48, words(1000000, 0x80001000)), (CODE, program)]


def patch(step):
    return reserved([(STEP, words(0x254A0000 | step))])


def burst():
    # Submit A, B, A back-to-back. With the FIFO enabled, its queued
    # buffer is replaced before B can reach the speakers.
    program = words(0x3C08A450, 0x240905F0, 0xAD090010, 0x240F0800,
                    0x240A4000, 0xAD0A0000, 0xAD0F0004, 0x240A4800, 0xAD0A0000, 0xAD0F0004,
                    0x240A4000, 0xAD0A0000, 0xAD0F0004, 0x1000FFFE, 0)
    return reserved(boot(program) + [(0x75C + 0x4000, words(0x00600030) * 512 + words(0x00400020) * 512)])


def vector():
    # Original RSP task. The CPU starts the signal processor, copies DMEM
    # back via SP DMA and submits that 512-frame buffer to the AI.
    cpu = words(0x3C08A450, 0x240905F0, 0xAD090010,
                0x3C0AA404, 0x3C0BA408, 0x240C0005, 0x240D07FF, 0x240E4000, 0x240F0800,
                0xAD600000, 0xAD4C0010, 0xAD400000, 0xAD4E0004, 0xAD4D000C,
                0xAD0E0000, 0xAD0F0004, 0x1000FFF8, 0)
    # Scalar DSP loop emits (-1020,-1020), (-1016,-1016) ... (1024,1024). A second loop
    # doubles eight samples at a time with LQV, VADDC, SQV. Then BREAK.
    imem = words(0x24010000, 0x2402FC00, 0x24030200, 0x24420004, 0xA4220000,
                 0xA4220002, 0x2463FFFF, 0x1460FFFB, 0x24210004,
                 0x24010000, 0x24030080, 0xC8202000, 0x4A000054, 0xE8212000, 0x2463FFFF,
                 0x1460FFFB, 0x24210010, 0x0000000D)
    return reserved(boot(cpu) + [(0x40175C, imem)])


def hle(voices, mib):
    # A synthetic OSTask invokes the high-level ABI1 mixer. Each task
    # clears the output, loads 256 stereo frames of opposite-sign ramps,
    # mixes identical low-gain voices, saves the result and plays it.
    cpu = words(0x3C08A450, 0x240905F0, 0xAD090010,
                0x3C0AA404, 0x240C0005, 0x240E4000, 0x240F0400,
                0xAD4C0010, 0xAD0E0000, 0xAD0F0004, 0x1000FFFC, 0)
    commands = words(0x08000000, 0x04000400, 0x02000400, 0x400, 0x04000000, 0x5000)
    commands += words(0x0C000000 | (0x4000 // voices), 0x400) * voices
    commands += words(0x06000000, 0x4000)
    task = words(2, 0, 0, 0, 0x6000, 0x40, 0x6000, 0x40, 0, 0, 0, 0, 0x7000, len(commands), 0, 0)
    abi = words(1) + bytes(0x24) + words(0x1E24138C, 0, 0xF0000F00)
    data = words(*[((i * 2) << 16) | ((-i * 2) & 65535) for i in range(1, 257)])
    return reserved(boot(cpu, mib) + [((mib << 20) + 0x75C + 0xFC0, task), (0x75C + 0x5000, data),
                                      (0x75C + 0x6000, abi), (0x75C + 0x7000, commands)])


def dma():
    # Copy 512 frames across a page boundary. Replace one portion
    # with an untouched page (silence) and the end with a half-word offset
    # transfer from the last cartridge page. No cartridge image is needed.
    code = [0x3C08A450, 0x240905F0, 0xAD090010, 0x3C0BA460]
    for src, dst, n in [(0x1200FE00, 0x4000, 2048), (0x12100000, 0x4200, 512), (0x13FFFEFE, 0x4700, 256)]:
        code += [0x3C090000 | (src >> 16), 0x35290000 | (src & 65535), 0x240A0000 | dst, 0x240C0000 | (n - 1),
                 0xAD6A0000, 0xAD690004, 0xAD6C000C]
    code += [0x240E4000, 0x240F0800, 0xAD0E0000, 0xAD0F0004, 0x1000FFFD, 0]
    first = b"".join(pack("<hh", i * 19 % 4096 - 2048, i * 23 % 4096 - 2048) for i in range(512))
    last = b"".join(pack("<hh", -500 - i, 1000 + i) for i in range(65))
    return reserved(boot(words(*code)), [(0x200FE00, first), (0x3FFFEFC, last)])


def card(folder):
    """Three tracks for an SD test. The two miniUSFs reuse the same program."""
    folder.mkdir(parents=True, exist_ok=False)
    cases = {}
    base = Signal()
    (folder / "shared.usflib").write_bytes(container(base.state(), "title=Shared data\n"))
    for number, (name, step) in enumerate([("Alpha.usf", 389), ("Bravo.miniusf", 601), ("Charlie.miniusf", 919)], 1):
        spec = replace(base, step=step)
        tags = "artist=Fliptune QA\ngame=USF Signals\nlength=6\nfade=0\nutf8=1\n"
        tags += f"title={Path(name).stem}\ntrack={number}\n"
        if number == 1:
            raw = spec.state()
        else:
            raw = patch(step)
            tags += "_lib=shared.usflib\n"
        (folder / name).write_bytes(container(raw, tags))
        cases[name] = spec
    return cases


def rsp_card(folder):
    """Eight-second SP DMA, main-CPU and high-level mixer tests for a console."""
    folder.mkdir(parents=True, exist_ok=False)
    tests = {"Delta.usf": Signal(duration=8000, shape="vector"),
             "Echo.usf": Signal(step=777, divider=1104, duration=8000, filters=7),
             "Foxtrot.usf": Signal(duration=8000, voices=32, gain=8 * 4096)}
    for i, (name, spec) in enumerate(tests.items(), 1):
        tags = f"title={Path(name).stem}\nartist=Fliptune QA\ngame=USF Stress\ntrack={i}\nlength=8\nfade=0\n"
        tags += f"volume={spec.gain // 4096}\n"
        (folder / name).write_bytes(container(spec.state(mib=8 if spec.voices else 4), tags))
    return tests


def suite(folder):
    good, bad = folder / "good", folder / "bad"
    cases = card(good)
    bad.mkdir()
    default = Signal()
    raw = default.state()

    def valid(name, spec, tags, data=None):
        (good / name).write_bytes(container(spec.state() if data is None else data, tags))
        cases[name] = spec

    # Every level patches the same instruction. The final numbered overlay wins.
    (good / "mid.usflib").write_bytes(container(patch(607), "_lib=shared.usflib\n_enablecompare=1\n"))
    (good / "end.usflib").write_bytes(container(patch(997)))
    valid("nested.miniusf", Signal(step=997, duration=1250, fade=375, gain=2048),
          "_lib=mid.usflib\r\n_lib2=end.usflib\r\nTitle=한글 Δ\r\nartist=Fliptune QA\r\n"
          "game=USF Overlays\r\ntrack=03\r\nlength=0:01.250\r\nfade=0,375\r\nvolume=0.5\r\nutf8=1",
          patch(881))
    valid("empty.miniusf", Signal(duration=1520), "_lib=shared.usflib\nlength=1.52\n", b"")
    (good / "공유 데이터.usflib").write_bytes(container(raw))
    valid("utf8.miniusf", Signal(duration=510), "_lib=공유 데이터.usflib\nutf8=1\nlength=0.51\n", b"")
    valid("sparse.usf", Signal(duration=1000, sparse=True), "length=1\n")
    valid("dma.usf", Signal(duration=1000, shape="dma"), "length=1\n")
    valid("stress.usf", Signal(step=777, divider=1104, duration=2000, filters=7), "length=2\n")
    valid("fullrate.USF", Signal(step=811, divider=2208, duration=800, shift=0, gain=8192),
          "length=0:00.800\nvolume=2\n")
    valid("expanded.usf", Signal(duration=700), "length=0.7\n", default.state(mib=8))
    valid("switch.usf", Signal(divider=3042, duration=1100, shape="switch"), "length=1.1\n")
    valid("slow.usf", Signal(duration=1100, shape="slow"), "length=1.1\n")
    valid("vector.usf", Signal(duration=1000, shape="vector"), "length=1\n")
    valid("hle.usf", Signal(duration=1000, voices=1), "length=1\n")
    valid("voices.usf", Signal(duration=1000, voices=32), "length=1\n", hle(32, 8))
    valid("burst.usf", Signal(duration=100, shape="burst"), "length=0.1\n")
    fifo = Signal(duration=100, shape="fifo")
    valid("flags.usf", fifo, "_enablecompare=\n_enablefifofull=0\nlength=0.1\n")
    (good / "fifo.usflib").write_bytes(container(burst(), "_enablefifofull=\n"))
    valid("flags.miniusf", fifo, "_lib=fifo.usflib\nlength=0.1\n", b"")
    valid("edge.usf", Signal(duration=1), "length=0.001\n")
    valid("defaults.usf", Signal(duration=150000, fade=8000), "")
    valid("long.usf", Signal(duration=3723456, fade=120000), "length=1:02:03.456\nfade=180\n")
    valid("padded.usf", Signal(duration=1000), "length=1\n", raw + words(0, 0, 0))
    # A single patch spans multiple I/O chunks. Later writes need not be aligned.
    pieces = boot(default.program())
    pieces += [(CODE + 4096, bytes(73731)), (STEP + 1, b"\x02")]
    valid("split.usf", Signal(step=645, duration=1500), "length=1.5\n", reserved(pieces))

    # The first DMA succeeds and is followed by a stalled driver. This
    # exercises read/seek error handling after successful opening.
    broken = default.program()[:-8] + words(0x1000FFFF, 0)
    (folder / "stall.usf").write_bytes(container(reserved(boot(broken)), "length=4\n"))
    # Touch every 4 KiB throughout the full logical 64 MiB address range,
    # independent of the renderer's cartridge page size.
    pages = [(i << 12, words(i + 1)) for i in range(1 << 14)]
    (folder / "many-pages.usf").write_bytes(container(reserved(boot(default.program()), pages), "length=1\n"))

    # Each bad input tests one routine format or dependency error.
    (bad / "shared.usflib").write_bytes(container(raw))
    (bad / "loop.usflib").write_bytes(container(tags="_lib=loop.usflib\n"))
    wrong = b"PSF\x01" + container(raw)[4:]
    (bad / "psx.usflib").write_bytes(wrong)
    (bad / "short.usflib").write_bytes(container(raw)[:15])
    errors = {
        "short.usf": b"PSF\x21" + bytes(7),
        "version.usf": wrong,
        "missing.miniusf": container(tags="_lib=gone.usflib\n"),
        "cycle.miniusf": container(tags="_lib=loop.usflib\n"),
        "wrong-lib.miniusf": container(tags="_lib=psx.usflib\n"),
        "short-lib.miniusf": container(tags="_lib=short.usflib\n"),
        "nul.miniusf": container(tags="_lib=shared.usflib\x00extra\n"),
        "parent.miniusf": container(tags="_lib=../good/shared.usflib\n"),
        "empty.usf": container(),
        "compressed.usf": container(raw, packed=compress(b"unused")),
        "reserved.usf": container(raw)[:-1],
        "chunk.usf": container(raw[:-1]),
        "junk.usf": container(raw + b"!"),
        "flag.usf": container(b"SR65" + raw[4:]),
        "length.usf": container(reserved(boot(default.program()) + [(0x40275C, words(0))])),
        "ram.usf": container(default.state(mib=2)),
        "state-end.usf": container(reserved(boot(default.program()) + [(0x80275A, words(0))])),
        "cart-end.usf": container(reserved(boot(default.program()), [(0x3FFFFFE, words(0))])),
        "noaudio.usf": container(reserved(boot(words(0x1000FFFF, 0)))),  # loops without issuing any audio
    }
    for name, data in errors.items():
        (bad / name).write_bytes(data)
    return cases, list(errors)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="new output directory")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--card", action="store_true", help="only the three six-second test tracks")
    mode.add_argument("--rsp-card", action="store_true", help="only the three eight-second processor tests")
    args = parser.parse_args()
    if args.folder.exists():
        parser.error(f"{args.folder} already exists")
    if args.card:
        tests, invalid = card(args.folder), []
    elif args.rsp_card:
        tests, invalid = rsp_card(args.folder), []
    else:
        tests, invalid = suite(args.folder)
    print(f"{args.folder}: {len(tests)} playable tracks and {len(invalid)} invalid cases")
