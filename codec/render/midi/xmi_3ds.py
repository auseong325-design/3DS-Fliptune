# SPDX-License-Identifier: GPL-3.0-only
"""XMIDI regression cases for suite.py xmi, using the Fliptune DS/DSi writers."""
import gzip
import struct

from common import check, fuzz, info, stress
from test_dos import END, X1, X2, catalog, equivalent, iff, rejected, replace, write, xmidi, xmid
from test_midi import cc, meta, off, on, program, smf, sysex, track, varint


def directories():
    extra = iff(b"JUNK", bytes((3 << 20) + 1))
    body = iff(b"EVNT", X1) + xmid(X2, extra) + xmid(X1, iff(b"EVNT", X2))
    path = write("mixed.xmi", iff(b"CAT ", b"XMID" + body))
    for index, title in enumerate(("Gate A", "Gate B", "Gate B", "Gate A"), 1):
        fields = info(f"{path}*{index}", "probe")
        check(fields["songs"] == "4" and int(fields["track"]) == index and fields["title"] == title,
              f"mixed CAT song {index}: {fields}")
    rejected(f"{path}*5")
    setup = write("setup.xmi", catalog(xmid(program(16) + END), xmid(X2)))
    rejected(f"{setup}*1")
    check(info(f"{setup}*2")["title"] == "Gate B", "unplayable first song hid second")
    multi = xmid(X1, iff(b"EVNT", X2))
    packed = write("multi.xmi", gzip.compress(multi))
    check(info(f"{packed}*2")["title"] == "Gate A", "compressed multi-EVNT FORM")
    # Some writers omit the very last IFF pad byte. An extra chunk after
    # the root, on the other hand, cannot contribute another song.
    odd = bytes(1 - (len(X2) & 1)) + X2
    form = iff(b"FORM", b"XMID" + iff(b"EVNT", odd)[:-1])[:-1]
    check(info(write("odd.xmi", form))["title"] == "Gate B", "missing final pad")
    tail = write("tail.xmi", xmid(X1) + iff(b"EVNT", X2))
    check(info(tail, "probe")["songs"] == "1", "stray EVNT counted outside root")


def repeats():
    pulse = lambda k: on(k, 90) + varint(8) + b"\x14"
    inner = cc(116, 3) + pulse(60) + cc(117, 127)
    outer = cc(116, 2) + inner + pulse(67) + cc(117, 64)
    once = cc(116, 4) + pulse(64) + cc(117, 63)
    data = outer + once + on(72, 90) + varint(8) + END
    path = write("nested.xmi", xmid(data))
    keys = [60, 60, 60, 67] * 2 + [64, 72]
    events = [(20 * i + dt, event) for i, key in enumerate(keys)
              for dt, event in ((0, on(key, 90)), (8, off(key)))]
    equivalent(path, "nested", events, 60, "XMI")
    nested = cc(116, 1) * 8 + pulse(60) + cc(117, 64) * 8 + END
    check(int(info(write("depth.xmi", xmid(nested)))["frames"]) > 0, "depth eight refused")


def forever():
    # A broken-out FOR must not capture the following shorter-than-500-ms loop.
    pulse = on(60, 90) + varint(6) + b"\x0c"
    data = cc(116, 0) + pulse + cc(117, 0) + cc(116, 0) + pulse + cc(117, 127) + END
    path = write("forever.xmi", xmid(data))
    result = info(path)
    rate = int(result["rate"])
    frame = lambda tick: (tick * ((rate << 24) // 120) + (1 << 23)) >> 24
    expected = 2 * frame(24) - frame(12) + 8 * rate
    check(int(result["frames"]) == expected and result["loops"] == "1", f"loop length {result}")


def seeking():
    pulse = on(60, 96) + varint(60) + b"\x78"
    data = cc(91, 0) + cc(116, 9) + pulse + cc(117, 127) + END
    path = write("seek-ctr.xmi", iff(b"CAT ", b"XMID" + xmid(X2) + xmid(data)))
    events = [(0, cc(91, 0))] + [(120 * i + dt, event) for i in range(9)
                                 for dt, event in ((0, on(60, 96)), (60, off(60)))]
    baseline = smf("seek-xmi-ctr", track(events, last=1080), division=60)
    result = stress(f"{path}*2", 9)
    check(result["moved"] == 0 and result["compared"] > 50000 and result == stress(baseline, 9),
          f"second-song seek differed from equivalent SMF: {result}")


def bad_directories():
    x = catalog(xmid(X1), xmid(X2))
    evnt = iff(b"EVNT", X1)
    bad = [
        x[:-5], replace(x, 4, b"\xff" * 4), replace(x, 20, b"\x03\0"),
        replace(x, x.index(b"EVNT") + 4, b"\x7f\xff\xff\xff"),
        iff(b"FORM", b"XDIR" + iff(b"INFO", b"\1\0") * 2) + iff(b"CAT ", b"XMID" + xmid(X1)),
        iff(b"CAT ", b"XMID" + iff(b"CAT ", b"XMID" + evnt) + evnt),
        iff(b"CAT ", b"XMID" + iff(b"FORM", b"XMID") + evnt),
        xmid(X1, xmid(X2)), xmid(X1, iff(b"EVNT", b"")),
        # The first EVNT tries to use two bytes from the next FORM.
        iff(b"CAT ", b"XMID" + replace(xmid(X1), 16, struct.pack(">I", len(X1) + 2)) + xmid(X2)),
        xmid(X1, iff(b"JUNK", b"") * 32767),
        iff(b"CAT ", b"XMID" + evnt * 10000),
    ]
    for i, data in enumerate(bad):
        rejected(write(f"broken-group-{i}.xmi", data))
    last = write("last.xmi", iff(b"CAT ", b"XMID" + evnt * 9999))
    check(info(f"{last}*9999", "probe")["songs"] == "9999", "valid song limit")
    check(info(write("chunks.xmi", xmid(X1, iff(b"JUNK", b"") * 32766)))["title"] == "Gate A",
          "valid chunk limit")


def bad_events():
    pulse = on(60) + b"\x01"
    start, end = cc(116, 127), cc(117, 127)
    bad = [
        on(60) + b"\x80" * 4 + END, pulse + END[:-1], pulse + b"\xf0\x7f" + END,
        pulse + meta(0x2f, b"\0"), pulse + b"\x01", pulse + cc(7, 5) * 513 + END,
        on(60) + varint(120 * 7200 + 1) + END, sysex(0x7e, 0xff, 9, 1) + X2,
        b"".join(on(i % 128, 80, i // 128) + b"\x40" for i in range(129)) + END,
        pulse + end + END, start + pulse + END, start * 9 + pulse + b"\1" + end * 9 + END,
        start + cc(116, 0) + pulse + b"\1" + end * 2 + END, cc(116, 0) + pulse + end + END,
        pulse + start * 3 + b"\1" + end * 3 + END,  # Over 250,000 steps
        pulse + start + bytes(140000) + b"\1" + end + END,  # Re-read over 16 MiB of delays
        pulse + start + sysex(*([1] * 127)) * 250 + b"\1" + end + END,  # Expanded stream over 3 MiB
        meta(1, bytes(3 << 20)) + X2,
    ]
    for i, data in enumerate(bad):
        rejected(write(f"broken-sequence-{i}.xmi", xmid(data)))


def damaged():
    fuzz(write("mutate.xmi", iff(b"CAT ", b"XMID" + xmid(X1) + xmid(X2))), 64)


def cases():
    return [(case.__name__, case) for case in
            (xmidi, directories, repeats, forever, seeking, bad_directories, bad_events, damaged)]
