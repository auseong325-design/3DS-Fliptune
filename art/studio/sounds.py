# SPDX-License-Identifier: MIT
"""Contacts, sliding steel, the patch plug and the wood that carries them."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, struck, touch


def rail(f, duration=.052):
    return struck(duration, [(f,.009,1.),(f*2.63,.007,.37),(f*4.71,.005,.16)],.00045)


def walnut(f):
    return struck(.079, [(f,.016,1.),(f*1.64,.011,.51),(f*3.2,.009,.25)],.0011)


def catch(body, contact, gap):
    return mix((0,.75,rail(body,.034)),(.002,.23,touch(.021,800,3900,.004)),
               (gap,1.,rail(contact)),(gap+.003,.14,touch(.014,1400,4700,.002)))


def paper(t):
    return rustle(t,720,3600,17,bell(.43,.24),.0025)


SOUNDS = dict(
    TAB=(.22,lambda: catch(355,612,.013)),
    ROW=(.13,lambda: mix((0,.33,paper(.031)),(.005,1.,rail(408,.028)))),
    OPEN=(.19,lambda: mix((0,.6,paper(.076)),(.045,1.,rail(522)))),
    CLOSE=(.20,lambda: mix((0,.3,paper(.056)),(.033,1.,walnut(292)))),
    PRESS=(.28,lambda: mix((0,.57,catch(378,471,.012)),(.016,1.,walnut(196)))),
    RELEASE=(.17,lambda: catch(492,788,.009)),
    ON=(.23,lambda: catch(362,697,.018)),
    OFF=(.21,lambda: catch(502,315,.016)),
    PUSH=(.22,lambda: mix((0,.32,touch(.034,700,2900,.006)),(.015,1.,catch(601,387,.017)))),
    UNPUSH=(.18,lambda: mix((0,1.,catch(386,576,.011)),(.019,.3,paper(.039)))),
    KEY=(.15,lambda: mix((0,.29,touch(.011,950,3500,.0016)),(.003,1.,rail(570,.023)))),
    STAR=(.19,lambda: mix((0,1.,catch(438,756,.012)),(.015,.18,rail(1335)))),
    FLIP=(.14,lambda: mix((0,.7,paper(.063)),(.018,.9,walnut(347)))),
    STOP=(.21,lambda: mix((0,.28,touch(.024,340,1500,.005)),(.003,1.,walnut(166)))),
)

if __name__ == '__main__':
    pack('studio',SOUNDS,hi=6300)
