# SPDX-License-Identifier: GPL-3.0-only
"""Collect the pinned Cargo metadata and sources used by this nightly, with no local config."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import tomllib


def crates(scratch):
    sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    registry = Path.home() / ".cargo/registry"
    origin = "index.crates.io-1949cf8c6b5b557f"
    index = registry / "index" / origin
    config = scratch / "config.json"
    config.write_text(json.dumps(dict(dl="https://static.crates.io/crates", api="https://crates.io")), encoding="ascii")
    files = {"inputs/registry/index/" + origin + "/config.json": config}
    # build-std resolves even target-specific packages (e.g. wasip1). Cargo needs their
    # index records, but downloads only the sources in the ARM dependency graph.
    for lock in (Path("Cargo.lock"), sysroot / "lib/rustlib/src/rust/library/Cargo.lock"):
        for pkg in tomllib.loads(lock.read_text())["package"]:
            if "checksum" not in pkg:
                continue
            name, version = pkg["name"], pkg["version"]
            entry = next((index / ".cache").rglob(name), None)
            if not entry:
                continue
            data = entry.read_bytes().split(b"\0")
            exact = data[data.index(version.encode()) + 1]
            record = json.loads(exact)
            if (record["name"], record["vers"], record["cksum"]) != (name, version, pkg["checksum"]):
                raise ValueError("registry record differs: " + name)
            # Retain the sparse cache format of the pinned nightly and only that version.
            path = scratch / name
            path.write_bytes(b'\x03\x02\0\0\0etag: "offline"\0' + version.encode() + b"\0" + exact + b"\0")
            files["inputs/" + entry.relative_to(registry.parent).as_posix()] = path
            archive = registry / "cache" / origin / f"{name}-{version}.crate"
            if archive.is_file():
                if sha256(archive.read_bytes()).hexdigest() != pkg["checksum"]:
                    raise ValueError("crate differs: " + name)
                files["inputs/" + archive.relative_to(registry.parent).as_posix()] = archive
    return files
