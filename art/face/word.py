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
       #####
   #########
   ########
   #########
       #####
        ####
        ####
        ####
        ####
       #####
############
###########
##########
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
    """The name with its lacquer and an outline of one point all round"""
    m = np.pad(ink(), 1)
    down = lambda a, n: np.vstack([np.zeros((n, a.shape[1]), bool), a[:-n]])
    side = m | down(m, 1) | down(m, 2)
    out = side.copy()
    for axis in (0, 1):
        out |= np.roll(side, 1, axis) | np.roll(side, -1, axis)
    a = np.zeros((*m.shape, 4), np.uint8)
    for where, c in ((out, INK), (side, SIDE), (m, CREAM), (m & ~np.roll(m, -1, 0), WARM)):
        a[where] = (*c, 255)
    return Image.fromarray(a)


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
