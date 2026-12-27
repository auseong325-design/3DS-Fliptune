#!/usr/bin/env python3
# Makes the packed files of crates/pack/tests: python3 tools/packed.py   (Python 3.14, for its Zstandard)
import bz2, lzma, pathlib, random, struct, zlib
from compression import zstd

here = pathlib.Path(__file__).parent.parent / "crates/pack/tests"
here.mkdir(exist_ok=True)
r = random.Random(3)
words = ["".join(r.choices("etaoinshrdlucmf", k=r.randint(1, 9))) for _ in range(300)]
text = " ".join(r.choices(words, k=9000)).encode()
# words, noise that cannot be packed, a long run, slow waves, and the words again
wave = b"".join(struct.pack("<hh", int(9000 * ((i * i // 97) % 400 / 200 - 1)), i % 90) for i in range(9000))
mixed = text[:20000] + r.randbytes(9000) + b"\0" * 70000 + wave + r.randbytes(200) + text[:30000]


def put(name, data):
    (here / name).write_bytes(data)


for name, data in ("text", text), ("mixed", mixed):
    (here / f"{name}.crc").write_text(f"{zlib.crc32(data):#010x}\n", newline="\n")
put("text.lzma", lzma.compress(text, lzma.FORMAT_ALONE, filters=[{"id": lzma.FILTER_LZMA1, "dict_size": 1 << 16}]))
put("mixed.lzma2", lzma.compress(mixed, lzma.FORMAT_RAW, filters=[{"id": lzma.FILTER_LZMA2, "dict_size": 1 << 18, "lc": 2, "lp": 1, "pb": 1}]))
put("mixed.bz2", bz2.compress(mixed[:60000], 9) + bz2.compress(mixed[60000:], 1))
put("text.zst", zstd.compress(text, 19))
put("mixed.zst", zstd.compress(mixed, 9, options=None) + zstd.compress(b""))
put("fast.zst", zstd.compress(mixed[:50000], 1) + zstd.compress(mixed[50000:], -5))
