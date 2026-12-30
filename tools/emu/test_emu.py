import io
from pathlib import Path
from types import SimpleNamespace
import tempfile
import unittest
from unittest.mock import patch
import wave

import numpy as np
from PIL import Image

import checks
import emu
import observe
import soak
from itertools import islice


class Tests(unittest.TestCase):
    def test_remote_requires_the_new_careful_input_layout(self):
        written = []
        rpc = SimpleNamespace(write_memory=lambda p, b: written.append((p, int.from_bytes(b, "little"))))
        with self.assertRaises(ValueError):
            emu.poke(rpc, {"ft_poke": (4096, 20)}, ("remote", "down"))
        self.assertFalse(written)
        emu.poke(rpc, {"ft_poke": (4096, 24)}, ("remote", "down"))
        self.assertEqual(written, [(4116, 2)])

    def test_inputs(self):
        self.assertEqual(emu.action("touch 160 134 for 60ms".split()), (4, {"touch": (160, 134)}))
        self.assertEqual(emu.action("pad 0.8 0 for 1s".split()), (60, {"circle_pad": (123, 0)}))
        self.assertEqual(list(emu.way("10 20 14 20 14 24 for 4f".split())), [(10, 20), (12, 20), (14, 20), (14, 22), (14, 24)])
        for text in ("touch 320 10", "pad nan 0", "press A for -1s", "lid close"):
            with self.assertRaises(ValueError):
                emu.action(text.split())
        emu.expect({"playing": 1}, ["playing"])
        with self.assertRaises(AssertionError):
            emu.expect({"gaps": 1}, ["gaps", "0"])

    def test_wait_for_state(self):
        clock = SimpleNamespace(frame=0)
        clock.ticks = lambda: round(clock.frame * observe.HZ / observe.FPS)
        clock.wait = lambda n: setattr(clock, "frame", clock.frame + n)

        def step(line):
            return emu.perform(None, None, {}, clock, line)

        with patch("emu.look", side_effect=lambda *_: {"shots": min(clock.frame, 2), "seen": clock.frame}):
            step("expect shots 0 within 5s")
            self.assertEqual(clock.frame, 0)
            step("expect shots 2 within 2f")
            self.assertEqual(clock.frame, 2)
            step("expect seen changes within 3f")
            self.assertEqual(clock.frame, 3)
            with self.assertRaisesRegex(TimeoutError, "expected shots 1, got 2"):
                step("expect shots 1 within 3f")
            self.assertEqual(clock.frame, 6)
            with self.assertRaises(ValueError):
                step("expect missing 1 within 5s")
            with self.assertRaises(AssertionError):
                step("expect shots 3")
            self.assertEqual(clock.frame, 6)

    def test_tour_events(self):
        clock = SimpleNamespace(ticks=lambda: 0, wait=lambda n: None)
        with patch("emu.fields", side_effect=[{"ft_away": 1}, {"ft_exposures": 2}, {"ft_lcd+4": 7}]):
            for line in ("expect away 1 within 5s", "expect exposures 2 within 5s", "expect lcd 7 within 5s"):
                emu.perform(None, None, {}, clock, line)
        with patch("emu.look", side_effect=[{"position_ms": n} for n in (17100, 100, 15100, 19100)]):
            for line in ("mark", "expect position_ms start within 5s",
                         "expect position_ms -2000 within 30s", "expect position_ms +2000 within 5s"):
                emu.perform(None, None, {}, clock, line)

    def test_a_wish_cannot_overwrite_an_unread_one(self):
        clock = SimpleNamespace(wait=lambda n: None)
        with patch("emu.poke"), patch("emu.fields", return_value={"ft_wish": 6}):
            with self.assertRaises(TimeoutError):
                emu.perform(None, None, {}, clock, "photograph picture")

    def test_ground(self):
        self.assertEqual(emu.ground(["0", "-1", "0"]), 513 << 10)
        self.assertEqual(emu.ground(["0", "0", "1"]), 511 << 20)
        for value in ("0 0 0", "1 2 3", "nan 0 0", "0 1"):
            with self.assertRaises(ValueError):
                emu.ground(value.split())

    def test_seed(self):
        a = list(islice(soak.gestures(37), 200))
        self.assertEqual(a, list(islice(soak.gestures(37), 200)))
        for line in a:
            if line.startswith("wait"):
                self.assertGreater(emu.duration(line.split()[1]), 0)
            else:
                self.assertGreater(emu.action(line.split())[0], 0)

    def test_exception(self):
        elf = Path("not-there.elf")
        self.assertFalse(soak.crash("unmapped Read16 @ 0x1FF41A00 at PC 0x001FBBCC", elf))
        log = "data abort\nPC: 001FBBCC LR=0x00201300 R0=00000001"
        self.assertIn("LR=", soak.crash(log, elf))
        self.assertEqual(len(soak.REGISTER.findall(log)), 3)

    def test_freeze(self):
        clock = object.__new__(observe.Clock)
        clock.ticks = lambda: 42
        with patch("observe.time.monotonic", side_effect=[10, 17]):
            with self.assertRaises(TimeoutError):
                clock.wait(1)

    def test_memory(self):
        rpc = SimpleNamespace(read_memory=lambda addr, n: addr.to_bytes(n, "little"))
        self.assertEqual(observe.fields(rpc, {"x": (30, 8)}, ["x+4:u32"]), {"x+4": 34})
        with self.assertRaises(ValueError):
            observe.fields(rpc, {"x": (30, 4)}, ["x+4:u32"])

    def test_stereo(self):
        img = Image.new("RGB", (800, 960))
        img.paste("red", (400, 0, 800, 480))
        img.paste("blue", (40, 480, 360, 960))
        rpc = SimpleNamespace(screenshot_raw=lambda scale: (*img.size, img.tobytes()))
        parts = observe.screens(rpc, 100)
        self.assertEqual(parts["top"].getbbox(), None)
        self.assertEqual(parts["right"].getpixel((399, 239)), (255, 0, 0))
        self.assertEqual(parts["bottom"].getbbox(), (0, 0, 320, 240))

    def test_diff(self):
        with tempfile.TemporaryDirectory() as root:
            a, b, out = [Path(root) / k for k in "abo"]
            a.mkdir()
            b.mkdir()
            img = Image.new("RGB", (3, 2))
            img.save(a / "test.png")
            img.putpixel((2, 1), (0, 0, 7))
            img.save(b / "test.png")
            with self.assertRaises(SystemExit) as status:
                checks.compare(SimpleNamespace(desk=a, emu=b, out=out, tolerance=0))
            self.assertEqual(status.exception.code, 1)
            with Image.open(out / "test.png") as diff:
                self.assertEqual(diff.getpixel((2, 1)), (0, 0, 7))

    def test_faults(self):
        pcm = np.random.default_rng(1).integers(-80, 81, 33000, dtype="<i2")
        pcm[500] = 24000
        pcm[5010:5060] = pcm[4960:5010]
        pcm[29970:30030] = 0
        buf = io.BytesIO()
        with wave.open(buf, "wb") as f:
            f.setparams((1, 2, 10000, 0, "NONE", ""))
            f.writeframes(pcm.tobytes())
        buf.seek(0)
        with wave.open(buf) as reader:
            faults = checks.scan(reader)["candidates"]
        for key in ("zero", "repeat", "click"):
            self.assertEqual(faults[key]["count"], 1)
        self.assertEqual(faults["zero"]["examples"], [[29970, 30030]])

    def test_pitch(self):
        # Input spectra only, no device or audio file.
        x = np.tile(np.arange(25), 500)
        y = np.tile(np.arange(20), 625)
        self.assertEqual(checks.pitch_report(x, x, 10000)["over_25_cents"], 0)
        self.assertAlmostEqual(checks.pitch_report(y, x, 10000)["median_cents"], 386.31, places=1)


if __name__ == "__main__":
    unittest.main()
