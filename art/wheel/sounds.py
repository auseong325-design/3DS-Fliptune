# SPDX-License-Identifier: MIT
"""Wheel Classic. A steel dome under a short-travel plastic key and the tick of the encoder."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, struck, touch


def dome(f, duration=.036, decay=.0048):
    # Resin face, steel tongue and the high, short snap at the edge of the dome.
    return mix((0, .35, touch(.012, 1450, 5750, .0017)),
               (.0004, 1, struck(duration, [(f, decay, .9), (f*2.52, .0031, .57),
                                           (f*4.25, .0016, .38)], .00023)))


def wipe(length):
    return rustle(length, 1300, 4800, 11, bell(.45, .21), .0018)


SOUNDS = dict(
    TAB=(.20, lambda: mix((0, .28, wipe(.017)), (.004, 1, dome(560)))),
    # A row passes under the finger. Short enough for the next detent.
    ROW=(.118, lambda: dome(1140, .023, .0028)),
    OPEN=(.22, lambda: mix((0, .28, wipe(.034)), (.012, 1, dome(738)), (.021, .32, dome(1210)))),
    CLOSE=(.205, lambda: mix((0, .38, wipe(.037)), (.014, 1, dome(428)))),
    PRESS=(.255, lambda: mix((0, .35, touch(.014, 410, 2300, .004)), (.003, 1, dome(340, .05, .008)))),
    RELEASE=(.14, lambda: dome(785, .031, .004)),
    ON=(.205, lambda: mix((0, .63, dome(520)), (.012, 1, dome(913)))),
    OFF=(.20, lambda: mix((0, .53, dome(825)), (.011, 1, dome(389)))),
    PUSH=(.2, lambda: mix((0, .33, wipe(.025)), (.012, 1, dome(652)), (.017, .36, dome(386)))),
    UNPUSH=(.16, lambda: mix((0, 1, dome(524)), (.005, .29, wipe(.032)))),
    KEY=(.142, lambda: dome(858, .021, .0026)),
    STAR=(.18, lambda: mix((0, .6, dome(710)), (.016, 1, dome(1260, .043, .0063)))),
    # The printed box slips along the inside of the lid.
    FLIP=(.155, lambda: mix((0, .64, wipe(.046)), (.019, 1, dome(302, .034)))),
    STOP=(.21, lambda: mix((0, 1, dome(256, .056, .009)), (.007, .4, touch(.025, 350, 1220, .004)))),
)

if __name__ == '__main__':
    pack('wheel', SOUNDS)
