# SPDX-License-Identifier: MIT
"""Extract only the Wuffs modules compiled for animated images."""
import re
import hashlib
from pathlib import Path

source = Path("../../inputs/wuffs")
if not source.is_dir():
    source = Path("../../../release-054/src/player/codecs/wuffs")
dest = Path(__file__).parent
data = (source / "wuffs-v0.4.inc").read_bytes().replace(b"\r\n", b"\n")
assert hashlib.sha256(data).hexdigest() == "5b2475dcc2488cace29dc9e62d94b509c2176b8a5e0529387c8c4d369784ad6b"
keep = "BASE GIF LZW PNG ADLER32 CRC32 DEFLATE ZLIB VP8 WEBP".split()
skip = 0
with (dest / "wuffs.inc").open("w", encoding="utf-8", newline="\n") as f:
    for line in data.decode().splitlines():
        if skip:
            if line.startswith("#if"):
                skip += 1
            if line.startswith("#endif"):
                skip -= 1
            continue
        m = re.match(r"^#if !defined\(WUFFS_CONFIG__MODULES\) \|\| defined\(WUFFS_CONFIG__MODULE__(\w+)\)", line)
        if m and m[1] not in keep:
            skip = 1
        else:
            # Limit VP8L to 16 groups. Guard every read and write as well as the parser.
            line = line.replace("f_huffman_nodes[256][6267]", "f_huffman_nodes[16][6267]")
            line = line.replace("v_p.ptr[2u] != 0u", "v_p.ptr[2u] != 0u || v_p.ptr[1u] >= 16u")
            if "self->private_data.f_huffman_nodes[" in line:
                index = line.split("f_huffman_nodes[")[1].split("]")[0]
                assert index in ("v_hg", "a_hg")
                print("    if (" + index + " >= 16u) return wuffs_base__make_status(wuffs_webp__error__unsupported_number_of_huffman_groups);", file=f)
            print(line.rstrip(), file=f)
assert not skip
(dest / "LICENSE-MIT").write_bytes((source / "LICENSE-MIT").read_bytes())
