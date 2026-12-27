# SPDX-License-Identifier: MIT
"""Draws and packs everything for the savers: python art/savers/make.py"""
import sys
from pathlib import Path
sys.path[:0] = [str(Path(__file__).parent), str(Path(__file__).parents[2] / 'tools')]
import pack
import card, deck, flip, night, record, stage, wall, water

g = pack.Group('savers')
stage.add(g)
flip.add(g)
card.add(g)
wall.add(g)
record.add(g)
deck.add(g)
night.add(g)
water.add(g)
g.save()
