# SPDX-License-Identifier: MIT
"""A spring under a wet key, a drop detaching and the short tail of the glass."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, slide, struck, touch


def drop(f, end, length, stop=250, ring=0.12):
    return mix((0, .32, touch(.009, 700, 3200, .0015)),
               (0, .66, struck(.031, [(stop, .006, 1.), (stop*2.34, .003, .26)], .0006)),
               (.003, .68, slide(length, f, end, length*.22, .002)),
               (.006, ring, struck(length, [(2043, length*.18, 1.), (3761, length*.12, .4)], .0009)))


def fizz(f, end, length, middle):
    return mix((0, .26, rustle(length, 1250, 5500, 20, bell(middle, .25), .0022)),
               (middle*length*.55, 1., drop(f, end, length*.62, 390)))


SOUNDS = dict(
    TAB=(.21, lambda: drop(505, 910, .053, 410)),
    ROW=(.13, lambda: drop(635, 1010, .026, 325, .04)),
    OPEN=(.23, lambda: fizz(433, 1135, .094, .51)),
    CLOSE=(.19, lambda: fizz(850, 444, .079, .31)),
    PRESS=(.26, lambda: drop(286, 528, .051, 182, .06)),
    RELEASE=(.16, lambda: drop(563, 1028, .043, 380)),
    ON=(.22, lambda: drop(482, 1140, .065, 344)),
    OFF=(.20, lambda: drop(722, 374, .059, 287)),
    PUSH=(.20, lambda: fizz(465, 768, .075, .6)),
    UNPUSH=(.18, lambda: fizz(690, 413, .065, .27)),
    KEY=(.13, lambda: mix((0, .45, touch(.012, 800, 4100, .0012)),
                          (.001, 1., slide(.021, 582, 851, .004, .0008)))),
    STAR=(.21, lambda: drop(600, 1527, .104, 413, .33)),
    FLIP=(.15, lambda: fizz(314, 574, .061, .29)),
    STOP=(.22, lambda: drop(286, 170, .068, 164, .04)),
)

if __name__ == '__main__':
    pack('soda', SOUNDS)
