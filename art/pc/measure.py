# SPDX-License-Identifier: GPL-3.0-only
"""The six consoles in millimetres, as they lie open, out of the measures of the models made for the films: art/pc/consoles.json.

    python art/pc/measure.py <folder with ctr, spr, ftr, n3ds, red, jan>     only after a measure has changed
    python art/pc/measure.py                                                 looks whether anything lies over anything else

The films measure a closed console: x from the left, y from the front to the hinge. A lid that opens turns about the axis of its
hinge, so what is `y` from the front there lies `2 axis - y` from it here. In the file y runs down, as on the screen."""
import json
import sys
from pathlib import Path
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
# in the order of `CFGU_GetSystemModel`, which is that of `Status::model`
MODELS = dict(ctr='3DS', spr='3DS XL', n3ds='New 3DS', ftr='2DS', red='New 3DS XL', jan='New 2DS XL')
FILE = HERE / 'consoles.json'
# where the lids begin and end (LID_Y, LID_D), and corners as circles, at the free edges and at the hinge (RF, LID_R; CORNER; CORN)
LIDS = dict(ctr=(-.3, 64.45), spr=(0, 81.2), n3ds=(0, 69.4), red=(0, 80.45), jan=(0, 80.9))
CORNERS = dict(ctr=(5.9, 5.9), spr=(15.5, 4.1), n3ds=(9.8, 3.), red=(16.3, 3.), jan=(11.3, 11.3))


def read(folder, name):
    d = {}
    exec((Path(folder) / name / 'dims.py').read_text(encoding='utf-8'), d)
    return SimpleNamespace(**d)


def console(name, d):
    """`up`: what is measured on the lid, `low`: on the lower half"""
    slab = name == 'ftr'
    far = d.Y1 if slab else 2 * d.AX_Y - min(0, LIDS[name][0])
    low = lambda y: far - y
    up = low if slab else lambda y: far - 2 * d.AX_Y + y
    rect = lambda f, r: [r[0], min(f(r[1]), f(r[3])), r[2], max(f(r[1]), f(r[3]))]
    c = dict(name=MODELS[name])
    # outlines: corners at the upper left, upper right, lower right and lower left
    if slab:
        c['shells'] = [[d.X0, 0, d.X1, d.Y1, d.RT, d.RT, d.RB, d.RB]]
    else:
        front, back = CORNERS[name]
        x = d.LOW_X if name == 'ctr' else 0
        c['shells'] = [[x, low(d.D), d.W - x, far, back, back, front, front],
                       [0, 0, d.W, up(LIDS[name][1]), front, front, back, back]]
        r = getattr(d, 'BAR_R', 5.)
        bar, ends = (d.BARX, d.CAPX) if name == 'jan' else (d.CAPX, (x, d.W - x))
        c['hinge'] = dict(y=[low(d.AX_Y + r), low(d.AX_Y - r)], bar=list(bar), ends=list(ends))
    # the dark pane of the lid, the picture in it, the frame around the lower one
    c['pane'] = rect(up, dict(ctr=lambda: d.SHEET, spr=lambda: d.PANEL, ftr=lambda: d.PLATE, jan=lambda: d.GLASS_U).get(name, lambda: d.BEZ_U)())
    c['pane_r'] = dict(ctr=4.2, spr=4., ftr=2., jan=9.).get(name, 2.)
    c['top'] = rect(up, d.LCD_U)
    c['frame'] = rect(low, dict(ftr=lambda: d.RIM, jan=lambda: d.STEP).get(name, lambda: d.FRAME)())
    c['frame_r'] = dict(ctr=1.7, spr=2.4, n3ds=2.5, ftr=1.5, red=2.2, jan=4.68)[name]
    c['window'], c['bottom'] = rect(low, d.WIN_L if name != 'spr' else d.OPEN), rect(low, d.LCD_L)
    # keys: middle and radius; bars: rectangles
    c['pad'] = [d.PAD[0], low(d.PAD[1]), d.PAD_R, d.WELL_R[1] if name == 'ftr' else d.PAD_WELL / 1.12 if name != 'ctr' else 9.6]
    c['cross'] = [d.DPAD[0], low(d.DPAD[1]), d.DPAD_L, d.DPAD_W]
    c['keys'] = {k: [x, low(y), d.BTN_R] for k, (x, y) in d.ABXY.items()}
    small = {}
    if hasattr(d, 'START'):
        small |= dict(START=[*d.START, d.SS_R], SELECT=[*d.SELECT, d.SS_R])
    if hasattr(d, 'CST'):
        small['STICK'] = [*d.CST, d.CST_R]
    if name == 'jan':
        small['HOME'] = [*d.HOME, d.HOME_R]
    if name == 'spr':
        small['POWER'] = [*d.PWR, d.PWR_R]
    if name == 'ctr':
        small['POWER'] = [*d.PWR[:2], d.PWR[2] / 1.4]
    if name == 'ftr':
        small['POWER'] = [*d.POWER, d.POWER_R]
    c['small'] = {k: [x, low(y), r] for k, (x, y, r) in small.items()}
    if name == 'ctr':
        bars = [[a, d.KEYS_Y[0], b, d.KEYS_Y[1]] for a, b in d.KEYS]
    elif name == 'spr':
        x0, x1, y = d.STRIP
        bars = [[a, 3.2, b, y] for a, b in zip((x0, *d.STRIP_D), (*d.STRIP_D, x1))]
    elif name == 'jan':
        bars = []
    else:
        x, y, w, h = d.HOME
        bars = [[x - w / 2, y - h / 2, x + w / 2, y + h / 2]]
    c['bars'] = [rect(low, b) for b in bars]
    # holes of the speakers around the middle of each group
    if name == 'ftr':
        c['speakers'], c['holes'] = [[d.SPK[4][0], up(d.SPK[4][1])]], dict(kind='field', pitch=d.SPK[1][0] - d.SPK[0][0], r=d.SPK_R)
    elif hasattr(d, 'SPK'):
        c['speakers'] = [[x, up(y)] for x, y in d.SPK]
        c['holes'] = dict(kind='ring' if name == 'spr' else 'cross', pitch=d.SPK_D, r=d.SPK_R)
    else:
        c['speakers'], c['holes'] = [], dict(kind='cross', pitch=4., r=.8)
    if name == 'jan':
        c['camera'] = [d.CAM_X, low(d.CAM_Y), d.CAMI[0]]
    else:
        x, y, r = (*(d.ICAM if name == 'ftr' else d.INCAM), 2.2)[:3]
        c['camera'] = [x, up(y), r]
    lamp = dict(n3ds=lambda: d.INLED, red=lambda: d.INLED, jan=lambda: d.LED_IN).get(name)
    c['lamp'] = [lamp()[0], (low if name == 'jan' else up)(lamp()[1])] if lamp else None
    c['feet'] = [[x, up(y), r] for (x, y), r in dict(
        spr=lambda: [(p, d.LPAD_R + .6) for p in d.LPADS], n3ds=lambda: [(p, d.FOOT_R) for p in d.LFEET],
        red=lambda: [(p, d.FOOT_R) for p in d.LFEET]).get(name, lambda: [])()]
    # the depth slider in the edge of the lid; on the 2DS the switch that puts it to sleep
    if name == 'ftr':
        x0, x1, y = d.SLOT
        c['slide'], c['knob'] = [x0, low(y) - 1.1, x1, low(y) + 1.1], [d.KNOB[0], low(y) - 1.6, d.KNOB[1], low(y) + 1.6]
    elif name != 'jan':
        a, b = dict(ctr=d.KNOB[1:], spr=(d.KNOB[0], sum(d.KNOB))).get(name, d.KNOB)
        c['slide'], c['knob'] = [d.W - 2.4, up(d.SLD[0]), d.W + .2, up(d.SLD[1])], [d.W - 2., up(a), d.W + .5, up(b)]
    else:
        c['slide'] = c['knob'] = None
    return c


def check(c):
    """What lies over something else or over an edge, in words. The measures say themselves what lies in what."""
    faults, gap = [], .35

    def inside(a, b, by, what):
        if a[0] < b[0] + by or a[1] < b[1] + by or a[2] > b[2] - by or a[3] > b[3] - by:
            faults.append(what)
    round_ = lambda k: (k[0] - k[2], k[1] - k[2], k[0] + k[2], k[1] + k[2])
    low, lid = c['shells'][0], c['shells'][-1]
    p, x = c['pad'], c['cross']
    discs = {**c['keys'], **c['small'], 'pad': [*p[:2], p[3]]}
    cross = {'cross up': [x[0] - x[3] / 2, x[1] - x[2] / 2, x[0] + x[3] / 2, x[1] + x[2] / 2],
             'cross': [x[0] - x[2] / 2, x[1] - x[3] / 2, x[0] + x[2] / 2, x[1] + x[3] / 2]}
    hole = c['holes']['pitch'] + c['holes']['r']
    holes = {f'speaker {i}': [*s, hole * (1.42 if c['holes']['kind'] == 'field' else 1)] for i, s in enumerate(c['speakers'])}
    camera = {'camera': c['camera']} if c['name'] != 'New 2DS XL' else {}
    feet = {f'foot {i}': f for i, f in enumerate(c['feet'])}
    slab = len(c['shells']) == 1
    parts = [(discs, {**cross, 'frame': c['frame']}, low), ({**holes, **camera, **feet}, {'pane': c['pane']}, lid)]
    if slab:
        parts = [({**discs, **holes, **camera}, {**cross, 'frame': c['frame'], 'pane': c['pane']}, low)]
    for round1, flat, shell in parts:
        names = list(round1)
        for i, a in enumerate(names):
            k = round1[a]
            inside(round_(k), shell, .5, f'{a} over the edge')
            for b in names[i + 1:]:
                if ((k[0] - round1[b][0]) ** 2 + (k[1] - round1[b][1]) ** 2) ** .5 < k[2] + round1[b][2] + gap:
                    faults.append(f'{a} over {b}')
            for b, r in flat.items():
                dx, dy = max(r[0] - k[0], 0, k[0] - r[2]), max(r[1] - k[1], 0, k[1] - r[3])
                if b == 'pane' and c['name'] == '3DS':              # one pane covers the whole lid, holes and camera are in it
                    inside(round_(k), r, .5, f'{a} over the pane')
                elif (dx * dx + dy * dy) ** .5 < k[2] + gap:
                    faults.append(f'{a} over {b}')
    for name in cross:
        inside(cross[name], low, 2, f'{name} over the edge')
        if cross[name][2] > c['frame'][0]:
            faults.append(f'{name} over frame')
    inside(c['top'], c['pane'], .8, 'the upper picture over its pane')
    inside(c['bottom'], c['window'], .2, 'the lower picture over its window')
    inside(c['window'], c['frame'], .4, 'the lower window over its frame')
    inside([*c['pane'][:3], c['pane'][3] - 2], lid, 1, 'the pane over the lid')        # on some it ends under the hinge
    for a, b in zip(c['bars'], c['bars'][1:]):
        if a[2] > b[0]:
            faults.append('a bar over the next')
    for a in c['bars']:
        if a[1] < c['window'][3] + .3 or a[3] > low[3]:
            faults.append('a bar over the window or the edge')
    two = c['speakers']
    if len(two) == 2 and (abs(two[0][0] + two[1][0] - low[0] - low[2]) > .2 or two[0][1] != two[1][1]):
        faults.append('the speakers are not even')
    return faults


def consoles():
    """All six, looked through"""
    all_ = json.loads(FILE.read_text(encoding='utf-8'))
    bad = [f"{c['name']}: {f}" for c in all_ for f in check(c)]
    if bad:
        sys.exit('\n'.join(bad))
    return all_


if __name__ == '__main__':
    if len(sys.argv) > 1:
        made = [json.loads(json.dumps(console(n, read(sys.argv[1], n))), parse_float=lambda v: round(float(v), 2)) for n in MODELS]
        lines = [',\n'.join(f'  {json.dumps(k)}: {json.dumps(v)}' for k, v in c.items()) for c in made]
        FILE.write_text('[' + ', '.join('{\n' + v + '\n}' for v in lines) + ']\n', encoding='utf-8', newline='\n')
    print(', '.join(c['name'] for c in consoles()), 'are in order')
