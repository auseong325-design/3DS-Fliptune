# SPDX-License-Identifier: MIT
"""Luna XP: mouse switch, paper files, a thin edge of bell glass."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, struck, touch


def switch(f, length=.021):
    return mix((0, .4, touch(.008, 900, 4100, .0017)),
               (.001, 1., struck(length, [(f, .004, 1.), (f*1.81, .003, .45), (f*4.1, .002, .21)], .00035)))


def glass(f, length, body):
    # The button meets the shell first. An inharmonic rim rings very briefly.
    return mix((0, .59, switch(body, min(.017, length-.004))),
               (.002, .80, struck(length-.002, [(f, length*.26, 1.), (f*1.018, length*.23, .35),
                                                (f*2.67, length*.12, .3), (f*3.79, length*.10, .16)], .00085)))


def card(ms):
    return rustle(ms, 1200, 5200, 17, bell(.42, .24), .002)


SOUNDS = dict(
    TAB=(.21, lambda: glass(1182, .035, 492)),
    ROW=(.12, lambda: glass(1361, .021, 743)),
    OPEN=(.23, lambda: glass(1517, .039, 581)),
    CLOSE=(.19, lambda: glass(908, .029, 436)),
    PRESS=(.24, lambda: glass(792, .056, 269)),
    RELEASE=(.16, lambda: glass(1251, .032, 622)),
    ON=(.21, lambda: glass(1663, .056, 491)),
    OFF=(.19, lambda: glass(996, .047, 402)),
    PUSH=(.2, lambda: mix((0, .44, card(.034)), (.014, .93, glass(1174, .03, 584)))),
    UNPUSH=(.18, lambda: mix((0, .87, switch(484)), (.003, .45, card(.039)))),
    KEY=(.14, lambda: switch(682, .014)),
    STAR=(.2, lambda: glass(1826, .074, 637)),
    FLIP=(.16, lambda: mix((0, .67, card(.05)), (.022, .44, switch(303)))),
    STOP=(.18, lambda: glass(613, .043, 238)),
)

if __name__ == '__main__':
    pack('luna', SOUNDS, hi=6700, warm=1.16)
