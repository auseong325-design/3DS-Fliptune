# SPDX-License-Identifier: MIT
"""An aluminium dome over a small switch, a spring catch and hard transparent cases."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, struck, touch


def ping(f, tail=.016):
    """The first flexural mode and a much shorter strike against the rim."""
    return struck(min(tail * 4.6, .087),
                  [(f, tail, 1), (f*1.73, tail*.61, .41), (f*3.14, tail*.28, .17),
                   (f*.44, .004, .55)], .00068)


def cap(f, tail, weight):
    return mix((0, .27, touch(.009, 1100, 5600, .0014)),
               (.001, weight, struck(.028, [(256, .006, 1.), (455, .005, .53), (835, .003, .26)])),
               (.002, 1., ping(f, tail)))


def catch(f, g, width):
    return mix((0, .52, ping(f, .007)), (width, 1., cap(g, .015, .52)))


def slide_in(opening):
    scrape = rustle(.048, 600, 3300, 14, bell(.52, .29), .002)
    if opening:
        return mix((0, .49, scrape), (.035, 1., cap(1427, .015, .65)))
    return mix((0, .33, scrape), (.023, 1., cap(931, .011, .85)))


SOUNDS = dict(
    TAB=(.212, lambda: cap(1307, .012, .66)),
    ROW=(.115, lambda: cap(1159, .006, .84)),
    OPEN=(.205, lambda: slide_in(True)),
    CLOSE=(.216, lambda: slide_in(False)),
    PRESS=(.268, lambda: cap(661, .014, 1.22)),
    RELEASE=(.162, lambda: cap(1267, .011, .54)),
    ON=(.215, lambda: catch(865, 1483, .012)),
    OFF=(.207, lambda: catch(1432, 844, .012)),
    PUSH=(.194, lambda: catch(765, 1280, .019)),
    UNPUSH=(.183, lambda: catch(1183, 694, .018)),
    KEY=(.154, lambda: mix((0, .42, touch(.008, 1200, 4200, .0012)), (.001, 1., ping(1582, .0045)))),
    STAR=(.194, lambda: mix((0, .48, ping(1193, .011)), (.014, 1., ping(1961, .019)))),
    FLIP=(.142, lambda: mix((0, .46, rustle(.038, 800, 4200, 9, bell(.43, .27), .0018)),
                            (.019, 1., cap(928, .008, 1.03)))),
    STOP=(.207, lambda: mix((0, 1., struck(.064, [(211, .012, 1), (389, .009, .44)])),
                            (.003, .37, ping(579, .008)))),
)


if __name__ == '__main__':
    pack('silver', SOUNDS, hi=7050, warm=1.16)
