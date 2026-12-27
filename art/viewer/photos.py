"""Makes the photographs with two pictures that show.txt puts on the card of the model:   python art/viewer/photos.py
Painted, not taken: a kite over a hill, and a mug at a window. What is near is moved further between the two lenses."""
import math
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

K, W, H = 2, 640, 480
to = Path(__file__).parent / 'card/DCIM/100NIN03'


def picture(layers, eye):
    out = Image.new('RGB', (W * K, H * K))
    for depth, blur, paint in layers:
        layer = Image.new('RGBA', out.size, (0, 0, 0, 0))
        paint(ImageDraw.Draw(layer), lambda x, y: ((x - eye * depth / 2) * K, y * K))
        out.paste(layer, (0, 0), layer.filter(ImageFilter.GaussianBlur(blur * K)))
    return out.resize((W, H), Image.LANCZOS)


def shape(points, colour):
    return lambda d, at: d.polygon([at(*p) for p in points], colour)


def disc(x, y, rx, ry, colour):
    return shape([(x + rx * math.cos(k * math.tau / 48), y + ry * math.sin(k * math.tau / 48)) for k in range(48)], colour)


def all_of(*parts):
    return lambda d, at: [p(d, at) for p in parts]


def hill(y, high, wave, colour, start=0.):
    top = [(x, y - high * math.sin(x / wave + start) - high * .3 * math.sin(x / wave * 2.7 + 1)) for x in range(-60, 720, 12)]
    return shape(top + [(720, 500), (-60, 500)], colour)


def tree(x, y, s, dark, light):
    return all_of(shape([(x - 7 * s, y), (x + 7 * s, y), (x + 4 * s, y - 90 * s), (x - 4 * s, y - 90 * s)], (96, 70, 52, 255)),
                  *(disc(x + a * s, y - b * s, r * s, r * s, dark) for a, b, r in ((-30, 95, 34), (26, 100, 36), (0, 130, 40))),
                  *(disc(x + a * s, y - b * s, r * s, r * s, light) for a, b, r in ((-36, 104, 22), (18, 112, 24), (-6, 142, 27))))


full = lambda c: shape([(-60, -10), (720, -10), (720, 500), (-60, 500)], c)
kite = all_of(shape([(402, 88), (452, 140), (428, 214), (368, 150)], (214, 62, 52, 255)), shape([(402, 88), (452, 140), (410, 146)], (240, 180, 70, 255)),
              shape([(428, 214), (437, 236), (419, 234)], (240, 180, 70, 255)), shape([(410, 146), (412, 146), (250, 420), (247, 420)], (250, 246, 236, 255)))
child = all_of(disc(244, 330, 19, 21, (66, 46, 40, 255)), disc(247, 335, 15, 16, (236, 196, 164, 255)),
               shape([(224, 352), (264, 352), (274, 424), (214, 424)], (58, 104, 168, 255)), shape([(258, 356), (272, 384), (252, 424), (244, 414), (258, 384)], (46, 86, 146, 255)),
               shape([(222, 424), (240, 424), (238, 474), (224, 474)], (70, 62, 78, 255)), shape([(248, 424), (268, 424), (266, 474), (252, 474)], (70, 62, 78, 255)))
grass = all_of(*(shape([(x, 490), (x + 9, 490), (x + 5 + 14 * math.sin(x), 490 - 46 - 30 * abs(math.sin(x * 1.7)))], c)
                 for x in range(-40, 700, 11) for c in [((88, 132, 60, 255), (112, 156, 70, 255), (70, 112, 58, 255))[x % 3]]))
park = [(0, 0, full((150, 200, 226, 255))), (0, 3, all_of(disc(140, 90, 70, 24, (246, 248, 246, 255)), disc(190, 78, 52, 26, (246, 248, 246, 255)), disc(560, 60, 60, 18, (240, 244, 246, 255)))),
        (2, 1, hill(300, 26, 90, (124, 160, 150, 255))), (4, .6, hill(356, 18, 130, (120, 164, 96, 255), 2)),
        (8, .4, all_of(tree(560, 392, 1.2, (62, 112, 66, 255), (92, 142, 74, 255)), tree(90, 384, .9, (70, 118, 70, 255), (102, 148, 80, 255)))),
        (9, .4, hill(424, 8, 120, (142, 178, 88, 255), 1)), (14, .3, all_of(kite, child)), (30, .8, grass)]
window = all_of(full((228, 216, 196, 255)), shape([(70, -10), (570, -10), (570, 330), (70, 330)], (176, 206, 220, 255)))
town = all_of(*(shape([(x, 330), (x + w, 330), (x + w, 330 - h), (x, 330 - h)], c) for x, w, h, c in
                ((80, 90, 120, (150, 120, 112, 255)), (180, 70, 180, (172, 150, 128, 255)), (262, 110, 96, (136, 128, 132, 255)), (384, 80, 210, (164, 138, 122, 255)), (476, 90, 140, (142, 122, 116, 255)))))
bars = all_of(*(shape(p, (250, 246, 238, 255)) for p in ([(306, -10), (330, -10), (330, 330), (306, 330)], [(70, 140), (570, 140), (570, 158), (70, 158)], [(40, 322), (600, 322), (616, 352), (24, 352)])))
mug = all_of(disc(330, 452, 118, 22, (120, 88, 66, 255)), disc(424, 372, 42, 46, (206, 70, 58, 255)), disc(424, 372, 25, 29, (188, 156, 128, 255)),
             shape([(248, 300), (404, 300), (392, 446), (262, 446)], (222, 82, 66, 255)), disc(327, 446, 65, 13, (222, 82, 66, 255)),
             shape([(268, 300), (300, 300), (298, 452), (276, 450)], (238, 128, 106, 255)), disc(326, 300, 78, 18, (244, 226, 208, 255)), disc(326, 303, 68, 13, (88, 54, 40, 255)))
room = [(0, 0, window), (0, 2, town), (10, .5, bars), (15, .5, shape([(-60, 352), (720, 352), (720, 500), (-60, 500)], (178, 138, 100, 255))), (26, .3, mug)]

to.mkdir(parents=True, exist_ok=True)
for n, scene in enumerate((room, park), 1):
    left, right = (picture(scene, eye) for eye in (-1, 1))
    left.save(to / f'HNI_{n:04}.MPO', format='MPO', save_all=True, append_images=[right], quality=88)
    print(to / f'HNI_{n:04}.MPO', (to / f'HNI_{n:04}.MPO').stat().st_size)
