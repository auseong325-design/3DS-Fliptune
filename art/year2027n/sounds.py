# SPDX-License-Identifier: MIT
from pathlib import Path
import sys

root = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(root / f) for f in ("art", "tools", "tools/art")]
from edition.sounds import make_sounds

if __name__ == "__main__":
    make_sounds("year2027n")
