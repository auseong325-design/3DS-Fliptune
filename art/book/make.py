# SPDX-License-Identifier: MIT
"""Draws and packs the theme: assets/book.ftg, crates/view/src/art/book.rs."""
import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[2] / 'tools')]
import boxes as X
import desk as D
import pack
import village as V
from paper import Pic, pale, settle

g = pack.Group('book')


def still(name, p, cast=None, tooth=.055):
    """A thing that stands on whole points. `cast`: how soft its shadow is, kept as a picture of its own (4 points larger all round)"""
    g.sprite(name, settle(p.out(tooth=tooth)) if isinstance(p, Pic) else p, smooth=False, dither=False)
    if cast:
        g.sprite(f'{name}_CAST', p.cast(cast), fmt='a4', smooth=False)


def nine(name, p, edge):
    g.nine(name, settle(p.out(tooth=.055)), edge, repeat=True, smooth=False, dither=False)


def cream(name, p, edge=None):
    """Cream paper, on which there is much to read: light and dark alone"""
    a = pale(p.out(tooth=.035), D.PAPER)
    if edge:
        g.nine(name, a, edge, repeat=True, fmt='la8', smooth=False)
    else:
        g.sprite(name, a, fmt='la8', smooth=False)


# the scene: rain is the day behind grey glass, only the lit windows are its own
for kind, c in V.KINDS.items():
    snow, first = kind == 'SNOW', kind == 'DAY'
    g.sprite(f'SKY_{kind}', V.sky(c, kind), fmt='etc1', smooth=False)
    still(f'COTTAGE_{kind}', V.house(c, 'home', 1, 0, 7, 24, 38, 20, snow), first and 1.4)
    still(f'SHOP_{kind}', V.house(c, 'shop', 2, 2, 8, 26, 36, 16, snow), first and 1.4)
    still(f'HUT_{kind}', V.house(c, 'home', 0, 0, 3, 16, 24, 8, snow), first and 1.2)
    still(f'CHURCH_{kind}', V.church(c, 4, snow), first and 1.2)
    if kind == 'RAIN':
        continue
    for i, n in enumerate(('FAR', 'MID', 'NEAR')):
        g.sprite(f'{n}_{kind}', V.hill(c, i, kind), fmt='etc1a4', smooth=False)
    g.sprite(f'ROAD_{kind}', V.road(c), fmt='etc1a4', smooth=False)
    still(f'PINE_{kind}', V.pine(c, 58, 5, snow), first and 1.4)
    still(f'FIR_{kind}', V.pine(c, 44, 6, snow), first and 1.4)
    still(f'LEAFY_{kind}', V.leafy(c, 42, 9, snow), first and 1.4)
    still(f'GRASS_{kind}', V.grass(c, 12))
for k, tones in {
        'SPRING': ((164,200,213),(255,209,198),(250,228,209)),
        'BREEZE': ((76,155,198),(151,213,224),(251,246,204)),
        'HARVEST': ((218,129,101),(255,208,135),(253,232,178)),
        'ORBIT': ((37,42,79),(83,94,145),(178,147,176))}.items():
    g.sprite('SKY_'+k,V.tint_sky(*tones),fmt='etc1',smooth=False)
for name,p in [('BLOSSOM',V.blossom()),('MAPLE',V.maple()),('KITE',V.kite()),('SATURN',V.saturn())]:
    still(name,p,1.4,.035)
for k,inks in [('SPRING',((226,143,151),(249,194,187))),('HARVEST',((188,77,38),(245,154,52)))]:
    still('LEAFY_'+k,V.leafy(dict(V.DAY,round=inks),42,9,False))
g.sprite('FLOOR', V.floor(V.DAY), fmt='etc1', smooth=False)
g.sprite('STRIP', V.strip().out(tooth=.03), fmt='etc1a4', smooth=False)
for name, p in dict(SUN=V.sun(V.DAY, 'DAY'), MOON=V.moon(), CLOUD=V.cloud(V.DAY, 46, 5), CLOUD_PINK=V.cloud(V.EVENING, 40, 6),
                    CLOUD_GREY=V.cloud(V.RAIN, 86, 6), CLOUD_DARK=V.cloud(V.RAIN, 64, 5, True)).items():
    still(name, p, 2.2, .03)
for name, p in dict(STAR=V.star(6, 5), STAR_SMALL=V.star(4.4, 9), FLAKE=V.flake(9, 1), FLAKE_SMALL=V.flake(6, 3), DROP=V.drop(), SNOWMAN=V.snowman(), STOP=V.stop(), BOARD=V.board()).items():
    still(name, p, 1.4, .04)
still('PUDDLE', V.puddle(19, 5))
still('PUDDLE_SMALL', V.puddle(12, 8))
still('POSTER', V.blank())
cream('SIGN', V.sign(), (34, 14, 34, 6))
g.nine('SIGN_CAST', V.sign().cast(2.6), (20, 20, 20, 20), fmt='a4', smooth=False)
still('DOT_PAST', V.dot(D.RED))
still('DOT', V.dot((212, 198, 176)))
g.sprite('BUS', settle(V.bus().out(2, tooth=.09)), scale=2)
g.sprite('BUS_CAST', V.bus().cast(1.8), fmt='a4', smooth=True)
g.sprite('WHEEL', settle(V.wheel().out(2, tooth=.07)), scale=2)
for i in range(len(V.TOWERS)):
    g.sprite(f'TOWER_{i}', V.tower(i).out(tooth=.055), fmt='etc1a4', smooth=False)

# the lower screen
g.sprite('TABLE', D.table(), fmt='etc1', smooth=False)
for n, c in zip(('PLAY', 'SHELF', 'QUEUE', 'DRAWER', 'SETTINGS'), (D.LEAF, D.TEAL, D.YELLOW, D.CORAL, D.LILAC)):
    still(f'TAB_{n}', D.tab(c, False))
cream('TAB_OPEN', D.tab(D.CREAM, True))
cream('PAGE', D.page(56, 56), (6, 6, 8, 9))
cream('BAND', D.band(), (4, 6, 4, 10))
cream('SHEET', D.sheet(), (9, 9, 13, 16))
still('GUTTER', D.gutter())
stitch = (238, 241, 226)
dark = lambda c: D.mix(c, (84, 58, 62), .16)
still('PATCH', D.slab(70, 56, D.GREEN, 5, 41, 2.6, sew=stitch))
still('PATCH_DOWN', D.slab(70, 56, dark(D.GREEN), 5, 41, press=True, sew=stitch))
still('PATCH_BIG', D.slab(94, 74, D.GREEN, 8, 44, 3, sew=stitch, under=(72, 118, 98)))
still('PATCH_BIG_DOWN', D.slab(94, 74, dark(D.GREEN), 8, 44, press=True, sew=stitch, under=(72, 118, 98)))
for n, r in (('PREV', 13), ('NEXT', 13), ('PLAY', 17), ('PAUSE', 15)):
    still(f'MARK_{n}', D.mark(n.lower(), r))
for n in ('PLAY', 'PAUSE'):
    still(f'MINI_{n}', D.mark(n.lower(), 6, D.INK, 2))
for n, c, put in (('CARD', D.CREAM, cream), ('CARD_ON', D.YELLOW, nine)):
    put(n, D.slab(40, 26, c, 3, 50 + len(n)), (7, 7, 9, 10))
    put(f'{n}_DOWN', D.slab(40, 26, c if put is cream else dark(c), 3, 50 + len(n), press=True), (7, 7, 9, 10))
for n, c, put in (('KEY', D.CREAM, cream), ('KEY_TEAL', D.TEAL, nine), ('KEY_ON', D.YELLOW, nine), ('KEY_CORAL', D.CORAL, nine), ('KEY_GREEN', D.GREEN, nine)):
    sew = D.mix(c, (150, 104, 80), .5) if n != 'KEY_GREEN' else stitch
    put(n, D.key(c, False, sew, 70 + len(n)), (11, 11, 13, 14))
    put(f'{n}_DOWN', D.key(c if put is cream else dark(c), True, sew, 70 + len(n)), (11, 11, 13, 14))
nine('SLOT', D.slot(), (5, 5, 5, 5))
nine('SLIT', D.slit(), (5, 8, 5, 8))
cream('PULLER', D.puller())
still('PIN', D.pin())
cream('STAMP', D.stamp(), (8, 8, 10, 11))
still('STAR_ON', D.favourite(True))
still('STAR_OFF', D.favourite(False))
still('STAR_TINY', D.favourite(True, 4.0))
still('BEAD', D.bead())
still('CALLOUT', D.callout())
still('STITCH_PAST', D.thread(D.RED, 1))
still('STITCH', D.thread((164, 134, 110), 2))
still('DASHES_PAST', D.dashes((250, 200, 112)))
still('DASHES', D.dashes((128, 158, 160)))
for n, p in D.icons().items():
    still(f'ICON_{n}', p)
for i, (s, c) in enumerate((('arrow', D.TEAL), ('notch', (238, 204, 136)), ('tail', (238, 170, 136)), ('arrow', (187, 187, 221)), ('notch', (187, 204, 153)))):
    nine(f'LABEL_{i}', D.label(s, c, 60 + i), (10, 10, 16, 13))
nine('LABEL_CHOSEN', D.label('arrow', D.RED, 66), (10, 10, 16, 13))
nine('PULL', D.pull(22), (8, 8, 24, 11))
nine('RIBBON', D.ribbon(False), (6, 8, 13, 11))
nine('RIBBON_IN', D.ribbon(True), (6, 8, 13, 11))
nine('TICKET', D.ticket(), (40, 17, 60, 20))
still('CORNERS', D.clip_corners())
still('KNOB', D.knob((250, 240, 216)))
still('KNOB_DOWN', D.knob((226, 210, 180)))
for n in ('PAST', 'STOP', 'NEXT'):
    still(f'HALT_{n}', D.stop_mark(n.lower()))
still('LINE', D.line((214, 92, 74)))
still('LINE_PAST', D.line((222, 208, 186)))
still('GRIP', D.grip())
nine('FLAG', D.flag(), (6, 8, 12, 8))
still('DOTS', D.dots())
nine('INDEX', D.index(), (6, 6, 8, 9))
still('BUBBLE', D.bubble())
still('STANDS', D.stands())
still('UNDERLINE', D.underline())
cream('TAG', D.tag(), (6, 4, 8, 8))
for n in ('BATTERY', 'PLUG', 'SLEEP', 'BOLT'):
    still(n, D.cell(n.lower()))
for n in ('BACK', 'SHIFT', 'LOCK'):
    still(f'SIGN_{n}', D.arrow(n.lower()))
cream('PLANK', D.plank(80, 27, D.CREAM, 90, False), (10, 13, 22, 16))
cream('PLATE', D.plate(D.CREAM, False), (12, 13, 14, 16))
nine('PLATE_CHOSEN', D.plate(D.RED, True), (12, 13, 14, 16))
nine('PLANK_CHOSEN', D.plank(80, 27, D.RED, 90, True), (10, 13, 22, 16))
still('POST', settle(D.post().out(tooth=.055)[4:44]))
still('NAIL', D.nail())

# the boxes for records
g.sprite('ROOM', X.room()[..., :3], fmt='etc1', smooth=False)
g.texture('BOARDS', X.board(), fmt='etc1', wrap='x', mips=True)
g.mesh('BOX', *X.mesh())
for n, p, edge in (('LABEL', X.label(), (13, 9, 15, 12)), ('SLIP', X.tag(), (11, 8, 13, 11))):
    g.nine(n, p.out(tooth=.035), edge, repeat=True, fmt='rgba8', smooth=False)
g.sprite('SPOT', X.dark(), fmt='la8')
g.save()
