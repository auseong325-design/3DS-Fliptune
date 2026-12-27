#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Four seconds of a quiet tone in every container that can say where its songs begin, for crates/media/src/chapters.rs.

  python3 tools/chapters.py crates/media/tests/chapters
"""
import pathlib, subprocess, sys, tempfile

CHAPTERS = [(0, "One"), (1000, "둘"), (2500, "Three")]
SHEET = """PERFORMER "Band"
TITLE "Record"
FILE "whole.wav" WAVE
  TRACK 01 AUDIO
    TITLE "One"
    INDEX 01 00:00:00
  TRACK 02 AUDIO
    TITLE "둘"
    PERFORMER "Guest"
    INDEX 01 00:01:00
  TRACK 03 AUDIO
    TITLE "Three"
    INDEX 01 00:02:37
"""


def main(to):
    to = pathlib.Path(to)
    to.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        meta = pathlib.Path(tmp, "meta")
        words = ";FFMETADATA1\ntitle=Whole\nartist=Band\nalbum=Series\n"
        for (at, name), end in zip(CHAPTERS, [1000, 2500, 4000]):
            words += f"[CHAPTER]\nTIMEBASE=1/1000\nSTART={at}\nEND={end}\ntitle={name}\n"
        meta.write_text(words)
        tone = ["ffmpeg", "-y", "-v", "error", "-f", "lavfi", "-i", "sine=300:r=8000:d=4,volume=0.001,aformat=s16"]
        # every kind of tag that holds them
        for name, codec in [("m4b", ["aac", "-b:a", "8k", "-f", "mp4"]), ("mka", ["aac", "-b:a", "8k"]), ("mp3", ["libmp3lame", "-b:a", "8k"])]:
            subprocess.run([*tone, "-i", meta, "-map_metadata", "1", "-map_chapters", "1", "-c:a", *codec, "-bitexact", to / f"a.{name}"], check=True)
        words = [f"CHAPTER{i:03}{k}" for i, (at, name) in enumerate(CHAPTERS, 1) for k in (f"=00:00:{at / 1000:06.3f}", f"NAME={name}")]
        words = [w for word in words for w in ("-metadata", word)]
        subprocess.run([*tone, *words, "-c:a", "flac", "-f", "ogg", "-bitexact", to / "a.ogg"], check=True)
        for name, codec in [("flac", ["flac"]), ("wv", ["wavpack"])]:
            subprocess.run([*tone, "-metadata", "title=Whole", "-metadata", f"cuesheet={SHEET}", "-c:a", *codec, "-bitexact", to / f"a.{name}"], check=True)


main(sys.argv[1])
