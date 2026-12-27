# SPDX-License-Identifier: MIT
"""The made-up card for the drawer: forty things that somebody has made in two years, some of them with the DSi edition.

    python tools/desk/drawer.py          writes tools/desk/drawer/{Drawer,3ds/Fliptune/Drawer}

Pictures of all kinds, texts, stickers on songs, a film to leaf through, short voices; four things in the tin; the songs are those of
the made-up library (`ft_view::demo`)."""
import math
import random
import shutil
import struct
import wave
import zlib
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent / 'drawer'
K = 3
RED, BLUE, GREEN, YELLOW, INK, PINK, ORANGE, BROWN, SKY, GREY, WHITE, NIGHT = (
    (206, 60, 48), (52, 92, 168), (78, 146, 84), (240, 196, 72), (52, 46, 44), (236, 142, 156), (232, 134, 58), (140, 92, 58),
    (158, 208, 230), (150, 148, 144), (252, 250, 244), (40, 52, 92))


class Page:
    """A sheet somebody draws on with a felt pen: no line is straight, no colour quite even"""
    def __init__(self, w, h, seed, ground=(250, 246, 236)):
        self.r = random.Random(seed)
        self.im = Image.new('RGB', (w * K, h * K), ground)
        self.d = ImageDraw.Draw(self.im)
        self.w, self.h = w, h

    def line(self, pts, c=INK, wide=2.4, close=False):
        pts = list(pts) + ([pts[0]] if close else [])
        out = []
        for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
            n = max(2, int(math.hypot(x1 - x0, y1 - y0) / 7))
            out += [(x0 + (x1 - x0) * i / n + self.r.gauss(0, .35), y0 + (y1 - y0) * i / n + self.r.gauss(0, .35)) for i in range(n)]
        out.append(pts[-1])
        q = [(x * K, y * K) for x, y in out]
        self.d.line(q, fill=c, width=round(wide * K), joint='curve')
        for x, y in (q[0], q[-1]):
            e = wide * K / 2
            self.d.ellipse((x - e, y - e, x + e, y + e), fill=c)

    def fill(self, pts, c, line=INK, wide=2.4):
        """Coloured in by strokes that do not reach the edge everywhere"""
        self.d.polygon([(x * K, y * K) for x, y in pts], fill=c)
        lo, hi = min(p[1] for p in pts), max(p[1] for p in pts)
        xs = [p[0] for p in pts]
        dark = tuple(int(v * .94) for v in c)
        m = Image.new('L', self.im.size)
        ImageDraw.Draw(m).polygon([(x * K, y * K) for x, y in pts], fill=255)
        s = self.im.copy()
        ds = ImageDraw.Draw(s)
        y = lo
        while y < hi:
            ds.line([(min(xs) * K, (y + self.r.uniform(-1, 1)) * K), (max(xs) * K, (y - 6 + self.r.uniform(-1, 1)) * K)], fill=dark, width=K)
            y += 4.2
        self.im.paste(s, mask=m)
        self.d = ImageDraw.Draw(self.im)
        if line:
            self.line(pts, line, wide, True)

    def round(self, x, y, rx, ry=None, c=None, line=INK, wide=2.4, a0=0, a1=360):
        ry = ry or rx
        pts = [(x + rx * math.cos(math.radians(a)), y + ry * math.sin(math.radians(a))) for a in np.linspace(a0, a1, 40)]
        if c:
            self.fill(pts, c, line, wide)
        else:
            self.line(pts, line, wide)

    def text(self, x, y, s, c=INK, size=20):
        f = ImageFont.truetype('malgunbd.ttf', size * K)
        for ch in s:
            self.d.text((x * K, (y + self.r.uniform(-1.2, 1.2)) * K), ch, font=f, fill=c)
            x += self.d.textlength(ch, font=f) / K

    def done(self):
        return self.im.resize((self.w, self.h), Image.BOX)


def cat(p, x, y, s, c=ORANGE):
    p.fill([(x - 26 * s, y - 14 * s), (x - 24 * s, y - 44 * s), (x - 8 * s, y - 26 * s), (x + 8 * s, y - 26 * s), (x + 24 * s, y - 44 * s), (x + 26 * s, y - 14 * s),
            (x + 22 * s, y + 10 * s), (x, y + 18 * s), (x - 22 * s, y + 10 * s)], c)
    for q in (-10, 10):
        p.round(x + q * s, y - 6 * s, 2.2 * s, c=INK)
    p.line([(x - 5 * s, y + 5 * s), (x, y + 8 * s), (x + 5 * s, y + 5 * s)])
    for q in (-1, 1):
        for k in (-3, 3):
            p.line([(x + q * 14 * s, y + 4 * s), (x + q * 32 * s, y + (4 + k) * s)], wide=1.4)


def ears(p, x, y, s):
    p.round(x, y - 16 * s, 30 * s, 26 * s, line=BLUE, wide=4, a0=180, a1=360)
    for q in (-30, 30):
        p.fill([(x + (q - 6) * s, y - 18 * s), (x + (q + 6) * s, y - 18 * s), (x + (q + 6) * s, y + 4 * s), (x + (q - 6) * s, y + 4 * s)], BLUE)


def cat_with_ears(p):
    cat(p, 128, 104, 1.7), ears(p, 128, 96, 1.7)
    for x, y in ((34, 60), (214, 44), (222, 128)):
        note(p, x, y, RED)


def note(p, x, y, c):
    p.round(x, y, 5, 4, c, c), p.line([(x + 5, y), (x + 5, y - 20), (x + 14, y - 16)], c, 2.6)


def sea(p):
    p.fill([(0, 104), (256, 100), (256, 192), (0, 192)], (96, 164, 196), None)
    p.round(196, 74, 22, c=ORANGE, line=None), p.fill([(0, 104), (256, 100), (256, 122), (0, 124)], (96, 164, 196), None)
    for y in (120, 140, 162):
        p.line([(x, y + (4 if x // 16 % 2 else -2)) for x in range(8, 250, 16)], WHITE, 2)
    p.fill([(60, 128), (138, 124), (124, 146), (74, 148)], RED), p.line([(98, 126), (97, 62)], BROWN, 3), p.fill([(101, 66), (101, 116), (136, 114)], WHITE)


def bus(p):
    p.fill([(0, 150), (256, 146), (256, 192), (0, 192)], (196, 192, 182), None)
    p.fill([(34, 70), (206, 68), (214, 92), (216, 146), (32, 148)], RED)
    for x in (46, 88, 130, 172):
        p.fill([(x, 82), (x + 30, 81), (x + 30, 106), (x, 107)], SKY)
    p.line([(33, 122), (215, 119)], WHITE, 4)
    for x in (72, 176):
        p.round(x, 148, 16, c=(70, 66, 64)), p.round(x, 148, 6, c=GREY)
    p.round(226, 30, 14, c=YELLOW, line=ORANGE)


def tree(p, x=128, y=170, s=1., c=GREEN):
    p.fill([(x - 8 * s, y), (x - 5 * s, y - 60 * s), (x + 6 * s, y - 60 * s), (x + 9 * s, y)], BROWN)
    p.fill([(x + 46 * s * math.cos(a) * (1 + .12 * math.sin(a * 5)), y - 92 * s + 42 * s * math.sin(a) * (1 + .12 * math.cos(a * 4))) for a in np.linspace(0, 6.2, 26)], c)


def autumn(p):
    p.fill([(0, 158), (256, 162), (256, 192), (0, 192)], (214, 178, 110), None)
    tree(p, 82, 166, 1.05, ORANGE), tree(p, 184, 168, .85, YELLOW)
    for i in range(16):
        x, y = p.r.uniform(10, 246), p.r.uniform(120, 186)
        p.round(x, y, 4, 2.4, (RED, ORANGE, YELLOW)[i % 3], None)


def snowman(p):
    p.fill([(0, 150), (90, 140), (256, 154), (256, 192), (0, 192)], WHITE, SKY, 2)
    p.round(128, 134, 38, c=WHITE), p.round(128, 78, 26, c=WHITE)
    p.fill([(108, 56), (150, 54), (144, 28), (114, 30)], NIGHT), p.fill([(104, 96), (152, 94), (154, 104), (106, 108)], RED), p.fill([(146, 100), (156, 100), (160, 128), (148, 130)], RED)
    for x in (119, 137):
        p.round(x, 74, 2.4, c=INK)
    p.fill([(128, 80), (150, 84), (128, 86)], ORANGE)
    for _ in range(26):
        p.round(p.r.uniform(4, 252), p.r.uniform(4, 150), 2, c=WHITE, line=None)


def cake(p):
    p.fill([(66, 96), (190, 94), (194, 158), (62, 160)], (246, 224, 186)), p.fill([(64, 94), (192, 92), (190, 108), (170, 118), (150, 106), (128, 120), (106, 107), (84, 118), (64, 108)], PINK)
    for i, x in enumerate((92, 118, 144, 168)):
        p.line([(x, 92), (x, 66)], (BLUE, GREEN, RED, YELLOW)[i], 5), p.round(x, 56, 4, 7, YELLOW, ORANGE, 1.6)
    p.line([(40, 162), (216, 158)], GREY, 4)


def night(p):
    p.fill([(0, 128), (50, 108), (110, 126), (170, 102), (256, 124), (256, 192), (0, 192)], (30, 40, 60), None)
    p.round(198, 48, 22, c=(250, 236, 180), line=None)
    for _ in range(24):
        p.round(p.r.uniform(6, 250), p.r.uniform(6, 96), 1.5, c=(250, 240, 200), line=None)
    p.fill([(66, 160), (66, 122), (92, 100), (118, 120), (118, 160)], (92, 74, 88), INK), p.fill([(80, 150), (80, 132), (96, 131), (96, 150)], YELLOW)


def rain(p):
    for _ in range(46):
        x, y = p.r.uniform(0, 256), p.r.uniform(0, 180)
        p.line([(x, y), (x - 4, y + 12)], (150, 176, 204), 1.6)
    p.fill([(60, 92), (78, 60), (108, 42), (128, 38), (150, 42), (180, 62), (196, 92), (174, 84), (152, 92), (128, 84), (104, 93), (82, 84)], YELLOW)
    p.line([(128, 40), (129, 150), (138, 160), (148, 152)], BROWN, 4)


def flower(p, c=PINK):
    p.line([(128, 176), (126, 98)], GREEN, 5), p.fill([(126, 140), (152, 118), (166, 124), (150, 142)], GREEN)
    for a in range(6):
        p.round(128 + 26 * math.cos(a * 1.047), 74 + 26 * math.sin(a * 1.047), 17, 14, c)
    p.round(128, 74, 13, c=YELLOW)


def guitar(p):
    p.fill([(94, 172), (62, 150), (72, 118), (100, 108), (112, 88), (142, 92), (146, 116), (138, 134), (146, 156), (124, 176)], (214, 150, 84))
    p.round(108, 136, 12, c=INK), p.fill([(120, 96), (186, 22), (198, 32), (132, 106)], BROWN), p.fill([(184, 24), (200, 8), (214, 20), (198, 36)], (90, 58, 40))
    for q in (-3, 0, 3):
        p.line([(100 + q, 152 + q), (196 + q, 28 + q)], (246, 240, 224), 1)


def cup(p):
    p.fill([(76, 84), (168, 82), (160, 152), (86, 154)], WHITE), p.round(172, 112, 18, 20, line=INK, a0=-80, a1=80), p.round(122, 84, 46, 9, (118, 74, 48))
    for x in (104, 124, 144):
        p.line([(x, 66), (x + 5, 54), (x - 2, 42), (x + 4, 30)], GREY, 2)


def mountain(p):
    p.fill([(0, 170), (70, 60), (112, 118), (160, 42), (256, 170)], (120, 160, 140)), p.fill([(54, 86), (70, 60), (88, 84), (76, 92), (66, 84)], WHITE), p.fill([(140, 74), (160, 42), (184, 74), (166, 82), (156, 72)], WHITE)
    p.fill([(0, 168), (256, 164), (256, 192), (0, 192)], GREEN, None), p.round(214, 34, 15, c=RED, line=None)


def penguin(p, x=128, hop=0):
    y = 110 - hop
    p.round(x, y, 34, 46, NIGHT), p.round(x, y + 8, 22, 34, WHITE, None), p.round(x - 9, y - 22, 3, c=WHITE), p.round(x + 9, y - 22, 3, c=WHITE)
    p.fill([(x - 6, y - 14), (x + 6, y - 14), (x, y - 5)], ORANGE), p.fill([(x - 24, y + 46), (x - 4, y + 42), (x - 6, y + 52)], ORANGE), p.fill([(x + 24, y + 46), (x + 4, y + 42), (x + 6, y + 52)], ORANGE)


def dog(p):
    p.fill([(72, 150), (76, 96), (100, 80), (150, 82), (168, 104), (170, 150), (150, 150), (146, 126), (100, 126), (92, 150)], (214, 176, 126))
    p.round(166, 74, 28, 24, (214, 176, 126)), p.fill([(144, 60), (134, 86), (148, 92), (156, 66)], BROWN), p.round(174, 68, 3, c=INK), p.round(192, 80, 5, 4, INK), p.line([(74, 100), (52, 78), (56, 62)], INK, 4)


def words_on(s, c=INK, size=26):
    def go(p):
        for i, l in enumerate(s.split('/')):
            p.text(p.w * .1, p.h * .14 + i * size * 1.5, l, c, size)
    return go


# where, day and time, kind, what, song, more
A = '오후네시'
MADE = [
    ('dsi', '2024-12-24 21:40', 'paint', snowman, ('겨울 방학/눈 오는 창가.mp3', '눈 오는 창가', '눈사람클럽', 214), dict()),
    ('dsi', '2024-12-31 23:52', 'memo', '올해 마지막 노래\n집 앞 - 오후네시\n\n내년에는\n- 기타 다시 배우기\n- 늦게 자지 않기\n- 한 달에 한 번 바다', None, dict()),
    ('dsi', '2025-01-08 08:10', 'sticky', words_on('우유/달걀/건전지'), None, dict(color=0)),
    ('dsi', '2025-01-19 17:25', 'paint', bus, ('가요/여름 끝의 버스.flac', '여름 끝의 버스', A, 200), dict()),
    ('dsi', '2025-02-02 22:03', 'diary', rain, ('비 오는 날의 정류장/우산은 없지만.mp3', '우산은 없지만', A, 271), dict(weather=3, text='비가 하루 종일 왔다. 노란 우산을 두고 와서 버스 정류장에서 두 곡을 더 들었다.')),
    ('dsi', '2025-02-26 13:30', 'voice', 2.4, None, dict()),
    ('dsi', '2025-03-14 19:12', 'paint', cake, None, dict()),
    ('dsi', '2025-03-29 15:46', 'flip', penguin, None, dict()),
    ('dsi', '2025-04-11 12:20', 'paint', flower, ('봄밤/느린 나무.mp3', '느린 나무', '하루', 233), dict()),
    ('dsi', '2025-05-05 10:02', 'diary', dog, None, dict(weather=1, text='공원에서 만난 개. 이름은 보리.')),
    ('dsi', '2025-05-23 07:44', 'memo', '골목 끝 집 2분 10초부터\n기타 소리 다시 듣기', ('퇴근길 모음/골목 끝 집.flac', '골목 끝 집', A, 252), dict()),
    ('dsi', '2025-06-17 23:18', 'paint', night, ('별똥별 세는 밤/잠든 신호등.mp3', '잠든 신호등', '작은곰', 197), dict()),
    ('dsi', '2025-07-02 18:55', 'sticky', words_on('막차/23:40', BLUE, 32), ('퇴근길 모음/막차 시간.flac', '막차 시간', A, 238), dict(color=2)),
    ('dsi', '2025-07-20 16:00', 'paint', sea, ('파도/먼 바다.mp3', '먼 바다', '남쪽바다', 251), dict()),
    ('ctr', '2025-08-09 14:21', 'photo', sea, None, dict()),
    ('ctr', '2025-08-15 20:37', 'paint', cat_with_ears, ('로켓과 고양이/작은 노래.mp3', '작은 노래', '별사탕', 188), dict()),
    ('ctr', '2025-08-31 11:11', 'memo', '여름방학 동안 들은 것\n1. 여름 끝의 버스\n2. 먼 바다\n3. Paper Umbrella\n4. 유리창 자리', None, dict()),
    ('ctr', '2025-09-13 09:32', 'sticky', words_on('아/침/용', RED, 30), ('가요/유리창 자리.flac', '유리창 자리', A, 245), dict(color=1)),
    ('ctr', '2025-10-03 17:08', 'paint', autumn, None, dict()),
    ('ctr', '2025-10-18 21:26', 'voice', 1.7, None, dict()),
    ('ctr', '2025-10-31 22:15', 'photo', night, None, dict()),
    ('ctr', '2025-11-11 12:12', 'paint', cup, ('창문 닦는 날/조용한 오후.mp3', '조용한 오후', '하루', 226), dict()),
    ('ctr', '2025-11-27 18:49', 'diary', autumn, None, dict(weather=2, text='은행잎을 밟으며 집까지 걸었다.')),
    ('ctr', '2025-12-25 16:30', 'diary', snowman, ('겨울 방학/하얀 약속.mp3', '여름 끝의 버스', A, 200), dict(weather=4, text='첫눈. 눈사람은 저녁까지 서 있었다.')),
    ('ctr', '2026-01-04 10:40', 'memo', '계단에서 듣는 노래\n가사 맞추기: 두 번째 절부터', ('퇴근길 모음/계단에서 듣는 노래.flac', '계단에서 듣는 노래', A, 242), dict()),
    ('ctr', '2026-01-22 23:05', 'paint', guitar, None, dict()),
    ('ctr', '2026-02-14 13:57', 'sticky', words_on('초코/반 개/남김', BROWN), None, dict(color=4)),
    ('ctr', '2026-03-08 15:15', 'flip', cat, None, dict()),
    ('ctr', '2026-04-02 08:28', 'paint', lambda p: flower(p, YELLOW), None, dict()),
    ('ctr', '2026-04-26 17:40', 'photo', mountain, None, dict()),
    ('ctr', '2026-05-16 21:09', 'memo', '새 이어폰\n왼쪽이 조금 작게 들림', None, dict()),
    ('ctr', '2026-06-21 19:33', 'paint', sea, None, dict()),
    ('ctr', '2026-07-12 11:50', 'sticky', words_on('Track 4!', BLUE, 24), ('Night Swim/Quiet Harbor.mp3', 'Quiet Harbor', 'Ada Fern', 205), dict(color=3)),
    ('ctr', '2026-08-30 20:22', 'paint', night, None, dict()),
    ('ctr', '2026-09-19 14:14', 'voice', 3.1, None, dict()),
    ('ctr', '2026-10-10 16:45', 'paint', dog, None, dict()),
    ('ctr', '2026-11-25 22:36', 'diary', cup, ('퇴근길 모음/불 켜진 약국.flac', '불 켜진 약국', A, 177), dict(weather=1, text='따뜻한 것을 마시고 일찍 잤다.')),
    ('ctr', '2026-12-06 12:01', 'paint', cat_with_ears, None, dict()),
    ('ctr', '2026-12-13 18:18', 'memo', '크리스마스에 틀 노래\n- 눈 오는 창가\n- 하얀 약속\n- 집 앞', None, dict()),
    ('ctr', '2026-12-20 09:47', 'sticky', words_on('선물/세 개', GREEN, 30), None, dict(color=0)),
]
TIN = [('2026-11-02 10:00', '2026-12-01 09:00', 'memo', '버릴 것 목록', '2026-11/1102-1000.txt'), ('2026-10-04 20:10', '2026-12-08 21:30', 'paint', bus, '2026-10/1004-2010.png'),
       ('2026-12-02 07:20', '2026-12-18 08:05', 'sticky', words_on('건전지/AA 2', RED), '2026-12/1202-0720.png'), ('2026-09-09 13:13', '2026-12-21 13:40', 'paint', flower, '2026-09/0909-1313.png')]


# the papers of the sticky pile: `PAPERS` in crates/table/src/made.rs
PAPERS = (0xFFE680, 0xF9BCC8, 0xAEDCF0, 0xC4E5A6, 0xFFCB94, 0xD9C6EE, 0xFBF7EC, 0xDAD6CC)


def picture(draw, w, h, seed, kind, color=0):
    ground = {'sticky': tuple(PAPERS[color].to_bytes(3, 'big')), 'diary': (252, 250, 242)}.get(kind, (250, 246, 236))
    if draw is night:
        ground = (54, 66, 108)
    if draw in (snowman, rain):
        ground = (186, 206, 222)
    if draw in (sea, mountain, bus):
        ground = (206, 226, 232)
    p = Page(256, 192, seed, ground)
    if draw is cat:
        cat(p, 128, 104, 1.8)
    else:
        draw(p)
    return p.done().resize((w, h), Image.LANCZOS)


def chunk(tag, data):
    return struct.pack('>I', len(data)) + tag + data + struct.pack('>I', zlib.crc32(tag + data))


def png(path, im, thumb):
    """With the small picture of the drawer in front, as both editions write it"""
    im.quantize(32, dither=Image.NONE).save(path, optimize=True)
    if thumb:
        a = (np.asarray(im.resize((48, 36), Image.BOX)).astype(int) * 31 + 127) // 255
        t = (0x8000 | a[..., 0] | a[..., 1] << 5 | a[..., 2] << 10).astype('<u2').tobytes()
        b = path.read_bytes()
        path.write_bytes(b[:33] + chunk(b'dsTH', t) + b[33:])


def write(root, name, kind, what, seed, dsi, color=0):
    f = root / name
    f.parent.mkdir(parents=True, exist_ok=True)
    if kind == 'memo':
        f.write_text(what, encoding='utf-8', newline='\n')
    elif kind == 'voice':
        n = int(what * 8000)
        t = np.arange(n) / 8000
        s = np.sin(2 * math.pi * 220 * t + 3 * np.sin(5 * t)) * np.abs(np.sin(7 * t)) * .3
        with wave.open(str(f), 'wb') as w:
            w.setnchannels(1), w.setsampwidth(2), w.setframerate(8000), w.writeframes((s * 32767).astype('<i2').tobytes())
    elif kind == 'photo':
        im = picture(what, 640, 480, seed, kind)
        im.resize((480, 360), Image.LANCZOS).save(f, quality=70)
    elif kind == 'flip':
        frames = []
        for i in range(6):
            p = Page(256, 192, i)
            penguin(p, 60 + i * 27, 14 * abs(math.sin(i * 1.2))) if what is penguin else cat(p, 128, 104 - 10 * (i % 2), 1.6)
            frames.append(p.done().quantize(16, dither=Image.NONE))
        frames[0].save(f, save_all=True, append_images=frames[1:], duration=150, loop=0)
    else:
        w, h = (256, 192) if dsi or kind != 'paint' else (320, 240)
        png(f, picture(what, w, h, seed, kind, color), True)


def section(name, kind, date, song, more):
    s = f'[{name}]\nkind={kind}\ndate={date}\n'
    if song:
        s += f'pin=song\nsong=/{song[0]}\ntitle={song[1]}\nartist={song[2]}\nlen={song[3]}\n'
    return s + ''.join(f'{k}={v}\n' for k, v in more.items() if k != 'text')


def main():
    shutil.rmtree(HERE, ignore_errors=True)
    lists = {}
    for i, (where, date, kind, what, song, more) in enumerate(MADE):
        root = HERE / ('Drawer' if where == 'dsi' else '3ds/Fliptune/Drawer')
        end = dict(memo='txt', voice='wav', photo='jpg', flip='gif').get(kind, 'png')
        name = f'{date[5:7]}{date[8:10]}-{date[11:13]}{date[14:16]}.{end}'
        write(root, f'{date[:7]}/{name}', kind, what, i, where == 'dsi', more.get('color', 0))
        if 'text' in more:
            (root / date[:7] / name.replace('.png', '.txt')).write_text(more['text'], encoding='utf-8', newline='\n')
        lists.setdefault(root / date[:7], []).append(section(name, kind, date, song, more))
    root = HERE / '3ds/Fliptune/Drawer/Trash'
    for i, (date, gone, kind, what, was) in enumerate(TIN):
        name = was[8:]
        write(root, name, kind, what, 90 + i, False)
        lists.setdefault(root, []).append(section(name, kind, date, None, {'deleted': gone, 'from': was}))
    for d, s in lists.items():
        (d / 'month.ini').write_text('\n'.join(s), encoding='utf-8', newline='\n')
    print(len(MADE), 'things,', sum(f.stat().st_size for f in HERE.rglob('*') if f.is_file()) // 1024, 'KB')


main()
