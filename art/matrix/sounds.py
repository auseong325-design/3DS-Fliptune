# SPDX-License-Identifier: MIT
"""Matrix MD. Dome switch, piezo feedback and the stop on the spring shutter."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, struck, touch


def dome(hz, length=.038):
    return struck(length, [(hz, .006, 1), (hz*2.75, .003, .48), (hz*5.2, .002, .24)], .0005)


def piezo(hz, length):
    return struck(length, [(hz, length*.22, 1), (hz*2, length*.12, .10), (hz*3, length*.13, .06)], .001)


def chirp(hz, length, key):
    return mix((0, .45, dome(key, min(length, .029))), (.002, 1., piezo(hz, length-.002)))


def change(start, end):
    return mix((0, .6, dome(440)), (.003, .64, piezo(start, .036)), (.021, 1., piezo(end, .049)))


def slide(f, end, delay):
    return mix((0, .38, rustle(delay+.009, 700, 3800, 14, bell(.4, .32))),
               (delay, .7, dome(f)), (delay+.003, 1., piezo(end, .045)))


SOUNDS = dict(
    TAB=(.20, lambda: chirp(1360, .047, 470)),
    ROW=(.12, lambda: chirp(1150, .028, 385)),
    OPEN=(.21, lambda: slide(490, 1570, .054)),
    CLOSE=(.19, lambda: slide(290, 1060, .034)),
    PRESS=(.24, lambda: mix((0, .40, touch(.012, 1300, 4200, .002)), (.004, 1., dome(247)),
                            (.009, .68, piezo(925, .053)))),
    RELEASE=(.14, lambda: mix((0, 1., dome(520)), (.006, .3, dome(920, .023)))),
    ON=(.18, lambda: change(1100, 1480)),
    OFF=(.17, lambda: change(1320, 880)),
    PUSH=(.21, lambda: slide(630, 1320, .029)),
    UNPUSH=(.17, lambda: slide(460, 970, .023)),
    KEY=(.11, lambda: chirp(1620, .025, 610)),
    STAR=(.19, lambda: change(1470, 1860)),
    FLIP=(.15, lambda: mix((0, .7, dome(320)), (.005, .39, rustle(.033, 1100, 4000, 7, bell(.5, .31))))),
    STOP=(.21, lambda: chirp(665, .088, 270)),
)

if __name__ == '__main__':
    pack('matrix', SOUNDS)
