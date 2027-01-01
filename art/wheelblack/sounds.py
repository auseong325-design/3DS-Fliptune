# SPDX-License-Identifier: MIT
"""Use the same dome and rotary encoder as Wheel Classic."""
from pathlib import Path
from runpy import run_path

wheel = run_path(str(Path(__file__).resolve().parents[1] / 'wheel' / 'sounds.py'))
wheel['pack']('wheelblack', wheel['SOUNDS'])
