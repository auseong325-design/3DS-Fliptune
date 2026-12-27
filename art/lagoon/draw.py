# SPDX-License-Identifier: MIT
"""Paints everything of the theme Lagoon CD and packs it: python art/lagoon/draw.py"""
import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).parent), str(Path(__file__).resolve().parents[2] / 'tools')]
import pack
from box import mesh, plastic, room, spine
from case import HEAD, LIME, SPINE_L, SPINE_R, TOP, band, clip, code, drop, empty, inlay, lid, slit, small_disc, spot, tab, tab_line, tray, wash
from gel import AQUA, BLUE, DRY, GREEN, GREY, WHITE, ball, fader, fill, juice, knob, pill, plate, signs, slider, slot, star, trough
from scene import bead_of_water, bubble, card, crest, disc, hub, rim, spectrum
from shore import shore
from small import bead, cover, field, front, glare, here, key, marks, pearl, sheet, strip, veil
from water import floor_, ripple

BODY = 'rgba8'                                                      # gel wants all steps of light

g = pack.Group('lagoon')

# Everything that is drawn in the same breath lies on the same texture: `page` keeps the number of orders low.
# Upper screen
g.texture('WATER', floor_(), fmt='etc1', wrap='xy')
g.texture('NET', ripple(), fmt='l4', wrap='xy')
g.texture('SILVER', disc(), fmt='la8')
g.texture('RAINBOW', spectrum(), fmt=BODY, wrap='x')
g.texture('RIM', rim(), fmt='la8')
up = dict(fmt=BODY, page='up')
g.sprite('HUB', hub(), **up)
g.sprite('CARD', card(), **up)
for i, d in enumerate((36, 24, 15, 9, 6)):
    g.sprite(f'BUBBLE{i}', bubble(d), **up)
g.nine('VEIL', veil(), (20, 16, 20, 18), **up)
g.nine('FRONT', front(), (18, 8, 8, 10), repeat=True, **up)
g.sprite('GLARE', glare(), fmt='a4')
g.sprite('SPOT', spot(), **up)
g.nine('LABEL', spine(40, 51, 1), (12, 24, 12, 24), **up)
g.nine('TAG', spine(32, 25, 1), (12, 11, 12, 11), **up)
g.nine('FILL_GREEN', fill(GREEN), (5, 3, 5, 3), **up)

# the song as a swell of the water
g.sprite('CREST', crest(), **up)
for i, d in enumerate((7, 5)):
    g.sprite(f'DROP{i}', bead_of_water(d), **up)

# drops of water over everything else, on both screens
g.sprite('PEARL', pearl(40, 40), **up)
g.nine('PEARL_WIDE', pearl(56, 26), (20, 12, 20, 16), **up)

# choosing an album
g.sprite('ROOM', room(), fmt='etc1', smooth=False)
g.texture('PLASTIC', plastic(), fmt=BODY)
g.mesh('BOX', *mesh())

# lower screen: what lies under a whole page, and what is there once
low = dict(fmt=BODY, page='low')
g.sprite('SHORE', shore(), fmt='rgb565', smooth=False)
g.sprite('TAB', tab(True), **low)
g.sprite('TAB_LINE', tab_line(), **low)
g.nine('INLAY', inlay(), (SPINE_L + 10, HEAD + 5, SPINE_R + 10, 10), **low)
g.sprite('BAND', band(262), fmt='rgb565', smooth=False)
g.sprite('CODE', code(), **low)
g.nine('LID', lid(), (14, 12, 14, 14), **low)
g.sprite('CLIP', clip(), **low)
g.nine('TRAY', tray(), (50, TOP + 8, 14, 14), **low)
g.sprite('EMPTY', empty(), **low)
g.nine('STRIP', strip(), (12, 10, 12, 10), **low)
for name, down in (('', False), ('_DOWN', True)):
    g.sprite('SIDE' + name, ball(68, 58, BLUE, down), **low)
    g.sprite('MIDDLE' + name, ball(94, 94, GREEN, down), **low)
g.sprite('SIDE_OFF', ball(68, 58, DRY, False, .55), **low)

# rows, lines, keys, small buttons, and all marks on them
paper, case = slit()
g.nine('SLIP', paper, (12, 6, 12, 8), **low)
g.nine('SLIT', case, (12, 6, 12, 8), **low)
g.nine('DROP', drop(), (18, 10, 18, 12), **low)
g.nine('WASH', wash(), (12, 8, 12, 8), **low)
g.sprite('HERE', here(), **low)
g.nine('SHEET', sheet(), (12, 10, 12, 14), **low)
g.nine('FIELD', field(), (9, 8, 9, 8), **low)
g.nine('PLATE', plate(), (12, 14, 12, 14), **low)
g.nine('TROUGH', trough(), (5, 3, 5, 3), **low)
g.nine('FILL', fill(BLUE), (5, 3, 5, 3), **low)
g.sprite('KNOB', knob(), **low)
for name, down in (('', False), ('_DOWN', True)):
    g.nine('PILL' + name, pill(WHITE, down), (12, 12, 12, 14), **low)
    g.nine('PILL_ON' + name, pill(LIME, down), (12, 12, 12, 14), **low)
    g.nine('CHIP' + name, pill(WHITE, down, h=20, r=7), (12, 9, 12, 12), **low)
    g.nine('CHIP_ON' + name, pill(LIME, down, h=20, r=7), (12, 9, 12, 12), **low)
    g.sprite('BEAD' + name, bead(24, GREEN, down), **low)
    for kind, colour in (('WHITE', WHITE), ('AQUA', AQUA), ('GREEN', LIME)):
        g.nine(f'KEY_{kind}{name}', key(colour, down), (9, 10, 9, 13), **low)
g.nine('KEY_OFF', key(DRY), (9, 10, 9, 13), **low)
g.nine('PILL_OFF', pill(GREY, off=True), (12, 12, 12, 14), **low)
g.nine('CHIP_OFF', pill(GREY, off=True, h=20, r=7), (12, 9, 12, 12), **low)

# tone, and long lists
g.nine('SLOT', slot(), (5, 5, 5, 5), **low)
g.nine('JUICE', juice(BLUE), (2, 2, 2, 2), **low)
g.nine('JUICE_OFF', juice(DRY), (2, 2, 2, 2), **low)
g.nine('SLIDER', slider(), (2, 4, 2, 4), **low)
g.sprite('FADER', fader(BLUE), **low)
g.sprite('FADER_ON', fader(GREEN, True), **low)
g.sprite('FADER_OFF', fader(DRY), **low)

# marks
for name, im in {**signs(), **marks()}.items():
    g.sprite('MARK_' + name, im, **(up if name in ('CELL', 'BOLT', 'PHONES', 'MOON') else low))
g.sprite('STAR', star(True), **low)
g.sprite('STAR_OFF', star(False), **low)
g.sprite('STAR_S', star(True, 9), **low)
g.sprite('DISC_S', small_disc(), **low)
g.sprite('NO_COVER', cover(0), fmt='rgb565')
g.save()
