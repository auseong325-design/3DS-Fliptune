#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""The card of card.py in the whole program: each song is begun, jumped into and left for the next, by nobody's hand.

    python tools/formats/tour.py write 105 > tour.txt          for so many songs, about 2.5 s for each
    python tools/emu/emu.py run tour.txt --app dist/fliptune-careful.3dsx --card '~/ctr/card-formats' --out shots/all --old --installed
    python tools/formats/tour.py judge shots/all 105

Checks the reported player state. Position after a fixed wait is not a measurement of audible startup latency.
"""
import json
import sys
from pathlib import Path

BEFORE = """battery 5
wait 9s
touch 96 14
wait 1200ms
press X
wait 600ms
press DOWN
wait 200ms
press A
wait 1s
press A
wait 300ms
touch 32 14"""
EACH = """wait 1200ms
look
touch 170 62
wait 900ms
look
press R"""


def write(songs):
    print(BEFORE)
    for _ in range(songs):
        print(EACH)
    print("wait 1s\nlook")


def judge(out, expected=None):
    seen = [json.loads(line) for line in (out / "events.jsonl").read_text(encoding="utf-8").splitlines()]
    if expected is None:
        expected = sum(e.get("input") == "press R" for e in seen)
    seen = [e for e in seen if "title" in e]
    if expected < 1 or len(seen) != 2 * expected + 1:
        sys.exit(f"incomplete tour: expected {2 * expected + 1} observations, got {len(seen)}")
    # The last look follows the last R press, outside the pairs.
    begun, jumped = seen[:-1:2], seen[1::2]
    songs, gaps, starts, seeks = set(), 0, 0, 0
    print("song   position before/after seek (ms)    gaps  trouble")
    for a, b in zip(begun, jumped):
        started = bool(a["playing"]) and a["position_ms"] >= 500 and a["song"] not in songs
        sought = (started and bool(b["playing"]) and b["song"] == a["song"]
                  and b["title"] == a["title"] and b["position_ms"] >= a["position_ms"] + 4000)
        songs.add(a["song"])
        starts += started
        seeks += sought
        wrong = not sought or a["gaps"] > gaps or b["gaps"] > gaps
        gaps = b["gaps"]
        print(f"{a['song']:4}{a['position_ms']:15}{b['position_ms']:16}{gaps:9}{b['trouble']:9}{'  <--' if wrong else ''}")
    gaps = max(e["gaps"] for e in seen)
    print(f"{len(songs)} distinct songs, {starts}/{expected} starts, {seeks}/{expected} seeks, {gaps} gaps")
    return int(starts != expected or seeks != expected or gaps != 0)


if __name__ == "__main__":
    if sys.argv[1] == "write":
        write(int(sys.argv[2]))
    elif sys.argv[1] == "judge":
        sys.exit(judge(Path(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else None))
    else:
        sys.exit("use write COUNT or judge DIRECTORY [COUNT]")
