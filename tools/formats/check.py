#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Plays the card of card.py through the engine on the PC (ft-songs heard) and says for each ending what came of it.

    python3 tools/formats/check.py ~/ctr/card-formats [ENDING...]

begin   ms by which the first sound comes late in the song, against the sound that was put in
end     ms that are heard more (+) or less than were put in
said    ms by which the length in the library is off what is heard
joint   ms below the loudness threshold at the tail, including fades and silence in the file
jump    ms between the place on the screen after a jump and the place of the sound
card    KB and reads before the first sound
alike   how much of the sound is the one that was put in, 1 = all. A computed song is held against itself, from beginning to end"""
import json
import subprocess as sp
import sys
from pathlib import Path

import numpy as np

import card

RATE = 32728.498


def place(piece, whole, near, reach):
    """Where in `whole` the piece lies, looked for around `near`: frame, and how alike the two are"""
    a = max(0, int(near - reach))
    room = whole[a:int(near + reach) + len(piece)]
    if not len(piece) or len(room) < len(piece) or np.abs(piece).max() < 30:
        return None, 0.0
    n = 1 << int(np.ceil(np.log2(len(room) + len(piece))))
    fit = np.fft.irfft(np.fft.rfft(room, n) * np.conj(np.fft.rfft(piece, n)), n)[:len(room) - len(piece) + 1]
    sums = np.concatenate([[0], np.cumsum(room * room)])
    power = np.sqrt(np.maximum(sums[len(piece):] - sums[:-len(piece)], 1) * (piece @ piece))
    fit = fit / power
    k = int(np.argmax(fit))
    return a + k, float(fit[k])


def main():
    root, only = Path(sys.argv[1]).expanduser(), sys.argv[2:]
    songs = [s for s in json.loads(Path(f"{root}.json").read_text()) if not only or s["ending"] in only]
    expected = set(only) if only else {s[1] for s in card.RECORDED + card.COMPUTED}
    found = {s["ending"] for s in songs}
    if found != expected or len(songs) != len(found):
        sys.exit(f"incomplete or duplicate manifest: missing {sorted(expected - found)}, unexpected {sorted(found - expected)}")
    out = card.BUILD / "heard"
    out.mkdir(exist_ok=True)
    run = "cargo run -q --profile desk -p ft-songs -- heard".split()
    text = sp.run([*run, str(root), str(out), *(s["path"] for s in songs)], capture_output=True, text=True)
    if text.returncode:
        sys.exit(text.stderr[-2000:])
    told = {}
    for line in text.stdout.splitlines():
        what, i, *rest = line.split("\t")
        told.setdefault(int(i), {}).setdefault(what, []).append(rest)
    evening = np.fromfile(out / "evening.s16", "<i2").reshape(-1, 2).astype(np.float32).sum(1)
    begins = {i: int(t["began"][0][0]) for i, t in told.items() if "began" in t}
    print("ending     begin    end   said  joint   jump  alike  title cover  card KB, reads")
    bad = 0
    for i, s in enumerate(songs):
        t = told.get(i, {})
        trouble = False
        for word in ("unread", "failed", "dry", "endless"):
            if word in t:
                trouble = True
                print(f"{s['ending']}: {word} {t[word]}")
        if i not in begins or "said" not in t or "jumped" not in t:
            print(f"{s['ending']}: NOT PLAYED")
            bad += 1
            continue
        a, b = begins[i], next((begins[j] for j in range(i + 1, len(songs)) if j in begins), len(evening))
        mine = evening[a:b]
        loud = np.flatnonzero(np.abs(mine) > 200)
        if not len(loud):
            print(f"{s['ending']}: SILENT")
            bad += 1
            continue
        # what the library knows, or what the player shows from the first second on
        ms, title, artist, cover, codec, size = t["said"][0]
        ms = int(ms) or int(t.get("length", [[0]])[0][0])
        to, shown, length, calls, read = map(int, t["jumped"][0])
        jump = np.fromfile(out / f"jump-{i}.s16", "<i2").reshape(-1, 2).astype(np.float32).sum(1)
        (out / f"jump-{i}.s16").unlink()
        half, second = int(RATE // 2), int(RATE)
        if s["rate"]:
            truth = card.tone(s["seed"], s["seconds"], 32728).astype(np.float32).sum(1)
            first, start_fit = place(mine[2 * second:3 * second], truth, 2 * second, half)
            _, alike = place(mine[12 * second:13 * second], truth, 12 * second, half)
            if first is None:
                print(f"{s['ending']}: NO START MARK")
                bad += 1
                continue
            alike = min(start_fit, alike)
            begin = (2 * second - first) / RATE * 1000
            last = loud[-1] + 1 if len(loud) else 0
            end = (last - len(truth)) / RATE * 1000 - begin
        else:
            truth, begin, end = mine, 0.0, 0.0
            alike = float(np.abs(mine).max() > 1000)
        # what is on the screen 256 steps of 64 frames after the jump is what is heard behind that step
        at = 256 * 64 + 64
        lies, sure = place(jump[at:at + second], truth, shown / 1000 * RATE, half * 2)
        off = (lies - shown / 1000 * RATE) / RATE * 1000 if lies is not None else float("nan")
        joint = 0.0
        if len(loud) and i + 1 in begins:
            joint = (len(mine) - 1 - loud[-1]) / RATE * 1000
        said = ms - len(mine) / RATE * 1000
        ext = s["ending"]
        wanted = {"sdat": "Format_sdat", "gbs": "Tune", "sap": "Tune"}.get(ext, s["title"] if ext in TITLED else None)
        wrong = (trouble or (wanted is not None and title != wanted) or (ext in COVER and not int(cover))
                 or not alike > 0.8 or not sure > 0.8 or not abs(off) <= 100
                 or (abs(said) > 50 and ext not in GUESSED) or abs(begin) > 50 or abs(end) > 50)
        bad += wrong
        print(f"{s['ending']:9}{begin:7.1f}{end:7.1f}{said:7.0f}{joint:7.1f}{off:7.1f}  {min(alike, sure):5.2f}  {'yes' if title == s['title'] else title[:4] or '-':5}"
              f"{'yes' if int(cover) else '-':5}{read / 1024:8.0f}{calls:5}  {codec[5:-1]}{'  <--' if wrong else ''}")
    print(bad, "to look at")
    return int(bad != 0)


COVER = {"mp3", "m4a", "flac"}
# How long these are nothing in the file says: the library has a guess until the song is played. FFmpeg writes a wrong one
# into CAF files with ALAC.
GUESSED = {"caf", "aac", "adts", "ec3", "nsf", "gbs", "sid", "psid", "rsid"}
TITLED = set("mp3 m4a m4r mov ogg oga opus spx wma asf wmv flac alac tta wv ape mac mpc mpp mp+ wav wave aif aiff aifc caf mka mkv webm weba "
             "mod xm s3m it mtm stm 669 uni dsm umx nst mid midi rmi kar nsf nsfe spc ay gym sid psid rsid rcp r36 g36 g18 "
             "ncsf minincsf 2sf mini2sf gsf minigsf psf minipsf".split())
if __name__ == "__main__":
    sys.exit(main())
