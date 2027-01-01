# SPDX-License-Identifier: GPL-3.0-only
import math
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import unittest
import wave

import banner
import r4check as rc

APP = Path(__file__).resolve().parents[2]/'app'
os.environ['PATH'] += os.pathsep+os.path.expanduser('~/ctr/tools/bin')


class Transport(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)/'home.bnr'
            subprocess.run(['bannertool', 'makebanner', '-ci', APP/'r4.cgfx', '-a', APP/'r4.wav', '-o', path],
                           check=True, stdout=subprocess.DEVNULL)
            cls.banner = path.read_bytes()
        cls.data, _ = banner.unpack(cls.banner, 0x88)
        cls.lists = {k: list(banner.entries(cls.data, banner.ref(cls.data, 32+8*k))) for k in range(15)
                     if banner.u(cls.data, 28+8*k)}
        cls.cmdl = cls.lists[0][0][1]
        cls.anim = cls.lists[9][0][1]

    def test_contacts_and_pcm(self):
        self.assertEqual(self.data, (APP/'r4.cgfx').read_bytes())
        picture, seconds, samples = banner.installed(self.banner)
        self.assertEqual(picture.size, (256, 256))
        with wave.open(str(APP/'r4.wav'), 'rb') as src:
            self.assertEqual(src.getparams()[:4], (2, 2, 32728, 72000))
            self.assertEqual(seconds, 72000/32728)
            self.assertEqual(src.readframes(72000), b''.join(struct.pack('<hh', *v) for v in zip(*samples)))
        self.assertTrue(all(max(map(abs, ch)) < 26000 and not any(ch[:128]+ch[-128:]) for ch in samples))
        peaks = []
        for tick in rc.CONTACTS:
            target = round(tick*32728/60)
            i = max(range(target-1300, target+1300), key=lambda n: max(abs(ch[n]) for ch in samples))
            self.assertLess(abs(i-target), .003*32728)
            peaks.append(max(abs(ch[i]) for ch in samples))
        self.assertEqual(peaks[-1], max(peaks))

    def test_motion_and_winding(self):
        parts, tracks, _ = rc.parse(self.data, self.lists, banner.u(self.data, 24)+20)
        for xyz, normals, _, faces in parts.values():
            for a, b, c in faces:
                x, y, z = (j-i for i, j in zip(xyz[a], xyz[b]))
                u, v, w = (j-i for i, j in zip(xyz[a], xyz[c]))
                self.assertGreater(sum(i*j for i, j in zip((y*w-z*v, z*u-x*w, x*v-y*u), normals[a])), 1e-7)
        self.assertTrue(all(math.isfinite(v) for axes in tracks.values() for curve in axes for _, v in curve))

    def test_late_shutter(self):
        broken = bytearray(self.data)
        bank = dict(banner.entries(broken, banner.ref(broken, self.anim+28)))['Bank3']
        segment = banner.ref(broken, banner.ref(broken, bank+32)+20)
        struct.pack_into('<f', broken, segment+20+8*15+4, 2.8)
        with self.assertRaisesRegex(SystemExit, 'R4 flap'):
            banner.model(broken)

    def test_forbidden_step_and_repeat(self):
        for delta in (0, 1):
            broken = bytearray(self.data)
            if delta:
                struct.pack_into('<I', broken, self.anim+16, 1)
            else:
                label = dict(banner.entries(broken, banner.ref(broken, self.anim+28)))['Label']
                segment = banner.ref(broken, banner.ref(broken, label+40)+20)
                struct.pack_into('<I', broken, segment+8, 192)
            with self.assertRaisesRegex(SystemExit, 'R4 (linear timing|clock)'):
                banner.model(broken)

    def test_wrong_binding(self):
        broken = bytearray(self.data)
        shape = banner.ref(broken, banner.ref(broken, self.cmdl+200))
        group = banner.ref(broken, banner.ref(broken, shape+48))
        struct.pack_into('<I', broken, banner.ref(broken, group+4), 8)
        with self.assertRaisesRegex(SystemExit, 'R4 rigid binding'):
            banner.model(broken)

    def test_changed_sound(self):
        broken = bytearray(self.banner)
        broken[-72000] ^= 8
        with self.assertRaisesRegex(SystemExit, 'R4 selection'):
            banner.installed(broken)
