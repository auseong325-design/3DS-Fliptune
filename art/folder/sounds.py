# SPDX-License-Identifier: MIT
"""Folder Sky: the twin resonances of a steel dome and the shell around it."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, struck, touch


def dome(f, length=.046, weight=.5):
    return mix((0, .25, touch(.013, 1000, 4500, .0028)),
               (.002, 1, struck(length, [(f, .009, 1), (2.23*f, .005, .38), (3.45*f, .003, .23)])),
               (.006, weight, struck(length*.85, [(f*1.47, .009, 1), (f*1.98, .005, .4)])))


def latch(f, lift):
    return mix((0, .45, dome(f, .032)), (.014, .9, dome(f*lift, .059)),
               (.003, .22, rustle(.026, 700, 2500, 12, bell(.45, .26))))


def page(f):
    return mix((0, .36, rustle(.044, 1200, 3800, 15, bell(.42, .17), .0025)),
               (.018, 1, dome(f, .033)))


SOUNDS = dict(
    TAB=(.21, lambda: dome(730, .034)),
    ROW=(.13, lambda: dome(610, .026, .28)),
    OPEN=(.21, lambda: latch(482, 1.43)),
    CLOSE=(.21, lambda: latch(570, .72)),
    PRESS=(.30, lambda: mix((0, 1, dome(325, .056)), (.006, .48, struck(.055, [(178, .011, 1)])))),
    RELEASE=(.17, lambda: dome(624, .038)),
    ON=(.22, lambda: latch(559, 1.32)),
    OFF=(.20, lambda: latch(595, .71)),
    PUSH=(.20, lambda: page(720)),
    UNPUSH=(.19, lambda: page(438)),
    KEY=(.16, lambda: dome(846, .021, .32)),
    STAR=(.20, lambda: mix((0, .7, dome(810)), (.012, 1, struck(.094, [(1260, .022, 1), (1905, .015, .38)])))),
    FLIP=(.16, lambda: page(346)),
    STOP=(.18, lambda: mix((0, .34, touch(.028, 500, 2400, .004)),
                            (.004, 1, struck(.074, [(194, .013, 1), (466, .009, .42)], .0018)))),
)


if __name__ == '__main__':
    pack('folder', SOUNDS, hi=6100)
