"""Reuse only local, synthetic decoder diagnostics. Never read the real-song corpus."""
import os
from pathlib import Path
import struct
import sys

root = Path(__file__).resolve().parents[5] / "release-054/src/player/tests/formats"
sys.path.insert(0, str(root))
out = Path(os.environ["FORMAT_WORK"])
out.mkdir(exist_ok=True, parents=True)

# With SONGS=folder the plain files as well, to be played by the whole player.
songs = os.environ.get("SONGS")

def save(name, kind, data, rate=32728, beside={}, ending=None):
    if songs:
        ending = ending or {1: "xm", 2: "mid", 4: "vgm", 5: "sid"}.get(kind, name.rstrip("0123456789"))
        (Path(songs) / f"{name}.{ending}").write_bytes(data)
        for other, bytes in beside.items():
            (Path(songs) / other.replace("*0", name)).write_bytes(bytes)
    head = struct.pack("<5I", kind, len(data), rate, 0, len(beside))
    more = b"".join(k.encode().ljust(32, b"\0") + struct.pack("<I", len(v)) + v for k, v in beside.items())
    (out / name).write_bytes(head + data + more)

import test_xmp as x
for n in (1, 32):
    sample = x.Sample(x.sine(), loop=(0, 2048))
    t = x.song({(0, i): (60, 1, 16, 0, 0) for i in range(n)}, channels=max(4, n))
    save("xmp%d" % n, 1, x.xm(t, [sample]))

import test_midi as m
for n in (1, 16):
    events = [(0, m.on(60, channel=i)) for i in range(n)]
    events += [(480, m.off(60, channel=i)) for i in range(n)]
    path = m.smf("diagnostic", m.track(events))
    save("midi%d" % n, 2, path.read_bytes())
    path.unlink()

events = []
for bar in range(24):
    chord = [(0, m.on(48 + [0, 5, 7, 3][bar % 4] + k, channel=c)) for c, k in enumerate((0, 12, 16, 19))]
    chord += [(0, m.on([36, 38, 42, 46][bar % 4], channel=9))]
    events += chord + [(960 * (i == 0), m.off(48 + [0, 5, 7, 3][bar % 4] + k, channel=c)) for i, (c, k) in enumerate(((0, 0), (1, 12), (2, 16), (3, 19)))]
path = m.smf("diagnostic", m.track(events))
save("midisong", 2, path.read_bytes())
path.unlink()

import test_gme as g
save("nsf", 3, g.nsf([g.song(90, (0, g.apu(440)))]))
save("gbs", 3, g.gbs([g.song(90, (0, g.dmg(440)))]))
for n in (1, 8):
    writes = g.dsp_setup(echo=1)
    for i in range(n):
        writes += g.dsp_note(440, voice=i)
    save("spc%d" % n, 3, g.spc([(0, a, v) for a, v in writes], g.waves(), length="3", fade="0"), 32000)

import gzip
import test_vgm as v
save("vgm", 4, v.song_sn().bytes())
save("vgmloop", 4, v.looped().bytes())
save("vgmdac", 4, v.song_dac(True).bytes())
save("vgz", 4, gzip.compress(v.song_opn2().bytes(), mtime=0), ending="vgz")
save("gym", 4, v.gym_body(), ending="gym")

import hashlib
import test_sid as s
band = {Path(k).stem: v for k, v in s.mixed().items()}
save("sid", 5, s.psid([s.band(400)], flags=4 | s.NEW))
save("sidold", 5, s.psid([s.band(400)], flags=4 | s.OLD))
save("sidthree", 5, band["band-three"])
# The program sets up its own interrupt.
raster = [":start", 0x78, *s.vector(0x314, "irq"), *s.poke(0xdc0d, 0x7f), *s.poke(0xd01a, 1), *s.poke(0xd012, 100), *s.poke(0xd011, 0x1b),
          0xa9, 0, 0x20, "init", 0x58, 0x60, ":irq", 0xee, 0x19, 0xd0, 0x20, "play", 0x4c, 0x81, 0xea]
save("sidrsid", 5, s.rsid([s.band(400)], *raster))
# Two songs, and how long they are in the list of the collection
two = s.psid([s.band(900, seed=k) for k in (5, 6)])
save("sidtimes", 5, two, beside={"Songlengths.md5": b"[Database]\r\n; /none.sid\r\n%s=0:09\r\n; /two.sid\r\n%s=0:04.250 1:00\r\n" % (b"0" * 32, hashlib.md5(two).hexdigest().encode())})

import numpy as np
import test_sdat as n
save("sdat", 7, n.dense(), ending="sdat")
items = [n.FAST, n.program(1), n.note(60, 100, 50), n.note(67, 80, 50), n.cmd(0xff)]
save("sseq", 7, n.sseq(items), beside={"song.sbnk": n.sbnk([None, (1, n.params())]), "song.swar": n.swar([n.DC])}, ending="sseq")
# Without a bank of its own: found by its contents in the first archive of the folder
save("sseqloose", 7, n.sseq(items), ending="sseq", beside={
    "*0.sdat": n.sdat([(n.sseq(items), 0, 127, 64, 0)], [(n.sbnk([None, (1, n.params())]), [0])], [n.swar([n.DC])])})
pcm = np.random.default_rng(3).integers(-9000, 9000, 40000)
items = [n.s16(0xe1, 200), "a", *[n.note(50 + 5 * i, 100, 24) for i in range(6)], n.To(0x94, "a")]
other = (n.sseq([n.note(10), n.cmd(0xff)]), 0, 127, 64, 0)
archive = n.sdat([other, None, (n.sseq(items), 0, 127, 64, 0)], [(n.sbnk([(1, n.params(1, 1, adsr=(127, 100, 90, 110)))]), [0, 1])],
                 [n.swar([n.DC]), n.swar([n.DC, n.wave(1, pcm, 900, 100)])], names=["One", "", "Three"])
save("ncsf", 7, n.psf(0x25, b"", struct.pack("<I", 2), "title=Three\nartist=Some One\ngame=Game\n_lib=set.ncsflib\nutf8=1\n"),
     beside={"set.ncsflib": n.psf(0x25, archive)}, ending="minincsf")
card = bytes(8192) + archive
save("2sf", 7, n.psf(0x24, struct.pack("<IIH", 0x1234, 2, 2), b"", "_lib=set.2sflib\ntitle=Three\nlength=0:05.5\nfade=2\n"),
     beside={"set.2sflib": n.psf(0x24, struct.pack("<II", 0, len(card)) + card)}, ending="mini2sf")
if songs:
    (Path(songs) / "several.sdat").write_bytes(archive)

import test_gsf as a
waves, notes = a.scale()
def take(path):
    data = Path(path).read_bytes()
    Path(path).unlink()
    return data
# The usual driver, replaced by the mixer here and once more as it is, with the program in a library
usual, plain = map(take, a.song("diagnostic.gsf", waves, notes, "length=4\nfade=1\ntitle=Scale", reverb=60, trial=(1,)))
head, body = usual.split(b"[TAG]")
save("gsf", 8, a.psf(0x22, None, "_lib=set.gsflib\n" + body.decode()), beside={"set.gsflib": head}, ending="minigsf")
save("gsfplain", 8, plain, ending="gsf")
tones = a.START + a.PSG_ON + """
    mov r0, #0
    strh r0, [r12, #0x60]
    ldr r0, =0xf080
    strh r0, [r12, #0x62]
    ldr r0, =0x8500
    strh r0, [r12, #0x64]
1:  b 1b
"""
save("gsftone", 8, a.psf(0x22, struct.pack("<II", 0x08000000, 0x08000000) + struct.pack("<I", len(a.assemble(tones))) + a.assemble(tones), "length=3"), ending="gsf")

import test_psf as p
head, body = take(p.driver_song("diagnostic.psf", "length=6\nfade=1\ntitle=Room")).split(b"[TAG]")
save("psf", 9, p.psf(None, "_lib=set.psflib\n" + body.decode()), 44100, beside={"set.psflib": head}, ending="minipsf")
save("psfcrowded", 9, take(p.crowded_song()), 44100, ending="psf")

# Programs that try to hang or to leave their memory, for damage.sh
if os.environ.get("HOSTILE"):
    out = Path(os.environ["HOSTILE"])
    out.mkdir(exist_ok=True, parents=True)
    for name, source in a.HOSTILE.items():
        save("gsf " + name, 8, take(a.gsf("hostile.gsf", a.assemble(a.START + source + "\n    .ltorg\n"), "length=2\nfade=0")))
    for name, source in p.HOSTILE.items():
        save("psf " + name, 9, take(p.song("hostile.psf", source, "length=2\nfade=0")), 44100)
    random = np.random.default_rng(7)
    for k in range(12):
        spoilt = bytearray(a.assemble(a.START)) + random.integers(0, 256, 30000, "u1").tobytes()
        save(f"gsf {k}", 8, a.psf(0x22, struct.pack("<III", 0x08000000, 0x08000000, len(spoilt)) + spoilt, "length=2"))
        spoilt = bytearray(p.zlib.decompress(head[16:]))
        for at in random.integers(2048, 2948, 1 + 5 * (k % 3)):
            spoilt[at] = random.integers(256)
        save(f"psf {k}", 9, p.psf(bytes(spoilt), "length=2"), 44100)
