# SPDX-License-Identifier: MIT
"""Bit Arcade. Key travel, token slot, detents, and short filtered square pulses."""
import sys
from pathlib import Path
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import RATE, mix, pack, struck, touch


def switch(f, ms, pulse=.35):
    t = np.arange(int(ms * RATE / 1000)) / RATE
    # Finite odd harmonics keep the pulse soft and below Nyquist.
    wave = sum(np.sin(t * 2 * np.pi * f * n) / n for n in (1, 3, 5, 7))
    wave *= (1 - np.exp(-t / .001)) * np.exp(-t * 3800 / ms)
    body = struck(ms / 1000, [(f*.63, .006, 1), (f*1.71, .004, .36)], .0008)
    return mix((0, .17, touch(.012, 850, 3800, .002)), (0, .74, body), (.002, pulse, wave))


def token(drop):
    ring = struck(.075, [(1160, .014, 1), (2080, .009, .4), (3420, .006, .33)])
    return mix((.024 if drop else 0, .6, ring), (0 if drop else .028, 1., switch(472, 46)))


SOUNDS = dict(
    TAB=(.24, lambda: switch(524, 48)),
    ROW=(.12, lambda: switch(386, 32, .2)),
    OPEN=(.23, lambda: mix((0, .7, switch(410, 60)), (.029, .8, switch(583, 64)))),
    CLOSE=(.21, lambda: mix((0, .6, switch(520, 49)), (.026, 1., switch(355, 47)))),
    PRESS=(.29, lambda: switch(306, 76, .49)),
    RELEASE=(.16, lambda: switch(615, 39, .27)),
    ON=(.23, lambda: switch(728, 67, .6)),
    OFF=(.22, lambda: switch(365, 58, .5)),
    PUSH=(.24, lambda: token(True)),
    UNPUSH=(.21, lambda: token(False)),
    KEY=(.16, lambda: switch(676, 21, .21)),
    STAR=(.23, lambda: mix((0, .8, token(True)), (.028, .56, switch(915, 72, .7)))),
    FLIP=(.17, lambda: mix((0, .4, touch(.036, 520, 3300, .011)), (.012, 1., switch(344, 41, .17)))),
    STOP=(.2, lambda: switch(220, 85, .51)),
)

if __name__ == '__main__':
    pack('arcade', SOUNDS, hi=5400)
