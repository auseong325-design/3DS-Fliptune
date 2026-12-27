# SPDX-License-Identifier: MIT
"""The lines the box is drawn with before it has colours, and its outline, both as the camera sees them.
A point is (x, y, z, when): 1/16 of a point of the screen, z behind the glass as in ft_draw, `when` in 1/1000 s."""
import numpy as np
import box as B, paint, word
from shape import hits, unit

STEP = .04


def ring(w, d, r, z, n=14):
    p, _ = B.ring(w, d, r, n)
    return np.column_stack([p, np.full(len(p), z)])


def circle(at, r, axis='x', n=72):
    t = np.arange(n) / n * 2 * np.pi
    a, b = r * np.cos(t), r * np.sin(t)
    o = np.zeros(n)
    return np.array(at) + np.stack({'x': (o, a, b), 'z': (a, b, o)}[axis], 1)


def dense(p, closed):
    out = []
    q = np.vstack([p, p[:1]]) if closed else np.asarray(p, float)
    for a, b in zip(q, q[1:]):
        k = max(1, int(np.linalg.norm(b - a) / STEP))
        out += [a + (b - a) * i / k for i in range(k)]
    return np.array(out if closed else out + [q[-1]])


class Seen:
    def __init__(self, cam, whole, glass, eyes):
        self.cam, self.glass, self.eyes = cam, glass, eyes
        self.a, self.e1, self.e2 = (v.astype(np.float32) for v in (whole[:, 0], whole[:, 1] - whole[:, 0], whole[:, 2] - whole[:, 0]))
        self.eye = cam.at + cam.axes[2] * cam.FAR

    def free(self, p, slack=.12):
        """Nothing between the eye and the point"""
        way = p - self.eye
        far = np.linalg.norm(way, axis=1)
        d = hits(np.tile(self.eye, (len(p), 1)).astype(np.float32), (way / far[:, None]).astype(np.float32), self.a, self.e1, self.e2)
        return d > far - slack

    def empty(self, xy):
        """Only the black ground at these points of the screen"""
        c = self.cam
        v = np.column_stack([(xy[:, 0] - 200) / 120 / c.f, (120 - xy[:, 1]) / 120 / c.f, np.full(len(xy), -1.)]) @ c.axes
        return hits(np.tile(self.eye, (len(xy), 1)).astype(np.float32), unit(v).astype(np.float32), self.a, self.e1, self.e2) > 1e8

    def flat(self, p):
        """On the screen, with the distance of its two pictures"""
        s = self.cam.screen(p)
        s[:, 2] = 120 * self.cam.f * self.eyes * (1 / self.glass - 1 / s[:, 2])
        return s


def strokes(cam):
    """name, begin, end (seconds), where the pen starts (a place in space), closed, points"""
    turn, move = B.lid_turn()
    lid = lambda p: np.asarray(p) @ turn.T + move
    w, d = B.W, B.D
    i, j = w - 2 * B.WALL, d - 2 * B.WALL
    x, y, z = B.DRUM_AT
    L, r = B.DRUM_L / 2 + .11, B.DRUM_R + .07
    wall, _ = B.ring(w, d, B.R, 40)
    place = cam.screen(np.column_stack([wall, np.full(len(wall), 1.)]))
    left, right, low = wall[place[:, 0].argmin()], wall[place[:, 0].argmax()], wall[place[:, 1].argmax()]
    up = lambda p, z0, z1: np.array([(*p, z0), (*p, z1)])
    comb = [(x - B.DRUM_L / 2 - .08, -2.40), (x + B.DRUM_L / 2 + .08, -2.40), (x + B.DRUM_L / 2 + .08, -1.44), (x - B.DRUM_L / 2 - .08, -1.44)]
    top = np.radians(62)                                # where the drum turns away from the eye
    out = [('foot', .00, .27, (*low, 0), True, ring(w, d, B.R, .05)),
           ('left', .17, .25, (*left, 0), False, up(left, .1, B.H - .1)), ('right', .22, .30, (*right, 0), False, up(right, .1, B.H - .1)),
           ('rim', .04, .33, (*low, B.H), True, ring(w, d, B.R, B.H)),
           ('mouth', .14, .40, (*low, B.H), True, ring(i, j, B.R - B.WALL, B.H)),
           ('lid', .13, .42, lid((-w / 2, d / 2, 0)), True, lid(ring(w, d, B.R, 0))),
           ('lidback', .18, .40, lid((-w / 2, d / 2, B.LID)), True, lid(ring(w, d, B.R, B.LID - .04))),
           ('lining', .24, .45, lid((-w / 2, d / 2, 0)), True, lid(ring(i, j, B.R - B.WALL, 0))),
           ('card', .30, .47, lid((-w / 2, d / 2, B.LID)), True, lid(ring(w - 3.1, d - 2.95, .22, B.LID - .53, 4))),
           ('drumL', .27, .42, (x - L, y, 0), True, circle((x - L, y, z), r)), ('drumR', .38, .48, (x + L, y, z + r), True, circle((x + L, y, z), r)),
           ('drum', .33, .44, (x - L, y, z + r), False, [(x + e * L, y + r * np.cos(top), z + r * np.sin(top)) for e in (-1, 1)]),
           ('comb', .30, .46, (*comb[0], z), True, [(*p, z - .02) for p in comb]),
           ('tips', .36, .47, (x - L, 0, z), False, [(comb[0][0], y - B.DRUM_R - .17, z), (comb[1][0], y - B.DRUM_R - .17, z)]),
           ('barrel', .26, .40, (-3.55, -2, 2.4), True, circle((-3.55, -.55, 2.40), .95, 'z')),
           ('clasp', .30, .42, (0, -d / 2 - .1, B.H), True,
            [(u, -d / 2 - .1, v) for u, v in ((-.5, B.H - .26), (.5, B.H - .26), (.5, B.H - .98), (-.5, B.H - .98))]),
           # the key, when the pen of the foot goes by behind it
           ('plate', .08, .20, (-w / 2, -.6, 1.62), True, circle(B.KEY_AT + (-.15, 0, 0), .42)),
           *(('shaft', .08, .15, (-w / 2, *q), False, [(-w / 2 - .15, *q), (-w / 2 - 1.05, *q)]) for q in ((-.49, 1.58), (-.71, 1.32)))]
    for t in range(B.TRACKS):                           # the teeth, one after the other
        q = x - B.DRUM_L / 2 + .34 + (B.DRUM_L - .68) * t / (B.TRACKS - 1)
        out.append(('tooth', .34 + .007 * t, .38 + .006 * t, (q, -1.44, z), False, [(q, -1.44, z), (q, y - B.DRUM_R - .17, z)]))
    c, s, face = B.W - 3.1, B.D - 2.95, B.LID - .54     # the tune: the outer lines of its staves and the stems
    sheet = lambda u, v: lid(((u / B.CARD[2] - .5) * c, (v / B.CARD[3] - .5) * s, face))
    for row, (low, high, marks) in enumerate(paint.staves()):
        for v in (low, high):
            out.append(('staff', .34 + .03 * row, .46 + .03 * row, sheet(paint.LEFT, v), False, [sheet(paint.LEFT, v), sheet(paint.RIGHT, v)]))
        for i, (u, foot, end) in enumerate(marks):
            out.append(('stem', .36 + .02 * row + .012 * i, .40 + .02 * row + .012 * i, sheet(u, foot), False, [sheet(u, foot), sheet(u, end)]))
    return out


def contour(seen, p):
    """The lines where a round part turns away from the eye, as rows of points"""
    pairs = [q for q in silhouette(seen, p)]
    rows = []
    while pairs:
        row = list(pairs.pop(0))
        grown = True
        while grown:
            grown = False
            for i, (a, b) in enumerate(pairs):
                for u, v in ((a, b), (b, a)):
                    if np.linalg.norm(row[-1] - u) < .01:
                        row.append(v)
                    elif np.linalg.norm(row[0] - u) < .01:
                        row.insert(0, v)
                    else:
                        continue
                    pairs.pop(i)
                    grown = True
                    break
                if grown:
                    break
        rows.append(np.array(row))
    return rows


def along(p):
    """The length of a row of points up to each of them"""
    return np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p[:, :2], axis=0), axis=1))])


def thin(p, off):
    """Leaves out what lies on the way anyway (Douglas and Peucker)"""
    if len(p) < 3:
        return p
    a, b = p[0, :2], p[-1, :2]
    n = np.array((-(b - a)[1], (b - a)[0])) / max(np.linalg.norm(b - a), 1e-6)
    far = np.abs((p[:, :2] - a) @ n) if np.linalg.norm(b - a) > .01 else np.linalg.norm(p[:, :2] - a, axis=1)
    k = far.argmax()
    if far[k] < off or not 0 < k < len(p) - 1:
        return p[[0, -1]]
    return np.vstack([thin(p[:k + 1], off)[:-1], thin(p[k:], off)])


def pens(s, ok, closed, home):
    """From the place next to `home` both ways, until all of the stroke is drawn: rows of its points in the order of the pen.
    The two pens of a closed one meet half way, or in the middle of a long piece that is hidden (not `ok`): else one of them
    would come out of there with nothing around it."""
    k = int(np.linalg.norm(s[:, :2] - home[:2], axis=1).argmin())
    if not closed:
        return np.arange(k, len(s)), np.arange(k, -1, -1)
    way = np.roll(np.arange(len(s)), -k)
    way = np.append(way, way[0])
    w = along(s[way])
    edge = np.flatnonzero(np.diff(np.concatenate([[1], ok[way], [1]])))
    dark = max(((w[min(b, len(w) - 1)] - w[a], w[min(b, len(w) - 1)] + w[a]) for a, b in zip(edge[::2], edge[1::2])), default=(0, 0))
    half = int(np.searchsorted(w, (dark[1] if dark[0] > 12 else w[-1]) / 2))
    return way[:half + 1], way[half:][::-1]


def runs(seen, key):
    """Every visible piece of a stroke, from where the pen comes to where it goes. Behind something the pen moves on unseen: what
    comes out on the other side comes later."""
    out = []
    plate = B.KEY_AT[0] - .3                            # its plate and shaft are strokes of their own
    bow = [('key', .15, .42, B.KEY_AT + (-1.0, 0, .2), False, q) for q in contour(seen, key) if len(q) > 3 and q[:, 0].max() < plate]
    for name, begin, end, start, closed, points in strokes(seen.cam) + bow:
        p = dense(points, closed)
        ok, s = seen.free(p, .5 if name == 'drum' else .12), seen.flat(p)      # its pins stand in the way
        pieces, away = [], []
        for way in pens(s, ok, closed, seen.flat(np.array([start], float))[0]):
            q, w = s[way], along(s[way])
            edge = np.flatnonzero(np.diff(np.concatenate([[0], ok[way], [0]])))
            for a, b in zip(edge[::2], edge[1::2]):
                if b - a > 3 and w[b - 1] - w[a] > 1:
                    pieces.append(q[a:b]), away.append(w[a:b])
        if not pieces:
            print('nowhere to be seen:', name)
            continue
        least, most = min(w[0] for w in away), max(w[-1] for w in away)
        for q, w in zip(pieces, away):
            way = np.clip((w - least) / (most - least), 0, 1)
            when = begin + (end - begin) * (1 - (1 - way) ** (1 / 1.5))         # quick at first, slower at the end
            q = np.column_stack([q, when * 1000])
            out.append(np.vstack([thin(q[k:k + 61], .12)[:-1] for k in range(0, len(q) - 1, 60)] + [q[-1:]]))
    return out


def name():
    """The edges of the letters of the name, one letter after the other"""
    out = []
    for i, p in word.outlines():
        way = along(p)
        out.append(np.column_stack([p, np.zeros(len(p)), 90 + 26 * i + 170 * way / way[-1]]))
    return out


def silhouette(seen, whole):
    """Edges between a side that is seen and one that is not"""
    near = np.round(whole.reshape(-1, 3), 3)
    _, name = np.unique(near, axis=0, return_inverse=True)
    name = name.reshape(-1, 3)
    n = np.cross(whole[:, 1] - whole[:, 0], whole[:, 2] - whole[:, 0])
    front = ((seen.eye - whole.mean(1)) * n).sum(1) > 0
    sides = {}
    for t in range(len(whole)):
        for i in range(3):
            j = (i + 1) % 3
            sides.setdefault(tuple(sorted((name[t, i], name[t, j]))), []).append((front[t], whole[t, i], whole[t, j]))
    return [e[0][1:] for e in sides.values() if any(f for f, _, _ in e) and not all(f for f, _, _ in e)]


def outline(seen, whole):
    """Pieces of the edge between the box and the black ground: (x, y, z) twice"""
    out = []
    for a, b in silhouette(seen, whole):
        k = max(2, int(np.linalg.norm(b - a) / .05))
        p = a + (b - a) * (np.arange(k) + .5)[:, None] / k
        s = seen.flat(p)
        m = s[-1, :2] - s[0, :2]
        m = np.array((-m[1], m[0])) / max(np.linalg.norm(m), 1e-6)
        ok = seen.free(p, .3) & (seen.empty(s[:, :2] + m * .7) | seen.empty(s[:, :2] - m * .7))
        edge = np.flatnonzero(np.diff(np.concatenate([[0], ok, [0]])))
        for i, j in zip(edge[::2], edge[1::2]):
            q = seen.flat(np.array([a + (b - a) * i / k, a + (b - a) * j / k]))
            if np.linalg.norm(q[1, :2] - q[0, :2]) > .3:
                out.append(q)
    return np.array(out)
