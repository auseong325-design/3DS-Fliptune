# SPDX-License-Identifier: MIT
"""Short, damped contacts on a glass slider and the two ends of its rail."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]/'tools'))
from strike import bell, mix, pack, rustle, struck, touch


def glass(f, length, rim=.24):
    # Elastomer backing, with a little ringing of the glass left at its edge.
    return mix((0, .31, touch(.012, 900, 4200, .0018)),
               (.001, 1, struck(length, [(f, length*.16, 1), (2.24*f, length*.11, .44),
                                        (2680, length*.21, rim), (4066, length*.1, rim*.45)], .00065)))


def rail(opening):
    f = 470 if opening else 305
    return mix((0, .28, rustle(.068, 670, 3100, 19, bell(.56, .27), .002)),
               (.048, 1., glass(f, .043, .14)))


SOUNDS = dict(
    TAB=(.20, lambda: glass(502, .048)),
    ROW=(.12, lambda: glass(665, .026, .12)),
    OPEN=(.21, lambda: rail(True)),
    CLOSE=(.19, lambda: rail(False)),
    PRESS=(.25, lambda: glass(248, .064, .16)),
    RELEASE=(.13, lambda: glass(481, .036)),
    ON=(.19, lambda: mix((0, .48, glass(365, .03)), (.012, 1., glass(813, .048)))),
    OFF=(.17, lambda: mix((0, .48, glass(712, .03)), (.012, 1., glass(312, .042)))),
    PUSH=(.18, lambda: mix((0, .3, rustle(.03, 800, 3100, 6, bell(.5, .34))), (.012, 1., glass(385, .04)))),
    UNPUSH=(.15, lambda: mix((0, 1., glass(612, .042)), (.005, .25, touch(.024, 900, 3800, .005)))),
    KEY=(.13, lambda: glass(724, .021, .1)),
    STAR=(.17, lambda: glass(940, .072, .5)),
    FLIP=(.13, lambda: mix((0, .7, rustle(.046, 700, 3300, 8, bell(.38, .23))), (.013, 1., glass(249, .03, .1)))),
    STOP=(.18, lambda: glass(184, .062, .07)),
)

if __name__ == '__main__':
    pack('orbit', SOUNDS, hi=6200, warm=1.25)
