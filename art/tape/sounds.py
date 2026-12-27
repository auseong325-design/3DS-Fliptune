# SPDX-License-Identifier: MIT
"""The lever passes a spring catch and lands on rubber. No recorded samples."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from strike import bell, mix, pack, rustle, struck, touch


def shell(f, duration=.038):
    return struck(duration, [(f, .006, 1.), (f*2.18, .004, .54), (f*3.71, .003, .24)], .00048)


def catch(f):
    return mix((0, .55, touch(.012, 1400, 5200, .002)),
               (.001, 1., struck(.045, [(f, .006, 1.), (2170, .004, .45), (3150, .003, .31)], .00032)))


def stop(f, duration=.060):
    return struck(duration, [(f, .011, 1.), (f*1.73, .007, .41), (f*3.2, .005, .23)], .001)


def paper(duration, grains):
    return rustle(duration, 1200, 4500, grains, bell(.41, .30), .002)


SOUNDS = dict(
    TAB=(.23, lambda: mix((0, .56, shell(468)), (.009, .88, catch(693)))),
    ROW=(.13, lambda: mix((0, .48, paper(.025, 8)), (.002, 1., shell(568, .023)))),
    # J-card pulled through the plastic lip, then snapped shut.
    OPEN=(.22, lambda: mix((0, .69, catch(470)), (.008, .65, paper(.079, 19)), (.052, .37, shell(667)))),
    CLOSE=(.24, lambda: mix((0, .4, paper(.054, 14)), (.033, .93, shell(383)), (.041, .53, catch(680)))),
    PRESS=(.30, lambda: mix((0, .34, touch(.018, 690, 3300, .003)), (.006, .61, catch(653)),
                            (.014, 1., stop(195, .047)), (.019, .26, shell(398)))),
    RELEASE=(.19, lambda: mix((0, .61, shell(396)), (.009, .87, catch(840)))),
    ON=(.23, lambda: mix((0, .77, shell(319)), (.012, .91, catch(775)))),
    OFF=(.22, lambda: mix((0, .51, catch(602)), (.010, 1., stop(246, .046)))),
    # Stop a spool against the pawl, or lift it and let the tape slide.
    PUSH=(.23, lambda: mix((0, .35, paper(.032, 12)), (.019, .79, catch(720)), (.027, 1., shell(304)))),
    UNPUSH=(.21, lambda: mix((0, .78, shell(383)), (.005, .55, catch(745)), (.012, .36, paper(.045, 14)))),
    KEY=(.16, lambda: mix((0, 1., shell(613, .021)), (.002, .37, touch(.012, 1800, 4600, .002)))),
    STAR=(.21, lambda: mix((0, .44, shell(693)), (.012, .71, catch(1028)))),
    FLIP=(.17, lambda: mix((0, .52, paper(.048, 16)), (.018, .63, shell(412)), (.025, .81, stop(217)))),
    STOP=(.20, lambda: mix((0, 1., stop(149, .071)), (.007, .34, shell(306)))),
)

if __name__ == '__main__':
    pack('tape', SOUNDS, hi=6800, warm=1.55)
