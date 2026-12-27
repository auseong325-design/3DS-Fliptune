"""Follows every playing of the test tune through a recording of the emulator, a fifth of a second at a time:
how well it matches the original and whether it ever jumps.  follow.py file.wav"""
import sys, os, numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'codec', 'clips')); from tune import tune
d = open(sys.argv[1], 'rb').read(); i = d.find(b'fmt '); r = int(np.frombuffer(d[i + 12:i + 16], '<u4')[0]); k = d.find(b'data') + 8; x = np.frombuffer(d[k:k + (len(d) - k) // 8 * 8], '<f4').astype(float).reshape(-1, 2)[:, 0]; T = tune(r)[:, 0]
def match(seg, q):
    n = 1 << (len(seg) + len(q)).bit_length(); c = np.fft.irfft(np.fft.rfft(seg, n) * np.conj(np.fft.rfft(q, n)), n)[:len(seg) - len(q) + 1]; s = np.cumsum(np.r_[0, seg ** 2]); e = np.maximum(s[len(q):] - s[:-len(q)], 0); return np.where(e > len(q) * 1e-6, c / np.sqrt(np.maximum(e, 1e-12) * (q @ q)), 0)     # silence matches nothing
S = int(1.2 * r); head = match(x, T[S:S + r // 2]); p = 0; w = r // 5       # a song rises from nothing within its first second, so it is looked for by what follows
while (head[p:] > .9).any():
    a = p + int(np.argmax(head[p:] > .9)); a += int(np.argmax(head[a:a + 3000])) - S; lag = []; t = int(1.0 * r)
    if a < 0: p = a + S + r; continue
    while t + w <= len(T) and a + t + w + 4000 < len(x): m = match(x[max(a + t - 4000, 0):a + t + w + 4000], T[t:t + w]); j = int(np.argmax(m)); lag.append((j - 4000, round(float(m[j]), 3))); t += w
    jumps = [(round(1 + n * .2, 1), lag[n][0] - lag[n - 1][0]) for n in range(1, len(lag)) if abs(lag[n][0] - lag[n - 1][0]) > 8]; good = [v for _, v in lag]
    print(f'at {a / r:7.2f} s  windows {len(lag)}  match lowest {min(good):.3f} median {np.median(good):.4f}  drift {lag[-1][0] - lag[0][0]:+d} samples  jumps {jumps}'); p = a + int(6.2 * r)     # one playing lasts seven seconds and begins the tune again
