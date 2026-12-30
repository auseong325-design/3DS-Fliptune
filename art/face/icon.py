# SPDX-License-Identifier: MIT
"""The app icons and wordmark. The R1 HOME plates have their own masters, see home.py.

    cargo run --release -p ft-view --example opening && python art/face/icon.py"""
from pathlib import Path
import cv2
import numpy as np
from PIL import Image, ImageFilter
import film, make, word         # noqa: E401

BRAND = Path(__file__).resolve().parent / 'brand'
# outline; lacquer from dark to light; velvet; paper; brass from dark to light; steel
COLOURS = dict(zip('K1234VvcabdeSs', (0x26120F, 0x5A1D14, 0x98391F, 0xCF6638, 0xF3B08C, 0x0F2634, 0x1D4C62, 0xFBF0D2, 0x5A3116, 0xA86F2C, 0xDFAE4A,
                                      0xFFE79E, 0x7088A0, 0xE2EBF0)))
# The console shows icons as full squares without opacity: there the box stands on paper
PAPER, INK = (0xF7, 0xEB, 0xCF), (0x2A, 0x16, 0x11)
LIGHT, RIM = (0xFF, 0xFA, 0xEE), 2.2       # the rim, in points
# Match the red 3 on the lower screen. The stems, heads and beam are cut on each grid.
COLOURS.update({key: int.from_bytes(bytes(rgb), 'big') for key, rgb in zip('Rrt', (word.RED, word.RED_EDGE, word.RED_SIDE))})
I48 = """
................................................
..........................KKKKK.................
......................KKKK22233K................
..................KKKK2233333233K....KKKKKKK....
..............KKKK22333333vvvv23K...KRRRRRRRK...
..........KKKK22333333vvvvvvvv23K...KrrrrrRRRK..
......KKKK22333333vvvvvvvvvvvv23K...KtttttRRRrK.
....KK22333333vvvvvvvvvvvvccvv233K...KKKKKRRRtK.
...K223333vvvvvvvvvvvvccccccvv223K.......KRRrK..
...K233vvvvvvvvvvvccccaaccccvv223K.....KKRRrtK..
...K23vvvvvvvvccccaaaaaaccccvvv23K....KRRRRtK...
...K23vvvccccccccaaaaacaccccvvv23K....KrrrRRK...
...K23vvvccccccccacccccaccccvvv23K....KtttrRRK..
...K223vvccccccccacccccacccccvv233K....KKKtRRRK.
...K223vvvcccccccaccccaacccccvv233K.......KRRRK.
....K23vvvcccccccacccaaacccccvv223K..KKKKKRRRrK.
....K23vvvccccccaaccaaaacccccvvv23K.KRRRRRRRrtK.
....K23vvvcccccaaacccaaccccccvvv23K.KrrrrrrrtK..
....K234vvccccaaaaccccccccvvvvvv23K.KtttttttK...
....K224vvcccccaacccccvvvvvvvvv223K..KKKKKKK....
.....K24vvvcccccccvvvvvvvvvv222222K.............
.....K24vvvcccvvvvvvvvvvv22222d2223K............
.....K23vvvvvvvvvvvvv222222222222223K...........
.....K233vvvvvvvvv22222222222addddbV3K..........
.....K224vvvvvv22222222222addddaeeeb23K.........
......K23vv222233222222ddddeeeeeeaebV23K........
......K133233dd332VddddeeeaeaeedaddbVV23K.......
.......KK33333322abeeaeaeeeadddddddbVVV23K......
.........K3322VVVaaeeeedddddddadddbbVVVV23K.....
........K32VVVVssaaeddaddadddddbbbbsadbVV23K....
........K23VVVVSSaadaddddddbbbbsasasabdbVV23K...
........K223VVVVsaaddddbbbbsasasasasssbbbVV3K...
........K2233VVbaVabbbbsasasasasssssssssa333K...
........K22233bbdddabsasasasssssssssS3333222K...
.......KKK2223bddsdddsasssssssssSS3333222222K...
......KdedK2223ddddddssssssssSS3333222222222K...
.....KeaadK22233eeeedbssssSS3333322222222222K...
.....KdaadK1ee333bbddbssS333322ded2222222222K...
.....KdaabdedK333abdbbb33322222bab2222222222K...
......KbKeaadK12333332222222222222222222KKKK....
........KdaadK1222222222222222222222KKK.........
........KdaabK1222222222222222222KKK............
.........KdbK.K122222222222222KKK...............
..........KK...K22222222222KKK..................
...............K22222222KKK.....................
................K2222KKK........................
.................KKKK...........................
................................................
"""
I24 = """
............KKKK........
........KKKK3333K..KKK..
....KKKK33vvvvv2K.KRRRK.
..KK3333vvccccv2K..KKKRK
.K23vvvvccaaccv2K...KRrK
.K2vvcccaaaaccv2K..KRRK.
.K23vcccaccaccv23K..KKRK
..K3vcccacaaccvv3K...KRK
..K3vccaacabccvv3K.KRRrK
..K3vccabccccvvv2K..KKK.
..K2vvccccvvv2222K......
..K23vvvvv22222222K.....
...K3vv222222deeeV3K....
...K333322adeaeeabV3K...
....K3VVVaeaeddadbVV3K..
....K2VssaddddsSsSsbV3K.
..KKK23bddbsSsSssss322K.
.Kded223dsdssssS322222K.
.Kdade13debSS33db22222K.
..Kbdad2333322222222KK..
...Kbdd1222222222KKK....
....KKKK222222KKK.......
.......K2222KK..........
........KKKK............
"""


def icon(text):
    rows = text[1:-1].split('\n')
    a = np.zeros((len(rows), len(rows[0]), 4), np.uint8)
    for y, row in enumerate(rows):
        for x, k in enumerate(row):
            if k != '.':
                v = COLOURS[k]
                a[y, x] = v >> 16, v >> 8 & 255, v & 255, 255
    return Image.fromarray(a)


def on(ground, im, at=(0, 0)):
    ground.paste(im, at, im)
    return ground


def solid_box():
    """The box as the opening ends with it, four times as large and without its black ground"""
    whole = make.solids()[1]
    k, m = 16, np.zeros((240 * 16, 400 * 16), np.uint8)
    for t in np.round(make.Camera(whole).screen(whole)[..., :2] * k * 16 - 8).astype(np.int32):
        cv2.fillConvexPoly(m, t, 255, shift=4)
    top = Image.open(make.ROOT / 'shots/opening/box.png').convert('RGB')
    top.putalpha(Image.fromarray(cv2.resize(m, top.size, interpolation=cv2.INTER_AREA)))
    return top.crop(top.getbbox())


def sixteen(im):
    """Sixteen steps a channel are all that the plate of the HOME menu has: the error of every point goes to its neighbours, or
    lacquer and velvet would fall into bands. Where nothing is seen the colour of the nearest edge lies, for the menu looks at the
    plate through a filter and would otherwise mix black into the edges."""
    a = np.asarray(im).astype(float)
    _, near = cv2.distanceTransformWithLabels((a[..., 3] < 8).astype(np.uint8), cv2.DIST_L2, 5, labelType=cv2.DIST_LABEL_PIXEL)
    colours = np.zeros((near.max() + 1, 3))
    seen = a[..., 3] >= 8
    colours[near[seen]] = a[seen][:, :3]
    a[..., :3] = colours[near]
    out = np.zeros(a.shape, np.uint8)
    for y in range(a.shape[0]):
        step = 1 - 2 * (y & 1)
        for x in range(a.shape[1])[::step]:
            v = np.clip(np.round(a[y, x] / 17), 0, 15) * 17
            e, out[y, x] = a[y, x] - v, v
            if a[y, x, 3] in (0, 255):
                e[3] = 0
            for dx, dy, part in ((step, 0, 7), (-step, 1, 3), (0, 1, 5), (step, 1, 1)):
                if y + dy < a.shape[0] and 0 <= x + dx < a.shape[1]:
                    a[y + dy, x + dx, :3] += e[:3] * part / 16
    return Image.fromarray(out)


def banner():
    """The box and the name stand free on the background of the menu, which can be white or, with a theme, nearly black: around the
    letters runs a rim of light paper."""
    box = solid_box()
    h = 116
    # a little soft first: the teeth of the comb are closer together than the points here
    box = box.filter(ImageFilter.GaussianBlur(.55 * box.height / h)).resize((round(box.width * h / box.height), h), Image.LANCZOS)
    a = film.drawn(256 - box.width - 16)
    whole = Image.new('RGBA', (256, 128))
    whole.alpha_composite(box, (4, 6))
    letters = np.zeros((128, 256))
    y, x = 64 - round(a.shape[0] * .42), box.width + 11
    letters[y:y + a.shape[0], x:x + a.shape[1]] = a
    away = cv2.distanceTransform((cv2.resize(letters, None, fx=8, fy=8, interpolation=cv2.INTER_CUBIC) < .5).astype(np.uint8), cv2.DIST_L2, 5) / 8
    rim = cv2.resize(np.clip(RIM + .5 - away, 0, 1), (256, 128), interpolation=cv2.INTER_AREA)
    for shape, colour in ((rim, LIGHT), (letters, INK)):
        layer = np.dstack([np.full(shape.shape, v) for v in colour] + [np.round(shape * 255)]).astype(np.uint8)
        whole.alpha_composite(Image.fromarray(layer))
    return sixteen(whole)


if __name__ == '__main__':
    BRAND.mkdir(exist_ok=True)
    for n, text in ((48, I48), (24, I24)):
        im = icon(text)
        on(Image.new('RGB', im.size, PAPER), im).save(make.ROOT / f'app/icon-{n}.png', optimize=True)
        im.save(BRAND / f'box-{n}.png', optimize=True)
    for colour, rgb in (('dark', '#2a1611'), ('light', '#ffffff')):
        (BRAND / f'name-{colour}.svg').write_text(film.svg(rgb), encoding='utf-8', newline='\n')
    name = word.picture()
    name.save(BRAND / 'name-points.png', optimize=True)
