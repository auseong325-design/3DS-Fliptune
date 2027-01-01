#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Generate a disposable diagnostic card and an English tools/emu script.

Usage: FT_TEST_DIR=/path/to/tools python3 tools/codecs/console_signals.py /new/directory
FT_TEST_DIR contains liblc3's elc3 and WavPack's wavpack. FFmpeg is on PATH.
The directory must be new. No existing card, settings or media are read.
"""
from pathlib import Path
import os
import random
import struct
import subprocess
import sys
import wave


def source(path):
    # Independent, low-level gated noise. The first few compressed packets
    # are intentionally unrepresentative of average AAC packet length.
    rng = random.Random(9394)
    with wave.open(str(path), "wb") as out:
        out.setparams((2, 2, 48000, 0, "NONE", ""))
        for start in range(0, 48000 * 9 + 157, 4096):
            data = bytearray()
            for i in range(start, min(start + 4096, 48000 * 9 + 157)):
                if i % 9517 < 3993:
                    data += struct.pack("<hh", rng.randrange(-1600, 1600), rng.randrange(-1600, 1600))
                else:
                    data += bytes(4)
            out.writeframesraw(data)


def transport(data):
    pos = 0
    while pos < len(data):
        if len(data) - pos < 3 or data[pos] != 0x56 or data[pos + 1] & 0xE0 != 0xE0:
            raise ValueError("invalid LOAS sync word")
        size = int.from_bytes(data[pos + 1:pos + 3], "big") & 8191
        pos += 3
        if size == 0 or len(data) - pos < size:
            raise ValueError("incomplete AudioMuxElement")
        yield data[pos:pos + size]
        pos += size


def generate(root, tools):
    root.mkdir(parents=True, exist_ok=False)
    music = root / "card" / "Music"
    music.mkdir(parents=True)
    wav = music / "12-Reference.wav"
    source(wav)

    def run(*args):
        subprocess.run(args, stdin=subprocess.DEVNULL, check=True)

    def ff(*args):
        run("ffmpeg", "-v", "error", "-nostdin", "-i", wav, *args)

    lc3 = music / "01-Check.lc3"
    run(tools / "elc3", "-b", "320000", "-m", "10", wav, lc3)
    run(tools / "elc3", "-b", "768000", "-m", "10", "-H", wav, music / "02-HR.lc3plus")
    run(tools / "wavpack", "-q", "-b4", "-c", "-f", wav, "-o", music / "03-Hybrid.wv")
    if not (music / "03-Hybrid.wvc").is_file():
        raise RuntimeError("missing WavPack correction file")
    loas = music / "04-Sync.loas"
    ff("-b:a", "160k", "-c:a", "aac", "-f", "latm", loas)
    (music / "05-Payload.latm").write_bytes(b"".join(transport(loas.read_bytes())))
    ff("-ac", "1", "-c:a", "dfpwm", "-f", "dfpwm", music / "06-Bit.dfpwm")
    ff("-ar", "11025", "-ac", "1", "-c:a", "adpcm_yamaha", "-f", "mmf", music / "07-Mobile.mmf")
    for name, kind in [("08-Voice.3ga", "3gp"), ("09-Phone.3gp", "3gp"), ("10-Clip.3g2", "3g2")]:
        ff("-b:a", "144k", "-c:a", "aac", "-f", kind, music / name)
    (music / "11-Test.txtp").write_bytes(b"12-Reference.wav\n")

    # Exercise the real UI, including the transition from a corrected WV
    # to AAC and TXTP reading its companion. Allow the card scan to finish.
    names = ["Check", "HR", "Hybrid", "Sync", "Payload", "Bit", "Mobile",
             "Voice", "Phone", "Clip", "Test", "Reference"]
    steps = ["wait 10s", "look", "touch 96 14", "wait 1s", "shot library",
             "press A", "expect playing within 4s", "touch 32 14", "wait 500ms"]
    for i, title in enumerate(names):
        if i:
            steps.append("touch 260 135")
        steps += [f"expect title {title} within 4s", "expect playing within 4s",
                  "wait 1600ms", "expect playing", "expect gaps 0", "look", f"shot p{i:02}"]
    steps += ["wait 900ms", "expect playing", "expect gaps 0", "look"]
    (root / "smoke.txt").write_text("\n".join(steps) + "\n", encoding="ascii", newline="\n")
    print(music, len(names), "tracks")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    generate(Path(sys.argv[1]).resolve(), Path(os.environ["FT_TEST_DIR"]).resolve())
