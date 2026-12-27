# SPDX-License-Identifier: MIT
"""Crystal: a fingernail, a polished table and a short spring behind it."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, struck, touch


def tap(f, duration, ring=.48):
    # The sprung seat speaks first. The narrow modes belong to the glass.
    seat = struck(duration*.65, [(f*.24,.005,1.), (f*.52,.003,.52)], .00045)
    glass = struck(duration-.002, [(f,duration*.19,1.), (f*1.57,duration*.106,.38),
                                    (f*2.19,duration*.071,.18)], .00037)
    nail = touch(.009, 1350, 6300, .0017)
    return mix((0, .31, nail), (.0006, .81, seat), (.002, ring, glass))


def slip(length, end, f):
    rail = rustle(length, 950, 4350, 19, bell(.46,.31), .002)
    return mix((0,.33,rail), (end,1.,tap(f,.047,.35)))


def latch(f, end):
    return mix((0,.51,tap(f,.038)), (.010,1.,tap(end,.056,.57)))


SOUNDS = dict(
    TAB=(.20, lambda: tap(2120,.068)),
    ROW=(.11, lambda: tap(2430,.040,.32)),
    OPEN=(.21, lambda: slip(.084,.067,2390)),
    CLOSE=(.21, lambda: slip(.069,.049,1580)),
    PRESS=(.27, lambda: tap(1310,.086,.42)),
    RELEASE=(.14, lambda: tap(2280,.056,.37)),
    ON=(.20, lambda: latch(1690,2330)),
    OFF=(.18, lambda: latch(2190,1490)),
    PUSH=(.19, lambda: slip(.042,.031,1950)),
    UNPUSH=(.18, lambda: slip(.058,.003,2440)),
    KEY=(.15, lambda: tap(2560,.025,.31)),
    STAR=(.19, lambda: tap(2640,.114,.83)),
    FLIP=(.15, lambda: slip(.049,.015,1450)),
    STOP=(.17, lambda: tap(930,.073,.24)),
)

if __name__ == '__main__':
    pack('crystal', SOUNDS)
