# SPDX-License-Identifier: MIT
"""Makes assets/ID.ftg:   bash tools/newtoy.sh ID
Centimetres, real sizes. x right, y away from the hand, z up; the origin where the rules have theirs (head of crates/toys/src/ID.rs).
First what it is made of (tools/art/stuff.py), then its shapes (tools/art/form.py), then which of them move by themselves."""
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from form import Mesh, R, T, block, box, circle, outward, plate, rounded, solid, tube, turned, wall
from stuff import Paint
from toy import Toy

W, H, D = 7.0, 5.0, 1.2                                 # of the thing
CM = 29                                                 # points to the centimetre: as many as the lower screen shows of it
toy = Toy('ID')

# 1. Surfaces. One picture for each side that is looked at, plain colours for what is hardly seen.
BLUE, PALE = (58, 92, 150), (150, 160, 176)
front = Paint(W, H, CM, BLUE).grain()
front.box(-2.6, -1.0, 2.6, 1.6, (243, 238, 222), r=.12).under(front.area(-2.6, -1.0, 2.6, 1.6, .12), .06, .4)
front.pressed(0, -1.75, 'MADE IN KOREA', 'Galmuri9', .7)
front.worn(front.rim(.14), PALE)
around = Paint(12, D, 20, BLUE, seed=5).grain().box(-9, -.012, 9, .012, tuple(v * .5 for v in BLUE))     # with the seam of the mould
around.worn(around.rim(.12), PALE)
s = toy.skins((512, 256), FRONT=front, AROUND=around, BACK=Paint(W, H, 10, BLUE, seed=9).grain(), DARK=(24, 24, 28))

# 2. Shapes. Every edge that a hand would feel has a bevel. `gloss` scales the look: paper .1, moulded plastic .4, metal 1.
skin = lambda side, x, y: {'front': s.FRONT, 'back': s.BACK}[side](x, y) if side != 'side' else s.AROUND.part(x, y)
case = block(W, H, D, .4, skin, bevel=.10, puff=.10, gloss=.4)

# 3. Parts: one for each thing that the rules move. Surfaces that are painted with their shade stay out of `only`.
toy.whole(case)                                         # closed from all sides, in every state: whole(case, lid.at(T(...) @ R('x', 90)))
toy.part('CASE', case, only=lambda c: c[:, 2] < D / 2 - .01)
toy.shadow('SHADE', rounded(W, H, .4)[0])
toy.save()
