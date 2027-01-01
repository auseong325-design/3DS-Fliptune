# SPDX-License-Identifier: MIT
"""Illustrations left and right of a full-height square album. Each side is 80×240.
Placement is in LCD coordinates [0,80) and [320,400). Nothing in the middle is packed.
All motifs and finishes are drawn at build time. The player adds only the live indicators.
"""
from press import Print, rgb, tint
from panorama import SCENES
from hardware import MACHINES
from ornaments import OBJECTS

# Ground and ink for the clock and the small signs on the opposite side.
INKS = {
    'canyon': (0x122F30,0xFFF1C8), 'koi': (0x153A3A,0xFFFDE9), 'catcher': (0xF3ECFF,0x3B335F),
    'seven':     (0xABD8FA,0x113254), 'snowleo':  (0x12121A,0xF1F2F8),
    'aero':      (0x122B42,0xF8FCFF), 'leopard':  (0xDCE0E6,0x1A2634),
    'shop':      (0x452414,0xFFF1CA), 'lagoon':    (0x065070,0xEFFFFB),
    'book':      (0xF5E9D0,0x543327), 'wheel':     (0x495D74,0xFFFFFF),
    'wheelblack':(0x101923,0xF1F8FF), 'jukebox':   (0x841B2C,0xFFF3CD),
    'silver':    (0x364958,0xF0FAFF), 'amp':       (0x101224,0xC6F882),
    'tape':      (0xF6E9C9,0x1F3036), 'matrix':    (0xD2E7A5,0x243D26),
    'metro':     (0x15132C,0xFFF2DB), 'studio':    (0x251C16,0xFFE3A2),
    'luna':      (0x134ABE,0xFFFFFF), 'arcade':    (0x061754,0xFFF0B0),
    'folder':    (0xDADAF7,0x23214F), 'orbit':     (0x200F1B,0xFFE8C8),
    'berry':     (0x9B1848,0xFFF4E4), 'soda':      (0x10465D,0xF7FFF4),
    'crystal':   (0x0C315D,0xE4FDFF), 'matte':     (0x1C1C1D,0xF7E8D4),
    'pulse':     (0x1A1A35,0xB4FFF5), 'stride':    (0x102C37,0xFFF0D3),
    'ion':       (0x0A2033,0xBDEFF8), 'pop':       (0xC3F9E3,0x153456),
    'prism':     (0x513B8E,0xFFF7FF), 'tube':      (0x071719,0x86FFDC),
    'clear':     (0x114B46,0xE7FFE5), 'year2027':  (0x134454,0xFFF9DD),
    'year2027n': (0x171B38,0xFFECCB),
}
STYLES={**SCENES,**MACHINES,**OBJECTS}

def margins(t):
    p=Print(31371+sum(ord(c)*(j+37) for j,c in enumerate(t)))
    # The two parts are conceived as a single piece, including the horizon and the lighting.
    # Reserve 24px in each corner. A temporary second line can descend to y=43.
    grain=STYLES[t](p)
    base,ink=INKS[t]
    for x in (0,320):
        if t in ('metro','orbit','year2027n','lagoon','crystal'):
            for y in range(43):
                p.rect(x,y,80,1,(*rgb(base),int(227*min(1,(43-y)/27))))
        elif t in ('matte','amp','ion','studio','pulse','tube'):
            p.grad(x,0,80,23,[tint(base,ink,.07),base,tint(base,0,.18)])
            p.rect(x,23,80,1,tint(base,0,.67))
            p.rect(x,24,80,.7,tint(base,ink,.25))
        elif t in ('book','tape','year2027'):
            p.grad(x,0,80,24,[tint(base,0xffffff,.09),base,tint(base,0,.035)])
            if t=='book':
                p.thread(x+3,21,77,0xAE7450)
                p.rect(x,24,80,1,(97,49,16,85))
            elif t=='tape':p.seam(23,0x846A4A,0xFFFDE6,1,x,x+80)
        elif t=='arcade':
            p.rect(x,0,80,24,base)
            p.rect(x,23,80,1,0x419ECC)
        elif t=='luna':
            p.grad(x,0,80,24,[0x629DF9,0x1259D5,0x134CC0,0x06309A])
            p.rect(x,23,80,1,0x002566)
        elif t in ('matrix','clear','wheel','wheelblack','silver','folder'):
            hi,lo=(.18,.30) if t!='folder' else (.48,.09)
            p.grad(x,0,80,23,[tint(base,0xffffff,hi),base,tint(base,0,lo)])
            p.seam(23,tint(base,0,.5),tint(base,0xffffff,.52),.85,x,x+80)
        else:
            p.grad(x,0,80,23,[tint(base,ink,.12),base,tint(base,0,.12)])
            p.rect(x,22,80,1,tint(base,0,.35))
            p.rect(x,23,80,.8,tint(base,ink,.52))
        # Contact shadow, restricted to the rails. Never tint any part of the jacket.
        for j,alpha in enumerate([125,72,39,22,13,8]):
            p.rect(79-j if x==0 else 320+j,0,1,240,(3,4,9,alpha))
    board=p.grain(*grain)
    return board[:,8:88],board[:,328:408]
