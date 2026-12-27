# SPDX-License-Identifier: MIT
"""Signs drawn by hand for the pictures that titles have in them now and then, in one colour and at the size of each font. For
tools/font.py; which picture becomes which sign is in crates/draw/src/near.rs."""
import numpy as np

SIZES = dict(small=9, body=11, title=13)                    # how high a sign is
FIRE, FACE, SMILE = 0xE000, 0xE001, 0xE002                  # of our own: a fire, a face without a name for all the others, one that smiles


def art(*rows):
    w = max(map(len, rows))
    return np.array([[c == '#' for c in r.ljust(w, '.')] for r in rows]).astype(int)


def mirrored(*rows):
    """The left half with the middle column, and the upper half with the middle row"""
    a = art(*rows)
    a = np.concatenate([a, a[:, -2::-1]], 1)
    return np.concatenate([a, a[-2::-1]])


def moon(n):
    y, x = np.mgrid[:n, :n] - (n - 1) / 2
    r = n / 2
    return (np.hypot(x, y) < r).astype(int) * (np.hypot(x - n * .3, y + n * .12) >= r * .86)


def face(n):
    y, x = np.mgrid[:n, :n] - (n - 1) / 2
    d = np.hypot(x, y)
    a = ((d < n / 2) & (d >= n / 2 - 1.05)).astype(int)
    eye = n // 2 - n // 5
    a[n // 2 - n // 6 - (n > 9):n // 2 + 1, [eye, n - 1 - eye]] = 1
    return a


def smile(n):
    a, low, side = face(n), n * 2 // 3, n // 2 - n // 4
    a[low, [side, n - 1 - side]] = 1
    a[low + 1, side + 1:n - 1 - side] = 1
    return a


def signs(n):
    snow = {9: mirrored('....#', '.#.##', '..#.#', '.#.##', '#####'),
            11: mirrored('.....#', '.#..##', '..#..#', '...#.#', '.#..##', '######'),
            13: mirrored('......#', '.#..#.#', '..#..##', '...#..#', '.#..#.#', '..#..##', '#######')}[n]
    flower = {9: mirrored('..##.', '.####', '#####', '####.', '.##..'),
              11: mirrored('..###.', '.#####', '######', '######', '.####.', '..##..'),
              13: mirrored('..####.', '.######', '#######', '#######', '#######', '.####..', '..###..')}[n]
    sun = {9: mirrored('....#', '.#...', '...##', '..###', '#.###'), 11: mirrored('.....#', '.....#', '..#...', '....##', '...###', '##.###'),
           13: mirrored('......#', '......#', '..#....', '.......', '.....##', '....###', '##..###')}[n]
    fire = {9: art('...#....', '...##...', '.#.###..', '.#####.#', '########', '###.####', '##...###', '##...##.', '.##.##..'),
            11: art('....#.....', '....##....', '...####...', '.#.####.#.', '.#########', '##########', '####.#####', '###...####', '##.....###',
                    '.##...###.', '..##.###..'),
            13: art('....#......', '....##.....', '....###....', '...#####...', '.#.#####.#.', '.##########', '###########', '#####.#####',
                    '####...####', '###.....###', '###.....###', '.###...###.', '..###.###..')}[n]
    sparkles = {9: art('.......#.', '...#..###', '...#...#.', '..###....', '#######..', '..###....', '...#...#.', '...#.....'),
                11: art('.........#.', '....#...###', '....#....#.', '....#......', '...###.....', '#########..', '...###.....', '....#......',
                        '....#....#.', '....#......'),
                13: art('..........#..', '..........#..', '....#...#####', '....#.....#..', '....#.....#..', '...###.......', '#########....',
                        '...###.......', '....#.....#..', '....#....###.', '....#.....#..')}[n]
    return {0x2600: sun, 0x263E: moon(n), 0x2744: snow, 0x273F: flower, 0x2728: sparkles, FIRE: fire, FACE: face(n), SMILE: smile(n)}
