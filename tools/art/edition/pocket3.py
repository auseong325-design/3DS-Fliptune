# SPDX-License-Identifier: MIT
"""Three 400+16 / 320 stereoscopic players. All paper, lacquer and plastic is local.
A title, cover, progress and touch masks remain separate from the printed surfaces.
"""
import numpy as np

import pack
from parts import crate_mesh, spot
from signs import starter, tint
from .drawing import Sheet, alpha, blend, radial, bolt
from .paint import pixels
from . import trails, pond, prize

SCENES = {"canyon": trails, "koi": pond, "catcher": prize}
NAMES = tuple(SCENES)


def top(name, room=False):
    a = SCENES[name]
    c = Sheet(416, 240)
    (a.room if room else a.sky)(c)
    a.band(c)
    return c


def floor(name, play):
    a = SCENES[name]
    body, bevel, field, ink, focus, live, dark, rule = a.PAINT
    c = Sheet(320, 240, body)
    if play:
        a.play(c)
    # Preserve contrast at both heights of the title and in large text.
    for y, h in ((28, 46), (194, 46)) if play else ((28, 212),):
        if name == "canyon":
            c.box(0, y, 320, h, ["2a5452", body, "1d4040"])
            c.box(0, y, 320, 1, "cea85a")
            c.box(0, y+h-1, 320, 1, dark)
            if y == 28 and play:
                for x in (6, 314):
                    bolt(c, x, 34, 2.1)
        elif name == "koi":
            c.box(0, y, 320, h, ["fff9e9", body, "f4efd6"])
            c.box(0, y, 320, 1, "a68a4b")
            c.box(0, y+h-1, 320, 1, "c3a569")
            for x in (1, 317):
                c.box(x, y+1, 1, h-2, "c5ab78")
        else:
            c.box(0, y, 320, h, ["fffaff", body, "e4dffa"])
            c.box(0, y, 320, 1.25, "ac70b1")
            c.box(0, y+h-2, 320, 2, "a4abf1")
            if y == 28 and play:
                for x in range(0, 320, 10):
                    c.box(x, y+h-2, 5, 2, "fff4b6")
    if not play:
        c.box(6, 53, 308, 147, rule, 4)
        c.box(7, 54, 306, 145, field, 3)
        if name == "koi":
            c.box(10, 57, 1, 138, "e7d9b2")
        elif name == "catcher":
            for x in range(14, 302, 11):
                c.box(x, 53.15, 5, .77, "d897d5")
    return c


def tile(name, tag):
    body, bevel, field, ink, focus, live, dark, rule = SCENES[name].PAINT
    c = Sheet(24, 18)
    if tag in ("PLATE", "DARK", "SLOT"):
        c.box(0, 0, 24, 18, rule, 2)
        c.box(1, 1, 22, 16, dark if tag == "DARK" else field if tag == "PLATE" else bevel, 1)
    else:
        down = tag == "KEY_DOWN"
        c.box(0, 0, 24, 18, dark if name == "canyon" else rule, 2)
        c.box(1, 1, 22, 16, bevel if down else body, 1)
        c.box(2, 1, 20, 1, rule if down else blend(field, "ffffff", .38))
        c.box(2, 16, 20, 1, body if down else rule)
    return c


def tab(name, on, down):
    body, bevel, field, ink, focus, live, dark, rule = SCENES[name].PAINT
    c = Sheet(64, 28, dark)
    if name == "canyon":
        c.box(.5, 1, 63, 26, "113639", 2)
        c.box(1, 1, 62, 25, ["ffdc84", "efb153"] if on else [bevel, body] if not down else body, 2)
        c.box(4, 2, 56, .88, "fff1b7" if on else "66836c")
        if on:
            c.box(15, 25, 34, 1, "9e5727")
    elif name == "koi":
        c.box(.2, 0, 63.6, 28, ["288760", "125d49"] if on else bevel if down else ["fff9e9", body])
        c.box(1, 26, 62, 1, "c69e58" if on else "cfb887")
        if on:
            c.poly([(25, 0), (31.5, 4), (38, 0)], "ffe2a2")
    else:
        c.box(0, 0, 64, 28, "ab97d3")
        c.box(.6, 1.25, 62.8, 26, ["9363d8", "6041a7"] if on else
              ["ffffff", "e7e4ff"] if not down else bevel, 6)
        c.box(3, 2, 58, 4, alpha("ffffff", 86), 2)
        if on:
            c.box(20, 24, 24, 1.6, "ffce68", .7)
    return c


def folder(name):
    a = SCENES[name]
    body, bevel, field, ink, focus, live, dark, rule = a.PAINT
    c = Sheet(120, 76)
    rim = dark if name != "koi" else "806343"
    c.box(19, 11, 32, 26, rim, 5)
    c.box(19, 17, 82, 47, rim, 6)
    c.box(21, 14, 28, 20, focus, 3)
    c.box(21, 20, 78, 40, focus, 4)
    c.box(24, 22, 72, 20, "ffffff", 3)
    c.box(16, 27, 88, 39, rim, 5)
    c.box(17.5, 28.5, 85, 36, [field, bevel], 4)
    if name == "canyon":
        trails.brass(c, 60, 46, 14, "386557")
    elif name == "koi":
        pond.pad(c, 60, 47, 18, .64)
        pond.flower(c, 60, 45, 13.5)
    else:
        prize.soft_star(c, 60, 46, 17)
    return c


def draw(name):
    a = SCENES[name]
    body, bevel, field, ink, focus, live, dark, rule = a.PAINT
    g = pack.Group(name)
    for tag, img, fmt in (("G_PLAY", floor(name, True), "rgb565"), ("G_LIST", floor(name, False), "etc1"),
                          ("WALL", top(name), "rgb565"), ("ROOM", top(name, True), "etc1")):
        g.sprite(tag, pixels(img.finish()), fmt=fmt, smooth=False)
    for tag in ("KEY", "KEY_DOWN", "PLATE", "DARK", "SLOT"):
        g.nine(tag, pixels(tile(name, tag).finish()), (2, 2, 2, 2), fmt="rgba8")
    for tag, size in (("BIG", (96, 100)), ("SIDE", (70, 74)), ("ROUND", (24, 24))):
        for down in (False, True):
            c = Sheet(*size)
            a.transport(c, tag, down)
            g.sprite(tag+("_DOWN" if down else ""), pixels(c.finish()), fmt="rgba8")
    for tag, w in (("FADER", 21), ("KNOB", 13)):
        c = Sheet(w, 15)
        if name == "canyon":
            c.box(.5, 1, w-1, 13, dark, 2)
            c.box(1.5, 2, w-3, 11, ["ffefad", "df963a"], 2)
            for x in (-2, 0, 2):
                c.box(w/2+x-.44, 5, .88, 5, "6b472a")
        elif name == "koi":
            c.circle(w/2, 7.5, 6.41, "9f7637")
            c.circle(w/2, 7.5, 5.51, ["9fe3ae", "3e9a67", "195342"])
            c.oval(w/2-1, 5, 2.28, .84, "e2ffc2")
        else:
            prize.candy(c, .45, 1, w-.9, 13, ["ffb6ec", "f3438a", "c63776"], "6e386c", 5.5)
        g.sprite(tag, pixels(c.finish()), fmt="rgba8")
    for tag in ("TAB", "TAB_ON", "TAB_DOWN"):
        face = tab(name, tag == "TAB_ON", tag == "TAB_DOWN")
        g.sprite(tag, pixels(face.finish()), fmt="rgb565", smooth=False)
    for tag, mask in starter().items():
        g.sprite(tag, mask, fmt="a4")
    g.sprite("BLANK", np.ones((4, 4, 4)), fmt="rgba8")
    c = Sheet(20, 20)
    c.circle(10, 10, 8, alpha("ffefbf", 46))
    c.sparkle(10, 10, 9)
    g.sprite("GLEAM", pixels(c.finish()), fmt="rgba8")
    # Keep the quiet paper backing at text depth. Each moving character
    # is its own original sprite with a one-pixel or wider sampling gutter.
    g.sprite("CARD", pixels(a.card().finish()), fmt="rgba5551", smooth=False, dither=False)
    for tag, canvas in a.sprites():
        g.sprite(tag, pixels(canvas.finish()), fmt="rgba4", smooth=True)
    c = Sheet(128, 64)
    c.box(0, 0, 128, 64, [bevel, field, body, bevel])
    for x in (3, 6, 121, 124):
        c.box(x, 1, 1, 62, rule)
    c.box(0, 0, 128, 2, live)
    c.box(0, 62, 128, 2, rule)
    g.texture("BOX_SIDE", pixels(c.finish()), fmt="rgb565")
    g.mesh("BOX", *crate_mesh())
    g.sprite("SPOT", tint(spot(), (20, 24, 34)), fmt="rgba8")
    cover = pixels(a.sleeve())
    for tag in ("SLEEVE", "JACKET"):
        g.sprite(tag, cover, fmt="rgb565")
    g.sprite("EMPTY", pixels(folder(name).finish()), fmt="rgba4")
    g.save()
    assert (pack.ROOT / f"assets/{name}.ftg").stat().st_size + 131200 <= pack.LIMIT


def collection(name):
    c = top(name, True)
    front = np.asarray(c.finish().convert("RGB"))
    for i in range(7):
        for x in (87-i, 328+i):
            c.box(x, 0, 1, 240, alpha("10202f", 98-13*i))
    edges = np.asarray(c.finish().convert("RGB"))
    return front, edges[:, 8:88], edges[:, 328:408]


def make_sounds(group):
    # Small contact noises. No soundtrack, sampled system sounds or startup cues.
    from strike import pack as sounds, struck, touch, mix
    def press(freq, release):
        ratio, air, decay = {"canyon": (.81, .37, .008), "koi": (1.17, .15, .018),
                             "catcher": (1.34, .29, .012)}[group]
        hz = freq*ratio
        knock = struck(.062, [(hz, decay, .84), (2.61*hz, decay*.71, .25), (4.7*hz, .005, .18)], .0004)
        return mix((0., air, touch(.023, 900, 3800, .003)), (.006 if release else .001, .89, knock))
    specs = [('TAB', 633), ('ROW', 315), ('OPEN', 761), ('CLOSE', 454), ('PRESS', 337), ('RELEASE', 558),
             ('ON', 921), ('OFF', 687), ('PUSH', 816), ('UNPUSH', 628), ('KEY', 573), ('STAR', 938),
             ('FLIP', 416), ('STOP', 261)]
    sounds(group, {k: (.114 if k == 'ROW' else .19, lambda i=i, k=k: press(i, k in ('RELEASE', 'OPEN')))
                   for k, i in specs})
