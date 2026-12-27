"""Looks at every picture of a run that was made with --film: what stands between two places, and for how long.
     python tools/emu/film.py report <out>                 one line for each input: when the first thing changed, when all was still
     python tools/emu/film.py flashes <out>                what was seen for a moment only
     python tools/emu/film.py strip <out> <event> [n] [least] [upper|lower|both]    the pictures from that input on, as one sheet
The film has one picture for each picture of the console. Where it begins beside the times of events.jsonl is found by the shots."""
import json
from pathlib import Path
import sys

import cv2
import numpy as np

# The times of the events count 59.83 pictures a second, the film has 60
PACE = 60 / 59.8261
HANDS = ("press", "touch", "stroke", "pad", "lid", "plug", "away", "lcd")


def frames(out):
    film = cv2.VideoCapture(str(out / "capture.mkv"))
    while True:
        more, picture = film.read()
        if not more:
            return
        yield picture


def halves(picture):
    return picture[:240, :400], picture[240:480, 40:360]


def events(out):
    read = [json.loads(line) for line in (out / "events.jsonl").read_text(encoding="utf-8").splitlines()]
    return [e for e in read if "input" in e]


def load(out):
    """Small grey pictures of both screens, kept beside the film"""
    kept = out / "small.npy"
    if not kept.exists():
        small = [cv2.resize(cv2.cvtColor(p, cv2.COLOR_BGR2GRAY)[:480, :400], (200, 240), interpolation=cv2.INTER_AREA) for p in frames(out)]
        np.save(kept, np.array(small, np.uint8))
    return np.load(kept, mmap_mode="r")


def offset(out, small):
    """Pictures of the film before the first event"""
    votes = []
    for e in events(out):
        if e["input"].startswith("shot "):
            top, low = (cv2.imread(str(out / f"{e['input'][5:]}-{s}.png"), 0) for s in ("top", "bottom"))
            if top is None or low is None:
                continue
            whole = np.zeros((480, 400), np.uint8)
            whole[:240], whole[240:, 40:360] = top, low
            want = cv2.resize(whole, (200, 240), interpolation=cv2.INTER_AREA).astype(np.int16)
            votes.append((round(e["frame"] * PACE), want))
    if not votes:
        return 0
    best = None
    for shift in range(-60, 900):
        near = [f + shift for f, _ in votes]
        if min(near) < 0 or max(near) >= len(small):
            continue
        far = float(np.median([np.abs(small[a].astype(np.int16) - w).mean() for a, (_, w) in zip(near, votes)]))
        best = min(best or (9e9, 0), (far, shift))
    return best[1] if best else 0


def at(event, shift):
    return round(event["frame"] * PACE) + shift


def report(out):
    small = load(out)
    shift = offset(out, small)
    print(f"{len(small)} pictures, the first event is at {shift}")
    hands = [e for e in events(out) if e["input"].split()[0] in HANDS]
    for n, e in enumerate(hands):
        a = at(e, shift)
        b = min(at(hands[n + 1], shift) if n + 1 < len(hands) else a + 240, a + 240, len(small) - 2)
        if b - a < 3 or a < 1:
            continue
        s = np.asarray(small[a - 1:b + 1], np.int16)
        d = np.abs(np.diff(s, axis=0)) > 14
        line = []
        for half in (slice(0, 120), slice(120, 240)):
            share = d[:, half].mean(axis=(1, 2)) * 100
            moved = np.flatnonzero(share > .15)
            # points that are there for one picture and gone again
            x, y, z = s[:-2, half], s[1:-1, half], s[2:, half]
            blip = (((np.abs(y - x) > 24) & (np.abs(y - z) > 24) & (np.abs(z - x) < 9)).mean(axis=(1, 2)) * 100)
            light = s[:, half].mean(axis=(1, 2))
            dip = min(light[0], light[-1]) - light.min()
            line.append(f"{moved[0] if len(moved) else -1:3}..{moved[-1] if len(moved) else -1:3} most {share.max():5.1f}@{share.argmax():<3} "
                        f"blip {blip.max():4.1f}@{blip.argmax():<3} dip {dip:4.0f}")
        print(f"{n:3} {e['frame']:6} {e['input'][:26]:26} | {line[0]} | {line[1]}")


def flashes(out):
    """Pictures that are there for one to three of them, and then it looks as before: something came and went, or was gone"""
    small = load(out)
    shift = offset(out, small)
    hands = [e for e in events(out) if e["input"].split()[0] in HANDS]
    begins = [at(e, shift) for e in hands]
    far = lambda a, b: (np.abs(a.astype(np.int16) - b) > 14).mean() * 100
    last = -9
    for i in range(1, len(small) - 4):
        for name, half in (("upper", slice(0, 120)), ("lower", slice(120, 240))):
            now = far(small[i - 1, half], small[i, half])
            if now < 1.5:
                continue
            for k in (1, 2, 3):
                again = far(small[i - 1, half], small[i + k, half])
                if again < now * .45 and far(small[i + k - 1, half], small[i + k, half]) > now * .5 and i > last + 3:
                    n = np.searchsorted(begins, i, side="right") - 1
                    print(f"{i:6} {name} for {k}: {now:5.1f} % other, then {again:4.1f} %   {i - begins[n]:4} after {n} {hands[n]['input']}")
                    last = i
                    break


def strip(out, event, n=24, least=0.4, which="both"):
    """Only pictures in which `least` percent of the points or more are new, each with its number since the input"""
    small = load(out)
    hands = [e for e in events(out) if e["input"].split()[0] in HANDS]
    first = at(hands[event], offset(out, small)) - 2
    want, last = {}, None
    for i in range(max(first, 0), min(first + 400, len(small))):
        if last is None or (np.abs(small[i].astype(np.int16) - last) > 14).mean() * 100 > least:
            want[i], last = i - first - 2, small[i].astype(np.int16)
        if len(want) == n:
            break
    cells = []
    for i, p in enumerate(frames(out)):
        if i in want:
            top, low = halves(p)
            cell = {"upper": top, "lower": low}.get(which)
            if cell is None:
                cell = np.zeros((480, 400, 3), np.uint8)
                cell[:240], cell[240:, 40:360] = top, low
            cell = cv2.resize(cell, None, fx=.5, fy=.5, interpolation=cv2.INTER_AREA)
            cv2.putText(cell, str(want[i]), (3, 12), cv2.FONT_HERSHEY_SIMPLEX, .4, (0, 255, 255), 1)
            cells.append(cell)
        if i > max(want):
            break
    wide = 8
    cells += [np.zeros_like(cells[0])] * (-len(cells) % wide)
    sheet = np.vstack([np.hstack(cells[i:i + wide]) for i in range(0, len(cells), wide)])
    name = out / f"strip-{event}.png"
    cv2.imwrite(str(name), sheet)
    print(name, sheet.shape)


if __name__ == "__main__":
    what, out, *rest = sys.argv[1:]
    if what in ("report", "flashes"):
        globals()[what](Path(out))
    else:
        for one in rest[0].split(","):
            strip(Path(out), int(one), *map(float, rest[1:3]), *rest[3:])
