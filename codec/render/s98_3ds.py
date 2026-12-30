# SPDX-License-Identifier: GPL-3.0-only
"""3DS S98 regression cases using the synthetic Fliptune DS/DSi register logs."""
import struct
import subprocess

from common import SAN, check
from test_logs import OPL_CLOCK, PSG_CLOCK, ay, render, s98, s98_chips, save, silence, tone, versions, wait, writes


def loop():
    prefix = writes(ay()) + wait(500)
    body = prefix + writes(ay(PSG_CLOCK, 660)) + wait(500)
    pcm, meta = render("loop.s98", s98(body, [(15, PSG_CLOCK, 0)], loop=len(prefix)), 9.5, hz=None, seek=True)
    rate = int(meta["rate"])
    tone(pcm, rate, 0, 440, "intro", .1, .45)
    tone(pcm, rate, 0, 660, "second pass", 1.1, 1.4)
    check(meta["loops"] == "1" and silence(pcm[-8:], 0), "loop and fade")
    return "two passes, exact loop point, fade and backward seeks"


def square(clock, hz, command):
    period = round(clock / (32 * hz))
    return writes([(1, 255), (0, 128 | (period & 15)), (0, period >> 4), (0, 0x90)], command)


def stereo():
    # A write to SN register 1 must not re-enable a side masked by the S98 table.
    clocks = OPL_CLOCK, 4000000
    left = square(clocks[0], 440, 0)
    right = square(clocks[1], 660, 2)
    dev = [(16, clocks[0], 2), (16, clocks[1], 1)]
    for version in (2, 3):
        pcm, meta = render(f"sn-pair-v{version}.s98", s98(left + right + wait(1000), dev, version), seek=True)
        tone(pcm, int(meta["rate"]), 1, 660, "second SN76489")
    pcm, _ = render("sn-left.s98", s98(left + wait(1000), dev[:1]))
    check(silence(pcm, 1), "SN76489 stereo mask")
    return "independent SN clocks and masks in v2 and v3"


def layouts():
    body = writes(ay(7987200 // 4)) + wait(1000)
    old = struct.pack("<4s6I", b"S981", 1, 0, 0, 0, 28, 0)
    render("short-v1.s98", old + body + b"\xfd")
    data = writes([(8, 15)]) + writes(ay(), 2) + wait(1000)
    render("dummy.s98", s98(data, [(0, 0, 0), (15, PSG_CLOCK, 0)]))
    return "28-byte v1 header and silent v3 placeholder"


def invalid():
    body = writes(ay()) + wait(1000)
    chips = [(15, PSG_CLOCK, 0)]
    valid = s98(body, chips)
    bad = [
        valid[:-1], valid[:12] + b"\1" + valid[13:], s98(body, chips * 3),
        s98(body, chips, loop=1), s98(body, chips, loop=len(body)),
        s98(writes([(2, 15)]) + wait(10), [(16, OPL_CLOCK, 0)]),
        s98(writes([(2, 15)], 1) + wait(10), chips),
        s98(writes(ay()) + b"\xfe\xff\xff\xff\xff\x0f", chips),
        s98(body, [(99, PSG_CLOCK, 0)]), s98(body, [(15, 0, 0)]),
        valid[:28] + struct.pack("<I", 17) + valid[32:],
        s98(writes([(8, 15)]) * 8193 + wait(1000), chips),
    ]
    for i, sample in enumerate(bad):
        path = save(f"bad-{i}.s98", sample)
        got = subprocess.run([SAN, "info", path], timeout=10, capture_output=True)
        check(got.returncode == 2, f"bad S98 {i} exited {got.returncode}: {got.stderr[-400:]}")
    return f"{len(bad)} malformed or out-of-range logs rejected"


def cases():
    return [("versions", versions), ("chips", s98_chips), ("loop", loop), ("SN pair", stereo),
            ("layouts", layouts), ("invalid", invalid)]
