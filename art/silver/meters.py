# SPDX-License-Identifier: MIT
"""Recessed stereo monitor and replaceable fader plate. Positions in silver.rs."""
import numpy as np
from panel import WHITE, brushed, clip, done, grid, lcd, paint, screw, stamp
from shelf import status


def analyser():
    a, (x, y) = brushed(416, 240, 105), grid(416, 240)
    x -= 8
    status(a, x, y)
    for u in (6, 394):
        for v in (33, 231):
            screw(a, x, y, u, v, u+.23*v)
    for v in (35, 76):
        lcd(a, x, y, (14, v, 345, v+36), 4)
        # Fiducials on the rim of each channel, outside the trace.
        ticks = np.mod(x-41., 12.)
        center = v+18.
        mark = (x>=41) * (x<=330) * (ticks<1)
        paint(a, 0x878e77, (.38*mark) * clip(2.-np.abs(y-center)))
        paint(a, 0x485835, .66*mark*((y==v+4.5)|(y==v+31.5)))
        stamp(a, x, y, (35, v+4, 36, v+32), 0x9ca28c)
        stamp(a, x, y, (36, v+4, 37, v+32), WHITE, opacity=.62)
        # The three columns behind the smoked level windows are deliberately dark at rest.
        stamp(a, x, y, (349, v, 386, v+37), WHITE, 4)
        stamp(a, x, y, (349, v, 386, v+36), 0x525c60, 4)
        stamp(a, x, y, (350, v+1, 385, v+35), 0x202832, 3)
        for j in range(3):
            for k in range(7):
                u, z = 353 + 10*j, v+29-k*4
                stamp(a, x, y, (u, z, u+8, z+3), 0x47525d)
    lcd(a, x, y, (14, 119, 386, 228), 5)
    for k in range(22):
        v = 216 - 4*k
        for u in (20, 374):
            n=6 if k%5==0 else 3
            stamp(a, x, y, (u+(6-n if u==20 else 0), v, u+(6 if u==20 else n), v+1), 0x607049)
    # Unlit electrodes, a space for the held peak on top of every column.
    m = (x>=32)*(x<368)*(y>=130)*(y<218)*(np.mod(x-32,14)<11)*(np.mod(218-y,4)<3)
    paint(a, 0x7a8864, m*.21)
    for u in range(37, 368, 14):
        stamp(a, x, y, (u-1, 220, u+1, 223), 0x879172)
    return done(a)


def sliders():
    a, (x, y) = brushed(304, 142, 99), grid(304, 142)
    lcd(a, x, y, (1, 1, 303, 141), 4., slope=0.)
    for i in range(10):
        u = 17 + 30*i
        for k in range(9):
            v = 15 + k*12
            n = 11 if k==4 else 8 if not k%2 else 6
            stamp(a, x, y, (u-n, v+1, u+n, v+2), WHITE, opacity=.58)
            stamp(a, x, y, (u-n, v, u+n, v+1), 0x6a735c if k!=4 else 0x354328)
        stamp(a, x, y, (u-3, 11, u+3, 117), WHITE, 2)
        stamp(a, x, y, (u-3, 10, u+3, 115), 0x60694d, 2)
        stamp(a, x, y, (u-2, 11, u+2, 114), 0x242f23, 1)
        stamp(a, x, y, (u-1, 12, u+1, 113), 0x4e573e, .8)
    return done(a)


def meter_parts(g):
    g.sprite('MONITOR', analyser(), fmt='etc1')
    # Eight identical centre rails share a strip of green glass.
    plate = sliders()
    for name, part in [('LEFT', plate[:, :32]), ('RAIL', plate[:, 32:62]), ('RIGHT', plate[:, 272:])]:
        g.sprite('FADER_'+name, part, fmt='etc1')
    # The monitor reveals as many rows of the strip as the band calls for.
    bank = np.zeros((88, 11, 4), np.uint8)
    bank[..., :3] = (36, 50, 34)
    bank[:8, :, :3] = (70, 99, 76)
    bank[..., 3] = np.where(np.arange(88)[:, None] % 4, 255, 0)
    g.sprite('ELECTRODE', bank, fmt='rgba8')
