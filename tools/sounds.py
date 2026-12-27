# SPDX-License-Identifier: MIT
"""Packs of short sounds: assets/<group>.fts and their names in art/<group>_snd.rs of the view or of the table.

    import sounds
    s = sounds.Pack('lagoon')
    s.add('PRESS', samples, 32728)          # mono, floats, full scale is 1.0
    s.save()

A sound is `0x100 * group + number`, the group being its number in GROUPS (art/mod.rs).
File, least significant byte first: `FTS1`, u16 count, u16 0, then 12 bytes each: u32 rate, u32 samples, u32 offset in the
file; then the samples, 16 bits, one channel. Also written to shots/<group>-<name>.wav to listen to and to look at.

    python tools/sounds.py level        all packs as `level` wants them, without making their sounds again

No sound stands out: what a touch says is equally loud in all themes, and so are the takes of one thing (KNOCK0, KNOCK1, ...).
"""
import re, struct, sys, wave
from pathlib import Path
import numpy as np
from pack import home, licence

ROOT = Path(__file__).resolve().parent.parent
LIMIT = 200_000
# How loud each touch of a theme is, in dB as `loudness` measures it: the middle of the 25 themes
TOUCH = dict(TAB=-26.5, ROW=-32.5, OPEN=-26.5, CLOSE=-28.5, PRESS=-27, RELEASE=-30.5, ON=-24.5, OFF=-27.5, PUSH=-25.5, UNPUSH=-27.5,
             KEY=-31, STAR=-24, FLIP=-30.5, STOP=-32)
# Notes of a scale or a dial: a low one sounds softer than a high one, as it should
NOTES = {'COMB', 'TEETH', 'DTMF'}
ROOM = 2.0


def loudness(x, rate):
    """The loudest 50 ms, weighted as the ear does (A), in dB below full scale"""
    x, pad = np.asarray(x, np.float64), np.zeros(int(rate * 0.1))
    x = np.r_[pad, x, pad]
    f = np.maximum(np.fft.rfftfreq(n := 1 << len(x).bit_length(), 1 / rate), 1e-3) ** 2
    a = 1.2589 * 12194**2 * f * f / ((f + 20.6**2) * np.sqrt((f + 107.7**2) * (f + 737.9**2)) * (f + 12194**2))
    power = np.cumsum(np.r_[0, np.fft.irfft(np.fft.rfft(x, n) * a, n)[: len(x)] ** 2])
    w = int(rate * 0.05)
    return 10 * np.log10((power[w:] - power[:-w]).max() / w + 1e-12)


def level(sounds):
    """Brings what is more than ROOM away from the others of its kind back to that distance"""
    theme = {'PUSH', 'UNPUSH'} <= {n for n, _, _ in sounds}
    loud, kinds, out = [loudness(x / 32768, r) for _, r, x in sounds], {}, []
    for (n, _, _), l in zip(sounds, loud):
        kinds.setdefault(re.sub(r'\d+$', '', n), []).append(l)
    for (n, rate, x), l in zip(sounds, loud):
        kind = re.sub(r'\d+$', '', n)
        if theme and n in TOUCH:
            middle = TOUCH[n]
        elif len(kinds[kind]) > 2 and kind not in NOTES:
            middle = float(np.median(kinds[kind]))
        else:
            middle = l
        by = float(np.clip(l, middle - ROOM, middle + ROOM)) - l
        # 0.1 dB is what rounding makes of it
        if abs(by) > 0.1:
            peak = np.abs(x).max() / 32767
            gain = min(10 ** (by / 20), max(1.0, 0.97 / peak))
            print(f'{n}: {20 * np.log10(gain):+.1f} dB')
            x = np.round(x * gain).astype('<i2')
        out.append((n, rate, x))
    return out


class Pack:
    def __init__(self, group):
        self.group, (self.home, self.number), self.list = group, home(group), []

    def add(self, name, samples, rate=32728):
        x = np.asarray(samples, np.float64).ravel()
        if not len(x) or not np.isfinite(x).all():
            sys.exit(f'{name}: empty or not a number')
        if np.abs(x).max() > 1.0:
            sys.exit(f'{name}: louder than full scale ({np.abs(x).max():.2f})')
        if abs(x[-1]) > 0.004 or abs(x[0]) > 0.02:
            sys.exit(f'{name}: begins or ends with a click ({x[0]:.3f}, {x[-1]:.3f}); fade it')
        if abs(x.mean()) > 0.01:
            sys.exit(f'{name}: not centred ({x.mean():.3f})')
        self.list.append((name, rate, np.round(x * 32767).astype('<i2')))

    def save(self):
        self.list = level(self.list)
        at = 8 + 12 * len(self.list)
        head, body = struct.pack('<4sHH', b'FTS1', len(self.list), 0), b''
        for _, rate, x in self.list:
            head += struct.pack('<III', rate, len(x), at + len(body))
            body += x.tobytes()
        out = ROOT / 'assets' / f'{self.group}.fts'
        out.parent.mkdir(exist_ok=True)
        out.write_bytes(head + body)
        rs = f'// SPDX-License-Identifier: {licence(self.home)}\n//! Written by `tools/sounds.py`.\n\n'
        rs += ''.join(f'pub const {n}: u16 = 0x{0x100 * self.number + i:03X};\n' for i, (n, _, _) in enumerate(self.list))
        (self.home / f'{self.group}_snd.rs').write_text(rs, encoding='utf-8', newline='\n')
        shots = ROOT / 'shots'
        shots.mkdir(exist_ok=True)
        for n, rate, x in self.list:
            with wave.open(str(shots / f'{self.group}-{n.lower()}.wav'), 'wb') as w:
                w.setnchannels(1), w.setsampwidth(2), w.setframerate(rate)
                w.writeframes(x.tobytes())
            r = np.sqrt((x / 32768.0) ** 2).mean()
            print(f'{self.group:9} {n:14} {len(x) / rate * 1000:6.0f} ms  peak {np.abs(x).max() / 32768:.2f}  mean {r:.3f}')
        print(f'{out.name}: {len(head) + len(body)} bytes')
        if len(head) + len(body) > LIMIT:
            print(f'  more than {LIMIT}: shorten something or use 16364 Hz')


def relevel():
    for path in sorted((ROOT / 'assets').glob('*.fts')):
        d, names = path.read_bytes(), (home(path.stem)[0] / f'{path.stem}_snd.rs').read_text(encoding='utf-8')
        names = re.findall(r'pub const (\w+): u16', names)
        was = []
        for i, n in enumerate(names):
            rate, count, at = struct.unpack_from('<III', d, 8 + 12 * i)
            was.append((n, rate, np.frombuffer(d, '<i2', count, at)))
        print(path.stem)
        now = level(was)
        path.write_bytes(d[: 8 + 12 * len(was)] + b''.join(x.tobytes() for _, _, x in now))


if __name__ == '__main__':
    if sys.argv[1:] != ['level']:
        sys.exit(__doc__)
    relevel()
