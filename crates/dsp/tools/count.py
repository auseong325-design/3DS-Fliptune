# SPDX-License-Identifier: MIT
"""Count executed ARM words, including conditional slots, in the proof harness."""
import re
import sys
from collections import Counter

sizes = Counter()
counts = Counter()
fir = []
with open(sys.argv[1], encoding="ascii") as trace:
    for line in trace:
        if line.startswith("IN: "):
            name = line.split()[1]
            start = None
        elif line.startswith("0x"):
            if start is None:
                start = int(line.split(":")[0], 16)
                sizes[start] = 0
            if line.split(":")[1].strip():
                sizes[start] += 1
        elif line.startswith("OBJD-T:"):
            sizes[start] += len(line.split()[1]) // 8
        elif line.startswith("Trace "):
            pc = int(re.search(r"\[\w+/(\w+)/", line)[1], 16)
            name = line.split()[-1]
            assert sizes[pc] and name.startswith("ft_")
            counts[name] += sizes[pc]
            if name == "ft_fir":
                if not fir:
                    first = pc
                if pc == first:
                    fir.append(0)
                fir[-1] += sizes[pc]
print(dict(counts))
assert len(fir) == 6*12
for i, rate in enumerate((44100, 48000)):
    print(rate, sum(fir[i::6]) / (12*257), "ARM instructions/output frame")
