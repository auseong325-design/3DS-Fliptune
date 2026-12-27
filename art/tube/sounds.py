# SPDX-License-Identifier: MIT
"""The rubber contact mat, changer latch and relay of Glass Tube."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, slide, struck, touch


def dome(f, length, return_stroke=False):
    start, end = (f*.74, f) if return_stroke else (f*1.34, f)
    return mix((0, .31, touch(.009, 460, 2150, .0024)),
               (.002, 1., slide(length-.002, start, end, length*.24, .0007)),
               (.004, .35, struck(length-.004, [(f*2.3, .004, 1.), (f*5.4, .002, .35)])))


def relay(closing):
    # The return spring hits the stop first on release. A faint bounce follows the contact.
    clack = struck(.036, [(670, .006, .9), (1662, .004, .51), (3174, .002, .28)], .0003)
    case = struck(.043, [(246, .008, 1.), (488, .006, .57)], .0012)
    a, b = (case, clack) if closing else (clack, case)
    return mix((0, .84, a), (.012, 1., b), (.0155, .21, touch(.013, 1330, 4100, .002)))


SOUNDS = dict(
    TAB=(.205, lambda: dome(239, .027)),
    ROW=(.125, lambda: dome(279, .016)),
    OPEN=(.225, lambda: mix((0, .32, rustle(.039, 350, 1570, 8, bell(.47, .22))), (.027, 1., dome(251, .028, True)))),
    CLOSE=(.21, lambda: mix((0, .28, touch(.016, 200, 1700, .003)), (.009, 1., dome(178, .037)))),
    PRESS=(.29, lambda: dome(153, .038)),
    RELEASE=(.17, lambda: dome(251, .026, True)),
    ON=(.23, lambda: relay(True)),
    OFF=(.21, lambda: relay(False)),
    PUSH=(.19, lambda: mix((0, 1., dome(220, .023)), (.013, .35, touch(.016, 940, 2720, .003)))),
    UNPUSH=(.18, lambda: dome(198, .028, True)),
    KEY=(.145, lambda: dome(308, .010)),
    STAR=(.205, lambda: mix((0, 1., dome(220, .028, True)), (.012, .13, struck(.032, [(1290, .005, 1.)])))),
    FLIP=(.15, lambda: mix((0, .5, rustle(.027, 240, 2300, 5, bell(.45, .26))), (.012, 1., dome(201, .022)))),
    STOP=(.20, lambda: dome(121, .048)),
)

if __name__ == '__main__':
    pack('tube', SOUNDS, hi=5100)
