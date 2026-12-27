# SPDX-License-Identifier: MIT
"""Short mechanical sounds from a folded metal front, springs and a rubber stop."""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, struck, touch


def contact(f, span=.066, ring=.24):
    return mix((0, .23, touch(.014, 870, 5100, .002)),
               (.002, 1., struck(span, [(f, span*.12, 1.), (2.17*f, span*.115, .43),
                                       (1738, span*.21, ring), (2971, span*.14, ring*.51)], .0006)))


def detent(f, end):
    return mix((0, .58, contact(f, .036)), (.011, 1., contact(end, .072, .34)))


def slide(f, span):
    return mix((0, .35, rustle(span, 770, 3910, 18, bell(.4, .32), .0025)),
               (span*.68, 1., contact(f, .059)))


SOUNDS = dict(
    TAB=(.22, lambda: contact(485, .061)),
    ROW=(.12, lambda: contact(830, .036, .12)),
    OPEN=(.21, lambda: slide(524, .084)),
    CLOSE=(.20, lambda: slide(325, .068)),
    PRESS=(.27, lambda: mix((0, .6, struck(.065, [(164, .011, 1.), (292, .008, .5)])),
                            (.004, 1., contact(268, .082)))),
    RELEASE=(.16, lambda: contact(431, .057, .32)),
    ON=(.21, lambda: detent(405, 687)),
    OFF=(.20, lambda: detent(635, 352)),
    PUSH=(.23, lambda: slide(617, .051)),
    UNPUSH=(.19, lambda: detent(731, 468)),
    KEY=(.14, lambda: contact(739, .024, .17)),
    STAR=(.20, lambda: contact(1018, .117, .52)),
    FLIP=(.16, lambda: slide(267, .036)),
    STOP=(.21, lambda: contact(179, .067, .09)),
)

if __name__ == '__main__':
    pack('ion', SOUNDS)
