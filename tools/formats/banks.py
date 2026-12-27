#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Compare the same synthetic MIDI with the SoundFonts from more.py.

Build codec/render privately and set FT_RENDER_LIB as in docs/FORMATS.md.
The shell tests the search order. Here the engine must actually sound different.
"""
import os
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np


def check(card, root):
    files = card / "Music/Fonts"
    # The PC test opener only looks beside the song. Use the shared bank from the synthetic card there.
    cases = [("built-in", None, False), ("shared", None, True), ("own", "own", True),
             ("large", "large", True), ("packed", "packed", True), ("direct", "own", False)]
    songs = []
    for name, local, shared in cases:
        at = root / name
        at.mkdir()
        (at / "song.mid").symlink_to(files / "for the card.mid")
        if local:
            (at / "song.sf2").symlink_to(files / (local + ".sf2"))
        if shared:
            (at / "soundfont.sf2").symlink_to(card / "_dsimusic/soundfont.sf2")
        songs.append(f"{name}/song.mid")
    run = "cargo run -q --profile desk -p ft-songs -- heard".split()
    log = subprocess.check_output([*run, root, root, *songs], text=True)
    errors = [line for line in log.splitlines() if line.split("\t")[0] in ("dry", "endless", "failed", "unread")]
    if errors:
        sys.exit("\n".join(errors))
    audio = {}
    for index, (name, _, _) in enumerate(cases):
        x = np.fromfile(root / f"jump-{index}.s16", "<i2").astype(float)
        if not len(x) or np.abs(x).max() <= 100:
            sys.exit(f"{name}: silent output")
        audio[name] = x
    for a, b, same in [("own", "direct", True), ("packed", "shared", True), ("own", "shared", False),
                       ("large", "shared", False), ("large", "built-in", False), ("shared", "built-in", False)]:
        diff = np.sqrt(np.mean((audio[a] - audio[b]) ** 2))
        print(a, b, "RMS difference", round(float(diff), 3))
        if not (diff < 2 if same else diff > 100):
            sys.exit(f"unexpected instruments: {a}, {b}")
    size = (files / "large.sf2").stat().st_size
    if size <= 6 << 20:
        sys.exit("large.sf2 must exceed the sample budget")
    print(f"6 comparisons passed, large.sf2 = {size} bytes")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=os.environ["CARGO_TARGET_DIR"], prefix="formats-banks-") as folder:
        check(Path(sys.argv[1]).expanduser().resolve(), Path(folder))
