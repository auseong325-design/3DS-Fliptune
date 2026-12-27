# SPDX-License-Identifier: GPL-3.0-only
from struct import pack, unpack_from
import sys

from trial import run

trace = "--check" not in sys.argv
for case, (step, divider) in enumerate([(389, 2208), (601, 1521), (919, 1104)]):
    out, counts = run("usf", pack("<I", case), trace)
    rate, state, peak = unpack_from("<III", out, -12)
    assert len(out) == rate * 8 + 12 and rate == 48681812 // divider
    expected = bytearray()
    for i in range(1, 2 * rate + 1):
        phase = (i * step) & 65535
        other = (phase, (phase * 2) & 65535, phase & 0x4000)[case]
        expected.extend(pack("<HH", phase, other))
    assert out[:-12] == expected
    assert not trace or len(counts) == 2
    print(step, rate, state, peak, counts, flush=True)
