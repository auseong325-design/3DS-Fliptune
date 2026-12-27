# SPDX-License-Identifier: GPL-3.0-only
"""python3 -m unittest discover -s tools/cia      (inside WSL, after tools/cia/get.sh)"""
import os
import struct
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from PIL import Image

import banner
import rsf

ROOT = Path(__file__).resolve().parents[2]
os.environ["PATH"] += os.pathsep + os.pathsep.join(["/opt/devkitpro/devkitARM/bin", os.path.expanduser("~/ctr/tools/bin")])


class Made(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.t = Path(folder.name)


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
    def test_the_banner_is_the_picture_and_no_damage_passes(self):
        out = self.t / "app.bnr"
        subprocess.run(["bannertool", "makebanner", "-i", ROOT / "app/banner.png", "-a", ROOT / "app/banner.wav", "-o", out],
                       check=True, stdout=subprocess.DEVNULL)
        good = out.read_bytes()
        picture, seconds, waves = banner.read(good)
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
            self.assertTrue(long.endswith("1.2.3"))
            self.assertEqual(any("\uac00" <= c <= "\ud7a3" for c in long), i == 7)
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
