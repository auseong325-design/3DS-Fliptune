"""Six seconds of music written for this app: four electric-piano chords, a bass, a bell line and a soft shaker.
Nothing is sampled. It ends in silence, so that a clip can start again without a click."""
import numpy as np
HZ = lambda n: 440.0 * 2 ** ((n - 69) / 12)
BEAT = .6
CHORDS = [(0, 1.9, 41, (57, 60, 64, 67)), (2, 1.9, 40, (55, 59, 62, 64)), (4, 1.9, 38, (53, 57, 60, 64)), (6, 3.0, 36, (52, 55, 59, 62))]
LINE = [(0, 76), (.75, 79), (1.5, 81), (2, 79), (3, 74), (3.5, 76), (4, 77), (4.75, 76), (5.5, 72), (6, 74), (6.5, 76), (7, 79)]

def tune(rate, seconds=6.0):
    n = int(rate * seconds); out = np.zeros((n, 2)); rng = np.random.default_rng(7); t = np.arange(n) / rate
    def put(at, y, pan):
        i = int(at * rate); m = min(len(y), n - i); a = (pan + 1) * np.pi / 4; out[i:i + m] += y[:m, None] * np.array([np.cos(a), np.sin(a)]) * 1.41
    def keys(f, dur, amp):
        k = np.arange(int((dur + .5) * rate)) / rate; body = np.sin(2 * np.pi * f * k + (1.5 * np.exp(-k * 5) + .25) * np.sin(2 * np.pi * f * k)); tine = .22 * np.exp(-k * 16) * np.sin(2 * np.pi * f * 7.03 * k)
        return amp * (body + tine) * np.minimum(k * 260, 1) * np.exp(-k * 1.35) * np.clip((dur + .5 - k) / .5, 0, 1) * (1 + .10 * np.sin(2 * np.pi * 4.6 * k))
    for at, dur, low, notes in CHORDS:
        for i, p in enumerate(notes): put(at * BEAT + i * .012, keys(HZ(p), dur * BEAT, .085), (-.55, -.15, .25, .6)[i])
        k = np.arange(int(dur * BEAT * rate)) / rate; f = HZ(low); put(at * BEAT, .17 * (np.sin(2 * np.pi * f * k) + .3 * np.sin(4 * np.pi * f * k)) * np.minimum(k * 90, 1) * np.exp(-k * 1.6) * np.clip((dur * BEAT - k) / .12, 0, 1), 0)
    for at, p in LINE:
        k = np.arange(int(1.6 * rate)) / rate; f = HZ(p + 12); y = sum(a * np.sin(2 * np.pi * f * h * k) * np.exp(-k * d) for h, a, d in ((1, .075, 3.4), (2.76, .018, 7.5), (5.4, .008, 13)))
        put(at * BEAT, y * np.minimum(k * 500, 1), .3 * np.sin(p)); put(at * BEAT + .27, y * .28, -.5 * np.sin(p))
    for i in range(16):                               # the shaker gives the top octave something to do
        m = int(.09 * rate); k = np.arange(m) / rate; h = rng.standard_normal(m + 2); y = (h[2:] - 2 * h[1:-1] + h[:-2]) * (rate / 48000) ** -1 * np.exp(-k * 60) * np.minimum(k * 700, 1); put(i * BEAT / 2, y * (.012 if i % 2 else .006), .4)
    out += rng.standard_normal((n, 2)) * 10 ** (-76 / 20)   # tape hiss: a real 24-bit file never compresses to nothing
    out *= (np.minimum(t * 200, 1) * np.clip((seconds - .02 - t) / .35, 0, 1))[:, None]
    return out * .62 / np.abs(out).max()
