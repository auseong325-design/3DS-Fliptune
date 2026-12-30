# SPDX-License-Identifier: GPL-3.0-only
"""python3 -m unittest discover -s tools/cia      (inside WSL, after tools/cia/get.sh)"""
import os
import struct
import subprocess
import sys
import tempfile
import unittest
import wave
from pathlib import Path

from PIL import Image

import banner
import boot
import check
import rsf

ROOT = Path(__file__).resolve().parents[2]
os.environ["PATH"] += os.pathsep + os.pathsep.join(["/opt/devkitpro/devkitARM/bin", os.path.expanduser("~/ctr/tools/bin")])


class TitleVersion(unittest.TestCase):
    def test_january_upgrade(self):
        current = check.title_version.number("1.1.27")
        self.assertEqual(current, 1088)
        for label, previous in (("1.1.0", 1040), ("1.1.11", 1051), ("1.3.7", 1079)):
            self.assertEqual(check.title_version.number(label), previous)
            self.assertGreater(current, previous)

    def test_fields_do_not_wrap(self):
        for invalid in ("64.0.0", "0.64.0", "1.2.16", "2.0.99", "-1.2.1", "1.1", "1.2.3-beta"):
            with self.assertRaises(ValueError):
                check.title_version.fields(invalid)


class Made(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.t = Path(folder.name)


class Startup(unittest.TestCase):
    parts = [
        boot.Segment(0x100000, 16, 16, 4096, 5),
        boot.Segment(0x101000, 12, 12, 8192, 4),
        boot.Segment(0x102000, 8, 0x1808, 12288, 6),
    ]

    def test_clear_stays_inside_writable_pages_on_old_systems(self):
        self.assertEqual(boot.layout(self.parts, 0x102008, 0x103808), 4 * 4096)
        # A start inside initialized data, a fractional word and a complete
        # extra page would all be fatal before a message could be drawn.
        for lo, hi in [(0x102004, 0x103808), (0x102008, 0x103807), (0x102008, 0x104808)]:
            with self.subTest(lo=lo, hi=hi), self.assertRaises(ValueError):
                boot.layout(self.parts, lo, hi)
        for base, size, flags in [(0x101000, 128, 6), (0x102000, 128, 7), (0x102000, 21 << 20, 6)]:
            bad = boot.Segment(base, 8, size, 12288, flags)
            with self.subTest(segment=bad), self.assertRaises(ValueError):
                boot.layout(self.parts[:2] + [bad], base + 8, base + size)

    def test_installed_title_does_not_count_the_bss_twice(self):
        ex = bytearray(64)
        for i, segment in enumerate(self.parts):
            struct.pack_into("<III", ex, 16 + 16 * i, segment.start, 1, segment.size)
        struct.pack_into("<I", ex, 60, 0x1800)
        boot.installed(self.parts, ex)
        for at in (16, 36, 48, 52, 56, 60):
            bad = bytearray(ex)
            bad[at] ^= 1
            with self.subTest(field=at), self.assertRaises(ValueError):
                boot.installed(self.parts, bad)

    def test_launcher_relocations_cannot_overwrite_the_zero_fill(self):
        app = bytearray(113)
        struct.pack_into("<4s2H9I", app, 0, b"3DSX", 44, 8, 0, 0, 16, 12, 0x1808, 0x1800, 108, 4, 112)
        struct.pack_into("<6I", app, 44, 0, 0, 0, 0, 1, 0)
        app[72:76] = b"_prm"
        struct.pack_into("<HH", app, 104, 1, 1)
        app[108:112] = b"SMDH"
        boot.launcher(self.parts, app, b"SMDH")
        for at in (4, 20, 24, 28, 32, 40, 72, 108):
            bad = bytearray(app)
            bad[at] ^= 1
            with self.subTest(field=at), self.assertRaises(ValueError):
                boot.launcher(self.parts, bad, b"SMDH")
        struct.pack_into("<HH", app, 104, 1, 2)
        with self.assertRaisesRegex(ValueError, "relocation past"):
            boot.launcher(self.parts, app, b"SMDH")


class Launch(Made):
    def test_banner_and_icon_cannot_replace_the_launch_logo(self):
        # Small stand-in for the header of this single-content SD title.
        header = bytearray(64 + 512)
        struct.pack_into("<I4xIII", header, 0, 32, 0, 0, 0)
        header[64 + 0x100:64 + 0x104] = b"NCCH"
        cia = self.t / "test.cia"
        cia.write_bytes(header)
        exefs = self.t / "exefs"
        exefs.mkdir()
        for name in ("code.bin", "banner.bin", "icon.bin"):
            (exefs / name).touch()
        with self.assertRaisesRegex(SystemExit, "missing ExeFS launch logo"):
            check.launch_logo(cia, exefs)
        for data in (b"", bytes(8192)):
            with self.subTest(length=len(data)):
                (exefs / "logo.bin").write_bytes(data)
                with self.assertRaisesRegex(SystemExit, "unexpected ExeFS launch logo"):
                    check.launch_logo(cia, exefs)


class Rights(Made):
    def services(self, constants):
        elf = self.t / "app.elf"
        elf.write_bytes(constants)
        return rsf.services(elf)

    def test_services_wherever_they_stand(self):
        # behind a zero, as C lays them down; behind another text, as Rust does; one that ends like another
        self.assertEqual(self.services(b"\0hid:USER\0no songsndm:u\0\xc3\xf5cam:u\0"), ["cam:u", "hid:USER", "ndm:u"])
        self.assertEqual(self.services(b"\0APT:S\0APT:A\0APT:U\0cfg:i\0hb:ndsp\0"), ["APT:U"])
        self.assertEqual(self.services(b"\0cam:up\0 DTS:X\0lsl:l\0mic:u"), [])

    def test_a_service_without_an_entry_stops_the_build(self):
        for name in ("boss:P", "news:s", "pxi:dev", "act:u", "am:net", "mcu::RTC"):
            for front in (b"\0", b"x"):
                with self.assertRaises(SystemExit) as end:
                    self.services(b"hid:USER\0" + front + name.encode() + b"\0")
                self.assertIn(name, str(end.exception))

    def test_every_service_has_its_modules(self):
        self.assertFalse(rsf.SERVICES.keys() & (rsf.OTHERS | rsf.REFUSED) or rsf.OTHERS & rsf.REFUSED)
        for name in rsf.SERVICES:
            self.assertLessEqual(len(name), 8)
            self.assertLessEqual({rsf.title(m) for m in rsf.ALWAYS.split()}, {rsf.title(m) for m in rsf.modules([name])})
        self.assertEqual(rsf.title("dsp"), 0x0004013000001A02)
        self.assertEqual(rsf.title("mvd"), 0x0004013020004102)

    def test_kernel_calls_in_every_dress(self):
        code = ".arm\nsvc 0x32\nsvcne 0x17\n.word 0xef000055\n.thumb\nsvc 0x24\n"
        subprocess.run(["arm-none-eabi-as", "-march=armv6k", "-o", self.t / "a.o", "-"], input=code.encode(), check=True)
        self.assertEqual(rsf.calls(self.t / "a.o"), [0x17, 0x24, 0x32])


class Shown(Made):
    def test_native_pressing_and_selection_cue(self):
        out = self.t / "moving.bnr"
        subprocess.run(["bannertool", "makebanner", "-ci", ROOT / "app/banner.cgfx", "-a", ROOT / "app/banner.wav",
                        "-o", out], check=True, stdout=subprocess.DEVNULL)
        data = out.read_bytes()
        picture, seconds, channels = banner.installed(data)
        self.assertEqual(picture.size, (256, 256))
        legacy = bytearray(data)
        struct.pack_into("<I", legacy, 0x88, (417536 << 8) | 0x11)
        with self.assertRaisesRegex(SystemExit, "unapproved"):
            banner.installed(legacy)
        with wave.open(str(ROOT / "app/banner.wav"), "rb") as src:
            self.assertEqual((src.getnchannels(), src.getframerate(), src.getnframes()), (2, 32728, 96560))
            self.assertEqual(seconds, src.getnframes() / src.getframerate())
            self.assertEqual(src.readframes(src.getnframes()), b"".join(struct.pack("<hh", *pair) for pair in zip(*channels)))
        model, _ = banner.unpack(data, 0x88)
        at = model.index(b"CANM")
        curves = banner.tracks(model, at)
        for tick in range(817):
            # Check key boundaries, including both endpoints, and the
            # intervals between. No gap and no two tapes at full size.
            visible = [name for name, keys in curves.items()
                       if next(v for t, v in reversed(keys) if t <= tick*.5) == 1]
            frame = tick//2 % 408
            view = frame//2 if frame < 44 else 204-frame//2 if frame >= 364 else 22+(frame-44)//2%40
            self.assertEqual(visible, [f"View{view:02d}"])
        cmdl = list(banner.entries(model, banner.ref(model, 0x20)))[0][1]
        poses = list(banner.shapes(model, cmdl, list(curves), model.index(b"IMAG")))
        first, last = poses[0][1], poses[22][1]
        middle = lambda p, k: (p[k][0]+p[k+2][0])/2
        centre = lambda p: p[2][0] - (p[0][1] - p[1][1])/2
        self.assertAlmostEqual(centre(first), 0)
        self.assertAlmostEqual(middle(first, 8), 0)
        self.assertLess(middle(last, 8), -3.5)
        self.assertGreater(centre(last), 8.5)
        # Both reels and the red label still turn after the slide ends.
        for corner in (4, 12, 16):
            self.assertNotEqual(poses[22][1][corner], poses[23][1][corner])
        self.assertAlmostEqual(last[4][1], last[7][1], places=5)
        self.assertEqual(poses[0][2][20][0]*256, 228)
        self.assertEqual(poses[-1][2][20][0]*256, 254)
        # Check all intervals including both seams on the final binary.
        order = [next(name for name, keys in curves.items()
                      if next(v for t, v in reversed(keys) if t <= tick) == 1)
                 for tick in range(0, 409, 2)]
        self.assertTrue(all(x != y for x, y in zip(order, order[1:])))
        self.assertEqual(order[0], order[-1])
        self.assertEqual(len(set(order)), 62)
        import math
        for index in (4, 12, 16):
            # The label and both hubs turn 9 degrees between consecutive
            # poses. Check wraparound and the boundary into the rewind.
            for j in range(40):
                def angle(pose):
                    a, d = poses[22 + pose][1][index:index+4:3]
                    return math.atan2(d[1]-a[1], d[0]-a[0])
                rotation = math.remainder(angle((j+1) % 40) - angle(j), math.tau)
                self.assertAlmostEqual(rotation, (-1 if index == 4 else 1) * math.pi / 20, places=5)
        for pos in (at+16, at+20, at+24, model.index(b"IMAG")+8, len(model)-1):
            bad = bytearray(model)
            bad[pos] ^= 1
            with self.subTest(pos=pos), self.assertRaises(SystemExit):
                banner.model(bytes(bad))

    def test_node_names_lookup_and_alignment_are_required(self):
        data = (ROOT / "app/banner.cgfx").read_bytes()
        cmdl = list(banner.entries(data, banner.ref(data, 0x20)))[0][1]
        names = list(banner.tracks(data, data.index(b"CANM")))
        table = banner.ref(data, cmdl+184)
        mesh = banner.ref(data, table)
        shape = banner.ref(data, banner.ref(data, cmdl+200))
        attr = banner.ref(data, banner.ref(data, shape+60))
        tree = banner.ref(data, banner.ref(data, cmdl+224)+28)
        for pos, value in ((mesh+112, 0), (mesh+112, banner.ref(data, mesh+12)-(mesh+112)),
                           (attr+24, banner.u(data, attr+24)+4)):
            changed = bytearray(data)
            struct.pack_into("<i", changed, pos, value)
            with self.subTest(pos=pos), self.assertRaises(SystemExit):
                list(banner.shapes(changed, cmdl, names, data.index(b"IMAG")))
        changed = bytearray(data)
        struct.pack_into("<H", changed, tree+16, 0)
        with self.assertRaises(SystemExit):
            banner.check_tree(changed, tree)

    def test_the_menu_cannot_turn_any_part_edge_on(self):
        data = (ROOT / "app/banner.cgfx").read_bytes()
        cmdl = list(banner.entries(data, banner.ref(data, 0x20)))[0][1]
        names = list(banner.tracks(data, data.index(b"CANM")))
        nodes = banner.rig(data, cmdl, names)
        for name, bone in nodes:
            for field in (212, 4, 56):
                changed = bytearray(data)
                struct.pack_into("<I", changed, bone+field, 1)
                with self.subTest(node=name, field=field), self.assertRaises(SystemExit):
                    banner.rig(changed, cmdl, names)

    def test_home_clips_corners_inside_the_lcd(self):
        data = (ROOT / "app/banner.cgfx").read_bytes()
        cmdl = list(banner.entries(data, banner.ref(data, 0x20)))[0][1]
        names = list(banner.tracks(data, data.index(b"CANM")))
        points = list(banner.shapes(data, cmdl, names, data.index(b"IMAG")))[-1][1]
        banner.fit(points)
        points[8] = (-18, 7.5, .32)
        with self.assertRaisesRegex(SystemExit, "crop"):
            banner.fit(points)

    def test_the_banner_is_the_picture_and_no_damage_passes(self):
        out = self.t / "app.bnr"
        subprocess.run(["bannertool", "makebanner", "-i", ROOT / "app/banner.png", "-a", ROOT / "app/banner.wav", "-o", out],
                       check=True, stdout=subprocess.DEVNULL)
        good = out.read_bytes()
        picture, seconds, waves = banner.installed(good)
        self.assertEqual(picture.tobytes(), Image.open(ROOT / "app/banner.png").convert("RGBA").tobytes())
        self.assertTrue(2 < seconds <= 3 and len(waves) == 2)
        wave = struct.unpack_from("<I", good, 0x84)[0]
        # magic, places and lengths of all three parts
        for at in (0, 4, 8, 0x0C, 0x40, 0x84, 0x88, 0x89, *(wave + o for o in (0, 4, 6, 12, 16, 0x14, 0x18, 0x1C, 0x20, 0x24, 0x28,
                                                                                   0x40, 0x44, 0x48, 0x49, 0x54, 0x5C))):
            bad = bytearray(good)
            bad[at] ^= 0x10
            with self.subTest(at=hex(at)), self.assertRaises((SystemExit, IndexError)):
                banner.read(bytes(bad))

    def test_the_card_of_the_app(self):
        out = self.t / "app.smdh"
        subprocess.run([sys.executable, ROOT / "app/smdh.py", ROOT / "app/icon-48.png", ROOT / "app/icon-24.png", "1.2.3", out], check=True)
        d = out.read_bytes()
        self.assertEqual((len(d), d[:8]), (0x36C0, b"SMDH\0\0\0\0"))
        for i in range(16):
            one = d[8 + 0x200 * i:][:0x200]
            short, long, maker = (one[a:b].decode("utf-16-le").rstrip("\0") for a, b in ((0, 0x80), (0x80, 0x180), (0x180, 0x200)))
            self.assertEqual((short, maker), ("3DS Fliptune", "Fliptune"))
            self.assertEqual(long, "3DS Fliptune Music Player")
        boot.card(d)
        for slot in (0, 7, 15):
            changed = bytearray(d)
            changed[8 + slot * 512 + 128] ^= 1
            with self.assertRaisesRegex(ValueError, "launcher title"):
                boot.card(changed)
        self.assertEqual(struct.unpack_from("<I", d, 0x2018)[0], 0x7FFFFFFF)
        self.assertEqual(struct.unpack_from("<I", d, 0x2028)[0], 0x105)
        for at, side in ((0x2040, 24), (0x24C0, 48)):
            want = Image.open(ROOT / f"app/icon-{side}.png").convert("RGB").load()
            for n in range(side * side):
                x, y = n % 64, n // 64      # the tile, then the point in it by every second bit
                tx, ty = y % (side // 8) * 8, y // (side // 8) * 8
                px = tx + (x & 1) + (x >> 2 & 1) * 2 + (x >> 4 & 1) * 4
                py = ty + (x >> 1 & 1) + (x >> 3 & 1) * 2 + (x >> 5 & 1) * 4
                v = struct.unpack_from("<H", d, at + 2 * n)[0]
                r, g, b = want[px, py]
                self.assertEqual((v >> 11, v >> 5 & 63, v & 31), (r >> 3, g >> 2, b >> 3))


if __name__ == "__main__":
    unittest.main()
