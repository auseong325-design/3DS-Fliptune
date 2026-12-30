# SPDX-License-Identifier: MIT
"""Night railway outside the window. Screens are 400 points wide, with eight more on each side for stereo."""
import math
import random

import numpy as np
from PIL import Image, ImageDraw

from metal import GOLD, WHITE, cut, grain, print_on, recess, screw


def mix(a, b, k):
    return tuple(round(t + (u-t)*k) for t, u in zip(a, b))


def night():
    rng = random.Random(817)
    w, h = 416, 160
    # The haze is brightest at the river mouth. Leave the clock against unbroken blue.
    y, x = np.mgrid[:h, :w]
    sky = np.zeros((h, w, 3))
    pts = [(0, (12, 13, 32)), (22, (26, 26, 55)), (56, (64, 48, 91)),
           (84, (155, 78, 100)), (101, (255, 144, 94)), (110, (241, 123, 70)),
           (111, (62, 45, 77)), (123, (31, 29, 53)), (160, (27, 29, 55))]
    for j in range(3):
        sky[..., j] = np.interp(y, [p[0] for p in pts], [p[1][j] for p in pts])
    sky += 9*np.exp(-((x-308)/94)**2)[..., None]
    sky += np.random.default_rng(72).normal(0, 1.35, (h,w,1))
    distance = np.hypot(x-305, y-51)
    sky += np.exp(-((distance/33)**2))[..., None] * (49, 38, 27)
    im = Image.fromarray(np.clip(sky, 0, 255).astype('uint8'))
    d = ImageDraw.Draw(im)
    for i in range(130):
        x, y = rng.randrange(416), rng.randrange(23, 81)
        d.point((x,y), rng.choice(['#715875', '#a0839a', '#816782', '#dac5b4']))
    for x, y in [(175, 35), (251, 49), (327, 31), (368, 61), (112, 49)]:
        d.line((x, y-2, x, y+2), '#886f89')
        d.line((x-2, y, x+2, y), '#a392a5')
        d.point((x, y), WHITE)
    # Warm rising moon, with a second set of wisps blown across its foot.
    for r,c in [(19, '#cb8b74'), (18, '#ffc888'), (17, '#ffe1b2')]:
        d.ellipse((305-r,51-r,305+r,51+r), c)
    for x,y,w in [(296, 46, 3),(302, 53, 5),(296, 51, 3),(303, 38, 4),(315, 55, 2),(312, 41, 2),(307, 61, 4)]:
        d.ellipse((x-w,y-w,x+w,y+w), '#f6d6a9')
    for x,y,span,c in [(5,51,135,'#58446e'),(111,66,78,'#805175'),(164,54,39,'#62486c'),
                        (209,72,72,'#985970'),(277,64,48,'#e69989'),(304,61,26,'#ffaa83'),
                        (318,67,63,'#aa6379'),(363,49,41,'#5e4167'),(270,76,95,'#bc6977')]:
        d.polygon([(x,y),(x+span//3,y-1),(x+span//2,y-3),(x+span*2//3,y-2),
                   (x+span*3//4,y-2),(x+span,y),(x+10,y+1)], c)
        d.line((x+2,y+3,x+span//3,y+3), c)
    for height, col, col2, s in [(92,'#a45e77','#d57c78',23),(100,'#684366','#7d5272',19)]:
        for x in range(-10, 420, 7):
            y = height-rng.randrange(s)
            w = rng.randrange(4, 15)
            d.rectangle((x, y, x+w, 110), col)
            d.line((x, y, x+w, y), col2)
            if rng.randrange(3) == 0:
                d.line((x+3, y-4, x+3, y), col)
    # Shafts from the warehouses and the moon are broken by cross-waves.
    for x in range(10, 416, 11):
        c = rng.choice([(229, 117, 79), (129, 80, 116), (114, 99, 128), (243, 167, 103)])
        for y in range(113, 156):
            if rng.random() < .45:
                a = x + rng.randrange(-4, 5)
                d.line((a, y, a+rng.randrange(1, 8), y), mix((27, 27, 56), c, rng.uniform(.12,.66)*(158-y)/45))
    for i in range(90):
        y = rng.randrange(116, 158)
        x = 305 + rng.randrange(-11, 11) - (y-116)//6
        w = rng.randrange(2,13)
        d.line((x-w//2,y,x+w//2,y), mix((38, 36, 64),(255, 180, 112),rng.uniform(.13,.76)))
    return im


def district():
    """24 vertical strips of lit windows over the same buildings in shadow."""
    rng = random.Random(39)
    im = Image.new('RGBA', (416, 91))
    lit = Image.new('RGBA', (240, 72))
    d, lamps = ImageDraw.Draw(im), ImageDraw.Draw(lit)
    # The back streets: water towers, aerials, roof terraces.
    for x in range(0, 416, 9):
        y = rng.randrange(43, 68)
        w = rng.randrange(9, 20)
        c = rng.choice(['#533452','#553655','#4d3453','#432f4b'])
        d.rectangle((x, y, x+w, 88), c)
        d.rectangle((x+4, y-2, x+9, y+16), c)
        for k in range(y+3, 80, 4):
            for j in range(x+1, x+w-1, 4):
                if rng.random() < .4:
                    d.line((j,k,j+1,k), rng.choice(('#956073','#e99269','#eeb784')))
    # Lattice transmission tower, with its red navigation light.
    for off, c in [(1,'#301e38'), (0,'#975469')]:
        d.line((232+off, 4, 232+off, 55), c)
        for side in [-1,1]:
            d.line((232+off, 12, 232+side*8+off, 58), c)
        for y in range(15, 54, 7):
            width = 1+(y-14)//6
            d.line((232-width+off, y, 232+width+off, y), c)
            d.line((232-width+off, y, 233+width+off, y+7), c)
            d.line((232+width+off, y, 231-width+off, y+7), c)
    d.rectangle((227,20,237,22), '#2f213b')
    d.line((228,20,236,20), '#ffb17d')
    d.rectangle((231, 4, 233, 5), '#ff5833')
    d.point((232, 4), '#ffe1ac')
    # Offset by 8 for the extra width, so office i starts at screen x=150+i*20.
    for i, top in enumerate((44, 31, 54, 47, 38, 57, 52, 61, 50, 33, 43, 29)):
        x = 158 + i*20
        front = rng.choice(['#221f3b', '#27223f', '#1c1e37', '#282137'])
        d.rectangle((x, top, x+19, 86), front)
        d.line((x, top, x+18, top), '#77445f')
        d.rectangle((x+16, top+1, x+19, 86), '#15172a')
        if i % 3:
            d.rectangle((x+1, top-4, x+13, top), front)
            d.line((x+3,top-8,x+3,top-4), '#27203a')
            d.point((x+3, top-8), '#ff7655')
        else:
            d.line((x+3, top-1, x+12, top-1), '#db8869')
        if i in (2, 6, 9):
            d.line((x+18, top+2, x+18, 75), '#b76454')
        elif i in (1, 7):
            d.line((x+3, top-7, x+11, top-7), '#9e5d63')
            d.line((x+8, top-8, x+8, top-4), '#2f233f')
        for y in range(top+3, 77, 4):
            if (y+1-top) % 16 == 0 and i in (0, 4, 5, 8, 10):
                d.line((x+1,y,x+15,y), '#56324c')
                continue
            for off in ((1, 5, 11, 15) if i%3 else (3, 8, 13)):
                seed = rng.random()
                on = rng.choice(('#eab16c','#ffe0a5','#ec925c','#eab186'))
                # A single building has a mixture of lamp temperatures.
                if i in (3,6,9,12) and seed < .28:
                    on = '#c6b6ab' if y%3 else '#eba77b'
                colour = on if seed < .17 else '#965367' if seed < .33 else '#3e3450'
                d.rectangle((x+off, y, x+off+2, y+1), colour)
                if .17 <= seed < .85:
                    lamps.rectangle((20*i+off,y-6,20*i+off+2,y-5), on)
    d.rectangle((0,80,415,89), '#151327')
    for i in range(0, 416, 5):
        d.line((i, 86, i+2, 86), rng.choice(('#d67345', '#63506b', '#fdbc6f')))
    return im, lit


def train():
    """A pair of driving cabs and two trailers, travelling to the left."""
    im = Image.new('RGBA', (222, 22))
    d = ImageDraw.Draw(im)
    for i in range(4):
        x = 20+i*50
        cut(d, (x,4,x+48,19),3,'#100e25')
        cut(d, (x+1,3,x+47,16),3,'#b77564')
        d.rectangle((x+2,5,x+46,14),'#f0b575')
        d.line((x+4,3,x+44,3), '#ffe0a2')
        d.line((x+2,14,x+46,14), '#ff602c', 2)
        d.rectangle((x+1,7,x+47,12), '#39243b')
        d.rectangle((x+14,1,x+33,2),'#4a374e')
        d.line((x+14,1,x+33,1),'#b66a68')
        for a in (6, 35):
            d.rectangle((x+a,16,x+a+6,19),'#181326')
            d.line((x+a+1,18,x+a+5,18),'#715267')
        for j in range(7):
            a = x+4+j*6
            if (i == 0 and j == 0) or (i == 3 and j == 6):
                continue
            if j in (2,5):
                d.rectangle((a-1,6,a+4,16), '#a45143')
                d.rectangle((a,7,a+3,11),'#ffbc63')
                d.line((a+2,7,a+2,16), '#673642')
            else:
                light=('#ffda94','#f9c783','#e9ad65','#bf835d','#ffd999')[(i*3+j)%5]
                d.rectangle((a,8,a+3,11), light)
                d.line((a,8,a+3,8), '#df9e69')
                if (i,j) in ((0,1),(0,4),(1,0),(1,1),(2,3),(2,6),(3,1),(3,4)):
                    d.point((a+1,10), '#834a4a')
                    d.line((a+1,11,a+2,11), '#834a4a')
                    if j in (0,4):
                        d.point((a+2,9), '#80505a')
                        d.line((a+2,10,a+3,11), '#744155')
        if i != 3:
            d.line((x+48,6,x+48,16),'#4d3440')
            d.line((x+49,7,x+49,16),'#120f23')
    d.polygon([(20,13),(24,5),(25,5),(24,13)], '#231f36')
    for i in range(20):
        d.line((i,14,i,14+(20-i)//7), (255,200,106, i*7))
    d.rectangle((20,13,23,14), '#fff8bb')
    d.line((216,13,218,13), '#ff3341', 2)
    return im


def bridge():
    """The near girders conceal the wheels and the shoes actually meet the piers."""
    im = Image.new('RGBA', (416, 61))
    d = ImageDraw.Draw(im)
    for x in range(16, 430, 77):
        d.rectangle((x-5, 34, x+6, 55), '#161527')
        d.rectangle((x-8, 38, x+8, 42), '#161527')
        d.rectangle((x-4,42,x-2,52), '#554058')
        d.line((x-7,54,x+9,54), '#100f22')
        d.line((x-4,56,x+7,56), '#584359')
        d.line((x-5,59,x+4,59), '#18162d')
        d.line((x-8,57,x-3,57), '#a85e49')
    for x in range(-4, 416, 14):
        d.line((x,31,x+7,38,x+14,31), '#171324', 2)
        d.line((x,31,x+7,38), '#6d4153')
    d.rectangle((0,27,415,31), '#110f23')
    d.line((0,27,415,27), '#bd8057')
    d.line((0,29,415,29), '#463047')
    d.line((0,38,415,38), '#131125', 2)
    d.line((0,39,415,39), '#53405a')
    for x in range(0,416,6):
        d.line((x,24,x,28),'#21162b')
    d.line((0,24,415,24),'#442c40')
    for x in range(-25, 480, 77):
        # Curved power line, hanging from each upright.
        for i in range(77):
            d.point((x+i, 3+round(3.6*i*(77-i)/(38.5**2))), '#372439')
        d.line((x, 1, x, 28), '#120f24', 2)
        d.line((x+1, 4, x+1, 17), '#604056')
        d.line((x-4, 3, x+4, 3), '#170f24', 2)
        d.line((x-3, 3, x, 7), '#25182d')
        d.line((x+3, 2, x+4, 2), '#feaa61')
    return im


def roof():
    """Riveted sign, posts, service ladder and water pipes of the corner house."""
    im = Image.new('RGBA', (167, 139))
    d = ImageDraw.Draw(im)
    # Screen origin (-8, 21). Poster at (19, 31).
    d.rectangle((0, 126, 154, 139), '#151224')
    for x in range(4,155,13):
        d.rectangle((x,129,x+7,137), '#d58348' if x%3 else '#362b41')
        d.line((x+2,129,x+2,137), '#211831')
    d.rectangle((0,125,157,128),'#31233a')
    d.line((0,124,157,124),'#ae6655')
    for x in (14, 146):
        d.rectangle((x, 7, x+4, 127), '#100e1c')
        d.line((x, 6, x, 125), '#816255')
        d.line((x+1, 6, x+1, 123), '#604351')
    for y in range(14,120,18):
        d.line((147,y,157,y+9,147,y+18), '#282139', 2)
        d.line((156,y,156,y+18), '#0d0e1d')
        d.point((155,y+9),'#d08552')
    d.line((162,88,162,123,166,123), '#1a162b', 2)
    for y in range(93,124,5):
        d.line((157,y,162,y),'#473546')
    cut(d,(19,6,146,127),2,'#0d0c1b')
    cut(d,(20,5,145,125),2,'#635062')
    cut(d,(21,5,144,124),1,'#2c2539')
    d.rectangle((24,7,141,123),'#191627')
    # The back of the hoarding remains when there is no song.
    for y in range(10, 122, 8):
        d.rectangle((27,y,138,y+6), '#3a3045')
        d.line((27,y,138,y), '#635066')
    for x in [40, 116]:
        d.rectangle((x, 10, x+3, 121), '#2b2034')
        d.line((x,10,x,121), '#7c5960')
        for y in range(15,121,16):
            d.point((x+2,y), '#be8666')
    d.line((26,9,139,9), '#e3a469')
    d.line((26,9,26,121), '#96705b')
    d.line((139,9,139,122), '#7e5a5a')
    d.line((28,122,139,122), '#ce8958')
    for x in [22,143]:
        for y in [7,66,122]:
            d.point((x,y),'#f4bc74')
    for x in [35,79,122]:
        d.rectangle((x+2,1,x+3,5), '#161326')
        cut(d,(x-4,2,x+10,6),1,'#211a2a')
        d.line((x-3,2,x+9,2),'#896257')
        d.line((x-3,6,x+9,6),'#e9a261')
        d.line((x-2,7,x+8,7),'#ffdb89')
    # A repair strip on the lower edge of the metal.
    d.line((45,124,60,124),'#795457',2)
    d.line((44,123,59,123),'#996f5b')
    return im


def rod():
    im = Image.new('RGBA', (97, 134))
    d = ImageDraw.Draw(im)
    for x,y,u,v,r in [(8,130,40,73,7),(40,73,69,28,5),(69,28,87,2,3)]:
        d.line((x+1,y+1,u+1,v+1), '#1a1a2b', r+1)
        d.line((x,y,u,v), '#4a4353', r)
        d.line((x-1,y-1,u-1,v-1), '#989398', r-2)
        d.line((x-1,y-1,u-1,v-1), '#fbd59f')
        if r > 3:
            d.line((u-4,v-2,u+4,v+3), '#252236', 3)
            d.line((u-4,v-2,u+4,v+3), '#e5b78a')
    d.line((84,6,88,1),'#231d30',6)
    d.line((84,5,87,1),'#beb1a1',2)
    d.ellipse((1,118,20,136),'#0d0c1b')
    d.ellipse((2,119,19,135),'#77717d')
    d.ellipse((3,120,18,134),'#3f3c4b')
    screw(d,10,127)
    return im


def skyline():
    """No poster in the empty player. Look across the boiler house to its tank."""
    im = Image.new('RGBA',(156,116))
    d = ImageDraw.Draw(im)
    d.rectangle((0,69,53,115), '#151525')
    d.rectangle((0,69,11,115),'#282238')
    d.line((0,69,53,69), '#855160', 2)
    for x in range(7, 47, 10):
        for y in range(77,114,10):
            d.rectangle((x,y,x+6,y+6),'#664356')
            d.rectangle((x,y+1,x+2,y+5), '#ffb368' if (x-y)%3 else '#27243c')
            d.rectangle((x+4,y+1,x+6,y+5),'#3d2e43')
    # Small broadcast mast between the clock and the rooftops.
    d.line((23,13,23,69),'#151528',2)
    for i in range(4):
        y = 15+6*i
        d.line((14-3*i,y,33+3*i,y-2),'#3c3049')
        d.line((14-3*i,y-1,26,y-2),'#ab706a')
    d.line((0,30,12,36,23,38,45,41,65,39,86,32),'#2b2034')
    d.line((23,27,39,42,47,63),'#221c31')
    # Tank on a braced trestle.
    for x in (65, 105):
        d.line((x,46,x,99),'#191629',4)
        d.line((x+2,46,x+2,99),'#61425a')
    d.line((65,56,105,94),'#19182d',3)
    d.line((105,56,65,94),'#19182d',3)
    d.rectangle((59,22,111,55),'#30273d')
    for x in range(62,112,5):
        d.line((x,25,x,55), '#51405a' if x>91 else '#201a31')
    for y in (28,41,52):
        d.line((58,y,112,y),'#17152a',3)
        d.line((58,y+1,112,y+1),'#95645f')
    d.polygon([(54,22),(82,8),(89,8),(116,22)], '#201b30')
    d.line((81,8,89,8,116,22),'#d17d5e')
    d.line((55,23,116,23),'#100e21',3)
    d.line((77,11,82,8,85,1),'#161227',2)
    d.rectangle((55,55,115,59),'#151424')
    for x in (112,119):
        d.line((x,26,x,90),'#23192a',2)
    for y in range(32,90,5):
        d.line((112,y,119,y),'#141123')
    d.rectangle((35,91,138,115),'#171526')
    d.rectangle((35,90,143,94),'#0e0e1a')
    d.line((35,90,143,90),'#b2695e')
    for x in range(41,132,12):
        d.rectangle((x,97,x+8,104),'#3a2b42' if x%5 else '#e58b50')
        d.line((x+4,98,x+4,104),'#191426')
    d.line((37,106,136,106),'#463349')
    return im


def set_top():
    """Injection-moulded case. Backlamp under smoked glass and a metal lip along the dial."""
    im = grain(416, 90, (40, 39, 53), 2347)
    d = ImageDraw.Draw(im)
    d.rectangle((0, 0, 415, 5), '#161828')
    d.line((0, 0, 415, 0), '#777384')
    d.line((0, 1, 415, 1), '#525060')
    d.line((0, 2, 415, 2), '#393945')
    d.line((0, 6, 415, 6), '#6a6570')
    for x in (15, 400):
        for j in range(10):
            y = 20+j*6
            d.line((x-4,y,x+4,y),'#090a13', 3)
            d.line((x-4,y+2,x+4,y+2),'#595a68')
        screw(d, x, 12)
    recess(d,(24,8,391,87),5, '#20121d')
    # The tuner and the clock share a glass, but not a line of print.
    d.line((30,11,311,11),'#75473c')
    d.line((290,16,290,55),'#7f4630')
    d.line((291,16,291,55),'#120e18')
    d.line((292,16,292,55),'#46262a')
    for j in range(23):
        k = math.sin((j+2)*math.pi/27)**.6
        d.line((27,61+j,389,61+j),mix((33,16,25),(75,32,26),k))
    d.line((27,59,388,59),'#080912')
    d.line((28,60,387,60),'#a65429')
    print_on(d,32,68,'FM', GOLD,2)
    d.line((54,65,54,80), '#915230')
    for i in range(81):
        x = 62+4*i
        h = 9 if i % 8 == 0 else 6 if i%4 == 0 else 3
        d.line((x,63,x,62+h), WHITE if h == 9 else '#ff993d')
        if i%8 == 0:
            s = str(i//8*10)
            print_on(d, x-2*len(s)+1,75,s, '#ffc26c')
    d.line((26,83,388,83),'#211323')
    d.line((27,84,387,84),'#5e4242')
    # Upper vents, two polished stretches on the edge where a thumb rests.
    for x in [27, 41, 55]:
        d.line((x,2,x+8,2),'#090a13',2)
        d.line((x,4,x+8,4),'#584d53')
    d.line((297,0,348,0),'#b5a698')
    d.line((318,1,340,1),'#817878')
    return im


def needle():
    im = Image.new('RGBA', (13, 27))
    d = ImageDraw.Draw(im)
    d.rectangle((7,4,10,25), (23,11,17,170))
    d.rectangle((5,2,7,25), '#8d2b16')
    d.line((6,3,6,24), '#ff5c13',2)
    d.line((5,4,5,24), '#ffc565')
    cut(d,(0,0,12,5),1, '#0a0a17')
    cut(d,(1,1,11,4),1,'#ac4d1f')
    d.line((2,1,10,1), '#ffe49c')
    d.line((4,3,8,3), '#ff9333')
    d.line((4,24,8,24), '#ff9d36')
    return im


def room(sky, city, iron):
    """Metal counter beneath the window, viewed a little from above."""
    im = grain(416,240,(41,42,56),712)
    im.paste(sky)
    im.paste(city, (0,22), city)
    im.paste(iron, (0,90), iron)
    d = ImageDraw.Draw(im)
    for i in range(4):
        y = 111+i*7
        d.line((0,y,415,y),'#141523',4)
        d.line((0,y+2,415,y+2),'#5b5160')
    d.rectangle((0,133,415,160),'#262331')
    for y in range(136,240,8):
        d.line((0,y,415,y),'#201d2b')
        d.line((0,y+1,415,y+1),'#393746')
    for x in (11,401):
        for y in (138,228):
            screw(d,x,y)
    return im


def instrument(sky):
    """The set seen straight on. A perforated steel frame and three smoked windows."""
    im = grain(416, 240, (46, 46, 60), 695)
    im.paste(sky.crop((0,0,416,24)))
    d = ImageDraw.Draw(im)
    for i,c in enumerate(('#6d6e79','#484854','#191924','#080811','#858588')):
        d.line((0,24+i,415,24+i),c)
    for x in [21,394]:
        for y in (37, 103, 119, 224):
            screw(d,x,y)
        for y in list(range(46,98,5))+list(range(129,219,5)):
            d.line((x-5,y,x+5,y),'#0c0c16',2)
            d.line((x-5,y+2,x+5,y+2),'#676373')
    for x in range(39,90,16):
        d.line((x,25,x+9,25),'#191924',2)
    for y in (32,72):
        recess(d,(32,y,383,y+36),4,'#221720')
        # Fiducials live behind the trace and stop before the right channel meter.
        for x in range(66,329,16):
            for j in range(y+6,y+31,6):
                d.point((x,j),'#66362b')
        d.line((64,y+18,329,y+18),'#4d2926')
        d.line((337,y+6,337,y+30),'#754332')
        for x in range(344,375,6):
            d.rectangle((x,y+6,x+3,y+29),'#44242b')
    recess(d,(32,112,383,232),4,'#1c121d')
    for j in range(24):
        x = 41 + j*14
        for row in range(17):
            y = 217-row*6
            d.rectangle((x,y,x+10,y+3),'#39232b')
            d.line((x,y+4,x+10,y+4),'#130e19')
        d.line((x+5,224,x+5,228 if j%4==0 else 226),'#b07443')
    d.line((36,234,379,234),'#535464')
    return im


def dial_strip():
    im = Image.new('RGBA', (24, 180), '#120f1a')
    d = ImageDraw.Draw(im)
    d.line((0,0,0,179),'#0b0b13')
    d.line((1,0,1,179),'#634558')
    d.line((23,0,23,179),'#826455')
    for i in range(36):
        y = 5*i
        d.line((4,y,17 if i%3==0 else 10,y), GOLD if i%3==0 else '#ac653d')
    d.line((13,0,13,179),'#7b4330')
    return im


def window(g):
    sky, (city, lit), iron = night(), district(), bridge()
    g.sprite('ROOM', room(sky, city, iron), fmt='etc1')
    g.sprite('SKY', sky, fmt='etc1')
    g.sprite('SCOPE', instrument(sky), fmt='etc1')
    g.sprite('DIAL', dial_strip(),fmt='rgba8')
    g.sprite('TOWN', city, fmt='rgba4')
    g.sprite('WINDOWS', lit, fmt='rgba4')
    g.sprite('TRAIN', train(), fmt='rgba4')
    g.sprite('VIADUCT', iron, fmt='rgba4')
    g.sprite('ROOF', roof(), fmt='rgba4')
    g.sprite('TANK', skyline(), fmt='etc1a4')
    g.sprite('AERIAL', rod(), fmt='rgba4')
    g.sprite('RECEIVER', set_top(), fmt='rgb565')
    g.sprite('NEEDLE', needle(), fmt='rgba8')
