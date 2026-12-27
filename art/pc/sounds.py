# SPDX-License-Identifier: GPL-3.0-only
"""Four short paired impacts from the spring contacts. No recordings."""
from pathlib import Path
from math import pi
import sys
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2]/'tools'))
import sounds

rng = np.random.default_rng(580)
# Preserve the sequence of the first pack, made after drawing the keyboard.
rng.integers(2, 6, 54)
s=sounds.Pack('pc')
for i in range(4):
    t=np.arange(1600)/16364
    noise=rng.normal(0,.6,len(t))
    wave=np.zeros_like(t)
    for at,f,a in [(0,350,.4),(.008+i*.001,670,1),(.021,270,.35)]:
        x=np.maximum(t-at,0)
        wave+=a*np.minimum(1,x*2000)*(noise+np.sin(x*2*pi*(f+i*9)))*np.exp(-x*141)
    s.add('JACK'+str(i),wave*.38*np.minimum(1,(t[-1]-t)*380),16364)
s.save()
