# SPDX-License-Identifier: MIT
"""Short mechanical touches for Clear Case."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, slide, struck, touch


def shell(f, length=.043):
    # Thin front over a hollow well, with a much shorter ring from the rim.
    return struck(length, [(f,.009,1.), (2.46*f,.005,.39), (4.3*f,.0026,.18)], .0006)


def dome(f, length=.034):
    return mix((0,.17,touch(.009,490,2600,.002)), (.002,.8,slide(length,f*1.34,f*.64,.006)),
               (.004,.38,shell(f*1.56,length-.002)))


def pins(f, seat):
    # The two spring leaves catch, then the cap strikes the shoulder.
    return mix((0,.25,rustle(.027,900,3600,9,bell(.48,.28))),
               (.009,.60,shell(f,.024)), (.024,.92,shell(seat,.042)))


SOUNDS = dict(
    TAB=(.22, lambda: dome(354)),
    ROW=(.12, lambda: mix((0,.18,touch(.009,800,2800,.002)), (0,1.,shell(486,.014)))),
    OPEN=(.22, lambda: mix((0,.38,rustle(.027,720,3200,12,bell(.45,.3))), (.014,1.,shell(482,.030)))),
    CLOSE=(.23, lambda: mix((0,.29,touch(.013,640,2800,.004)), (.004,.9,shell(344,.026)))),
    PRESS=(.29, lambda: mix((0,1.,dome(187,.052)), (.010,.32,shell(326)))),
    RELEASE=(.16, lambda: mix((0,.7,dome(418)), (.003,.35,slide(.028,298,516,.008)))),
    ON=(.25, lambda: pins(469,684)),
    OFF=(.22, lambda: pins(517,318)),
    PUSH=(.24, lambda: pins(671,462)),
    UNPUSH=(.19, lambda: mix((0,1.,shell(519,.027)), (.009,.4,rustle(.035,870,3450,10,bell(.31,.27))))),
    KEY=(.14, lambda: mix((0,.25,touch(.008,650,3800,.002)), (.001,.9,shell(568,.012)))),
    STAR=(.21, lambda: mix((0,.9,dome(442)), (.012,.45,shell(926,.031)))),
    FLIP=(.16, lambda: mix((0,.28,rustle(.025,690,3050,6,bell(.48,.26))), (.012,.9,shell(377,.026)))),
    STOP=(.21, lambda: mix((0,.7,dome(169)), (.006,.48,shell(289,.044)))),
)

if __name__ == '__main__':
    pack('clear', SOUNDS, hi=6350, warm=1.15)
