# SPDX-License-Identifier: MIT
"""Compact 90, side A / side B. All distances are in HOME screen pixels.
One set of contact times drives both the mechanics and the sound master.
"""
import math

FPS = 60
RELEASE, SLIDE, CLIPS = 9, (12, 45), (45, 57, 69)
RUN, STOP = 132, 540
UNIT = 44.786 * math.tan(math.pi / 12) / 120
PITCH = .695
PANELS = (33, 96, 156, 223)
ZERO = (0., 0., 0.)


def ramp(t, a, b):
    u = min(1., max(0., (t-a)/(b-a)))
    return u*u*(3-2*u)


def wind(t):
    """Integral of a smooth clutch, constant speed, then friction to rest."""
    def start(at, width):
        u = min(1., max(0., (t-at)/width))
        return width*u**3*(1-u/2) + max(0, t-at-width)
    return start(14, 76) - start(384, STOP-384)


def keys():
    # radians in XYZ order, translations in px. Always provide the final
    # pose as a bind pose so nonanimating readers still show the whole name.
    dense = sorted({*range(0, 76, 3), 14, 46, 50, 58, 85, 98, 120, 132,
                    152, 180, 214, 248, 282, 316, 350, 384, 420, 456, 500, STOP})
    spin = [0, 14, *range(18, 91, 6), *range(108, 384, 18),
            *range(384, 530, 8), 536, STOP]
    def pose(t):
        s = ramp(t, *SLIDE)
        kick = ramp(t, 2, RELEASE) - ramp(t, RELEASE, 17)
        catch = ramp(t, 30, 44) - ramp(t, 44, 57)
        drift = math.sin((t-42)*math.pi/82) * ramp(t, 46, 86) * (1-ramp(t, 270, STOP))
        return s, kick, catch, drift

    def tape(t):
        s, k, c, d = pose(t)
        return (-12-26*s+1.5*k-2.2*c, -1+4*math.sin(s*math.pi)-1.2*k+.6*d,
                7+3*s+3*k+1.7*d)

    def look(t):
        s, k, c, d = pose(t)
        return (-14+4*s+2*k+2.6*c+d, -31+12*s+1.6*k+3*c+2.6*d, 5-6.4*s+.4*k-.9*c+.45*d)

    def vinyl(t):
        s, k, c, d = pose(t)
        return (39+51*s+1.6*c, .2+2.4*math.sin(s*math.pi)-.65*d, -24+12*s-c)

    def light(t):
        s, k, c, d = pose(t)
        return (4-1.7*s, -5+6*s+2*c-2*d, -10+11*s+1.6*d)

    def part(name, parent, pos, rot, frames):
        return (name, parent, [(t, pos(t), tuple(map(math.radians, rot(t)))) for t in frames])

    yield part('Cassette', None, tape, look, dense)
    for name, x, rate in [('Takeup', -45, 2.72), ('Supply', 45, 2.14)]:
        yield part(name, 'Cassette', lambda t: (PITCH*x, -5*PITCH, 0),
                   lambda t: (0, 0, wind(t)*rate*360/wind(STOP)), spin)
    for i, at in enumerate(CLIPS):
        def turn(t):
            # The lip springs off its stop and seats a second time.
            a = (180*ramp(t, at-14, at) - 2.2*(ramp(t, at, at+2)-ramp(t, at+2, at+5)))
            return (a, 0, 0)
        yield part(f'Bank{i+1}', 'Cassette', lambda t: (0, 42*PITCH, 10.1),
                   turn, [0, *range(at-14, at+6), STOP])
    yield part('Latch', 'Cassette',
               lambda t: (2.8*(ramp(t, 2, RELEASE)-ramp(t, RELEASE, 16)), -45, 0),
               lambda t: ZERO, [0, *range(2, 17), STOP])
    yield part('Pressing', None, vinyl, light, dense)
    yield part('Label', 'Pressing', lambda t: ZERO,
               lambda t: (0, 0, -1800*wind(t)/wind(STOP)), spin)
