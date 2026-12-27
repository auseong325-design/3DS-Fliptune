# SPDX-License-Identifier: MIT
"""Makes assets/pinwheel.fts:   python art/pinwheel/sounds.py      (the Python of tools/newtoy.sh; `newtoy.sh pinwheel snd` runs it)
Every recording that is used here stands in NOTICE.md."""
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import RATE, Sounds, band, cut, mix, pitch, plastic, soft

BOOK = '../new/book'                                    # leaves of an old book, beside the numbered recordings
s = Sounds('pinwheel')


def light(x, ms):
    """A vane weighs a twentieth of a leaf: only the rustle is left, and it is over sooner"""
    x = band(x, 850, 7000)
    return x * np.exp(-np.arange(len(x)) / (ms / 1000 * RATE))


leaf = [cut(BOOK, t, 56, 30) for t in (3.560, 3.675, 3.819, 4.334, 4.431, 4.515, 4.709, 4.931)]
# a vane going past the stick
s.add('FLAP', .22, *(light(x, 12) for x in leaf[:6]), ms=34)
# a finger against a vane
slap = [band(cut(BOOK, t, 78, 40), 420, 6500) for t in (11.62, 11.80, 12.03, 12.21, 5.292)]
s.add('FLICK', .55, *(mix((x, 1, 0), (light(leaf[i], 20), .5, 4)) for i, x in enumerate(slap)), ms=78)
# another sheet between the fingers
s.add('PAPER', .5, *(band(cut(BOOK, t, ms, 60), 500, 6500) for t, ms in ((10.10, 148), (10.62, 138), (11.02, 148), (12.30, 146))), ms=150)
# a pin goes into wood; the wheel taps against its bead
tap = [cut(398499, t, 24) for t in (1.21, 1.28, 2.42, 3.50, 4.585)]
s.add('PIN', .4, *(soft(mix((pitch(x, 1.25), .6, 0), (plastic(k * 1.5, 26), .8, .4)), 5200) for x, k in zip(tap, (1, 1.07, .94, 1.12, .9))), ms=30)
s.save()
