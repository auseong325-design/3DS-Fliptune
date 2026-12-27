# SPDX-License-Identifier: MIT
"""The music of the opening: assets/face.fts, and app/banner.wav for the HOME menu.

The same music as in DSi and DS Fliptune. A warm A major chord for all the lines: it seeps in with the first of them, never
breaks off and opens up slowly, fullest while the colours come. When the picture is complete two bells of the same chord ring,
and all of it dies away. The notes and both instruments were made for this program.
"""
import sys, wave
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools'))
import sounds  # noqa: E402

RATE = 32728
SECOND = 59.8261                    # times are counted in pictures of the DSi, as in the family's script
GRACE, BELL, END = 42, 47, 154      # the two bells; the DSi has room until 106, here they ring out
COUNT = round(END / SECOND * RATE)
T = np.arange(COUNT) / RATE * SECOND
TOP = 14800                         # Hz, nothing above
PEAK = .5


def note(semitones):
    return 110 * 2 ** (semitones / 12)


def smooth(x, seconds):
    w = np.hanning(int(RATE * seconds) | 1)
    return np.convolve(np.pad(x, len(w) // 2, 'edge'), w / w.sum(), 'valid')


def ramp(*points):
    """Through (time, value): straight in time, equal steps in pitch."""
    at, value = zip(*points)
    return np.exp(np.interp(T, at, np.log(value)))


def voice(hz, k, shape, start=0.):
    h = k * hz
    return shape * np.clip((TOP - h) / 1600, 0, 1) * np.sin(2 * np.pi * h * T / SECOND + start)


def strings(hz, mouth, start):
    """Three soft strings, five cents apart, with little above the mouth."""
    out = 0
    for j, (cents, level) in enumerate(((0, 1.), (5, .6), (-5, .6))):
        f = hz * 2 ** (cents / 1200)
        for k in range(1, 15):
            out = out + level * voice(f, k, 1 / k ** 1.15 / (1 + (k * f / mouth) ** 4), 2.4 * k * k + 1.7 * j + start)
    return out


def chord():
    mouth = ramp((0, 700), (12, 1100), (36, 2500), (BELL, 1500), (75, 700), (106, 500))
    out = sum(level * strings(note(n), mouth, .9 * i) for i, (n, level) in enumerate(((12, .8), (19, .7), (24, 1.), (28, .55))))
    out /= np.sqrt(smooth(out ** 2, .05))       # the strings beat against each other; the only swell is the next line, in dB
    at, loud = zip((0, -9), (12, -5), (22, -3.5), (35, 0), (44, -4), (52, -10), (75, -20), (110, -36), (END, -60))
    return out * 10 ** (smooth(np.interp(T, at, loud), .1) / 20) * np.sin(np.clip(T / 4, 0, 1) * np.pi / 2) ** 2


def struck(at, attack, fall):
    """The loudness of a bell: a short rise, then it dies away. Both in seconds."""
    x = (T - at) / SECOND
    return np.where(x < 0, 0, np.sin(np.clip(x / attack, 0, 1) * np.pi / 2) ** 2 * np.exp(-np.maximum(x, 0) / fall))


def bell(at, hz, fall):
    """A pulse a quarter wide behind a mouth that closes, a second one a hair sharper, and the plain tone."""
    mouth = ramp((at, 6000), (at + 6, 3600), (at + 30, 2200))
    out = .5 * voice(hz, 1, struck(at, .003, fall))
    for f, level in ((hz, 1.), (hz * 1.0012, .3)):
        for k in range(1, int(TOP / f) + 1):
            h = k * f
            shape = 1 / (1 + (h / mouth) ** 4) + .9 * np.exp(-(np.log2(h / mouth) / .4) ** 2)
            out = out + voice(f, k, level * np.sin(np.pi * k / 4) / k * shape * struck(at, .002, fall))
    return out


def music():
    bells = .62 * bell(GRACE, note(40), .26) + bell(BELL, note(48), .32)        # C#, A; the first rings on below the second
    x = sum(level * part / abs(part).max() for level, part in ((1., bells), (.6, chord())))
    x *= np.cos(np.clip((T - END + 22) / 22, 0, 1) * np.pi / 2) ** 2
    x[0] = 0
    return x * PEAK / abs(x).max()


if __name__ == '__main__':
    x = music()
    pack = sounds.Pack('face')
    pack.add('MUSIC', x, RATE)
    pack.save()
    with wave.open(str(ROOT / 'app/banner.wav'), 'wb') as out:
        # Two channels, as every banner has that is known to work. Both speakers together are 3 dB louder than one, which is taken
        # back here: -19 LUFS, between the banners of other tools (-16 to -23). Whole lines of 32 bytes a channel: bannertool lays
        # the channels one behind the other without a gap, and the console reads them in such lines.
        x = np.append(x, np.zeros(-len(x) % 16))
        out.setparams((2, 2, RATE, 0, 'NONE', ''))
        out.writeframes(np.repeat(np.round(x * 32767 * 10 ** (-3 / 20)).astype('<i2'), 2).tobytes())
