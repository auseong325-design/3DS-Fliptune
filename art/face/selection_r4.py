# SPDX-License-Identifier: MIT
"""Mechanical selection foley for the compact cassette. No recordings.
A spring, two guide rails, ABS shutters and a flat drive belt.
"""
import argparse
from pathlib import Path
import wave

import numpy as np
from scipy import signal

from transport import RELEASE, SLIDE, CLIPS, FPS, RUN

RATE = 32728
COUNT = round(RATE*RUN/FPS/16)*16


def sam(tick):
    return round(RATE*tick/FPS)


def filt(x, band):
    return signal.sosfilt(signal.butter(2, band, fs=RATE, btype='bandpass', output='sos'), x, axis=0)


def envelope(t, a, b):
    x = np.clip((t-a)/(b-a), 0., 1.)
    return x*x*(3.-2*x)


def master():
    rng = np.random.default_rng(0xC090)
    mix = np.zeros((COUNT, 2), dtype=float)
    time = np.arange(COUNT)/RATE

    def friction(t, lo, hi):
        x = filt(rng.standard_normal(len(t)), (lo, hi))
        return x/np.sqrt(np.mean(x*x))

    def place(when, x, pan):
        # Narrow angles keep the hand-off on the 3DS speaker baseline.
        l = min(len(x), COUNT-when)
        left, right = np.sqrt(1.-pan), np.sqrt(1.+pan)
        mix[when:when+l, 0] += x[:l]*left
        mix[when:when+l, 1] += x[:l]*right

    def impact(when, gain, mass, pan, hardness, decay=1.):
        # A very short broadband tap excites the plastic shell. Three
        # coupled, inharmonic surface modes settle much sooner than the
        # lower cabinet response. Each impact has its own excitation.
        t = np.arange(round(.18*RATE))/RATE
        strike = friction(t, 1300, 8700)
        body = friction(t, 320, 2400)
        x = (.48*hardness*strike*np.exp(-t/.0013) + .26*body*np.exp(-t/.0043))
        modes = ((242, .023, .20), (593, .0125, .29), (1217, .009, .17),
                 (2113, .0048, .15), (3846, .003, .08))
        for freq, damp, level in modes:
            hz = freq*rng.uniform(.97, 1.03)/mass
            phase = hz*t+.04*(1-np.exp(-t/.002))
            x += level*np.sin(2*np.pi*phase)*np.exp(-t/(decay*damp))
        x *= envelope(t, 0., .00024)
        place(when, gain*x/np.max(np.abs(x)), pan)

    # Pawl under spring tension, then hard contact at full travel.
    pr = envelope(time, .034, .102)*envelope(time, .172, .141)
    place(0, pr*(.012*friction(time, 710, 1850)+.005*friction(time, 2460, 4900)), -.13)
    impact(sam(RELEASE), .52, .91, -.17, .9)
    impact(sam(RELEASE)+round(.018*RATE), .16, .75, -.13, 1., .59)
    impact(sam(RELEASE)+round(.041*RATE), .085, 1.32, -.12, .7, .58)

    # The sleeve travels at the derivative of the smoothstep used by the
    # animation, with fine scratches set by travel distance, not by time.
    u = np.clip((time*FPS-SLIDE[0])/(SLIDE[1]-SLIDE[0]), 0., 1.)
    v, distance = 4*u*(1-u), u*u*(3.-2*u)
    paper = .018*friction(time, 760, 3600)+.009*friction(time, 2500, 6200)
    rail = .019*friction(time, 230, 820)
    ribs = (1+.17*np.sin(2*np.pi*distance*13)+.13*np.cos(2*np.pi*distance*19.45))
    place(0, (paper*v**1.6+rail*v)*ribs, -.19+distance*.44)
    for at in (.08, .24, .49, .8, .94):
        impact(int(np.searchsorted(distance, at)), .045, .79, .17, 1., .4)

    for i, tick in enumerate(CLIPS):
        start = sam(tick)
        pan = [-.28, -.1, .07][i]
        # The little rush of air from a shutter is quiet enough to leave
        # a clean transient on the frame in which the edge hits its stop.
        air = envelope(time*FPS, tick-11, tick-6)*envelope(time*FPS, tick, tick-3)
        place(0, .012*friction(time, 1000, 4800)*air, pan)
        impact(start, [.68, .64, .86][i], [1.08, .96, 1.13][i], pan, [.64, .71, .73][i])
        impact(start+round(RATE*.0065), .21, .82, pan+.05, .85, .55)
        impact(start+round(RATE*.031), .105, 1., pan, .43, .50)
        if i == 2:
            impact(start+round(RATE*.002), .41, 1.64, -.09, .3, 1.8)
            impact(start+round(RATE*.049), .06, 1.08, -.12, .7, .63)

    # A belt under load, slight eccentricity. Let the pressure decay into
    # the brief room tail instead of leaving hiss during the visual coast.
    phase = np.cumsum(54+101*envelope(time, .42, 1.49))/RATE
    rumble = friction(time, 155, 510)
    load = envelope(time, .49, 1.21)*envelope(time, 2.13, 1.25)
    bearing = (.016*rumble+.007*friction(time, 660, 1950))
    bearing *= (.83+.16*np.sin(phase*.175)+.08*np.sin(phase*2*np.pi))
    place(0, load*bearing, .13)

    # Table and small enclosure reflections. No feedback path or limiter
    # lookahead, to preserve the timing of the four mechanical contacts.
    dry = mix.copy()
    for ms, gain in ((7.8, .078), (13.5, .07), (19.1, .05), (32.8, .034), (53.2, .022)):
        k = round(ms*.001*RATE)
        mix[k:] += dry[:-k, ::-1]*gain
    mix = filt(mix, (88, 10900))
    mix = np.tanh(mix*1.65)
    mix *= .765 / np.max(np.abs(mix))
    mix *= envelope(time, 2.177, 2.075)[:, None]
    dither = (rng.random(mix.shape)-rng.random(mix.shape))*.5
    pcm = np.rint(mix*32767+dither).astype('<i2')
    pcm[:128] = pcm[-128:] = 0
    return pcm


def write(out):
    pcm = master()
    out.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(out), 'wb') as f:
        f.setparams((2, 2, RATE, COUNT, 'NONE', 'not compressed'))
        f.writeframes(pcm.tobytes())
    for tick in (RELEASE, *CLIPS):
        p = sam(tick)
        onset = p+np.argmax(np.abs(pcm[p:p+300]).max(axis=1))
        print(f'contact {tick:3}  target {p:5}  peak {(onset-p)*1000/RATE:.2f} ms')
    print(f'{COUNT} stereo frames, {RATE} Hz, {COUNT/RATE:.6f} s, {np.max(np.abs(pcm))} peak')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=Path, default=Path(__file__).resolve().parents[2]/'app/r4.wav')
    write(parser.parse_args().out)
