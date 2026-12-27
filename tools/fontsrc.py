# SPDX-License-Identifier: MIT
"""The fonts beside Galmuri, as tools/fonts.sh has fetched them, and which letters names of songs are written with. For
tools/font.py. A letter is (points 0..1, x from the start, y from the foot of the line, upwards negative, advance)."""
import gzip, unicodedata, zipfile
from functools import cache
from pathlib import Path
import numpy as np
from fontTools.ttLib import TTFont

# As wide as they are: Hebrew, and the vowels of Thai and Lao that stand beside their letter. No mark is drawn over these.
OWN = [(0x5BE, 0x5BE), (0x5D0, 0x5F4), (0xFB1D, 0xFB1D), (0xFB1F, 0xFB4F), (0xE30, 0xE30), (0xE32, 0xE32), (0xE40, 0xE45),
       (0xEB0, 0xEB0), (0xEB2, 0xEB2), (0xEC0, 0xEC4)]
MORE = next(p / 'fonts/more' for p in Path(__file__).resolve().parents if (p / 'fonts/more/Unihan.zip').exists())


def cut(a, x, y, step):
    if not a.any():
        return a[:0, :0], 0, 0, step
    ys, xs = np.nonzero(a)
    return a[ys.min():ys.max() + 1, xs.min():xs.max() + 1], x + int(xs.min()), y + int(ys.min()), step


@cache
def unifont():
    """{code: letter}, 16 points high, the foot two points over the end; marks lie over the letter before them"""
    back = {}
    for line in (MORE / 'unifont-combining-18.0.02.txt').read_text().splitlines():
        if line and line[0] != '#':
            code, x = line.split(':')
            back[int(code, 16)] = int(x)
    out = {}
    for line in gzip.open(MORE / 'unifont_all-18.0.02.hex.gz', 'rt'):
        code, bits = line.strip().split(':')
        code, w = int(code, 16), len(bits) // 4
        if unicodedata.category(chr(code)) in ('Cn', 'Co', 'Cs', 'Cc'):
            continue                                        # a box with the number in it
        a = np.unpackbits(np.frombuffer(bytes.fromhex(bits), np.uint8)).reshape(16, w).astype(int)
        mark = unicodedata.category(chr(code)) == 'Mn'
        if code in back and not mark and a[3:].any():       # a vowel beside its letter: as wide as it is, arcs reach over others
            own = np.nonzero(a[3:].any(0))[0]
            left, right = int(own[0]), int(own[-1])
            out[code] = cut(a, -left, -14, right - left + 1 + (right < 15 and left > 0))
            if code == 0x103C:                              # Myanmar's r stands before its letter and reaches round it
                out[code] = cut(a, 0, -14, 2)
            continue
        a, x, y, step = cut(a, back.get(code, -w if w == 8 else 0) if mark else 0, -14, 0 if mark else w)
        if a.size and any(p <= code <= q for p, q in OWN):  # every letter in a cell of 8: a thin one stood in a hole
            x, step = 1, a.shape[1] + 2
        if w == 16 and not mark and x > 1 and 0x900 <= code < 0x1800:   # India to Cambodia: the marks count from the right end
            x, step = 1, step - x + 1
        out[code] = a, x, y, step
    return out


@cache
def fusion(size, forms):
    """{code: letter} of Fusion Pixel Font, 10 or 12 points, with the forms of zh_hans, zh_hant or ja"""
    file = zipfile.ZipFile(MORE / f'fusion-pixel-font-{size}px-proportional-otb-v2026.11.10.zip')
    font = TTFont(file.open(f'fusion-pixel-{size}px-proportional-{forms}.otb'))
    shared = {name: t.metrics for t in font['EBLC'].strikes[0].indexSubTables if hasattr(t, 'metrics') for name in t.names}
    pictures, out = font['EBDT'].strikeData[0], {}
    for code, name in font.getBestCmap().items():
        if name not in pictures:
            continue
        g = pictures[name]
        m = getattr(g, 'metrics', None) or shared[name]
        big = hasattr(m, 'horiAdvance')
        x, y, step = (m.horiBearingX, m.horiBearingY, m.horiAdvance) if big else (m.BearingX, m.BearingY, m.Advance)
        rows = [np.unpackbits(np.frombuffer(g.getRow(i, metrics=m), np.uint8))[:m.width] for i in range(m.height)]
        out[code] = cut(np.array(rows, int).reshape(m.height, m.width), x, -y, step)
    return out


@cache
def often():
    """The characters that Chinese and Japanese texts are full of, the most frequent ones of the Chinese apart"""
    counted, joyo = {}, set()
    unihan = zipfile.ZipFile(MORE / 'Unihan.zip')
    for name in unihan.namelist():
        for line in unihan.read(name).decode().splitlines():
            if '\tkHanyuPinlu\t' in line:                   # hǎo(6060) hào(142)
                code, _, all_ = line.split('\t')
                counted[int(code[2:], 16)] = sum(int(n.split(')')[0]) for n in all_.split('(')[1:])
            elif '\tkJoyoKanji\t' in line:
                joyo.add(int(line.split('\t')[0][2:], 16))
    first = set(sorted(counted, key=lambda c: -counted[c])[:896])
    return first, joyo - first


def wansung(c):
    """Is it one of the 2,350 syllables of KS X 1001?"""
    try:
        return len(c.encode('euc_kr')) == 2
    except UnicodeEncodeError:
        return False


def named(*ranges):
    return {c for a, b in ranges for c in range(a, b + 1) if unicodedata.category(chr(c)) not in ('Cn', 'Co', 'Cs', 'Cc')}


@cache
def han():
    """Chinese characters by the lists that name them: {list: codes}"""
    def table(name, highs, lows, lead=b''):
        got = set()
        for h in highs:
            for l in lows:
                try:
                    got |= {ord(c) for c in (lead + bytes([h, l])).decode(name)}
                except UnicodeDecodeError:
                    pass
        return {c for c in got if 'Lo' == unicodedata.category(chr(c)) and unicodedata.name(chr(c)).startswith('CJK')}
    upper, low = range(0xA1, 0xFF), range(0x40, 0xFF)
    general = set()
    unihan = zipfile.ZipFile(MORE / 'Unihan.zip')
    for name in unihan.namelist():
        for line in unihan.read(name).decode().splitlines():
            if '\tkTGH\t' in line:
                general.add(int(line.split('\t')[0][2:], 16))
    return {
        '통용규범한자표 8,105자': general, 'GB 2312 1급 3,755자': table('gb2312', range(0xB0, 0xD8), upper),
        'GB 2312 2급 3,008자': table('gb2312', range(0xD8, 0xF8), upper),
        'KS X 1001 한자': table('euc_kr', range(0xCA, 0xFE), upper),
        'Big5 1수준': table('big5', range(0xA4, 0xC7), low), 'Big5 2수준': table('big5', range(0xC9, 0xFA), low),
        'HKSCS (광둥어)': table('big5hkscs', range(0x87, 0xFF), low) - table('big5', range(0xA1, 0xFA), low),
        'JIS X 0208 1·2수준': table('euc_jp', range(0xB0, 0xF5), upper),
        'JIS X 0213 3·4수준': table('shift_jisx0213', range(0x81, 0xFD), low) - table('euc_jp', range(0xB0, 0xF5), upper),
        '기본 한자 전체 (GBK)': named((0x4E00, 0x9FFF)),
    }


ZHUYIN = {*range(0x3105, 0x312A)}
SCRIPTS = {
    '베트남어': named((0x1EA0, 0x1EF9), (0x1A0, 0x1A1), (0x1AF, 0x1B0)), '라틴 확장-A·B': named((0x100, 0x24F)),
    '라틴 확장 추가': named((0x1E00, 0x1E9F), (0x1EFA, 0x1EFF)), '그리스 문자': named((0x370, 0x3FF)),
    '그리스 문자 확장': named((0x1F00, 0x1FFF)), '키릴 문자와 보충': named((0x400, 0x52F)), '타이 문자': named((0xE00, 0xE5F)),
    '히브리 문자': named((0x5BE, 0x5BE), (0x5C0, 0x5C0), (0x5C3, 0x5C3), (0x5D0, 0x5F4)), '아랍 문자': named((0x60C, 0x6FF)), '아랍 문자 이어 쓴 꼴 A·B': named((0xFB50, 0xFBFF), (0xFE70, 0xFEFC)),
    '아르메니아 문자': named((0x531, 0x58A)), '조지아 문자': named((0x10A0, 0x10FF)), '인도와 동남아시아 문자': named((0x900, 0xDFF), (0xE80, 0x109F), (0x1780, 0x17FF)),
    '화살표': named((0x2190, 0x21FF)), '음악 부호': named((0x2669, 0x266F)), '여러 부호와 장식': named((0x2600, 0x27BF)), '색칠한 화살표와 네모': named((0x2B00, 0x2BFF)),
    '멋 부린 글자(ᴛʜᴇ, ꜱ, ᗩ, Ꮮ)': named((0x1D00, 0x1D7F), (0xA720, 0xA7FF), (0x13A0, 0x13FF), (0x1400, 0x167F)),
}
# Unifont has these too; no name of a song has been seen with them
RARE = [(0x700, 0x74F), (0x780, 0x8FF), (0x1100, 0x11FF), (0x1360, 0x139F), (0x1680, 0x169F), (0x1700, 0x177F), (0x1800, 0x1CFF), (0x1DC0, 0x1DFF),
        (0x2800, 0x28FF), (0x2980, 0x2AFF), (0x2C00, 0x2C5F), (0x2C80, 0x2D2F), (0x2D80, 0x2DFF), (0x2E80, 0x2FFF), (0x31C0, 0x31EF),
        (0xA000, 0xA71F), (0xA800, 0xABFF), (0xD7B0, 0xFAFF), (0xFC00, 0xFDEF), (0xFE00, 0xFE1F)]
