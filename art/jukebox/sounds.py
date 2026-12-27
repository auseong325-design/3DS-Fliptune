# SPDX-License-Identifier: MIT
"""Diner 45. A selector, return springs and coins falling through a chute."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, slide, struck, touch


def latch(f, duration=.035):
    return struck(duration, [(f, .006, 1), (f*1.93, .004, .52), (f*4.45, .003, .19)], .00045)


def nickel(f):
    return struck(.074, [(f, .013, .68), (f*1.57, .017, 1), (f*2.69, .009, .36)], .0004)


def spring(f):
    return mix((0, .22, slide(.037, f, f*1.28, .009)), (.009, 1, latch(f*1.4)))


def rail(f):
    # The rack drags on the felt on the way out, hits the stop going in.
    opening = f > 400
    return mix((0, .46, rustle(.052, 510, 3070, 19, bell(.46 if opening else .24, .31))),
               (.037 if opening else .022, 1, latch(f)),
               (.040 if opening else .025, .18, nickel(1210 if opening else 850)))


SOUNDS = dict(
    TAB=(.21, lambda: mix((0, 1, latch(475)), (.011, .49, spring(505)))),
    ROW=(.14, lambda: mix((0, 1, latch(566, .024)), (.003, .42, touch(.023, 960, 3520, .003)))),
    OPEN=(.21, lambda: rail(565)),
    CLOSE=(.22, lambda: rail(305)),
    PRESS=(.29, lambda: mix((0, .3, touch(.016, 930, 3200, .003)), (.005, 1, latch(263)), (.011, .32, latch(640)))),
    RELEASE=(.18, lambda: spring(463)),
    ON=(.22, lambda: mix((0, 1, latch(372)), (.013, .56, nickel(1480)))),
    OFF=(.2, lambda: mix((0, .57, latch(715)), (.011, 1, latch(331)))),
    # The nickel hits the side and bounces off the plate below.
    PUSH=(.23, lambda: mix((0, 1, latch(520)), (.009, .65, nickel(1157)), (.033, .41, nickel(1786)))),
    UNPUSH=(.19, lambda: mix((0, 1, spring(473)), (.02, .34, latch(355)))),
    KEY=(.16, lambda: mix((0, 1, latch(720, .0212)), (.004, .2, touch(.01, 1350, 3800, .002)))),
    STAR=(.19, lambda: mix((0, .88, latch(720)), (.006, .73, nickel(1672)))),
    FLIP=(.15, lambda: mix((0, .6, rustle(.036, 780, 3400, 12, bell(.45, .23))), (.019, 1, latch(280)))),
    STOP=(.2, lambda: mix((0, 1, latch(195)), (.005, .43, struck(.051, [(332, .01, 1), (914, .005, .31)])))),
)

if __name__ == '__main__':
    pack('jukebox', SOUNDS, hi=6200)
