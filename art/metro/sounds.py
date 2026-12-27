# SPDX-License-Identifier: MIT
"""Fourteen controls on the pocket receiver. Generate using python art/metro/sounds.py."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, struck, touch


def shell(f, seconds):
    # The ABS case, a steel click spring and the small board behind it.
    return struck(seconds, [(f,.008,1.), (f*2.51,.005,.42), (1930,.003,.23)], .00053)


def detent(f, seconds):
    # A brass shaft transmits a little of the case impact to the tuning drum.
    return mix((0,.42,touch(.013,900,3350,.0027)),
               (.001,1.,shell(f,seconds-.001)),
               (.002,.25,struck(seconds-.002,[(817,.015,.48),(1323,.012,.25),(2349,.005,.12)],.0014)))


def preset(f, end, seconds):
    return mix((0,.53,shell(f,.028)), (.006,.29,touch(.018,1250,4300,.0022)),
               (.010,1.,detent(end,seconds-.010)))


def scan(closing):
    friction = rustle(.062,630,2530,19,bell(.46,.29),.0027)
    if closing:
        return mix((0,.32,friction), (.052,1.,detent(314,.044)))
    return mix((0,.86,detent(432,.047)), (.006,.32,friction), (.058,.45,shell(656,.039)))


SOUNDS = dict(
    TAB=(.22, lambda: detent(394,.050)),
    ROW=(.12, lambda: detent(555,.028)),
    OPEN=(.21, lambda: scan(False)),
    CLOSE=(.21, lambda: scan(True)),
    PRESS=(.28, lambda: mix((0,.35,touch(.022,510,2500,.004)),
                            (.004,1.,detent(236,.063)),
                            (.006,.31,struck(.058,[(145,.013,1.),(392,.008,.3)],.0018)))),
    RELEASE=(.17, lambda: detent(474,.046)),
    ON=(.22, lambda: preset(354,643,.055)),
    OFF=(.21, lambda: preset(588,316,.056)),
    PUSH=(.23, lambda: preset(362,467,.061)),
    UNPUSH=(.18, lambda: preset(508,389,.053)),
    KEY=(.15, lambda: mix((0,1.,shell(710,.021)), (0,.39,touch(.014,1580,3850,.002)))),
    STAR=(.21, lambda: mix((0,.65,detent(508,.042)),
                           (.005,.55,struck(.066,[(1004,.014,1.),(1797,.013,.31)],.0011)))),
    FLIP=(.16, lambda: mix((0,.42,rustle(.046,860,3050,9,bell(.44,.28),.002)),
                           (.015,1.,shell(348,.039)))),
    STOP=(.19, lambda: mix((0,.32,touch(.025,420,2100,.003)),
                           (.003,1.,struck(.074,[(171,.015,1.),(407,.012,.41),(734,.006,.2)],.0015)))),
)

if __name__ == '__main__':
    pack('metro', SOUNDS, lo=105, hi=6700, warm=1.18)
