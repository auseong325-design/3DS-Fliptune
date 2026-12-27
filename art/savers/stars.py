# SPDX-License-Identifier: MIT
"""Run with no arguments for the included HYG 4.4 extract. Refresh that extract
with python3 art/savers/stars.py hyg_v44.csv.gz (URL and attribution in NOTICES.md).
"""
import csv
import gzip
import hashlib
import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CUT = HERE / 'hyg.csv'
SHA256 = '00b349893b9a53106dd488d8371e8d2fa586043e500bb3cdb8bff3931682197d'
# HYG identifiers at the visibility boundary and in variable or multiple systems.
INCLUDE = {10800, 13254, 13468, 67451, 78086, 87877, 97318, 106459, 110326, 112160}
OMIT = {6179, 15481, 18210, 25919, 34828, 34926, 40054, 42505, 44262, 64037, 71536,
        76433, 77426, 78354, 78879, 80232, 84147, 87844, 87994, 91633, 91639, 93530,
        118360, 118632, 119131}
# Art direction in half-magnitude bands. Draw both lights of eight unresolved
# pairs at one pixel. HYG sometimes gives a joint magnitude or a faint companion.
BANDS = {
    27: (27919,),
    42: (36744, 78086),
    47: (4417, 71879),
    52: (3814, 5353, 10800, 60776, 67259, 85530, 92133),
    57: (18677, 26142, 34000, 34943, 55476, 61748, 84086, 110645),
    62: (7068, 9467, 13468, 13497, 32672, 37570, 38847, 71569, 78693, 87920, 97318),
    67: (8813, 13114, 17757, 17842, 22987, 29353, 29987, 30794, 34887, 37962, 53262,
         54921, 67455, 73579, 84853, 98375),
}
LEVELS = {i: (level,) for level, ids in BANDS.items() for i in ids}
LEVELS.update({13813: (52, 62), 13880: (67, 67), 26662: (42, 62), 37124: (67, 67),
               39840: (37, 62), 50440: (47, 57), 76044: (57, 57), 110614: (62, 67)})


def extract(path):
    if hashlib.sha256(path.read_bytes()).hexdigest() != SHA256:
        raise ValueError("expected HYG v4.4 compressed CSV")
    columns = ['id', 'ra', 'dec', 'mag', 'ci']
    with gzip.open(path, 'rt', encoding='utf-8', newline='') as f, CUT.open('w', encoding='utf-8', newline='') as dest:
        writer = csv.DictWriter(dest, columns, extrasaction='ignore', lineterminator='\n')
        writer.writeheader()
        for row in csv.DictReader(f):
            i = int(row['id'])
            if i in INCLUDE or (i and i not in OMIT and float(row['mag']) <= 4.75 and float(row['dec']) > -53):
                writer.writerow(row)


if len(sys.argv) == 2:
    extract(Path(sys.argv[1]))
rows = []
with CUT.open(encoding='utf-8', newline='') as f:
    for row in csv.DictReader(f):
        ra = float(row['ra']) * math.pi / 12
        dec = math.radians(float(row['dec']))
        bv = float(row['ci'] or 0.5)
        for level in LEVELS.get(int(row['id']), (round(float(row['mag']) * 10) + 20,)):
            rows.append((level, bv, math.cos(dec) * math.cos(ra), math.cos(dec) * math.sin(ra), math.sin(dec)))
if len(rows) != 1041:
    raise ValueError("unexpected sky size")
rows.sort()
# blue, white, cream, orange
kind = lambda bv: sum(bv > k for k in (.0, .45, 1.05))
out = f'''// SPDX-License-Identifier: GPL-3.0-only
//! HYG 4.4 by David Nash (Astronexus), CC BY-SA 4.0. Adapted by art/savers/stars.py. See NOTICES.md.

/// Direction in the equator system of the year 2000 times 32767, magnitude times 10 and 20 more, colour from blue to orange;
/// the brightest first
#[rustfmt::skip]
pub static STARS: [(i16, i16, i16, u8, u8); {len(rows)}] = [
'''
cell = [f'({round(x * 32767)},{round(y * 32767)},{round(z * 32767)},{m},{kind(bv)}),' for m, bv, x, y, z in rows]
line = '   '
for c in cell:
    if len(line) + len(c) > 119:
        out += line + '\n'
        line = '   '
    line += ' ' + c
out += line + '\n];\n'
p = Path(__file__).resolve().parents[2] / 'crates/view/src/scene/saver/stars.rs'
p.write_text(out, encoding='utf-8', newline='\n')
print(len(rows), 'stars,', len(rows) * 8, 'bytes in the app,', len(out), 'in the source')
