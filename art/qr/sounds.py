# SPDX-License-Identifier: MIT
"""Four short runs of the rubber feed roller and its ratchet."""
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/'tools/art'))
from struck import Sounds,hiss,mix,plastic,soft
s=Sounds('qr')
def feed(i):
    teeth=[(plastic(1.2+.07*i,12),.35 if j%3 else .52,6+j*(10+.22*i)) for j in range(14)]
    return soft(mix((hiss(151,374+i,450,3000),.47,0),*teeth,(plastic(.72,28),.6,155)),4200)
s.add('FEED',.27,*(feed(i) for i in range(4)),ms=190,half=True)
s.save()
