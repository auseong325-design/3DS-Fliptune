# SPDX-License-Identifier: MIT
"""SilverMix 7, drawn directly at native pitch. Run with the project's art Python."""
from panel import controls, pack
from shelf import cabinet
from meters import meter_parts


if __name__ == '__main__':
    group = pack.Group('silver')
    controls(group)
    cabinet(group)
    meter_parts(group)
    group.save()
