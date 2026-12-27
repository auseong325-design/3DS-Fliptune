"""Looks at a recording of the emulator's output: where there is sound, which pitch, and how well it matches the test tune.  hear.py file.wav"""
import sys, os, wave, numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'codec', 'clips')); from tune import tune
d = open(sys.argv[1], 'rb').read(); i = d.find(b'fmt '); ch, r = int(np.frombuffer(d[i + 10:i + 12], '<u2')[0]), int(np.frombuffer(d[i + 12:i + 16], '<u4')[0]); bits = int(np.frombuffer(d[i + 22:i + 24], '<u2')[0]); fl = np.frombuffer(d[i + 8:i + 10], '<u2')[0]; k = d.find(b'data') + 8
sub = np.frombuffer(d[i + 32:i + 34], '<u2')[0] if fl == 0xFFFE else fl; x = np.frombuffer(d[k:k + (len(d) - k) // (ch * bits // 8) * (ch * bits // 8)], '<f4' if sub == 3 else '<i2').astype(float).reshape(-1, ch)[:, :2]; x /= 1 if sub == 3 else 32768
print('rate', r, 'channels', ch, 'bits', bits, 'seconds', round(len(x) / r, 1), 'peak', round(abs(x).max(), 3))
h = r // 50; e = np.sqrt((x[:len(x) // h * h].reshape(-1, h, 2) ** 2).mean((1, 2))); on = e > 1e-4; edge = np.flatnonzero(np.diff(np.r_[0, on.astype(int), 0])); segs = []
for a, b in zip(edge[::2], edge[1::2]):
    if segs and a - segs[-1][1] < 25: segs[-1][1] = b
    else: segs.append([a, b])
ref = tune(r); R = {}
for a, b in segs:
    y = x[a * h:b * h]; f = np.fft.rfftfreq(len(y), 1 / r); top = [round(float(f[np.argmax(abs(np.fft.rfft(y[:, c] * np.hanning(len(y)))))]), 2) for c in (0, 1)]; s = f'{a / 50:6.1f}-{b / 50:5.1f} s  level {20 * np.log10(np.sqrt((y ** 2).mean())):6.1f} dB  strongest {top[0]:7.2f} / {top[1]:7.2f} Hz'
    if (b - a) / 50 > 5:
        n = 1 << (len(y) + len(ref)).bit_length(); c = np.fft.irfft(np.fft.rfft(y[:, 0], n) * np.conj(np.fft.rfft(ref[:int(5 * r), 0], n))); p = int(np.argmax(c[:len(y)])); m = min(int(5 * r), len(y) - p); u, v = y[p:p + m], ref[:m]; g = [(u[:, c] @ v[:, c]) / np.sqrt((u[:, c] @ u[:, c]) * (v[:, c] @ v[:, c])) for c in (0, 1)]; s += f'  tune at {p / r:.2f} s, match L {g[0]:.4f} R {g[1]:.4f}'
        q = np.sqrt((y[:len(y) // 48 * 48].reshape(-1, 48, 2) ** 2).mean((1, 2))); s += f'  silent milliseconds inside {int((q[60:-60] < 1e-6).sum())}'
    print(s)
