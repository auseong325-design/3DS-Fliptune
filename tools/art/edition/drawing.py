# SPDX-License-Identifier: MIT
"""Small geometry helpers for the stereoscopic scenes. Coordinates in LCD points."""
from math import sin, cos, pi
from .paint import Sheet, alpha, blend


def curve(p, a, b, q, n=16):
    return [tuple(s**3*i + 3*s*s*t*j + 3*s*t*t*k + t**3*l
                  for i, j, k, l in zip(p, a, b, q))
            for h in range(n+1) for t in [h/n] for s in [1-t]]


def radial(x, y, r, count, rotation=-pi/2, inner=.48):
    return [(x+r*k*cos(a), y+r*k*sin(a))
            for i in range(2*count) for a in [rotation+i*pi/count]
            for k in [inner if i%2 else 1]]


def bolt(c, x, y, r, ink="344744"):
    c.circle(x, y+.42, r*1.15, ink)
    c.circle(x, y, r, ["fffcdd", "c5ac79", "897456"])
    c.line([(x-.5*r, y+.46*r), (x+.52*r, y-.46*r)], ink, max(.52, r*.25))


def petal(c, a, b, wide, color, curl=0, tip=.24):
    u, v = a
    x, y = b
    dx, dy = x-u, y-v
    w = wide / max(.001, (dx*dx+dy*dy)**.5)
    def coord(t, s):
        return u+t*dx-s*w*dy, v+t*dy+s*w*dx
    c.poly(curve(a, coord(.27, curl+1), coord(1-tip, curl+.71), b)
           + curve(b, coord(1-tip, curl-.7), coord(.27, curl-1), a), color)
