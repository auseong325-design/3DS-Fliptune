# SPDX-License-Identifier: GPL-3.0-only
"""What tools/count/run.sh has counted, for people.
  look.py OUT               every order of the script: frames, drawn ones, instructions of the quiet, middle and heaviest frame
  look.py OUT frame N       where the instructions of frame N went; `worst N`: the heaviest of order N
  look.py OUT all KIND      the same for all steps of a kind: 1 voice, 2 feeder, 3 main, 4 cook, 5 worker
Milliseconds are estimated for the old console: 2.5 cycles for an instruction (the decoders took 2.4 to 3.0 on a real one),
and 45 for every line of code that comes from memory."""
import sys

HZ = 268.1e6
sys.stdout.reconfigure(encoding="utf-8")
out, *how = sys.argv[1:]


def ms(n, miss):
    return (n * 2.5 + miss * 45) / HZ * 1000


steps, all_ = {k: [] for k in range(6)}, {}
for line in open(out + ".steps", encoding="utf-8"):
    head, *f = line.rstrip("\n").split("\t")
    if len(head.split()) != 5:
        continue  # still running
    what, kind, i, n, miss = head.split()
    row = (int(n), int(miss), f, int(i))
    if what == "all":
        all_[int(kind)] = row
    else:
        steps[int(kind)].append(row)


def tell(row, most=45):
    n, miss, f, i = row
    print(f"{n} instructions, {miss} lines of code, about {ms(n, miss):.2f} ms" + (f", {i} steps" if how[0] == "all" else ""))
    for name, v in sorted((x.rsplit(":", 1) for x in f), key=lambda x: -int(x[1]))[:most]:
        print(f"{100 * int(v) / n:5.1f} %  {int(v):9}  {name[:110]}")


orders, at = [["start", []]], 0
for line in open(out + ".frames", encoding="utf-8"):
    w = line.split()
    if line.startswith(">"):
        orders.append([line[2:].strip(), []])
    elif w and w[0] == "frame" and at < len(steps[3]):
        orders[-1][1].append((at, *map(int, w[1:])))
        at += 1
if how[:1] == ["frame"]:
    tell(steps[3][int(how[1])])
elif how[:1] == ["worst"]:
    tell(steps[3][max(orders[int(how[1])][1], key=lambda f: steps[3][f[0]][0])[0]])
elif how[:1] == ["all"]:
    tell(all_[int(how[1])])
else:
    print("  n order                                     frames drawn     quiet ms   drawn ms, middle  heaviest (corners, orders)")
    for n, (name, f) in enumerate(orders):
        if not f:
            continue
        drawn = sorted((x for x in f if x[2] or x[3]), key=lambda x: steps[3][x[0]][0])
        still = sorted((x for x in f if not (x[2] or x[3])), key=lambda x: steps[3][x[0]][0])
        t = lambda x: f"{ms(*steps[3][x[0]][:2]):8.2f}"
        row = t(still[len(still) // 2]) if still else "       -"
        if drawn:
            m, w = drawn[len(drawn) // 2], drawn[-1]
            row += f"   {t(m)} ({m[4]}, {m[5]})  {t(w)} ({w[4]}, {w[5]}) frame {w[0]}"
        print(f"{n:3} {name[:42]:42} {len(f):6} {len(drawn):5}  {row}")
    for k, name in enumerate(["", "voice", "feeder", "main", "cook", "worker"]):
        s = sorted(steps[k])
        if s:
            total = sum(ms(*x[:2]) for x in s)
            print(f"{name:7} {len(s):6} steps, middle {ms(*s[len(s)//2][:2]):7.3f} ms, longest {ms(*s[-1][:2]):8.3f}, all {total:9.1f} ms")
