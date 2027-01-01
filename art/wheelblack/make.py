# SPDX-License-Identifier: MIT
"""Wheel Black shares its industrial design and key mechanisms with Wheel Classic."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "wheel"))
import make

make.NIGHT = True
make.draw("wheelblack")
