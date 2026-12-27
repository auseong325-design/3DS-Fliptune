# SPDX-License-Identifier: MIT
"""Berry Charm. A round plastic key, cotton on metal and loose glass beads."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, struck, touch


def bead(hz, decay=.011):
    return struck(decay*5, [(hz, decay, 1.), (hz*1.86, decay*.56, .48), (hz*3.27, decay*.31, .28)], .00035)


def pair(hz, then, gap=.013):
    return mix((0, .34, touch(.012, 900, 3900, .002)), (.002, 1., bead(hz)), (gap, .54, bead(then)))


def silk(length):
    return rustle(length, 600, 3300, 16, bell(.42, .31), .003)


SOUNDS = dict(
    TAB=(.22, lambda: pair(690, 1210, .009)),
    ROW=(.12, lambda: mix((0, .5, silk(.028)), (.005, 1., bead(1110, .007)))),
    OPEN=(.22, lambda: mix((0, .48, silk(.068)), (.041, 1., pair(840, 1440)))),
    CLOSE=(.20, lambda: mix((0, .42, silk(.052)), (.028, 1., pair(820, 510)))),
    PRESS=(.29, lambda: mix((0, 1., bead(265, .014)), (.006, .38, pair(640, 970)))),
    RELEASE=(.17, lambda: pair(515, 1080, .008)),
    ON=(.21, lambda: pair(770, 1450, .019)),
    OFF=(.20, lambda: pair(1010, 550, .016)),
    PUSH=(.21, lambda: mix((0, .35, silk(.043)), (.021, 1., pair(590, 1270)))),
    UNPUSH=(.19, lambda: mix((0, 1., pair(1020, 665)), (.017, .4, silk(.046)))),
    KEY=(.15, lambda: mix((0, 1., bead(830, .005)), (.002, .45, touch(.016, 1200, 4100, .002)))),
    STAR=(.19, lambda: mix((0, 1., pair(950, 1330)), (.019, .43, bead(2350, .019)))),
    FLIP=(.17, lambda: mix((0, 1., silk(.035)), (.01, .72, bead(480, .008)))),
    STOP=(.22, lambda: mix((0, 1., bead(230, .016)), (.011, .24, bead(630)))),
)

if __name__ == '__main__':
    pack('berry', SOUNDS, hi=6300)
