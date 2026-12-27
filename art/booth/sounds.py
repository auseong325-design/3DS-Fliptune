# SPDX-License-Identifier: MIT
"""A lamp relay and the short chatter of the paper feed."""
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/'tools/art'))
from struck import Sounds, plastic, body, mix, hiss, soft, swell
s=Sounds('booth')
def tick(i):
    return mix((plastic(.81+i*.03),.58,0),(body(90,(1368+i*13,1,38),(2848,.35,15)),.47,3))
def feed(i):
    teeth=[(plastic(.48+.012*i,18),.30 if j%3 else .41,12+j*(12+i*.19)) for j in range(16)]
    return soft(mix((swell(hiss(238,801+i,250,4300)),.56,0),*teeth,(plastic(.69,37),.72,220)),3700)
s.add('RELAY',.20,*(tick(i) for i in range(4)),ms=96,half=True)
s.add('FEED',.23,*(feed(i) for i in range(4)),ms=265,half=True)
s.save()
