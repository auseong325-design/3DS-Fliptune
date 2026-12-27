# SPDX-License-Identifier: MIT
"""Makes assets/ID.fts:   python art/ID/sounds.py      (the Python of tools/newtoy.sh; `newtoy.sh ID snd` runs it)
Every recording that is used here stands in NOTICE.md."""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import Sounds, band, body, cut, hiss, mix, pitch, plastic, soft, swell, tin

s = Sounds('ID')
hit = [cut(398499, t, 35) for t in (1.21, 1.28, 2.42, 3.50, 4.585)]                 # small plastic bricks
s.add('TAP', .5, *(soft(mix((pitch(h, .8), .5, 0), (plastic(k), 1, .4)), 3600) for h, k in zip(hit, (1, 1.05, .95, 1.09, .92))))
s.save()
