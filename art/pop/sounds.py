# SPDX-License-Identifier: MIT
"""Snap-through of a rubber web, the harder stop under it and the return."""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, slide, struck, touch


def snap(f, duration, stop=.32):
    # Tension drops as the dome buckles. The cap hits the switch a little later.
    return mix((0, .24, touch(.012, 680, 3900, .003)),
               (.001, 1, slide(duration, f*1.46, f*.72, duration*.23, .0016)),
               (.005, stop, struck(duration*.66, [(f*2.1, .006, 1), (f*5.7, .003, .39)])))


def pull(f, length, end):
    return mix((0, .33, rustle(length, 440, 2300, 24, bell(.42, .28))),
               (end, 1, snap(f, .049)))


SOUNDS = dict(
    TAB=(.22, lambda: snap(442, .049)),
    ROW=(.135, lambda: snap(520, .030, .14)),
    OPEN=(.23, lambda: pull(503, .089, .061)),
    CLOSE=(.22, lambda: pull(340, .076, .046)),
    PRESS=(.30, lambda: snap(262, .071, .45)),
    RELEASE=(.19, lambda: snap(427, .047, .22)),
    ON=(.23, lambda: mix((0, .55, snap(332, .036)), (.017, 1, snap(557, .052)))),
    OFF=(.22, lambda: mix((0, .48, snap(473, .036)), (.014, 1, snap(294, .047)))),
    PUSH=(.20, lambda: pull(395, .031, .023)),
    UNPUSH=(.17, lambda: pull(561, .045, .006)),
    KEY=(.16, lambda: snap(647, .024, .34)),
    STAR=(.22, lambda: mix((0, 1, snap(685, .065)), (.031, .32, snap(535, .042)))),
    FLIP=(.18, lambda: mix((0, .58, rustle(.047, 700, 3400, 11, bell(.38, .26))),
                           (.021, 1, snap(316, .041, .46)))),
    STOP=(.20, lambda: snap(187, .087, .13)),
)

if __name__ == '__main__':
    pack('pop', SOUNDS)
