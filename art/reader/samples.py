# SPDX-License-Identifier: MIT
"""Makes the invented books of tools/desk/books:   python art/reader/samples.py   (pillow)
Two stories, a comic, a text and a page of notes, written and drawn for this. The stories are told on and on, so that there are
chapters of real length."""
import io
import random
import zipfile
from pathlib import Path
from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parents[2] / 'tools/desk/books'
KO = ['역에 내린 것은 여덟 시가 조금 지나서였다. 비는 그쳤지만 처마에서는 아직 물이 떨어졌다. 나는 우산을 접어 가방에 넣고, 표를 받는 사람이 없는 개찰구를 지났다.',
      '“막차는 벌써 갔는데요.” 매점 아주머니가 셔터를 반쯤 내리다 말고 말했다. 나는 막차를 타러 온 것이 아니라고 했다. 아주머니는 잠깐 나를 보더니 셔터를 다시 올렸다.',
      '따뜻한 캔 커피를 두 개 샀다. 하나는 주머니에 넣고 하나는 땄다. 김이 안경을 가려서 한동안 아무것도 보이지 않았다.',
      '시계는 언제나 칠 분 늦었다. 고치려는 사람이 몇 번 왔지만, 올 때마다 기차가 먼저 떠나서 그냥 돌아갔다고 한다. 그래서 이 마을 사람들은 모두 칠 분을 더해서 산다.',
      '언덕을 오르는 길은 세 갈래였다. 왼쪽은 학교로, 오른쪽은 바다로 간다. 가운데 길이 어디로 가는지는 아무도 말해 주지 않았다.',
      '편지에는 주소 대신 그림이 있었다. 등대와 나무 한 그루, 그리고 고양이 세 마리. 나는 그것이 길을 가리킨다는 것을 한참 뒤에야 알았다.',
      '등대지기는 책을 읽고 있었다. 불을 켜는 시각까지는 아직 이십 분이 남아 있었다. “앉아요.” 그가 책에서 눈을 떼지 않고 말했다. “이 장만 끝내고.”',
      '우리는 말없이 앉아 있었다. 파도가 한 번 칠 때마다 창문이 아주 조금 떨렸다. 책장 넘어가는 소리가 그 사이에 끼어들었다.']
EN = ['It was a little after eight when I got off the train. The rain had stopped, but water was still falling from the eaves. I folded my umbrella and walked through a gate where nobody took my ticket.',
      '“The last one has gone,” said the woman at the kiosk, her shutter half way down. I told her that I had not come for the last one. She looked at me for a moment and pushed the shutter up again.',
      'I bought two cans of hot coffee, put one into my pocket and opened the other. The steam covered my glasses, and for a while I saw nothing at all.',
      'The clock was always seven minutes slow. Somebody had come to mend it more than once, but each time the train left first, and he went home. So the people here add seven minutes to everything.',
      'Three roads went up the hill. The left one goes to the school, the right one to the sea. Where the one in the middle goes, nobody would tell me.',
      'There was a drawing on the letter where the address should have been: a lighthouse, a tree, and three cats. It took me far too long to see that it was a map.',
      'The keeper was reading. There were twenty minutes left until he had to light the lamp. “Sit down,” he said without looking up. “Let me finish this chapter.”',
      'We sat there and said nothing. The window shook a little with every wave, and between the waves I could hear him turn the pages.']


def told(all, seed, n):
    r = random.Random(seed)
    out, last = [], []
    while len(out) < n:
        k = r.choice([i for i in range(len(all)) if i not in last])
        last = (last + [k])[-4:]
        out.append(all[k])
    return out


def jpeg(im, q=72):
    b = io.BytesIO()
    im.convert('RGB').save(b, 'JPEG', quality=q)
    return b.getvalue()


def lighthouse(w, h, title=False):
    s = 3
    im = Image.new('RGB', (w * s, h * s), (31, 52, 84))
    d = ImageDraw.Draw(im)
    for y in range(h * s):
        t = y / (h * s)
        d.line([(0, y), (w * s, y)], fill=(int(24 + 190 * t ** 2), int(44 + 110 * t ** 1.6), int(86 + 30 * t)))
    W, H = w * s, h * s
    r = random.Random(4)
    for _ in range(60):
        x, y = r.random() * W, r.random() * H * .5
        d.ellipse([x, y, x + s, y + s], fill=(240, 236, 210))
    d.polygon([(W * .56, H * .3), (0, H * .12), (0, H * .3)], fill=(236, 214, 140))
    d.rectangle([0, H * .8, W, H], fill=(22, 38, 58))
    for i in range(9):
        y = H * (.82 + i * .02)
        d.line([(r.random() * W * .5, y), (W * (.4 + r.random() * .5), y)], fill=(70, 100, 122), width=s)
    d.polygon([(W * .4, H * .84), (W * .55, H * .74), (W * .8, H * .75), (W, H * .84), (W, H), (W * .3, H)], fill=(40, 36, 38))
    d.polygon([(W * .56, H * .76), (W * .59, H * .34), (W * .67, H * .34), (W * .7, H * .76)], fill=(232, 226, 212))
    for i in (0, 2):
        a, b = .43 + i * .11, .52 + i * .11
        d.polygon([(W * (.59 - (a - .34) * .07), H * a), (W * (.67 + (a - .34) * .07), H * a),
                   (W * (.67 + (b - .34) * .07), H * b), (W * (.59 - (b - .34) * .07), H * b)], fill=(178, 52, 44))
    d.rectangle([W * .58, H * .27, W * .68, H * .34], fill=(252, 226, 150))
    d.polygon([(W * .57, H * .27), (W * .63, H * .21), (W * .69, H * .27)], fill=(120, 36, 32))
    return im.resize((w, h), Image.LANCZOS)


def cat(d, x, y, k, ink=0, look=1):
    d.ellipse([x - 26 * k, y - 20 * k, x + 26 * k, y + 22 * k], fill=ink)
    for e in (-1, 1):
        d.polygon([(x + e * 24 * k, y - 4 * k), (x + e * 22 * k, y - 34 * k), (x + e * 4 * k, y - 18 * k)], fill=ink)
        ex = x + e * 10 * k
        d.ellipse([ex - 6 * k, y - 7 * k, ex + 6 * k, y + 5 * k], fill=255)
        d.ellipse([ex - 2 * k + look * 2 * k, y - 4 * k, ex + 2 * k + look * 2 * k, y + 3 * k], fill=0)
    d.ellipse([x - 20 * k, y + 14 * k, x + 20 * k, y + 74 * k], fill=ink)


def comic(n, w=480, h=690, seed=1):
    """A page of a comic without words: a cat, an umbrella, rain"""
    s = 2
    r = random.Random(seed * 100 + n)
    im = Image.new('L', (w * s, h * s), 255)
    d = ImageDraw.Draw(im)
    m, g = 22 * s, 9 * s
    rows = [[1], [2, 1], [1, 1]] if n % 3 == 0 else [[1, 2], [1], [1, 1]] if n % 3 == 1 else [[1, 1], [1, 1, 1], [1]]
    if w > h:
        rows = [[1]]
    y, hh = m, (h * s - 2 * m - g * (len(rows) - 1)) / len(rows)
    for row in rows:
        x, ww = m, (w * s - 2 * m - g * (len(row) - 1)) / sum(row)
        for c in row:
            b = [x, y, x + ww * c, y + hh]
            p = Image.new('L', (int(b[2] - b[0]), int(b[3] - b[1])), 255)
            q = ImageDraw.Draw(p)
            pw, ph = p.size
            kind = r.randrange(4)
            tone = r.choice([255, 226, 200, 40])
            q.rectangle([0, 0, pw, ph], fill=tone)
            if kind == 0:
                for i in range(70):
                    a, e = r.random() * pw * 1.2, r.random() * ph
                    q.line([(a, e), (a - 12 * s, e + 34 * s)], fill=255 if tone < 90 else 90, width=s)
            if kind == 1:
                for i in range(48):
                    from math import cos, sin
                    a = i / 48 * 6.283 + r.random() * .06
                    k = min(pw, ph) * (.42 + r.random() * .1)
                    q.line([(pw / 2 + cos(a) * k, ph / 2 + sin(a) * k), (pw / 2 + cos(a) * pw, ph / 2 + sin(a) * pw)], fill=0 if tone > 90 else 255, width=s)
            q.rectangle([0, ph * .82, pw, ph], fill=0 if tone > 90 else 90)
            k = ph / 230 * r.choice([1, 1.4, .8])
            cx = pw * r.uniform(.35, .65)
            cat(q, cx, ph * .82 - 66 * k, k, ink=20 if tone > 90 else 235, look=r.choice([-1, 1]))
            if kind in (0, 2):
                ux, uy = cx + 6 * k, ph * .82 - 118 * k
                q.pieslice([ux - 70 * k, uy - 44 * k, ux + 70 * k, uy + 60 * k], 180, 360, fill=255, outline=0, width=2 * s)
                q.line([(ux, uy - 40 * k), (ux, uy + 60 * k)], fill=0, width=2 * s)
            if kind == 3 and tone > 90:
                q.ellipse([pw * .06, ph * .06, pw * .44, ph * .3], fill=255, outline=0, width=2 * s)
                q.text((pw * .2, ph * .1), '?!', fill=0, font_size=int(ph * .13))
            im.paste(p, (int(b[0]), int(b[1])))
            d.rectangle(b, outline=0, width=3 * s)
            x += ww * c + g
        y += hh + g
    return im.resize((w, h), Image.LANCZOS)


def packed(files):
    b = io.BytesIO()
    with zipfile.ZipFile(b, 'w', zipfile.ZIP_DEFLATED) as z:
        for name, data in files:
            # the same every time
            z.writestr(zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0)), data, zipfile.ZIP_DEFLATED)
    return b.getvalue()


def epub(title, author, chapters, cover, picture):
    page = '<html xmlns="http://www.w3.org/1999/xhtml"><head><title>{}</title></head><body>{}</body></html>'
    items = ''.join(f'<item id="c{i}" href="c{i}.xhtml" media-type="application/xhtml+xml"/>' for i in range(len(chapters)))
    spine = ''.join(f'<itemref idref="c{i}"/>' for i in range(len(chapters)))
    nav = ''.join(f'<navPoint><navLabel><text>{t}</text></navLabel><content src="c{i}.xhtml"/></navPoint>' for i, (t, _) in enumerate(chapters))
    opf = (f'<package xmlns="http://www.idpf.org/2007/opf" version="2.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/">'
           f'<dc:title>{title}</dc:title><dc:creator>{author}</dc:creator><meta name="cover" content="cover"/></metadata>'
           f'<manifest><item id="cover" href="cover.jpg" media-type="image/jpeg"/><item id="p" href="p.jpg" media-type="image/jpeg"/>'
           f'<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>{items}</manifest><spine toc="ncx">{spine}</spine></package>')
    return packed([('mimetype', 'application/epub+zip'),
                   ('META-INF/container.xml', '<container><rootfiles><rootfile full-path="b.opf"/></rootfiles></container>'),
                   ('b.opf', opf), ('toc.ncx', f'<ncx><navMap>{nav}</navMap></ncx>'),
                   ('cover.jpg', jpeg(cover)), ('p.jpg', jpeg(picture))]
                  + [(f'c{i}.xhtml', page.format(t, b)) for i, (t, b) in enumerate(chapters)])


def story(all, names, ko):
    out = []
    for i, n in enumerate(names):
        text = [f'<p>{t}</p>' for t in told(all, i + 1, 26)]
        if i == 0:
            text.insert(3, '<div><img src="p.jpg"/></div>')
        if i == 1:
            ruby = ('<p>표지판에는 <ruby>灯台<rt>등대</rt></ruby>와 <ruby>三毛猫<rt>삼색이</rt></ruby>라고만 쓰여 있었다. <b>굵은 글씨</b>였다. 처음 이야기는 <a href="c0.xhtml">여기</a>에 있다.</p>' if ko else
                    '<p>The sign said only <ruby>灯台<rt>lighthouse</rt></ruby> and <ruby>猫<rt>cat</rt></ruby>, in <b>heavy letters</b>. How it began is told <a href="c0.xhtml">here</a>.</p>')
            text.insert(1, ruby)
            rows = [('기차', '떠남', '오는 곳'), ('첫차', '06:12', '산 너머'), ('막차', '20:05', '바다')] if ko else \
                   [('Train', 'Leaves', 'Comes from'), ('First', '06:12', 'Over the hill'), ('Last', '20:05', 'The sea')]
            text.insert(3, '<table>' + ''.join('<tr>' + ''.join(f'<td>{c}</td>' for c in r) + '</tr>' for r in rows) + '</table>')
            text.insert(5, '<blockquote><p>' + all[5] + '</p></blockquote><ul><li>' + '</li><li>'.join(
                ['우산', '캔 커피 두 개', '주소 없는 편지'] if ko else ['An umbrella', 'Two cans of coffee', 'A letter without an address']) + '</li></ul>')
        text.insert(12, '<hr/>')
        out.append((n, f'<h2>{n}</h2>' + ''.join(text)))
    return out


def main():
    def put(name, data):
        p = OUT / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(data)
    cover, inside = lighthouse(300, 440), lighthouse(420, 260)
    put('ko/story.epub', epub('등대로 가는 길', '윤서아', story(KO, ['여덟 시의 역', '세 갈래 길', '주소 없는 편지', '등대지기', '칠 분'], True), cover, inside))
    put('en/story.epub', epub('The Road to the Lighthouse', 'Ellen Marsh', story(EN, ['The Station at Eight', 'Three Roads', 'A Letter', 'The Keeper', 'Seven Minutes'], False), cover, inside))
    pages = [(f'p{i:02}.jpg', jpeg(comic(i), 60)) for i in range(9)]
    pages[4] = ('p04.jpg', jpeg(comic(4, 900, 640), 60))
    put('cat.cbz', packed(pages))
    put('ko/text.txt', '\n'.join(told(KO, 9, 60)).encode('cp949', 'replace'))
    put('en/text.txt', '\n\n'.join(told(EN, 9, 60)).encode())
    put('ko/list.md', '# 짐 싸기\n\n바다에 **사흘** 있을 때 쓰는 목록.\n\n## 가방\n\n- 우산\n- 필름 두 통\n  - 하나는 흑백\n- 책 한 권\n\n> 가벼운 쪽이 이긴다.\n\n1. 표를 산다\n2. 시계에 칠 분을 더한다\n\n---\n\n끝.\n'.encode())
    put('en/list.md', b'# Packing\n\nA list for **three days** at the sea.\n\n## The bag\n\n- umbrella\n- two rolls of film\n  - one of them black and white\n- one book\n\n> The lighter one wins.\n\n1. Buy the ticket\n2. Add seven minutes\n\n---\n\nThe end.\n')
    print(sum(p.stat().st_size for p in OUT.rglob('*') if p.is_file()) >> 10, 'KB')


main()
