# SPDX-License-Identifier: MIT
"""Amp 98. Close plastic contacts as heard through an early 8-bit sound card."""
import sys
from pathlib import Path
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, struck, touch


def contact(hz, duration=.032, grit=.25):
    # Palm on the cap, then a short spring impulse. Sample and hold before filtering.
    body = struck(duration, [(hz, duration*.19, 1.), (hz*2.43, .003, .45), (3245, .0018, .23)], .00035)
    tap = mix((0, grit, touch(.01, 920, 5300, .002)), (.002, 1., body))
    return np.repeat(np.rint(96*tap[::3]), 3)/96


def latch(a, b):
    return mix((0, .36, contact(a)), (.011, 1., contact(b, .037)))


SOUNDS = dict(
    TAB=(.23, lambda: contact(625, .034)),
    ROW=(.12, lambda: contact(864, .023, .48)),
    OPEN=(.21, lambda: latch(490, 815)),
    CLOSE=(.22, lambda: latch(810, 402)),
    PRESS=(.30, lambda: contact(259, .054, .37)),
    RELEASE=(.18, lambda: contact(585, .028, .42)),
    ON=(.21, lambda: latch(605, 961)),
    OFF=(.20, lambda: latch(784, 496)),
    PUSH=(.23, lambda: latch(359, 590)),
    UNPUSH=(.20, lambda: latch(690, 375)),
    KEY=(.16, lambda: contact(1054, .019, .34)),
    STAR=(.21, lambda: latch(756, 1220)),
    FLIP=(.16, lambda: mix((0, .56, rustle(.042, 680, 3200, 7, bell(.4, .3))), (.012, 1., contact(356)))),
    STOP=(.21, lambda: contact(167, .072, .14)),
)

if __name__ == '__main__':
    pack('amp', SOUNDS, hi=6900)
