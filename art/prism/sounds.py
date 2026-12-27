# SPDX-License-Identifier: MIT
"""Prism Air. Thin sheets sliding against the light box, with a short glass resonance."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, struck, touch


def glass(f, length=.086):
    return struck(length, [(f, length*.18, .88), (f*2.76, length*.21, .23),
                           (f*2.85, length*.13, .16), (f*4.6, length*.08, .10)], .0015)


def sheet(length, n, center=.33):
    return rustle(length, 1400, 4900, n, bell(center, .26), .0024)


def lift(f, length, delay=.007):
    return mix((0., .65, sheet(length*.65, 9)), (delay, 1., glass(f, length-delay)))


SOUNDS = dict(
    TAB=(.20, lambda: lift(712,.080)),
    ROW=(.12, lambda: mix((0,.9,sheet(.038,7)),(.003,.4,glass(937,.035)))),
    OPEN=(.19, lambda: mix((0,1.,sheet(.095,28)),(.029,.65,glass(984)))),
    CLOSE=(.19, lambda: mix((0,1.,sheet(.083,18,.51)),(.033,.71,glass(580,.068)))),
    PRESS=(.23, lambda: mix((0,.33,touch(.014,900,3500,.003)),(.002,1.,glass(388,.068)),(.007,.26,glass(1086)))),
    RELEASE=(.15, lambda: lift(740,.071)),
    ON=(.21, lambda: mix((0,.68,glass(592,.059)),(.017,1.,glass(936)))),
    OFF=(.19, lambda: mix((0,.72,glass(841,.048)),(.013,.94,glass(503,.074)))),
    PUSH=(.20, lambda: lift(815,.095,.019)),
    UNPUSH=(.18, lambda: mix((0,.78,glass(618)),(.012,1.,sheet(.052,12)))),
    KEY=(.14, lambda: mix((0,.5,touch(.012,1800,4600,.002)),(.001,1.,glass(906,.026)))),
    STAR=(.19, lambda: mix((0,.45,glass(865)),(.012,1.,glass(1312,.106)))),
    FLIP=(.14, lambda: mix((0,1.,sheet(.063,14)),(.032,.35,glass(390,.052)))),
    STOP=(.18, lambda: mix((0,.52,sheet(.047,10)),(.004,1.,glass(291,.094)))),
)

if __name__ == '__main__':
    pack('prism', SOUNDS)
