"""Stops the build when a letter used in the sources is missing from the bitmap fonts (they are made by probe/assets/make.py font)."""
import glob, os, struct, sys
R = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); need = set()
for f in glob.glob(R + '/probe/src/**/*.rs', recursive=True) + glob.glob(R + '/core/src/**/*.rs', recursive=True):
    for line in open(f, encoding='utf-8'):
        need |= {c for c in line.split('//')[0] if ord(c) > 126}
bad = 0
for n in ('f11', 'f11b', 'f14'):
    d = open(f'{R}/probe/assets/out/{n}.fnt', 'rb').read(); k = struct.unpack_from('<H', d, 4)[0]; have = {chr(struct.unpack_from('<H', d, 8 + i * 12)[0]) for i in range(k)}; miss = sorted(need - have)
    if miss: bad = 1; print(n, 'lacks', ''.join(miss), '- run probe/assets/make.py font')
sys.exit(bad)
