# SPDX-License-Identifier: MIT
"""Sounds of the theme Matte Black:   python art/matte/sounds.py

Rubber paint over plastic, dome switches below: low, short, dull, no ring. Every sound says which movement makes it.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, struck, touch

click = lambda f, a=1.: struck(.045, [(f * .62, .010, a), (f * 1.3, .005, .45 * a), (f * 3.1, .0025, .16 * a)], .0011)

SOUNDS = dict(
    # a flat key goes down beside its neighbours
    TAB=(.26, lambda: mix((0, .3, touch(.01, 1500, 5000, .002)), (.004, 1., click(420)))),
    # a finger on the plate
    ROW=(.13, lambda: mix((0, 1., rustle(.03, 1200, 4200, 5, bell(.3, .3), .003)))),
    # a lid slides out, and back into its catch
    OPEN=(.24, lambda: mix((0, .5, rustle(.11, 700, 3000, 24, bell(.5, .3))), (.09, 1., click(520)))),
    CLOSE=(.26, lambda: mix((0, .4, rustle(.07, 600, 2600, 16, bell(.4, .3))), (.06, 1., click(330)))),
    # the big buttons: down to the stop, and up again
    PRESS=(.32, lambda: mix((0, .22, touch(.012, 1500, 4600, .002)), (.006, 1., struck(.07, [(210, .014, 1.), (520, .008, .5), (1500, .004, .2)], .001)))),
    RELEASE=(.17, lambda: mix((0, 1., struck(.05, [(360, .009, 1.), (880, .005, .5)], .0008)))),
    # a switch
    ON=(.28, lambda: mix((0, .4, click(900)), (.018, 1., click(480)))),
    OFF=(.25, lambda: mix((0, .4, click(760)), (.016, 1., click(340)))),
    PUSH=(.26, lambda: mix((0, .5, rustle(.04, 1300, 4200, 8, bell(.4, .3))), (.035, 1., click(560)))),
    UNPUSH=(.22, lambda: mix((0, 1., click(620)), (.012, .5, rustle(.05, 1200, 3800, 9, bell(.3, .3))))),
    KEY=(.22, lambda: mix((0, 1., click(610)), (0, .4, touch(.01, 1600, 5000, .002)))),
    STAR=(.22, lambda: mix((0, .5, click(1150)), (.02, 1., click(700)))),
    # one record passes the next
    FLIP=(.20, lambda: mix((0, .5, rustle(.03, 1000, 4000, 6, bell(.4, .3), .003)), (.014, 1., struck(.06, [(230, .011, 1.), (520, .007, .5)], .0016)))),
    # against the end
    STOP=(.24, lambda: mix((0, 1., struck(.09, [(150, .016, 1.), (330, .010, .5)], .0026)))),
)

if __name__ == '__main__':
    pack('matte', SOUNDS)
