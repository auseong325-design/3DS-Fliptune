# SPDX-License-Identifier: MIT
"""Makes assets/fonts/{small,body,bold,title,pen}.ftf out of the TrueType files in the folder fonts beside this one, and more-{small,body,
title,pen}.ftf with the letters that these lack out of what tools/fonts.sh has fetched. What lang/*.tsv is written with goes into
the first files. docs/FONTS.md says what is in them.

    python3 tools/font.py                   with Pillow, NumPy, OpenCV and fontTools

The layout of the files is described at the head of crates/draw/src/text.rs. The Galmuri fonts are drawn at the size where one
of their squares is one point; Nanum Pen at 22 points with a little more weight (0.35), as in the mock-ups.
"""
import io, struct, sys, unicodedata, zlib
from pathlib import Path
import numpy as np
from fontTools.ttLib import TTFont
from PIL import Image, ImageDraw, ImageFilter, ImageFont
import fontpen, fontsigns, fontsrc, fontworld

ROOT = Path(__file__).resolve().parent.parent
#            file, size, kilobytes at most
FONTS = dict(small=('Galmuri9', 10, 500), body=('Galmuri11', 12, 500), bold=('Galmuri11-Bold', 12, 500),
             title=('Galmuri14', 15, 500), pen=('NanumPen', 22, 3000))
SOURCES = next(p / 'fonts' for p in ROOT.parents if (p / 'fonts/NanumPen.ttf').exists())
MOST = 28                                                   # largest side of a letter; the pages have no larger cells
FAR = 0xE100                                                # codes in the second files for letters beyond U+FFFF, see text.rs
# drawn as another letter when the font lacks them
SAME = {0xA0: 0x20, 0x2764: 0x2665, 0x2212: 0x2D, 0x2010: 0x2D, 0x2011: 0x2D, 0x2015: 0x2014, 0x22EF: 0x2026, 0x2027: 0xB7, 0x2219: 0xB7,
        0x2B50: 0x2605, 0x2BB: 0x2018, 0x2BC: 0x2019, 0x9AD9: 0x9AD8, 0x6FF5: 0x6FF1}
# never seen, not even as a box: control characters, marks for joining, direction and variants, and accents that found no letter
SILENT = [*range(1, 0x20), *range(0x7F, 0xA0), 0xAD, *range(0x300, 0x350), *range(0x591, 0x5BE), 0x5BF, 0x5C1, 0x5C2, 0x5C4, 0x5C5, 0x5C7, *range(0x610, 0x61B), 0x61C,
          *range(0x64B, 0x660), 0x670, *range(0x6D6, 0x6DD), *range(0x6DF, 0x6E5), 0x6E7, 0x6E8, *range(0x6EA, 0x6EE), 0x115F, *range(0x1160, 0x1200), 0x180E,
          *range(0x200B, 0x2010), *range(0x2028, 0x202F), *range(0x2060, 0x2070), *range(0x20D0, 0x20F1), *range(0xFE00, 0xFE10), 0xFEFF]
SPACES = {9: 1, 0x2000: .5, 0x2001: 1, 0x2002: .5, 0x2003: 1, 0x2004: .33, 0x2005: .25, 0x2006: .17, 0x2007: .5, 0x2008: .25, 0x2009: .2,
          0x200A: .1, 0x202F: .2, 0x205F: .22, 0xFFA0: .5}


def mended(path):
    """Nanum Pen, its outlines all running the way that belongs to what they are: clockwise around ink, the other way around a hole.
    In some 600 letters (중, 꿈, 녕, 든) single strokes run the wrong way, or share a part that does. Filled they look the same, but the extra weight made
    them thinner instead of thicker."""
    tt = TTFont(path)
    glyf = tt['glyf']

    def ring(at, on):
        """The outline as a polygon"""
        out, n = [], len(at)
        for i in range(n):
            a, b, c = at[i - 1], at[i], at[(i + 1) % n]
            if on[i]:
                out.append(b)
            else:                                           # a curve: from the point before it, or halfway to another one like it
                a, c = a if on[i - 1] else (a + b) / 2, c if on[(i + 1) % n] else (b + c) / 2
                out += [a * (1 - t) ** 2 + b * 2 * t * (1 - t) + c * t * t for t in (0, .25, .5, .75, 1)]
        return np.array(out)
    area = lambda r: (r[:, 0] * np.roll(r[:, 1], -1) - np.roll(r[:, 0], -1) * r[:, 1]).sum() / 2

    def winding(p, r):
        a, b = r, np.roll(r, -1, 0)
        side = (b[:, 0] - a[:, 0]) * (p[:, None, 1] - a[:, 1]) - (p[:, None, 0] - a[:, 0]) * (b[:, 1] - a[:, 1])
        up = (a[:, 1] <= p[:, None, 1]) & (b[:, 1] > p[:, None, 1]) & (side > 0)
        down = (a[:, 1] > p[:, None, 1]) & (b[:, 1] <= p[:, None, 1]) & (side < 0)
        return up.sum(1).astype(int) - down.sum(1)
    turned = 0
    for name in tt.getGlyphOrder():
        g = glyf[name]
        if g.numberOfContours <= 0:
            continue
        ends = [0] + [e + 1 for e in g.endPtsOfContours]
        parts = [slice(a, b) for a, b in zip(ends, ends[1:]) if b - a > 2]
        at, on = np.array(g.coordinates, float), np.array(g.flags) & 1
        rings = [ring(at[s], on[s]) for s in parts]
        wrong = []
        for s, r in zip(parts, rings):
            along = np.roll(r, -1, 0) - r
            long = np.hypot(*along.T)
            some = np.argsort(-long)[:9]
            some = some[long[some] > 0]
            way = area(r)
            if way == 0 or not len(some):
                continue
            normal = np.stack([-along[some, 1], along[some, 0]], 1) / long[some, None] * np.sign(way)
            inside = r[some] + along[some] / 2 + 2 * normal
            ink = np.mean(sum(winding(inside, q) for q in rings) != 0) > .5
            if ink == (way > 0):
                wrong.append(s)
        for s in wrong:
            g.coordinates[s] = list(g.coordinates[s])[::-1]
            g.flags[s] = g.flags[s][::-1]
        if wrong:
            turned += 1
            g.removeHinting()
    print(f'{turned} shapes of {Path(path).name} have strokes that ran the wrong way')
    out = io.BytesIO()
    tt.save(out)
    out.seek(0)
    return out


class Letters:
    """Pictures of the letters of one font: {code: (points 0..top, x, y, advance)}, y from the top of the line."""

    def __init__(self, name, bare=False):
        file, self.size, self.limit = FONTS[name]
        path = str(SOURCES / f'{file}.ttf')
        self.pen = name == 'pen'
        self.font, tt = ImageFont.truetype(mended(path) if self.pen else path, self.size), TTFont(path)
        self.tt, self.names = tt, tt.getBestCmap()
        h = tt['hhea']
        self.foot = round(h.ascent * self.size / tt['head'].unitsPerEm)
        self.line = (h.ascent - h.descent + h.lineGap) * self.size // tt['head'].unitsPerEm
        self.all = {}
        codes = [c for c in sorted(tt.getBestCmap()) if (0x20 <= c < 0xE000 or 0xF900 <= c < 0xFFFE) and c not in SILENT]
        for c in codes:
            self.all[c] = self.draw(chr(c))
        if name == 'body':                                  # the others fall back to it
            self.all.update({c: (np.zeros((0, 0), int), 0, 0, 0) for c in SILENT})
        self.all.update({c: (np.zeros((0, 0), int), 0, 0, max(1, round(k * self.size))) for c, k in SPACES.items()})
        if bare:
            return
        if self.pen:
            self.missing()
        if name in fontsigns.SIZES:
            for c, a in fontsigns.signs(fontsigns.SIZES[name]).items():
                self.all.setdefault(c, (a, 0, self.foot - fontsigns.SIZES[name] + (fontsigns.SIZES[name] - a.shape[0]) // 2, a.shape[1] + 1))
        if name == 'title':
            self.scripts()
        if not self.pen:
            self.kin()
        if name in ('small', 'body', 'title'):              # Bold takes them from Body and makes them bold itself
            for c, (a, x, y, step) in fontworld.scripts(name).items():
                self.all.setdefault(c, (a, x, y + self.foot, step))
        if not self.pen:                                    # `…` stands on the line, `⋯` half as high: turn.rs picks it beside Korean, Chinese, Japanese
            a, x, y, step = self.all[0x2026]
            self.all[0x22EF], self.all[0x2026] = (a, x, y, step), (a, x, self.foot - a.shape[0], step)
        first = {0x1100 + i: ord(c) for i, c in enumerate('ㄱㄲㄴㄷㄸㄹㅁㅂㅃㅅㅆㅇㅈㅉㅊㅋㅌㅍㅎ')}
        for c, like in {**SAME, **first}.items():           # a syllable written apart is as wide as its first letter: text.rs joins them
            if c not in self.all and like in self.all:
                self.all[c] = self.all[like]
        self.top = self.all[ord('가')][2]

    def missing(self):
        """What Nanum Pen lacks, put together from what it has: letters with accents, dashes, dots. Marks for music and the like
        come from Galmuri 14 with its squares melted together; other scripts stay with Galmuri 11."""
        paper = lambda *put: self.cut(np.maximum.reduce([np.pad(a, ((32 + y, 64 - y - a.shape[0]), (32 + x, 64 - x - a.shape[1])))
                                                         for a, x, y in put]))
        ink = lambda c: self.all[ord(c)]
        dot, dx, dy, dstep = ink('.')
        put = lambda c, a, x, y, step: self.all.setdefault(ord(c), (*paper((a, x, y)), step))
        self.all[0x2026] = (*paper(*((dot, dx + i * dstep, dy) for i in range(3))), 3 * dstep)
        put('·', dot, dx + 1, dy - 6, dstep + 2), put('・', dot, dx + 4, dy - 6, 2 * dstep)
        put('•', scaled(dot, 1.6, 1.6), dx, dy - 7, dstep + 3)
        dash, x, y, step = ink('-')
        put('–', scaled(dash, 1.5, 1), x, y, round(step * 1.4)), put('—', scaled(dash, 2.4, 1), x, y, round(step * 2.2))
        grave, hat, tilde, ring, comma = (scaled(ink(c)[0], k, k) for c, k in (('`', 1), ('^', .8), ('~', .7), ('°', .8), (',', .8)))
        two = np.pad(dot, ((0, 0), (0, dot.shape[1] + 1)))
        two[:, -dot.shape[1]:] = dot
        above = {0x300: grave, 0x301: grave[:, ::-1], 0x302: hat, 0x303: tilde, 0x304: scaled(dash, .9, .8), 0x306: hat[::-1],
                 0x307: dot, 0x308: two, 0x30A: ring, 0x30B: np.concatenate([grave[:, ::-1]] * 2, 1), 0x30C: hat[::-1],
                 0x309: scaled(ink('?')[0][:-dot.shape[0] - 2], .5, .45)}
        horn = scaled(ink(',')[0], .9, .9)
        below = {0x326: comma, 0x327: comma, 0x328: comma[:, ::-1], 0x323: dot}
        for c in [*range(0xC0, 0x180), 0x1A0, 0x1A1, 0x1AF, 0x1B0, *range(0x218, 0x21C), *range(0x1E00, 0x1E9A), *range(0x1EA0, 0x1EFA)]:
            base, *marks = map(ord, unicodedata.normalize('NFD', chr(c)))
            if not marks or base not in self.all or any(m not in above and m not in below and m != 0x31B for m in marks):
                continue
            a, x, y, step = self.all[base]
            if chr(base) in 'ij' and marks[0] in above:     # without its dot
                gap = 2 + int(a[2:a.shape[0] // 2].sum(1).argmin())
                a, y = a[gap:], y + gap
            parts, top, middle, beside = [(a, x, y)], y, x + a.shape[1] / 2, None
            for m in marks:
                k = above.get(m, below.get(m))
                if m == 0x31B:                              # the horn, on the right shoulder
                    parts.append((horn, x + a.shape[1] - 2, y - 2))
                    step += 1
                    continue
                if beside and m in above:                   # two storeys need too much room
                    parts.append((scaled(k, .85, .85), *beside))
                    continue
                at = max(top - 1 - k.shape[0], -3) if m in above else self.foot - 2
                left = round(middle - k.shape[1] / 2)
                parts.append((k, left, at))
                if m in above:
                    top, beside = at, (left + k.shape[1] - 1, max(at - 2, -3)) if m in (0x302, 0x306) else None
            self.all[c] = (*paper(*parts), step)
        for c, (l, r, lap) in {0xC6: 'AE4', 0xE6: 'ae3', 0x152: 'OE4', 0x153: 'oe3'}.items():
            (a, x, y, step), (b, u, v, more) = ink(l), ink(r)
            self.all[c] = (*paper((a, x, y), (b, step - int(lap) + u, v)), step + more - int(lap))
        slash, bar = scaled(ink('/')[0], .8, .8), scaled(dash, .9, .8)
        for c, like, k, x, y in ((0xD8, 'O', slash, 2, 2), (0xF8, 'o', slash, 0, 5), (0x141, 'L', bar, 0, 7), (0x142, 'l', bar, 0, 7),
                                 (0x110, 'D', bar, -2, 7), (0xD0, 'D', bar, -2, 7), (0x111, 'd', bar, 3, 4), (0x126, 'H', bar, 2, 8),
                                 (0x127, 'h', bar, 0, 5)):
            a, u, v, step = ink(like)
            self.all[c] = (*paper((a, u, v), (k, x, y)), step)
        a, x, y, step = ink('i')
        gap = 2 + int(a[2:a.shape[0] // 2].sum(1).argmin())
        put('ı', a[gap:], x, y + gap, step)
        a, x, y, step = ink('e')
        put('ə', a[::-1, ::-1], x, y, step), put('Ə', scaled(a[::-1, ::-1], 1.2, 1.25), x, self.foot - round(a.shape[0] * 1.25), step + 2)
        for c, like in ('¿?', '¡!'):
            a, x, y, step = ink(like)
            put(c, a[::-1, ::-1], x, y + 4, step)
        for c, like in ('ªa', 'ºo'):
            a, x, y, step = ink(like)
            put(c, scaled(a, .65, .6), x, ink('A')[2], round(step * .7))
        a, x, y, step = ink(',')
        put('‚', a, x, y, step), put('„', *paper((a, x, y), (a, x + a.shape[1] + 1, y)), step + a.shape[1] + 1)
        for c, like in ('‹<', '›>', '«<', '»>'):
            a, x, y, step = ink(like)
            a = scaled(a, .55, .7)
            two = (c in '«»') * (a.shape[1] + 1)
            put(c, *paper((a, x, self.foot - 2 - a.shape[0]), (a, x + two, self.foot - 2 - a.shape[0])), a.shape[1] + two + 2)
        for c in map(ord, 'ßþðÞ'):                          # shapes that nothing here resembles
            a, x, y, step = fontpen.written('Mynerve-Regular', c, 19, 0, 1, .3, 0)
            put(chr(c), a, x, y + self.foot, step)
        self.all[0x1E9E] = self.all[0xDF]
        soft = Letters('title')
        for c in '♪♫♬♩♥♡★☆♠♣♦♢→←↑↓↔○●□■△▲▽▼◇◆◎※〜「」『』。':
            a, x, y, step = soft.all[ord(c)]
            a = melted(a)
            put(c, a, x, y + self.foot - soft.foot, step)

    def scripts(self):
        """What Galmuri 14 lacks and whole names are written with: Vietnamese and other letters with accents, put together from its
        own; Cyrillic and Greek, where they do not look like a Latin letter, from Galmuri 11, made two or three rows higher and a
        column wider by laying straight pieces twice: they then have the height of the Latin ones. What Galmuri 11 lacks too is
        from Unifont."""
        paper = lambda *put: self.cut(np.maximum.reduce([np.pad(a, ((32 + y, 64 - y - a.shape[0]), (32 + x, 64 - x - a.shape[1])))
                                                         for a, x, y in put]))
        has = lambda c: self.all.get(ord(c))

        def mark(whole, base):
            (a, x, y, _), (b, u, v, _) = has(whole), has(base)
            full = np.zeros((40, 40), int)
            full[10 + y:10 + y + a.shape[0], 10 + x:10 + x + a.shape[1]] = a
            full[10 + v:10 + v + b.shape[0], 10 + u:10 + u + b.shape[1]] -= b
            return fontsrc.cut(np.maximum(full, 0), 0, 0, 0)[0]
        dot = has('.')[0]
        above = {0x301: mark('á', 'a'), 0x300: mark('à', 'a'), 0x302: mark('â', 'a'), 0x303: mark('ã', 'a'), 0x304: mark('ā', 'a'),
                 0x306: mark('ă', 'a'), 0x307: mark('ė', 'e'), 0x308: mark('ä', 'a'), 0x30A: mark('å', 'a'), 0x30B: mark('ő', 'o'),
                 0x30C: mark('ě', 'e'), 0x309: fontsigns.art('##.', '..#', '.#.'), 0x30F: mark('ő', 'o')[:, ::-1], 0x311: mark('ă', 'a')[::-1]}
        above[0x342], above[0x313] = above[0x303], fontsigns.art('.#', '#.')
        above[0x314] = above[0x313][:, ::-1]
        below = {0x323: dot[-1:], 0x331: np.ones((1, 5), int), 0x32D: above[0x302], 0x330: above[0x303], 0x324: above[0x308],
                 0x325: above[0x30A], 0x326: fontsigns.art('.#', '#.'), 0x327: fontsigns.art('.#.', '..#', '##.'),
                 0x328: fontsigns.art('.#', '#.', '##'), 0x32E: above[0x306]}

        latin = dict(zip('АВЕЅІЈКМНОРСТХаеорсухѕіјԁһԛԝӀΑΒΕΖΗΙΚΜΝΟΡΤΥΧο', 'ABESIJKMHOPCTXaeopcyxsijdhqwlABEZHIKMNOPTYXo'))
        for c, like in latin.items():
            self.all.setdefault(ord(c), has(like))
        self.all.setdefault(0x131, has('ı') or has('i'))
        wide, body = 'ΘΞЖШЩЮФЫЪМДЛмшщжюфыъдлψωφΨΩΦ', Letters('body', bare=True)
        for c in sorted(fontsrc.SCRIPTS['키릴 문자와 보충'] | fontsrc.SCRIPTS['그리스 문자'] | {0x1E9E}):
            if c in self.all or c in SILENT or unicodedata.combining(chr(c)) or len(unicodedata.normalize('NFD', chr(c))) > 1:
                continue
            if c in body.all:
                a, x, y, step = body.all[c]
                high = body.foot - y                        # 8 and 11 points there are 10 and 14 here
                rows, cols = 0 if high < 7 or a.shape[0] < 7 else 3 if high > 9 else 2, int(chr(c).isupper() or a.shape[1] > 8)
                self.all[c] = grown(a, rows, cols, high), x, self.foot - high - rows, step + cols
                continue
            a, x, y, step = fontsrc.unifont()[c]
            if a.size:
                rows = 0 if y > -7 or a.shape[0] < 7 else 3 if chr(c).isupper() else 2
                self.all[c] = grown(a, rows, chr(c) in wide, -y), x + 1, self.foot + y - rows, step + 1 + (chr(c) in wide)

        def joined(c):
            base, *marks = map(ord, unicodedata.normalize('NFD', chr(c)))
            if not marks or base not in self.all or any(m not in above and m not in below and m != 0x31B for m in marks):
                return
            a, x, y, step = self.all[base]
            if base in map(ord, 'ijіј') and marks[0] in above:
                a, y = a[3:], y + 3                         # without its dot
            parts, top, middle, foot, hat = [(a, x, y)], y, x + (a.shape[1] - 1) / 2, max(self.foot, y + a.shape[0]), None
            for m in marks:
                k = above.get(m, below.get(m))
                if m == 0x31B:                              # the horn, on the right shoulder
                    right = x + a.shape[1] - (chr(base) in 'oO')
                    parts.append((fontsigns.art('.#', '.#', '#.'), right, y - 1))
                    step += 1
                elif m in below:
                    parts.append((k, round(middle - (k.shape[1] - 1) / 2), foot + (m != 0x327 and m != 0x328)))
                    foot += k.shape[0] + 1
                elif hat and m in (0x300, 0x301, 0x309):    # beside the hat and not over it: two storeys need too much room
                    parts.append((k, hat, top - 1))
                else:
                    at = top - 1 - k.shape[0]
                    left = round(middle - (k.shape[1] - 1) / 2)
                    parts.append((k, left, at))
                    top, hat = at, left + k.shape[1] + (m == 0x306) if m in (0x302, 0x306) else None    # clear of the arms of a breve
            left = min(p[1] for p in parts)
            self.all[c] = (*paper(*((a, x - min(left, 0), y) for a, x, y in parts)), step - min(left, 0))
        for c in [*range(0xC0, 0x250), *range(0x1E00, 0x1F00), *range(0x384, 0x400), *range(0x400, 0x530), *range(0x1F00, 0x2000)]:
            if c not in self.all:
                joined(c)

        a, x, y, step = has('う')
        a = np.pad(a, ((0, 0), (0, 2)))
        a[:2, -3:] = [1, 0, 1]
        self.all[ord('ゔ')] = a, x - 1, y, step

    def kin(self):
        """Letters of Kazakh, Mongolian and their neighbours, put together from the strokes of the Russian and Latin ones"""
        has = lambda c: self.all.get(ord(c))

        def put(c, a, x, y, step):
            self.all[ord(c)] = a, x, y, step
        a, x, y, step = has('e')
        put('ə', a[::-1, ::-1], x, y, step)
        a, x, y, step = has('O')                            # open on the left between its shoulder and the bar
        a, bar = a.copy(), a.shape[0] // 2
        thick = int(a[bar, :a.shape[1] // 2].sum())
        a[bar] = 1
        a[np.nonzero(a[:, :thick].all(1))[0][0] + 1:bar, :thick] = 0
        put('Ə', a, x, y, step)
        if not has('К'):                                    # Bold has no Cyrillic: whole words are Body's then
            return self.marked()
        self.all[ord('ә')], self.all[ord('Ә')] = has('ə'), has('Ə')
        tail = has('Ц')[0].shape[0] - has('И')[0].shape[0]
        for c, like in zip('ҚқҢңҖҗҲҳҶҷ', 'КкНнЖжХхЧч'):     # with the foot of a Ц on the right leg
            a, x, y, step = has(like)
            a = np.pad(a, ((0, tail), (0, 0)))
            a[-tail - 1:, -1] = 1
            put(c, a, x, y, step)
        for c, like in zip('Ғғ', 'Гг'):
            a, x, y, step = has(like)
            stem = int(a.sum(0).argmax())
            a = np.pad(a, ((0, 0), (max(0, 2 - stem), 0)))
            a[a.shape[0] // 2, max(stem, 2) - 2:max(stem, 2) + 3] = 1
            put(c, a, x, y, step + a.shape[1] - has(like)[0].shape[1])
        a, x, y, step = has('Y')
        n = has('x')[0].shape[0] + has('p')[0].shape[0] - has('n')[0].shape[0]
        low = np.delete(a, range(a.shape[0] - 1 - (a.shape[0] - n), a.shape[0] - 1), 0)     # as high as an x, down like a p
        for c, a, y in (('Ү', a, y), ('ү', low, self.foot - has('x')[0].shape[0])):
            put(c, a, x, y, step)
            stem, across = int(a[-1].argmax()), a.copy()
            bar = min(int(np.nonzero(a.sum(1) == a[-1].sum())[0][0]) + 2, a.shape[0] - 2)
            across[bar, max(stem - 2, 0):stem + 2 + a[-1].sum()] = 1
            put('Ұ' if c == 'Ү' else 'ұ', across, x, y, step)
        for c, like in zip('Өө', 'Oo'):
            a, x, y, step = has(like)
            a = a.copy()
            a[a.shape[0] // 2] |= a.any(0)
            put(c, a, x, y, step)
        a, x, y, step = has('h')
        put('һ', a, x, y, step)
        a, x, y, step = has('Ч')
        put('Һ', a[::-1, ::-1], x, y, step)
        (a, x, y, _), (b, u, v, _) = has('ά'), has('α')     # Greek capitals carry the accent in front of them
        accent = np.pad(a, 1)
        accent[1 + v - y:1 + v - y + b.shape[0], 1 + u - x:1 + u - x + b.shape[1]] -= b
        accent = fontsrc.cut(np.maximum(accent, 0), 0, 0, 0)[0]
        for c, like in zip('ΆΈΉΊΌΎΏ', 'ΑΕΗΙΟΥΩ'):
            a, x, y, step = has(like)
            wide = accent.shape[1] + (like not in 'ΑΟΩ')
            a = np.pad(a, ((0, 0), (wide, 0)))
            a[:accent.shape[0], :accent.shape[1]] |= accent
            put(c, a, x, y, step + wide)

    def marked(self):
        """The Latin letters with marks that Bold lacks: its own letter, and over it what Body has more than the plain one"""
        body, own = Letters('body').all, self.all
        for c in [*range(0xC0, 0x180), 0x1A0, 0x1A1, 0x1AF, 0x1B0, *range(0x218, 0x21C), *range(0x1E00, 0x1E9A), *range(0x1EA0, 0x1EFA)]:
            base = ord('i' if c == 0x131 else unicodedata.normalize('NFD', chr(c))[0])
            if c in own or c not in body or base == c or base not in own:
                continue
            sheet, whole = np.zeros((40, 40), int), np.zeros((40, 40), int)
            (a, x, y, step), (b, u, v, thin), (d, left, top, wide) = body[c], body[base], own[base]
            whole[10 + y:10 + y + a.shape[0], 10 + x:10 + x + a.shape[1]] = a
            if chr(base) in 'ij':
                b = b.copy()
                b[:3] = 0                                   # its dot is not there under an accent
            mark = whole.copy()
            mark[10 + v:10 + v + b.shape[0], 10 + u:10 + u + b.shape[1]] &= 1 - b
            above = mark[:10 + v + 3].any() and c not in (0x12F, 0x1ECB)
            if chr(base) in 'ij' and (above or c == 0x131):
                gap = int(d.sum(1).argmin()) + 1            # without its dot
                d, top = d[gap:], top + gap
            sheet[10 + top:10 + top + d.shape[0], 10 + left:10 + left + d.shape[1]] = d
            horn = 'WITH HORN' in unicodedata.name(chr(c))
            sheet |= np.roll(mark, wide - thin if horn else (d.shape[1] - b.shape[1] + 1) // 2 + left - u, 1)
            a, x, y, _ = fontsrc.cut(sheet, -10, -10, 0)
            own[c] = a, x, y, wide + step - thin
        for c, like, row, side in (('Đ', 'D', .5, 0), ('đ', 'd', .15, 1), ('Ħ', 'H', .25, 2), ('ħ', 'h', .15, 0), ('Ł', 'L', .5, 0), ('ł', 'l', .5, 2)):
            a, x, y, step = own[ord(like)]
            a = np.pad(a, ((0, 0), (side != 1, side != 0)))
            at = round(a.shape[0] * row)
            a[at, slice(*((0, 5), (-5, None), (None,))[side])] = 1
            own.setdefault(ord(c), (a, x, y, step + (side == 2) + (side != 1)))
        a, x, y, step = body[0x1E9E]
        own.setdefault(0x1E9E, (np.pad(a, ((0, 0), (0, 1))) | np.pad(a, ((0, 0), (1, 0))), x, y, step + 1))
        for c, (l, r) in {'Œ': 'OE', 'œ': 'oe'}.items():
            (a, x, y, _), (b, u, _, step) = own[ord(l)], own[ord(r)]
            both = np.zeros((a.shape[0], a.shape[1] + b.shape[1] - 2), int)
            both[:, :a.shape[1]] = a
            both[:, a.shape[1] - 2:] |= b
            own.setdefault(ord(c), (both, x, y, a.shape[1] - 2 + step))

    @staticmethod
    def cut(a):
        """Without the empty rim: points, place"""
        ys, xs = np.nonzero(a)
        x, y = xs.min(), ys.min()
        return a[y:ys.max() + 1, x:xs.max() + 1], x - 32, y - 32

    def draw(self, ch):
        advance = round(self.font.getlength(ch))
        a = self.written(ch) if self.pen else self.squares(ch)
        if not a.any():
            return a[:0, :0], 0, 0, advance
        return *self.cut(a), advance

    def written(self, ch):
        def drawn(weight):
            im = Image.new('L', (96, 96))
            ImageDraw.Draw(im).text((32, 32), ch, font=self.font, fill=255, stroke_width=weight)
            return np.asarray(im).astype(int)
        a = drawn(.35)
        if np.maximum(drawn(0) - a, 0).sum() > 255:
            sys.exit(f'{ch}: the extra weight takes something away')
        return (a * 15 + 127) // 255

    def squares(self, ch):
        """A letter of a pixel font out of its outline, which runs along whole squares. Drawn by FreeType at this size, the hints of the
        font tore the accents of 270 Latin letters apart."""
        glyf = self.tt['glyf']
        at, ends, _ = glyf[self.names[ord(ch)]].getCoordinates(glyf)
        square = self.tt['head'].unitsPerEm // self.size
        at = np.array(at)
        if len(at) and (at % square).any():
            sys.exit(f'{ch}: not on whole points')
        at = at // square
        turns = np.zeros((96, 96), int)
        for i, j in zip([0, *(e + 1 for e in ends)], [e + 1 for e in ends]):
            ring = at[i:j]
            for (x, y), (u, v) in zip(ring, np.roll(ring, -1, 0)):
                if x != u and y != v:
                    sys.exit(f'{ch}: not on whole points')
                turns[32 + self.foot - max(y, v):32 + self.foot - min(y, v), 32 + x:] += np.sign(v - y)
        return (turns != 0).astype(int)


def grown(a, rows, cols, foot):
    """A pixel letter some rows higher and columns wider: those are laid twice that change least, not two beside each other, and
    none below its foot"""
    for axis, n in ((0, rows), (1, int(cols))):
        taken = []
        for _ in range(n):
            a = np.moveaxis(a, axis, 0)
            costs = [(int((a[i] != a[i + 1]).sum()) + (9 if any(abs(i - t) < 3 for t in taken) else 0), abs(i - len(a) // 2), i)
                     for i in range(1, min(len(a), len(a) if axis else foot) - 1)]
            i = min(costs)[2]
            taken = [t + (t > i) for t in taken] + [i]
            a = np.moveaxis(np.insert(a, i, a[i], 0), 0, axis)
    return a


def shrunk(a, most):
    """A pixel letter without the rows and columns that are missed least: they are like a neighbour, and no strokes touch then"""
    for axis in (0, 1):
        a = np.moveaxis(a, axis, 0)
        while len(a) > most:
            def cost(i):
                before, after = (a[j] if 0 <= j < len(a) else 0 * a[0] for j in (i - 1, i + 1))
                if not 0 < i < len(a) - 1:
                    return 2 * int((a[i] & ~before & ~after & 1).sum()) + 3
                lost, touch = (a[i] & ~before & ~after & 1).sum(), (before & after & (1 - a[i])).sum()
                return 2 * (lost + touch) + .2 * ((before != a[i]).sum() + (a[i] != after).sum()) + .02 * abs(i - len(a) / 2)
            a = np.delete(a, min(range(len(a)), key=cost), 0)
        a = np.moveaxis(a, 0, axis)
    return a


def scaled(a, kx, ky):
    size = max(1, round(a.shape[1] * kx)), max(1, round(a.shape[0] * ky))
    return np.asarray(Image.fromarray((a * 17).astype(np.uint8)).resize(size, Image.LANCZOS)).astype(int) // 17


def melted(a):
    """A pixel letter as if it had been drawn with a pen: corners round, steps smooth."""
    im = Image.fromarray((np.pad(a, 1) * 255).astype(np.uint8))
    im = im.resize((im.width * 8, im.height * 8), Image.NEAREST).filter(ImageFilter.GaussianBlur(5.5)).point(lambda v: 255 * (v > 72))
    return np.asarray(im.resize((im.width // 8, im.height // 8), Image.BOX)).astype(int) // 17


def steps(a, pen):
    """The yes-no questions that describe a letter: [(place in the table of odds, answer)]. text.rs asks the same ones."""
    h, w = a.shape
    out = []
    if not pen:
        p = np.pad(a, 3)
        near = [(0, -1), (0, -2), (0, -3), (-1, 2), (-1, 1), (-1, 0), (-1, -1), (-1, -2), (-2, 1), (-2, 0), (-2, -1), (-3, 0)]
        ctx = sum(p[3 + dy:3 + dy + h, 3 + dx:3 + dx + w] << i for i, (dy, dx) in enumerate(near))
        return list(zip(ctx.ravel().tolist(), a.ravel().tolist()))
    p = np.pad(np.array([0] + [1] * 9 + [2] * 5 + [3])[a], 1)
    ctx = p[:-2, 2:] | p[:-2, 1:-1] << 2 | p[:-2, :-2] << 4 | p[1:-1, :-2] << 6
    for c, v in zip((ctx.ravel() << 4).tolist(), a.ravel().tolist()):
        out.append((c, int(v > 0)))
        if v:
            out.append((c + 8, int(v == 15)))
            if v < 15:                                      # 1..14, highest bit first; the last one only if it is open
                out += [(c + 1, v >> 3), (c + 2 + (v >> 3), v >> 2 & 1), (c + 4 + (v >> 2), v >> 1 & 1)]
                if 1 < v < 14:
                    out.append((c + 8 + (v >> 1), v & 1))
    return out


def squeeze(asked, odds):
    """Range coder: every answer takes its share of a range of 32 bits, `odds` / 256 of it for a no. Zeros at the end are dropped."""
    low, size, bits = 0, 0xFFFFFFFF, 32
    for c, yes in asked:
        no = (size >> 8) * odds[c]
        if yes:
            low, size = low + no, size - no
        else:
            size = no
        while size < 1 << 24:
            low, size, bits = low << 8, size << 8, bits + 8
    for k in range(bits, -1, -1):
        v = (low + (1 << k) - 1) >> k << k
        if v < low + size:
            return v.to_bytes(bits // 8, 'big').rstrip(b'\0')


def tables(codes):
    """For every upper byte: its bits, and how many letters come before each word"""
    for high in sorted({c >> 8 for c in codes}):
        bits = [0] * 8
        for c in codes:
            if c >> 8 == high:
                bits[c >> 5 & 7] |= 1 << (c & 31)
        yield high, bits, [sum(b.bit_count() for b in bits[:i]) for i in range(9)]


def build(f, name):
    codes = sorted(f.all)
    w, h = {'small': (6, 8), 'body': (7, 9), 'bold': (8, 9), 'title': (9, 11), 'pen': (12, 14)}[name]
    frame = np.full((h, w), 15 if f.pen else 1)
    frame[1:-1, 1:-1] = 0
    letters = [(frame, 1, f.foot - h, w + 2)] + [f.all[c] for c in codes]       # number 0: what no font has
    if max(max(a.shape) for a, *_ in letters) > MOST:
        sys.exit(f'{name}: a letter larger than {MOST}')

    asked = [steps(a, f.pen) for a, *_ in letters]
    count = np.zeros((4096, 2), np.int64)
    flat = np.array([x for a in asked for x in a])
    np.add.at(count, (flat[:, 0], flat[:, 1]), 1)
    odds = np.clip(np.round((count[:, 0] + .4) / (count.sum(1) + .8) * 256), 1, 255).astype(int).tolist()
    data = [squeeze(a, odds) if a else b'' for a in asked]
    assert max(map(len, data)) < 256

    pages, number, before = [], bytearray(256), 1
    for high, bits, ones in tables(codes):
        pages.append(struct.pack('<HH8B8I', before, 0, *ones[:8], *bits))
        before += ones[8]
        number[high] = len(pages)
    shapes = [(a.shape[1], a.shape[0], x, y, step) for a, x, y, step in letters]
    boxes = sorted(set(shapes))
    place = {b: i for i, b in enumerate(boxes)}
    starts = np.cumsum([0] + [len(d) for d in data])[:-1:16]
    body = bytes(number) + b''.join(pages) + bytes(odds) + b''.join(struct.pack('<BBbbBB', *b, 0) for b in boxes)
    body += np.array(starts, '<u4').tobytes() + np.array([place[s] for s in shapes], '<u2').tobytes() + bytes(map(len, data)) + b''.join(data)
    head = struct.pack('<4sBBBBHHII', b'FTF1', f.line, f.foot, f.top, f.pen, len(pages), len(boxes), len(letters), 20 + len(body))
    out = ROOT / 'assets/fonts' / f'{name}.ftf'
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(head + body)
    print(f'{name:6} line {f.line:2}  foot {f.foot:2}  {len(codes):5} letters  {len(boxes):4} boxes  shapes {sum(map(len, data)) / 1024:4.0f} KB'
          f'  file {(20 + len(body)) / 1024:4.0f} KB of {f.limit}')
    if 20 + len(body) > f.limit * 1024:
        sys.exit('too large')
    return f'{name} {len(letters)} {look(zip([0] + codes, letters), f.pen)}\n', odds


def look(letters, smooth=False):
    """What every letter looks like, as a number for the test in text.rs"""
    crc = 0
    for c, (a, *box) in letters:
        crc = zlib.crc32(struct.pack('<HBBbbB', c, a.shape[1], a.shape[0], *box) + (a if smooth else 15 * a).astype(np.uint8).tobytes(), crc)
    return f'{crc:08x}'


def beyond(f, name):
    """What a font lacks and others have: {code: letter}"""
    if name == 'pen':                                       # and the syllables that hardly any word has, or it would be 900 KB
        rare = [c for c in f.all if 0xAC00 <= c < 0xD7A4 and not fontsrc.wansung(chr(c))]
        out = {c: f.all.pop(c) for c in rare}
        return out | {c: (a, x, y + f.foot, step) for c, (a, x, y, step) in fontpen.letters().items() if c not in f.all}
    han, every = fontsrc.han(), set().union(fontsrc.ZHUYIN, *fontsrc.han().values())
    simple, old = han['통용규범한자표 8,105자'], han['Big5 1수준'] | han['Big5 2수준'] | han['HKSCS (광둥어)']
    out = {}
    if name != 'title':
        size = 10 if name == 'small' else 12
        fonts = [fontsrc.fusion(size, forms) for forms in ('zh_hans', 'zh_hant', 'ja')]
        for c in fonts[0]:
            if 0x20 < c < 0x3400 and c not in SILENT and not any(a <= c <= b for a, b in fontsrc.RARE) or c in every:
                out[c] = fonts[0 if c in simple else 1 if c in old else 2][c]
    if name != 'small':
        for c, (a, x, y, step) in fontsrc.unifont().items():
            other = name == 'body' and c not in SILENT and 0x100 <= c < 0xFFFE and not 0x3400 <= c < 0xA000 and not any(a <= c <= b for a, b in fontsrc.RARE)
            if c in every and name == 'title' and a.size:   # 16 points high: as large as those of Galmuri 14
                a, y, step = shrunk(a, 14), max(y, -14), 15
            if c in every or other:
                out.setdefault(c, (a, x, y, step))
    return {c: (a, x, y + f.foot, step) for c, (a, x, y, step) in out.items() if c not in f.all and not 0xD800 <= c < 0xF900}


def more(f, name, odds, out):
    """The second file: what the first one lacks, in blocks of 128 letters, the common ones together"""
    han = fontsrc.han()
    common = [han['GB 2312 1급 3,755자'] | han['Big5 1수준'] | han['JIS X 0208 1·2수준'], {c for c in out if c < 0x3400}]
    far = sorted(c for c in out if c > 0xFFFF)
    place = {c: FAR + i for i, c in enumerate(far)}         # what lies beyond U+FFFF, with codes of its own
    if name == 'pen':                                       # its blocks are large: a note should need few of them
        common = [set(), common[1]]
    groups = [sorted(c for c in out if c in common[0]), sorted(c for c in out if c in common[1] - common[0])]
    rest = {c for c in out if c not in common[0] | common[1]}
    alike = (lambda c: out[c][3]) if name != 'pen' else (lambda c: 0xAC00 <= c < 0xD7A4)
    groups += [sorted(place.get(c, c) for c in rest if alike(c) == kind) for kind in sorted({*map(alike, rest)})]
    if name == 'pen':
        syllables = groups.pop()
        first, then = fontsrc.often()
        rest = groups.pop()
        groups += [[c for c in rest if c in first], [c for c in rest if c in then], [c for c in rest if c not in first | then], syllables]
    groups = [g for g in groups if g]
    letters = [(c, out[far[c - FAR] if FAR <= c < FAR + len(far) else c]) for g in groups for c in g]
    if max(max(a.shape) for _, (a, *_) in letters) > MOST or len(letters) > 0xFF00:
        sys.exit(f'more-{name}: a letter larger than {MOST}, or too many')

    pages, widths, number = [], bytearray(), 0
    for g in groups:
        for high, bits, ones in tables(g):
            wide = [a[3] for _, a in letters[number:number + ones[8]]]
            same = wide[0] if len(set(wide)) == 1 else 256 + len(widths)
            if same > 255:
                widths += bytes(wide)
            pages.append(struct.pack('<HHHH8I', high, number, same, 0, *bits))
            number += ones[8]
    blocks = []
    for i in range(0, len(letters), 128):
        some = [a for _, a in letters[i:i + 128]]
        shapes = [(a.shape[1], a.shape[0], x, y) for a, x, y, _ in some]
        boxes = sorted(set(shapes))
        data = [squeeze(asked, odds) if (asked := steps(a, f.pen)) else b'' for a, *_ in some]
        blocks.append(bytes([len(boxes), len(some)]) + b''.join(struct.pack('<BBbb', *b) for b in boxes)
                      + bytes(v for s, d in zip(shapes, data) for v in (boxes.index(s), len(d))) + b''.join(data))
    size = 20 + 40 * len(pages) + len(widths) + 4 * len(far) + 4 * (len(blocks) + 1)
    head = struct.pack('<4sIHHHHI', b'FTM1', size, len(pages), len(widths), len(far), len(blocks), len(letters))
    head += b''.join(pages) + np.array(far, '<u4').tobytes() + (size + np.cumsum([0] + [len(b) for b in blocks])).astype('<u4').tobytes() + bytes(widths)
    assert len(head) == size
    path = ROOT / 'assets/fonts' / f'more-{name}.ftf'
    path.write_bytes(head + b''.join(blocks))
    print(f'more-{name:5} {len(letters):5} letters  head {size / 1024:.1f} KB  {len(blocks)} blocks, largest {max(map(len, blocks)) / 1024:.1f} KB, '
          f'{sum(map(len, groups[:1])) // 128 + 1} of common ones  file {path.stat().st_size / 1024:.0f} KB')
    return f'more-{name} {len(letters)} {look(letters, f.pen)}\n'


def table(have, beyond):
    """The table in docs/FONTS.md: how many letters of each list a size has itself, how many are in its second file, how many come
    from the body font, and how many have none"""
    rows = ['| | 글자 | 작은(9) | 본문(11)·굵은 | 제목(14) | 손글씨(22) |', '|---|---:|---:|---:|---:|---:|']
    body = have['body'], beyond['body']
    for name, codes in {**fontsrc.han(), **fontsrc.SCRIPTS}.items():
        cells = []
        for n in ('small', 'body', 'title', 'pen'):
            left, parts = codes - {*SILENT}, []
            for s in (have[n], beyond[n]) + (body if n != 'body' else ()):
                parts.append(len(left & s))
                left = left - s
            cells.append(f'{parts[0]:,} + {parts[1]:,}' + (f' + {sum(parts[2:]):,}' if sum(parts[2:]) else '') + (f', 없음 {len(left):,}' if left else ''))
        rows.append(f'| {name} | {len(codes):,} | ' + ' | '.join(cells) + ' |')
    path = ROOT / 'docs/FONTS.md'
    text = path.read_text(encoding='utf-8')
    a, b = (text.index(f'<!-- {w} -->') for w in ('table', 'end'))
    path.write_text(text[:a] + '<!-- table -->\n' + '\n'.join(rows) + '\n' + text[b:], encoding='utf-8', newline='\n')


def settle(every, others):
    """Moves into the first files what the words of the screens are written with, and stops if a language lacks a letter"""
    words, keys = ({ord(c) for c in some} - {*SILENT} for some in (fontworld.words(), fontworld.keys()))
    for name, out in others.items():
        moved = sorted((words if name == 'pen' else words | keys) & out.keys())     # nothing is printed on a key by hand
        every[name].all.update((c, out.pop(c)) for c in moved)
        print(f'{name}: {len(moved)} letters of the screens come from the second file')
    short = []
    for name, f in every.items():
        have = f.all.keys()
        if name == 'bold':                                  # whole words of other scripts are Body's, made bold
            have = have | {c for c in every['body'].all if not 0x41 <= c < 0x250 and not 0x1E00 <= c < 0x1F00}
        if name == 'pen':                                   # a note may wait for its letters a moment
            have = have | others[name].keys()
        for tongue, letters in {**fontworld.LANGUAGES, 'the words': map(chr, words), 'the keys': map(chr, keys)}.items():
            if lost := {*map(ord, letters)} - have:
                short.append(f'{name} lacks for {tongue}: ' + ' '.join(f'{chr(c)} {c:04X}' for c in sorted(lost)))
    if short:
        sys.exit('\n'.join(short))


if __name__ == '__main__':
    every = {n: Letters(n) for n in FONTS}
    others = {n: beyond(every[n], n) for n in ('small', 'body', 'title', 'pen')}
    settle(every, others)
    first = {n: build(f, n) for n, f in every.items()}
    second = {n: more(every[n], n, first[n][1], out) for n, out in others.items()}
    table({n: set(f.all) for n, f in every.items()}, {n: set(out) for n, out in others.items()})
    (ROOT / 'crates/draw/tests').mkdir(exist_ok=True)
    (ROOT / 'crates/draw/tests/fonts.txt').write_text(''.join([t[0] for t in first.values()] + list(second.values())), newline='\n')
