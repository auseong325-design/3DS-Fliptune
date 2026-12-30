# SPDX-License-Identifier: MIT
"""Short mechanical effects for a paper stamp and a brass/glass push key."""
from strike import bell, mix, pack, rustle, struck, touch


def make_sounds(group):
    winter = group == 'year2027n'

    def tap(f):
        if winter:
            return struck(.086, [(f, .011, .8), (f*2.71, .016, .39),
                                 (f*4.91, .008, .17)], .00055)
        return struck(.045, [(f*.72, .007, .9), (f*1.71, .004, .6)], .00062)

    def brush(span):
        return rustle(span, 860 if winter else 1480, 3680 if winter else 5800,
                      int(span*210), bell(.4, .3), .003)

    def contact(f, span, delay, gain):
        return mix((0., gain, brush(span)), (delay, 1., tap(f)))

    # In the day edition the paper catches just before the die touches down.
    # On the winter box, two separate edges of the latch click on release.
    noises = {
        "TAB":     (.22, lambda: contact(443, .033, .009, .23 if winter else .56)),
        "ROW":     (.11, lambda: mix((0., 1., touch(.016, 1100, 3900, .003)))),
        "OPEN":    (.23, lambda: contact(555, .109, .09, .32 if winter else .77)),
        "CLOSE":   (.22, lambda: contact(383, .074, .062, .41 if winter else .64)),
        "PRESS":   (.27, lambda: contact(243, .043, .007, .14 if winter else .47)),
        "RELEASE": (.13, lambda: mix((0., 1., tap(401)), (.008, .45 if winter else .18, tap(639)))),
        "ON":      (.23, lambda: mix((0., .37, tap(802)), (.011, 1., tap(567)))),
        "OFF":     (.21, lambda: mix((0., .42, tap(648)), (.008, 1., tap(353)))),
        "PUSH":    (.24, lambda: contact(624, .042, .029, .24 if winter else .71)),
        "UNPUSH":  (.20, lambda: mix((0., 1., tap(532)), (.014, .62, brush(.047)))),
        "KEY":     (.16, lambda: contact(568, .021, .004, .28)),
        "STAR":    (.20, lambda: contact(822, .027, .014, .34)),
        "FLIP":    (.19, lambda: contact(271, .063, .032, .65)),
        "STOP":    (.21, lambda: mix((0., 1., tap(175)))),
    }
    pack(group, noises)
