# SPDX-License-Identifier: GPL-3.0-only
# The same title ID was already installed as 1.3.7 (1079) on preview systems.
# The January release must update those installs. Only the CIA ticket and TMD use
# this mapping. All user-visible version strings come from the Cargo workspace.
import re
import sys


def fields(version):
    if not re.fullmatch(r"[0-9]+[.][0-9]+[.][0-9]+", version):
        raise ValueError("Invalid release version " + version)
    if version == "1.1.27":
        return 1, 4, 0
    major, minor, micro = map(int, version.split("."))
    if major > 63 or minor > 63 or micro > 15:
        raise ValueError("Release needs an explicit HOME title version " + version)
    return major, minor, micro


def number(version):
    major, minor, micro = fields(version)
    return (major << 10) | (minor << 4) | micro


if __name__ == "__main__":
    print(*fields(sys.argv[1]))
