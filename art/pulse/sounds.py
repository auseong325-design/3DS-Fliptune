# SPDX-License-Identifier: MIT
"""Pulse. The key touches its bed just as the monitor bends in pitch."""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import mix, pack, slide, struck, touch


def cue(ms, start, end, spring=.2):
    t = .001*ms
    return lambda: mix((0,.18,touch(.010,1100,4100,.002)),
                       (.001,spring,struck(t,[(245,.012,1.),(683,.005,.39),(1590,.003,.14)])),
                       (.002,1.,slide(t,start,end,.28*t,.0016)),
                       (.002,.14,slide(t,2.03*start,2*end,.19*t)))


SOUNDS = dict(
    TAB=(.24,cue(52,360,670)),
    ROW=(.13,cue(28,540,410,.34)),
    OPEN=(.22,cue(101,267,713)),
    CLOSE=(.21,cue(88,590,235)),
    PRESS=(.29,cue(70,365,154,.72)),
    RELEASE=(.16,cue(47,289,519,.43)),
    ON=(.23,cue(76,411,871)),
    OFF=(.21,cue(70,622,302)),
    PUSH=(.24,cue(61,331,753,.55)),
    UNPUSH=(.2,cue(58,577,252,.5)),
    KEY=(.15,cue(21,622,819,.45)),
    STAR=(.21,cue(93,477,1104,.12)),
    FLIP=(.17,lambda: mix((0,.48,touch(.028,650,2900,.006)),
                         (.004,1.,slide(.044,271,171,.012)))),
    STOP=(.23,cue(84,227,119,.75)),
)

if __name__ == '__main__':
    pack('pulse',SOUNDS)
