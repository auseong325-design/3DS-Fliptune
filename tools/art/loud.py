# SPDX-License-Identifier: MIT
"""How loud the sounds of all toys are beside each other, as the ear weighs them:
     python tools/art/loud.py [toy ...]
For each toy its sounds, the loudest first: the loudest 50 ms of a take in dB (A), with the loudness that toy/<id>.rs gives it, and
how far its takes are apart if that is more than 4 dB. After the bar those whose loudness is worked out in the code, without it."""
import re, struct, sys
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
VIEW = ROOT / 'crates/view/src'


def heard(x, rate):
    n = len(x) + rate // 20
    f = np.fft.rfftfreq(n, 1 / rate) ** 2 + 1e-9
    ear = 1.26 * 12194 ** 2 * f ** 2 / ((f + 20.6 ** 2) * np.sqrt((f + 107.7 ** 2) * (f + 737.9 ** 2)) * (f + 12194 ** 2))
    y = np.fft.irfft(np.fft.rfft(x, n) * ear, n)
    return 10 * np.log10(np.convolve(y ** 2, np.ones(rate // 20) / (rate // 20)).max() + 1e-12)


for toy in sys.argv[1:] or sorted(p.stem for p in (VIEW / 'toy').glob('*.rs') if (ROOT / f'assets/{p.stem}.fts').exists()):
    data = (ROOT / f'assets/{toy}.fts').read_bytes()
    level = {}
    for i, name in enumerate(re.findall(r'pub const (\w+): u16', (VIEW / f'art/{toy}_snd.rs').read_text(encoding='utf-8'))):
        rate, count, at = struct.unpack_from('<III', data, 8 + 12 * i)
        level.setdefault(name.rstrip('0123456789'), []).append(heard(np.frombuffer(data, '<i2', count, at) / 32768, rate))
    said = {}
    for name, loud in re.findall(r'&snd::(\w+), ([0-9.]+)', (VIEW / f'toy/{toy}.rs').read_text(encoding='utf-8')):
        if name in level:
            said[name] = max(said.get(name, -99), np.mean(level[name]) + 20 * np.log10(float(loud)))
    apart = lambda k: f'(+-{np.ptp(level[k]) / 2:.0f})' if np.ptp(level[k]) > 4 else ''
    row = lambda all: '  '.join(f'{k} {v:.0f}{apart(k)}' for k, v in sorted(all.items(), key=lambda a: -a[1]))
    print(f'{toy}: {row(said)}  |  {row({k: np.mean(v) for k, v in level.items() if k not in said})}')
