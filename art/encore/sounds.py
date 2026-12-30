# SPDX-License-Identifier: MIT
"""The latch and hinge effects from the Fliptune Credits Room study."""
from pathlib import Path
import sys
import wave

import numpy as np

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parents[1] / 'tools'))
from sounds import Pack

bank = Pack('encore')
for name in ('release', 'lock'):
    with wave.open(str(here / (name + '.wav'))) as source:
        assert source.getnchannels() == source.getsampwidth() == 2
        data = np.frombuffer(source.readframes(source.getnframes()), '<i2').reshape(-1, 2)
        bank.add(name.upper(), data.mean(1) / 32768, source.getframerate())
bank.save()
