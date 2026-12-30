# SPDX-License-Identifier: MIT
"""The name in points, as the family writes it: cut on the grid by hand, lit like the icon, standing on two rows of lacquer.
Letters are 20 rows high, small ones 14; '~' is u and n with their common stroke."""
import cv2
import numpy as np
from PIL import Image

LETTERS = {
    '3': '''
##########
###########
############
       #####
        ####
        ####
        ####
       ####
   #######
   ######
   #######
       ####
        ####
         ####
         ####
         ####
        #####
############
###########
#########
''',
    'D': '''
##########
############
#############
####    #####
####      ####
####      ####
####      ####
####      ####
####      ####
####      ####
####      ####
####      ####
####      ####
####      ####
####      ####
####      ####
####    #####
#############
############
##########
''',
    'S': '''
   ##########
  ###########
 ############
#####
####
####
####
####
#####
 ##########
  ##########
   ##########
        #####
         ####
         ####
         ####
        #####
############
###########
##########
''',
    'F': '''
############
############
############
####
####
####
####
####
###########
###########
###########
####
####
####
####
####
####
####
####
####
''',
    'l': '''
####
####
####
####
####
####
####
####
####
####
####
####
####
####
####
####
####
####
####
####
''',
    'i': '''






####
####
####
####
####
####
####
####
####
####
####
####
####
####
''',
    'p': '''






   #######
  #########
 ###########
#####   #####
####     ####
####     ####
####     ####
####     ####
####     ####
####     ####
#####   #####
############
###########
##########
####
####
####
####
####
####
''',
    't': '''


  ####
  ####
  ####
  ####
#########
#########
#########
  ####
  ####
  ####
  ####
  ####
  ####
  ####
  #####
  #######
   ######
    #####
''',
    '~': '''






####        ######
####       ########
####      ##########
####     #####  #####
####     ####    ####
####     ####    ####
####     ####    ####
####     ####    ####
####     ####    ####
####     ####    ####
#####  #####     ####
 ##########      ####
  ########       ####
   ######        ####
''',
    'e': '''






   #######
  #########
 ###########
#####   #####
####     ####
####     ####
#############
#############
#############
####
#####
 ###########
  ##########
   #########
''',
}
DOT = """
 ##
####
####
 ##
"""
ABOVE, BELOW, DEEP = 4, 6, 2                            # rows over the capitals, under the line, and of lacquer
# outline, lacquer, face, the last row of the face
INK, SIDE, CREAM, WARM = (38, 18, 15), (152, 57, 31), (251, 240, 210), (236, 216, 170)
# The 3 and its small counterparts in the launcher share the same red enamel.
RED, RED_EDGE, RED_SIDE = (242, 59, 66), (214, 41, 51), (152, 30, 38)


def grid(text):
    rows = text[1:-1].split('\n')
    return np.array([[c == '#' for c in r.ljust(max(map(len, rows)))] for r in rows])


def letters():
    """(place, ink) of every letter, and how wide the name is"""
    x, out = 0, []
    for k in '3DS Flipt~e':
        if k == ' ':
            x += 5
            continue
        a = grid(LETTERS[k])
        m = np.zeros((ABOVE + 20 + BELOW + DEEP, a.shape[1]), bool)
        m[ABOVE:ABOVE + len(a)] = a
        if k == 'i':
            m[ABOVE - 2:ABOVE + 2] |= grid(DOT)
        out.append((x, m))
        x += a.shape[1] + 3
    return out, x - 3


def ink():
    parts, wide = letters()
    return np.hstack([np.pad(m, ((0, 0), (0, max(0, b - a - m.shape[1])))) for (a, m), b in zip(parts, [x for x, _ in parts[1:]] + [wide])])


def picture():
    """The finished name."""
    width = grid(LETTERS['3']).shape[1]
    m = np.pad(ink(), 1)
    down = lambda a, n: np.vstack([np.zeros((n, a.shape[1]), bool), a[:-n]])
    side = m | down(m, 1) | down(m, 2)
    out = side.copy()
    for axis in (0, 1):
        out |= np.roll(side, 1, axis) | np.roll(side, -1, axis)
    a = np.zeros((*m.shape, 4), np.uint8)
    a[out] = (*INK, 255)
    # The first column is the outline. Colour the face and both rows below it together.
    three = np.arange(m.shape[1]) <= width
    for mask, cream, red in ((side, SIDE, RED_SIDE), (m, CREAM, RED), (m & ~np.roll(m, -1, 0), WARM, RED_EDGE)):
        a[mask] = (*cream, 255)
        a[mask & three] = (*red, 255)
    return Image.fromarray(a)


def reflection():
    """B: cream, warm enamel, then one soft reflection across the 3. Just 13 by 22 points change.
    Turn the cells on their sides so all 28 fit in the two gaps on the name's existing texture."""
    def ease(x):
        k = np.clip(x, 0, 1)
        return k * k * (3 - 2 * k)

    def mix(a, b, k):
        return a + (b - a) * k[..., None]

    # The endpoints are the colours actually shown by the picture chip.
    def displayed(rows):
        levels = np.arange(32) * 8 + np.arange(32) // 4
        # Exactly halfway between two steps, tools/pack.py rounds up.
        return levels[np.searchsorted((levels[1:] + levels[:-1]) / 2, rows, side='right')]

    face = grid(LETTERS['3'])
    h, w = face.shape
    assert (w, h + DEEP) == (13, 22)
    y, x = np.nonzero(face)
    edge = ~np.pad(face, ((0, 1), (0, 0)))[y + 1, x]
    layer = np.where(edge, 1, 0)
    # The two rows below a stroke take their light from the edge above them.
    side_y, side_x = np.tile(y[edge], 2), np.tile(x[edge], 2)
    below = np.r_[y[edge] + 1, y[edge] + 2]
    visible = ~np.pad(face, ((0, DEEP), (0, 0)))[below, side_x]
    row = np.r_[y, below[visible]]
    x = np.r_[x, side_x[visible]]
    y = np.r_[y, side_y[visible]]
    layer = np.r_[layer, np.full(len(row) - len(layer), 2)]
    cream = displayed([CREAM, WARM, SIDE])[layer]
    red = displayed([RED, RED_EDGE, RED_SIDE])[layer]
    warm = np.array([[255, 211, 149], [249, 172, 103], [159, 57, 33]])[layer]
    shine = np.array([[255, 245, 214], [255, 196, 134], [234, 115, 66]])[layer]
    plane = (x + .37 * y) / 19.03
    depth = np.array([0, .009, .023])[layer]
    strength = np.array([1, .63, .18])[layer]
    # The second bell is at picture 47 of the original 59.8261 Hz score.
    t = (47 + np.arange(28)[:, None]) / 60 - 47 / 59.8261
    base = mix(cream, warm, ease(t / .101))
    base = mix(base, red, ease((t - .062 * plane - depth) / (.261 - .014 * plane)))
    distance = np.abs(t - (.133 + .250 * plane))
    gloss = (.38 * (1 - ease(distance / .034)) + .15 * (1 - ease(distance / .067))) * strength
    cells = np.zeros((28, w, h + DEEP, 4), np.uint8)
    cells[:, x, row, :3] = np.rint(mix(base, shine, gloss))
    cells[:, x, row, 3] = 255

    def sheet(part, rows):
        return np.vstack([np.hstack(r) for r in np.split(part, rows)])

    return sheet(cells[:12], 2), sheet(cells[12:], 4)


def outlines():
    """Every edge of every letter as a row of points, the first at the lower left: (number of the letter, points)"""
    out = []
    for i, (x, m) in enumerate(letters()[0]):
        big = cv2.GaussianBlur(np.pad(m, 2).repeat(8, 0).repeat(8, 1).astype(np.float32), (0, 0), 5) > .5     # corners a little round
        found, _ = cv2.findContours(big.astype(np.uint8), cv2.RETR_CCOMP, cv2.CHAIN_APPROX_NONE)
        for c in found:
            c = cv2.approxPolyDP(c, 1.6, True)[:, 0] / 8 - 2 + 1 / 16
            c = np.roll(c, -int((c[:, 0] - c[:, 1]).argmin()), 0)
            out.append((i, np.vstack([c, c[:1]]) + (x, 0)))
    return out
