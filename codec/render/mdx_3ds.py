# SPDX-License-Identifier: GPL-3.0-only
"""3DS cases for suite.py mdx. Use the DS/DSi test_mdx fixtures and audio checks."""
import struct
from unittest.mock import patch

import numpy as np
import test_mdx as ds
from common import check, decode, info


def sidecars():
    # 3DS uses the renderer's side-file callback, with no Slot-1/USB handoff.
    p = ds.note(1, 32) + ds.END
    fm = ds.INIT + ds.note(54, 32) + ds.END
    expected = decode(ds.save("alone.mdx", ds.score({0: fm})))[0]
    valid = ds.bank({1: ds.sample(512)})
    ds.save("outside.pdx", valid)
    ds.save("sub/.hidden.pdx", valid)
    ds.save("sub/nested/inside.pdx", valid)
    ds.save("sub/bank.PdX", valid)
    names = ("absent", "../outside", "..\\outside", "sd:/outside", "sub/../outside.pdx",
             "nested/inside", ".hidden", "*0.PdX", "bank ", "bank.")
    for i, name in enumerate(names):
        path = ds.save(f"sub/missing-{i}.mdx", ds.score({0: fm, 8: p}, bank=name))
        check(np.array_equal(expected, decode(path)[0]), f"FM-only fallback for {name}")
        ds.rejected(ds.save(f"sub/unsafe-{i}.mdx", ds.score({8: p}, bank=name, patches=b"")))
    path = ds.save("sub/valid.mdx", ds.score({8: p}, bank="bank.PdX", patches=b""))
    pcm, rate = ds.play(path, ds.ticks((32, 200)))
    ds.tone(pcm, rate, .03, .35, 0, 512)
    bad = ds.save("broken.mdx", ds.score({8: p}, bank="bad", patches=b""))
    for off, n in ((0, 0), (1, 128), (767, 1), (768, 0xffffffff), (0xffffff80, 0xff), (len(valid) - 1, 2)):
        damaged = bytearray(valid)
        struct.pack_into(">II", damaged, 8, off, n)
        ds.save("bad.pdx", damaged)
        ds.rejected(bad)
    ds.save("bad.pdx", valid[:700])
    ds.rejected(bad)


def budget():
    # Two references to a sample over half the 8 MiB log cap must fit once.
    data = ds.sample(512).ljust((4 << 20) + 1, b"\0")
    parts = {8: ds.note(1, 16) + ds.note(2, 16) + ds.END}
    ds.save("shared.pdx", ds.bank({1: data, 2: data}))
    path = ds.save("shared.mdx", ds.score(parts, bank="shared", patches=b""))
    pcm, rate = ds.play(path, ds.ticks((32, 200)))
    ds.tone(pcm, rate, .03, .18, 0, 512)
    ds.tone(pcm, rate, .26, .42, 0, 512)
    ds.save("distinct.pdx", ds.bank({1: data, 2: data[:-1] + b"\1"}))
    bad = ds.save("distinct.mdx", ds.score(parts, bank="distinct", patches=b""))
    ds.rejected(bad)
    ds.rejected(bad, "probe")
    # An unrelated entry can exceed the cap on its own.
    small = ds.save("small.mdx", ds.score({8: ds.note(1, 16) + ds.END}, bank="sparse", patches=b""))
    ds.save("sparse.pdx", ds.bank({1: ds.sample(512), 2: bytes(8 << 20)}))
    check(int(info(small)["frames"]) > 1000, "unreferenced PDX bytes counted against the 3DS log")


def malformed():
    # Force the nested instrument-write case above 8 MiB as well as the
    # smaller DS/DSi caps. No malformed-input check is removed.
    with patch.object(ds, "INIT", ds.INIT * 2):
        return ds.malformed()


def titles():
    # Other formats recognized by the same renderer also use these prefixes.
    parts = {0: ds.INIT + ds.note(54, 32) + ds.END}
    for i, name in enumerate(("S983", "YM6!", "RAD by REALiTY!!", "PSG\x1a", "T" * 4095)):
        path = ds.save(f"title-{i}.MdX", ds.score(parts, title=name))
        fields = info(path)
        check(fields["codec"] == "MDX" and fields["title"] == name[:95], f"MDX title {i}: {fields}")
    ds.rejected(ds.save("long-title.mdx", ds.score(parts, title="T" * 4096)))


def cases():
    replace = {
        ds.sidecars: ("PDX names, FM fallback and invalid rows", sidecars),
        ds.budget: ("PDX memory budget", budget),
        ds.malformed: ("bad input and expansion limits", malformed),
    }
    return [replace.get(call, (label, call)) for label, call in ds.cases()] + [("MDX title collisions", titles)]
