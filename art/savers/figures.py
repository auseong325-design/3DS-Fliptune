# SPDX-License-Identifier: MIT
"""Our own figures 0 to 9 for flaps, calendars and dials: one stroke of even width, drawn as paths, no font."""
import math
import numpy as np
from PIL import Image, ImageDraw

K = 8                                                        # drawn so many times larger


def arc(cx, cy, rx, ry, a, b, n=48, p=2.25):
    """Piece of a slightly squared ellipse, degrees, 0 = right, 90 = down."""
    out = []
    for i in range(n + 1):
        t = math.radians(a + (b - a) * i / n)
        c, s = math.cos(t), math.sin(t)
        out.append((cx + rx * math.copysign(abs(c) ** (2 / p), c), cy + ry * math.copysign(abs(s) ** (2 / p), s)))
    return out


def paths(ch, w, h, s):
    """Middle lines of a figure in a box w x h for the stroke s."""
    l, r, t, b, m = s / 2, w - s / 2, s / 2, h - s / 2, w / 2
    rx = m - s / 2
    up, lo = (h * .47 - s / 2) / 2, (h * .55 - s / 2) / 2    # radii of the upper and the lower bowl
    cu, cl = t + up, b - lo
    if ch == '0':
        return [arc(m, h / 2, rx, (b - t) / 2, 0, 361, 96)]
    if ch == '1':
        x = w * .60
        return [[(x, h), (x, 0)], [(x, t + s * .32), (w * .40, h * .185), (w * .14, h * .235)]]
    if ch == '2':
        ry = h * .30 - t
        top = arc(m, t + ry, rx, ry, 188, 372)
        x, y = top[-1]
        return [top + [(x - w * .06, y + h * .085), (x - w * .2, y + h * .2), (l + w * .085, b - h * .13), (l - w * .055, b)], [(0, b), (w, b)]]
    if ch == '3':
        return [arc(m, cu, rx * .93, up, 194, 450), arc(m, cl, rx, lo, -90, 170), [(m - w * .13, cu + up), (m + 1, cu + up)]]
    if ch == '4':
        x = w * .70
        return [[(x, h), (x, 0)], [(x, t * .3), (l * .9, h * .70)], [(0, h * .725), (w, h * .725)]]
    if ch == '5':
        ry = (h * .62 - s / 2) / 2
        return [[(w * .94, t), (w * .17, t)], [(w * .215, 0), (w * .15, h * .47)], arc(m, b - ry, rx, ry, 214, 528)[0:]]
    if ch in '69':
        ry = (h * .60 - s / 2) / 2
        bowl = arc(m, b - ry, rx, ry, 0, 361, 96)
        back = arc(m, h * .5, rx, h * .5 - t, 180, 334)
        out = [bowl, [(l, b - ry), (l, h * .5)] + back[1:]]
        return out if ch == '6' else [[(w - x, h - y) for x, y in p] for p in out]
    if ch == '7':
        return [[(0, t), (w, t)], [(r - w * .01, t * .4), (w * .62, h * .42), (w * .46, h * .70), (w * .39, h)]]
    return [arc(m, cu, rx * .90, up, 0, 361, 96), arc(m, cl, rx, lo, 0, 361, 96)]


def figure(ch, w, h, s, flat=.90):
    """Opacity 0..1, (h, w). `flat`: strokes that lie are thinner than strokes that stand, as in every good type."""
    W, H = round(w * K), round(h * K / flat)
    im = Image.new('L', (W, H), 0)
    d = ImageDraw.Draw(im)
    for p in paths(ch, w, h / flat, s):
        p = np.array(p) * K
        e = np.diff(p, axis=0)
        n = np.stack([-e[:, 1], e[:, 0]], 1) / np.maximum(np.hypot(*e.T), 1e-6)[:, None]
        if np.hypot(*(p[0] - p[-1])) < s * K / 4:            # closed: the seam is a joint like the others
            before, after = np.concatenate([n[-1:], n]), np.concatenate([n, n[:1]])
        else:
            before, after = np.concatenate([n[:1], n]), np.concatenate([n, n[-1:]])
        side = (before + after) * (s * K / 2 / np.maximum(1 + (before * after).sum(1), .5))[:, None]
        for i in range(len(e)):
            d.polygon([tuple(q) for q in (p[i] - side[i], p[i + 1] - side[i + 1], p[i + 1] + side[i + 1], p[i] + side[i])], fill=255)
    return np.asarray(im.resize((round(w), round(h)), Image.LANCZOS if h > 30 else Image.BOX), np.float32) / 255


def number(text, w, h, s, gap):
    """Several figures beside each other."""
    fig = [figure(c, w, h, s) for c in text]
    if len(fig) == 2 and text[0] == '1':
        gap = gap - round(w * .1)
    return np.concatenate([np.pad(f, ((0, 0), (0, gap if i < len(fig) - 1 else 0))) for i, f in enumerate(fig)], 1)


if __name__ == '__main__':
    import sys
    rows = [np.concatenate([np.pad(figure(c, w, h, s), 4) for c in '0123456789'], 1) for w, h, s in ((50, 84, 12), (34, 54, 8.5), (11, 17, 2.6))]
    wide = max(r.shape[1] for r in rows)
    im = np.concatenate([np.pad(r, ((0, 0), (0, wide - r.shape[1]))) for r in rows])
    im = Image.fromarray((im * 220 + 16).clip(0, 255).astype(np.uint8))
    im.resize((im.width * 2, im.height * 2), 0).save(sys.argv[1])
