# SPDX-License-Identifier: GPL-3.0-only
"""The click against the spring and the latch catching. Python art/voice/sounds.py"""
from pathlib import Path
import sys
import numpy as np
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/'tools'))
import sounds

rng = np.random.default_rng(21840)
rate = 16364
s = sounds.Pack('voice')
for name,delay,pitch in [('KEY',.012,420),('LATCH',.031,285),('SLIDE',.007,790)]:
    for n in range(4):
        t = np.arange(int(rate*(delay+.061)))/rate
        body = np.zeros_like(t)
        for at,strength in ((0,.53),(delay*rng.uniform(.8,1.12),1)):
            u = np.maximum(0,t-at)
            impact = rng.normal(0,.45,len(t))*np.exp(-330*u)
            for f,a in [(pitch,1),(pitch*2.38,.43),(2850,.26)]:
                impact += a*np.sin(2*np.pi*f*rng.uniform(.955,1.04)*u)*np.exp(-u*(85+f*.04))
            body += impact*np.minimum(1,2300*u)*strength
        body *= np.minimum(1,(t[-1]-t)*240)
        s.add(f'{name}{n}',body*.49/np.max(abs(body)),rate)
s.save()
