# SPDX-License-Identifier: MIT
"""Letters of the scripts that no pixel font for these sizes has: Thai, Georgian, Armenian, Hebrew and Arabic, drawn from
outlines one point thin, and what each of the 58 languages is written with. For tools/font.py; letters are as in fontsrc.py.

An outline at 12 points loses hooks and loops where they fall between two points. So every letter is drawn some twenty times, a
little larger, smaller, thinner and heavier, and the picture is taken that keeps closest to the outline."""
import re, unicodedata
from functools import cache
from pathlib import Path
import cv2
import numpy as np
from PIL import Image, ImageDraw, ImageFont
import fontsigns
from fontsrc import MORE, cut

FINE = 8                                                    # the outline is looked at in points divided by this
chars = lambda *ranges: [c for a, b in ranges for c in range(a, b + 1) if unicodedata.category(chr(c)) != 'Cn']
GEORGIAN, ARMENIAN = chars((0x10D0, 0x10FA)), chars((0x531, 0x556), (0x559, 0x58A))
THAI = chars((0xE01, 0xE30), (0xE32, 0xE32), (0xE3F, 0xE46), (0xE4F, 0xE5B))
THAI_FORMS = [*range(0xF700, 0xF71C)]                        # what crates/text/src/turn.rs makes of them
HEBREW = chars((0x5BE, 0x5BE), (0x5D0, 0x5EA), (0x5F0, 0x5F4))
ARABIC = chars((0x60C, 0x60D), (0x61B, 0x61B), (0x61F, 0x64A), (0x660, 0x66F), (0x671, 0x6D5), (0x6EE, 0x6FF), (0xFB50, 0xFBFF), (0xFE70, 0xFEFC))
# file, letters, weight of the outline that is looked at (0: it has only one), weights tried, and for each size the points
OUTLINES = [('NotoSansGeorgian', GEORGIAN, 100, (200, 300, 400), dict(small=12, body=15.5, title=18.5)),
            ('NotoSansArmenian', ARMENIAN, 100, (200, 300, 400), dict(small=11.5, body=15, title=18.5)),
            ('Sarabun-Light', THAI, 0, (0,), dict(body=15, title=18.5)),
            ('Heebo', HEBREW, 100, (200, 300, 400), dict(body=14, title=17.5))]
ARAB = dict(small=10, body=13, title=16)


@cache
def face(file, size, weight):
    f = ImageFont.truetype(str(MORE / f'{file}.ttf'), size)
    if weight:
        f.set_variation_by_axes([100, weight] if len(f.get_variation_axes()) == 2 else [weight])
    return f


def picture(font, c, smooth, side=48):
    """A letter on a square, its start a quarter from the left, its foot at five eighths"""
    im = Image.new('L', (side, side))
    d = ImageDraw.Draw(im)
    d.fontmode = 'L' if smooth else '1'
    d.text((side // 4, side * 5 // 8), chr(c), font=font, fill=255, anchor='ls')
    return np.asarray(im)


def nearest(file, c, size, thin, weights):
    """The picture of a letter that lies closest to its outline: no part of one far from the other, few blots, the right height"""
    line = picture(face(file, size * FINE, thin), c, True, 48 * FINE) > 128
    if not line.any():
        return None
    away = lambda ink: cv2.distanceTransform((~ink).astype(np.uint8), cv2.DIST_L2, 5) / FINE
    far, (ys, xs), best = away(line), np.nonzero(line), (99, None)
    for weight in weights:
        for more in (0, -.25, .25, -.5, .5, -.75, .75):
            a = picture(face(file, size + more, weight), c, False) > 0
            if not a.any():
                continue
            lost = np.maximum(away(np.kron(a, np.ones((FINE, FINE), bool)))[ys, xs] - .25, 0)
            rows, cols = np.nonzero(a)
            stray = np.maximum(far[rows * FINE + FINE // 2, cols * FINE + FINE // 2] - .45, 0)
            blots = (a[1:, 1:] & a[:-1, 1:] & a[1:, :-1] & a[:-1, :-1]).sum() / a.sum()
            ends = abs(rows.min() - round(ys.min() / FINE)) + abs(rows.max() + 1 - round((ys.max() + 1) / FINE))
            cost = 4 * (lost ** 2).mean() + np.percentile(lost, 97) + 4 * (stray ** 2).mean() + 1.5 * blots + .12 * ends + .02 * abs(more)
            if cost < best[0]:
                best = cost, a
    return best[1]


def fixed(file):
    """{code: letter} of one of Markus Kuhn's fonts for terminals, every letter as wide as it is"""
    out = {}
    for g in (MORE / f'{file}.bdf').read_text().split('STARTCHAR')[1:]:
        code, (w, h, x, y) = int(re.search(r'ENCODING (-?\d+)', g)[1]), map(int, re.search(r'BBX (.+)', g)[1].split())
        a = np.array([[int(b) for b in f'{int(r, 16):0{4 * len(r)}b}'[:w]] for r in g.split('BITMAP')[1].split()[:h]], int).reshape(h, w)
        a, _, y, _ = cut(a, 0, -y - h, 0)
        out[code] = a, 0, y, a.shape[1] + 1
    return out


def spaced(a, left, right, tight):
    """Points, place and advance of a letter that has so much room on both sides in its font"""
    gap = 1 if tight else min(max(round(left + right), 1), 2)
    return a, gap - 1, gap + a.shape[1]


A = fontsigns.art
# Thai marks from the left end of their picture; the last place lies over the last point but one of the letter before
VOWELS = {'small': {0xE31: A('.#..#', '.###.'), 0xE34: A('.###.', '#####'), 0xE35: A('.##.#', '#####'), 0xE36: A('.####', '#####'),
                    0xE37: A('.#.#.#', '######'), 0xE47: A('.####', '#.##.'), 0xE4D: A('.##', '.##')},
          'body': {0xE31: A('##...#', '##..#.', '.###..'), 0xE34: A('.###.', '#...#', '#####'), 0xE35: A('....#', '.##.#', '#..##', '#####'),
                   0xE36: A('...##', '.####', '#...#', '#####'), 0xE37: A('...#.#', '.###.#', '#..#.#', '######'),
                   0xE47: A('.####', '#....', '#.##.', '##.##'), 0xE4D: A('.#.', '#.#', '.#.')}}
VOWELS['title'] = {**VOWELS['body'], 0xE31: A('.#....#', '#.#..#.', '.#..#..', '..##...'), 0xE34: A('..###..', '.#...#.', '#.....#', '#######'),
                   0xE35: A('......#', '..###.#', '.#...##', '#######'), 0xE36: A('.....#.', '..###.#', '.#...#.', '#######'),
                   0xE37: A('....#.#', '..###.#', '.#..#.#', '#######')}
LOW = {0xE38: A('##', '.#', '.#'), 0xE39: A('##..#', '.#..#', '.####'), 0xE3A: A('#')}
TONES = {0xE48: A('#', '#', '#'), 0xE49: A('##..#', '.#.#.', '.##..'), 0xE4A: A('#.#.#', '#.#.#', '####.'), 0xE4B: A('.#.', '###', '.#.'),
         0xE4C: A('..##', '.#..', '###.', '###.')}
SMALL_TONES = {0xE48: A('#', '#'), 0xE49: A('#..#', '.##.'), 0xE4A: A('#.#.#', '####.'), 0xE4B: A('.#.', '###', '.#.'), 0xE4C: A('.##', '##.', '##.')}

RING = {'small': A('.#.#.', '#...#', '.....', '.....', '#...#', '.#.#.'),
        'body': A('..#.#..', '#.....#', '.......', '#.....#', '.......', '#.....#', '.......', '..#.#..'),
        'title': A('..#.#..', '#.....#', '.......', '#.....#', '.......', '.......', '#.....#', '.......', '#.....#', '..#.#..')}


def thai(size, tall):
    """The marks of Thai: vowels over and under a letter, tones over both. The same mark has a code of its own where it stands
    elsewhere, as in the fonts of Windows (crates/text/src/turn.rs picks it): lower where there is no vowel, and further left
    beside a letter with a long neck."""
    out, tones = {}, SMALL_TONES if size == 'small' else TONES
    put = lambda c, a, foot, left: out.__setitem__(c, (a, -a.shape[1] - left, foot - a.shape[0], 0))
    neck = 2
    for i, c in enumerate((0xE34, 0xE35, 0xE36, 0xE37)):
        put(c, VOWELS[size][c], -tall - 1, 1), put(0xF701 + i, VOWELS[size][c], -tall - 1, 1 + neck)
    for c, moved in ((0xE31, 0xF710), (0xE4D, 0xF711), (0xE47, 0xF712)):
        put(c, VOWELS[size][c], -tall - 1, 0), put(moved, VOWELS[size][c], -tall - 1, neck)
    over = tall + 1 + max(a.shape[0] for a in VOWELS[size].values())
    for i, (c, a) in enumerate(tones.items()):
        put(c, a, -over - (size == 'title'), 1), put(0xF713 + i, a, -over - (size == 'title'), 1 + neck)
        put(0xF70A + i, a, -tall - 2, 1), put(0xF705 + i, a, -tall - 2, 1 + neck)
    for c, a in LOW.items():
        a = a[1:] if size == 'small' else a
        put(c, a, 1 + a.shape[0], 1)
    out[0xE4E] = out[0xE4C]
    ring = RING[size]                                       # stands under a mark without a letter, on the keys above all
    out[0x25CC] = ring, 0 if size == 'small' else 1, -ring.shape[0], ring.shape[1] + 1 + (size != 'small')
    return out


def feet(out):
    """Thai letters with a foot under the line, and a vowel there: two lose the foot, under the other two the vowel stands lower"""
    for c, plain in ((0xE10, 0xF700), (0xE0D, 0xF70F)):
        a, x, y, step = out[c]
        out[plain] = cut(a[:-y], x, y, step)
    a, _, y, _ = out[0xE0F]
    for i in range(3):
        low, x, top, step = out[0xE38 + i]
        out[0xF718 + i] = low, x, top + max(a.shape[0] + y, 0), step


DOTS = {**dict.fromkeys('بجنخذزضظغف', 1), **dict.fromkeys('تقيةی', 2), **dict.fromkeys('ثشپچژڤڭ', 3)}
DOTTED = {1: A('#'), 2: A('#.#'), 3: A('.#.', '#.#')}


def arabic(size, c, like):
    """Drawn once and not chosen like the others, or the joints would not meet. Its dots are set by hand: one, two and three of them
    are all the same blot otherwise. Where it joins nothing it has one clear point beside it, or two in
    the larger sizes: not none, as rounding left it."""
    font, large = (face('NotoKufiArabic', ARAB[size] * k, 400) for k in (1, FINE))
    a, step = (picture(font, like, False) > 0).astype(int), round(font.getlength(chr(like)))
    kind, number = unicodedata.name(chr(c)).split()[-2:], DOTS.get(unicodedata.normalize('NFKC', chr(c)))
    if number:
        line = (picture(large, like, True, 48 * FINE) > 128).astype(np.uint8)
        n, part, box, _ = cv2.connectedComponentsWithStats(line)
        body = 1 + int(box[1:, 4].argmax())
        dots = [i for i in range(1, n) if i != body and max(box[i, 2:4]) < .3 * ARAB[size] * FINE]
        if dots:                                            # ی has none at the end of a word
            left, top = box[dots, 0].min(), box[dots, 1].min()
            right, foot = (box[dots, 0] + box[dots, 2]).max(), (box[dots, 1] + box[dots, 3]).max()
            to = [cv2.distanceTransform(1 - np.isin(part, some).astype(np.uint8), cv2.DIST_L2, 5)[FINE // 2::FINE, FINE // 2::FINE] for some in ([body], dots)]
            a[to[1] < to[0]] = 0
            rows, below = np.nonzero(a.any(1))[0], top + foot > 2 * np.average(np.nonzero(part == body)[0])
            sign = DOTTED[number][::-1] if below else DOTTED[number]
            h, w = sign.shape
            x, y = round((left + right) / 2 / FINE - w / 2), round(top / FINE) if below else round(foot / FINE) - h
            free = lambda x, y: not (np.pad(a, 1)[y:y + h + 2, x:x + w + 2] & cv2.dilate(np.pad(sign, 1).astype(np.uint8), np.ones((3, 3), np.uint8))).any()
            x, y = min(((x + i, y + j) for i in (0, -1, 1) for j in range(-3, 4) if free(x + i, y + j)), key=lambda p: 2 * abs(p[0] - x) + abs(p[1] - y))
            a[y:y + h, x:x + w] |= sign
    a, x, y, step = cut(a, -12, -30, step)
    if 'FORM' in kind:
        clear = 0 if size == 'small' else min(max(x, 0), 1)
        if kind[0] in ('ISOLATED', 'FINAL'):
            x, step = clear, step + clear - x
        if kind[0] in ('ISOLATED', 'INITIAL'):
            step = x + a.shape[1] + 1
        if size == 'small' and kind[0] in ('INITIAL', 'MEDIAL') and unicodedata.normalize('NFKC', chr(c)) in tuple('جحخچ'):
            x, step = x + 1, step + 1                           # a stem beside its roof closes it to a loop: mim
        if y + a.shape[0] == -1:                                # rounded up: its foot would run a step above the others
            y += 1
        a, x = joined(a, x, y, step, kind[0] in ('INITIAL', 'MEDIAL'), kind[0] in ('FINAL', 'MEDIAL'))
    return a, x, y, step


def joined(a, x, y, step, left, right):
    """Letters meet on the line, on the row above it: from the left end of the letter's room, to the right one"""
    foot, more = -1 - y, max(x, 0) if left else 0
    if not 0 <= foot < a.shape[0] or not a[foot].any():
        return a, x
    a, x = np.pad(a, ((0, 0), (more, max(step - x - a.shape[1], 0) if right else 0))), x - more
    ends = np.nonzero(a[foot])[0]
    if left:
        a[foot, max(-x, 0):ends[0]] = 1
    if right:
        a[foot, ends[-1]:step - x] = 1
    return a, x


@cache
def scripts(size):
    """{code: letter} of all five for small, body or title"""
    out = {}
    if size == 'small':
        out |= {c: g for f, some in (('6x13', THAI), ('8x13', HEBREW)) for c, g in fixed(f).items() if c in some}
        out[0x5BE], out[0x589] = (A('###'), 0, -7, 4), (A('#', '.', '.', '.', '#'), 0, -5, 2)
    for file, codes, thin, weights, sizes in OUTLINES:
        for c in codes if size in sizes else ():
            if c not in font_codes(file):
                continue
            a = nearest(file, c, sizes[size], thin, weights)
            wide = face(file, sizes[size] * FINE, thin)
            left, _, right, _ = wide.getbbox(chr(c), anchor='ls')
            if a is None:
                continue
            _, _, y, _ = cut(a, 0, -30, 0)
            a, x, step = spaced(cut(a, 0, 0, 0)[0].astype(int), left / FINE, (wide.getlength(chr(c)) - right) / FINE, size == 'small')
            out[c] = a, x, y, step
    stem, down = {'small': (3, 1), 'body': (5, 1), 'title': (6, 2)}[size]      # Ho of Armenian: its foot turned into a C
    ho = A('...##', '.##..', '.#...', *['#....'] * stem, '.#...', '..##.', *['....#'] * down)
    out[0x540] = ho, 0 if size == 'small' else 1, down - ho.shape[0], 6 if size == 'small' else 7
    tall = {'small': 6, 'body': 8, 'title': 10}[size]
    out |= thai(size, tall)
    aa, ring = out[0xE32], VOWELS[size][0xE4D]              # the vowel am: a ring over the letter before, and aa
    high = np.zeros((tall + 1 + ring.shape[0], aa[0].shape[1] + 3 + aa[1]), int)
    high[:ring.shape[0], :ring.shape[1]] = ring
    high[-aa[0].shape[0]:, -aa[0].shape[1]:] = aa[0]
    out[0xE33] = high, -3, -high.shape[0], aa[3]
    further = np.zeros((high.shape[0], high.shape[1] + 2), int)
    further[ring.shape[0]:, 2:], further[:ring.shape[0], :ring.shape[1]] = high[ring.shape[0]:], ring
    out[0xF71B] = further, -5, -high.shape[0], aa[3]
    feet(out)
    has = font_codes('NotoKufiArabic')
    for c in ARABIC:
        alone = unicodedata.normalize('NFKC', chr(c))
        like = c if c in has else ord(alone) if len(alone) == 1 and 'ISOLATED' in unicodedata.name(chr(c)) and ord(alone) in has else None
        if like and unicodedata.category(chr(c)) != 'Mn':
            out[c] = arabic(size, c, like)
    return out


@cache
def font_codes(file):
    from fontTools.ttLib import TTFont
    return frozenset(TTFont(MORE / f'{file}.ttf', lazy=True).getBestCmap())


def both(small):
    return small + ''.join(c.upper() for c in small if len(c.upper()) == 1)


RUSSIAN = 'абвгдеёжзийклмнопрстуфхцчшщъыьэюя'
MARKS = '«»„“”‚‘’–—…·'
JOINED = lambda text: text + ''.join(map(chr, (c for c in ARABIC if c >= 0xFB50 and c not in (0xFBE8, 0xFBE9) and unicodedata.normalize('NFKC', chr(c)) in [*text, 'لا', 'لأ', 'لإ', 'لآ'])))
# What the languages of crates/text/src/tongue.rs are written with, after the main sets of the CLDR, beyond A to Z. Japanese and
# Chinese characters are too many: those that the words of the screens need count.
LANGUAGES = {k: (both(v) if ord(v[0]) < 0x590 else v) + MARKS for k, v in {
    'ko': 'ㄱㅎ가힣', 'en': 'æéïö', 'ja': ''.join(map(chr, [*range(0x3041, 0x3094), *range(0x30A1, 0x30F7)])) + 'ー・、。「」『』々〜', 'fr': 'àâæçéèêëîïôœùûüÿ', 'de': 'äöüß',
    'it': 'àéèìòóù', 'es': 'áéíñóúü¿¡ªº', 'nl': 'áäéëíïóöúü', 'pt-PT': 'áàâãçéêíóòôõúü', 'pt-BR': 'áàâãçéêíóòôõúü', 'ru': RUSSIAN,
    'zh-Hans': '，。、：；？！（）《》“”', 'zh-Hant': '，。、：；？！（）《》「」', 'sv': 'åäöéà', 'da': 'æøåé', 'nb': 'æøåéèêóòôà', 'fi': 'åäöšž', 'is': 'áðéíóúýþæö',
    'pl': 'ąćęłńóśźż', 'cs': 'áčďéěíňóřšťúůýž', 'sk': 'áäčďéíĺľňóôŕšťúýž', 'hu': 'áéíóöőúüű', 'ro': 'ăâîșț', 'hr': 'čćđšž', 'sl': 'čšžćđ',
    'sr': 'абвгдђежзијклљмнњопрстћуфхцчџш', 'bg': 'абвгдежзийклмнопрстуфхцчшщъьюяѝ', 'mk': 'абвгдѓежзѕијклљмнњопрстќуфхцчџшѐѝ', 'uk': 'абвгґдеєжзиіїйклмнопрстуфхцчшщьюя’',
    'be': RUSSIAN + 'іў’', 'el': 'αβγδεζηθικλμνξοπρσςτυφχψωάέήίόύώϊϋΐΰ', 'tr': 'çğıİöşüâîû', 'et': 'äöõüšž', 'lv': 'āčēģīķļņšūž', 'lt': 'ąčęėįšųūž', 'sq': 'çë',
    'ca': 'àçéèíïóòúü·', 'gl': 'áéíñóúüï', 'eu': 'çñ', 'id': 'é', 'ms': 'é', 'fil': 'ñ', 'vi': 'àáảãạăằắẳẵặâầấẩẫậđèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵ',
    'af': 'áâéèêëîïôöúû', 'sw': 'é', 'ga': 'áéíóú', 'cy': 'áàâäéèêëíìîïóòôöúùûüýŷÿŵẃẁẅỳ', 'eo': 'ĉĝĥĵŝŭ', 'kk': RUSSIAN + 'әғқңөұүһі', 'mn': RUSSIAN + 'өү',
    'uz': 'ʻʼ‘’', 'az': 'çəğıİöşü', 'ka': ''.join(map(chr, GEORGIAN[:33])), 'hy': ''.join(map(chr, ARMENIAN)),
    'th': 'กขฃคฅฆงจฉชซฌญฎฏฐฑฒณดตถทธนบปผฝพฟภมยรฤลวศษสหฬอฮฯะัาำิีึืุูเแโใไๅๆ็่้๊๋์ํ' + ''.join(map(chr, THAI_FORMS)),
    'he': ''.join(map(chr, HEBREW)), 'ar': JOINED('ءآأؤإئابةتثجحخدذرزسشصضطظعغـفقكلمنهوىي،؛؟٠١٢٣٤٥٦٧٨٩'), 'fa': JOINED('ءآأؤئابةپتثجچحخدذرزژسشصضطظعغفقکگلمنهوی،؛؟۰۱۲۳۴۵۶۷۸۹')}.items()}


# where the letters on the keys stand, and those on the strip beside a list; crates/draw/src/text.rs, `words_of_the_screens`, looks there too
KEYS = 'crates/view/src/keys/plans.rs', 'crates/table/src/kit/board.rs', 'crates/text/src/order.rs'
ROOT = Path(__file__).resolve().parent.parent


def source(path):
    return re.sub(r'^\s*//.*', '', (ROOT / path).read_text(encoding='utf-8').split('#[cfg(test)]')[0], flags=re.M)


def words():
    """All characters that the screens are written with, as they stand there: the names of the languages, and lang/ (tools/words.py)"""
    names = ''.join(re.findall(r'^    t\("[^"]*", "([^"]*)"', source('crates/text/src/tongue.rs'), re.M))
    return shown(names + ''.join(p.read_text(encoding='utf-8') for p in sorted((ROOT / 'lang').glob('*.tsv'))))


def keys():
    return shown(''.join(s for p in KEYS for s in re.findall(r'"([^"\\]*)"', source(p))))


def shown(text):
    text += 'ۀ' * ('ه\u0654' in text) + 'ئ' * ('ی\u0654' in text)     # one letter on the screen
    return {c for c in JOINED(text) if c >= ' '} | {*map(chr, THAI_FORMS), '◌'}
