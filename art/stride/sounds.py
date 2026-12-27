# SPDX-License-Identifier: MIT
"""Stride. A plucked return spring, a metal leaf hitting its felt stop."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, struck, touch


def spring(f, length, damper=1):
    d = .19*length
    return struck(length, [(f, d, 1), (2.017*f, .71*d, .48*damper),
                           (3.14*f, .52*d, .24*damper), (5.4*f, .28*d, .09)], .0006)


def leaf(f, length, stop=.009):
    return mix((0, .28, touch(.012, 1020, 5200, .002)), (.001, 1, spring(f, length)),
               (stop, .38, spring(f*.61, length*.55, .52)))


def runner(f, length, close):
    scrape = rustle(length, 650, 3700, 22, bell(.43, .31), .003)
    return mix((.002, .30, scrape), (length*.64 if close else 0, 1, leaf(f, .044)))


SOUNDS = dict(
    TAB=(.23, lambda: leaf(528, .071)),
    ROW=(.14, lambda: leaf(610, .030, .006)),
    OPEN=(.21, lambda: runner(589, .101, False)),
    CLOSE=(.23, lambda: runner(339, .086, True)),
    PRESS=(.30, lambda: leaf(239, .078, .014)),
    RELEASE=(.16, lambda: leaf(428, .055)),
    ON=(.23, lambda: mix((0, .68, spring(406, .047)), (.013, 1, leaf(703, .063)))),
    OFF=(.22, lambda: mix((0, .59, spring(540, .043)), (.012, 1, leaf(319, .063)))),
    PUSH=(.24, lambda: runner(486, .061, True)),
    UNPUSH=(.20, lambda: runner(384, .057, False)),
    KEY=(.16, lambda: leaf(763, .021, .005)),
    STAR=(.20, lambda: mix((0, .72, leaf(564, .054)), (.015, .81, spring(858, .090)))),
    FLIP=(.18, lambda: mix((0, .36, touch(.029, 520, 3700, .007)), (.008, 1, leaf(348, .044)))),
    STOP=(.21, lambda: mix((0, 1, spring(163, .079, .43)), (.011, .25, leaf(241, .042)))),
)

if __name__ == '__main__':
    pack('stride', SOUNDS, hi=6500, warm=1.15)
