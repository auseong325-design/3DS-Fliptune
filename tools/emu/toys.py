"""Writes the tour that takes every toy out of the drawer, one after the other, and puts it back:
     python tools/emu/toys.py > <tour.txt>;  python tools/emu/emu.py run <tour.txt> --old --installed ...
     python tools/emu/toys.py pages    the same for the pages (photographs, books, films, the desk ...), with a song playing.
                                       Its card wants photographs in /DCIM, books in /Books and /Comics, films in /Videos.
     python tools/emu/toys.py themes   every theme by the settings, one after the other, each with the page that plays and the queue.
What lies in the drawer and where comes from the drawer itself (lying.rs, MADE and GROWING), so a new toy is on the tour by itself.
The way goes by the direction pad as `next` in crates/table/src/drawer.rs walks it."""
import collections, pathlib, re, sys

HERE = pathlib.Path(__file__).resolve().parents[2]
text = lambda p: (HERE / p).read_text(encoding='utf-8')
table = text('crates/table/src/lib.rs')
listed = lambda name: re.findall(r'\b[A-Z][A-Z0-9]*\b', re.search(rf'static {name}: &\[u8\] = &(?:\{{.*?)?\[(.*?)\]', table, re.S)[1])
made, growing = listed('MADE'), listed('GROWING')
things = {}
for of, name, x, y in re.findall(r'Thing \{ number: (page|toy)::(\w+), .*?at: \((\d+), (\d+)\)', text('crates/table/src/lying.rs')):
    if (name in made) if of == 'page' else (name not in growing):
        things[name] = (of, float(x), float(y))
WAYS = {'RIGHT': (1, 0), 'LEFT': (-1, 0), 'DOWN': (0, 1), 'UP': (0, -1)}


def beside(name, way):
    _, x, y = things[name]
    best = None
    for other, (_, ox, oy) in things.items():
        along = (ox - x) * way[0] + (oy - y) * way[1]
        aside = abs((ox - x) * way[1] - (oy - y) * way[0])
        if other != name and along > 6 and aside < along * 2.5 + 20:
            best = min(best or (9e9, ''), (along + 2 * aside, other))
    return best and best[1]


def way_to(start, end):
    seen, todo = {start: []}, collections.deque([start])
    while todo:
        at = todo.popleft()
        if at == end:
            return seen[at]
        for press, way in WAYS.items():
            to = beside(at, way)
            if to and to not in seen:
                seen[to] = seen[at] + [press]
                todo.append(to)
    return None


def home(say):
    """The first press chooses what lies nearest to the middle of the screen: from there to the left end, where the way is known."""
    say('press RIGHT\nwait 300ms')
    for _ in range(len(things)):
        say('press LEFT\nwait 150ms')
    ends = {n for n in things if not beside(n, WAYS['LEFT'])}
    while any(beside(n, WAYS['UP']) for n in ends):
        say('press UP\nwait 300ms')
        ends = {beside(n, WAYS['UP']) or n for n in ends}
    if len(ends) > 1:
        sys.exit(f'where one is at the left end is not known: {sorted(ends)}')
    return ends.pop()


def pages():
    say = print
    say('# written by tools/emu/toys.py pages: every page out of the drawer, used a little, and back, with a song playing\nwait 9s\n'
        'touch 96 14\nwait 1s\npress A\nexpect playing within 3s')
    # what a page has made lies in the drawer from then on, and the way of the buttons beside it is another one
    first = ('CHART', 'HEAP', 'SEARCH', 'BIN')
    for page in sorted((n for n, t in things.items() if t[0] == 'page'), key=lambda n: (n not in first, things[n][1])):
        # B leads out of a page step by step and at last out of the drawer: the tab brings it back, and one finds oneself anew
        say('touch 224 14\nwait 1200ms')
        way = way_to(home(say), page)
        if way is None:
            print('no way by the buttons to', page, file=sys.stderr)
            continue
        for press in way:
            say(f'press {press}\nwait 300ms')
        n = page.lower()
        say(f'shot {n}-0-chosen\npress A\nwait 400ms\nshot {n}-1-way\nwait 4s\nshot {n}-2-open\npress A\nwait 1500ms\nshot {n}-3-first\n'
            f'press RIGHT\nwait 400ms\npress A\nwait 2s\nshot {n}-4-second\ntouch 160 120 for 60ms\nwait 1200ms\nshot {n}-5-touched')
        for _ in range(5):
            say('press B\nwait 500ms')
        say(f'shot {n}-6-left')
    say('expect gaps 0\nlook\nclose')


def themes():
    say = print
    ids = re.findall(r'Entry \{ id: "(\w+)"', text('crates/view/src/themes/mod.rs'))
    say('# written by tools/emu/toys.py themes: every theme chosen in the settings, with a song playing\nwait 9s\n'
        'touch 96 14\nwait 1s\npress A\nexpect playing within 3s\ntouch 32 14\nwait 1s\ntouch 40 217\nwait 1s\nshot 00-first-play')
    # The whole list is repeated, or it is at its end before the ninth theme. The chooser opens at the theme that is worn, three
    # in a row: one step to the right is the next one, over the end of the row and of the page.
    for n, name in enumerate(['second', 'third', *ids], 1):
        say(f'touch 288 14\nwait 900ms\ntouch 260 74\nwait 900ms\npress RIGHT\nwait 300ms\npress A\nwait 2500ms\npress B\nwait 700ms\n'
            f'touch 32 14\nwait 1800ms\nshot {n:02}-{name}-play\ntouch 160 14\nwait 1s\nshot {n:02}-{name}-queue\nexpect gaps 0')
    say('look\nclose')


def main():
    if sys.argv[1:] in (['pages'], ['themes']):
        return globals()[sys.argv[1]]()
    say = print
    say('# written by tools/emu/toys.py: every toy out of the drawer, played with, and back, with a song playing\nwait 9s\n'
        'touch 96 14\nwait 1s\npress A\nexpect playing within 3s\ntouch 224 14\nwait 1500ms\nshot drawer')
    at = home(say)
    toys = [n for n, t in sorted(things.items(), key=lambda t: t[1][1]) if t[0] == 'toy']
    for toy in toys:
        way = way_to(at, toy)
        if way is None:
            print('no way by the buttons to', toy, 'from', at, file=sys.stderr)
            continue
        for press in way:
            say(f'press {press}\nwait 300ms')
        # back by the bar: B is the toy's own first (it takes the eye from the viewer, the disk out of the drive)
        n = toy.lower()
        # A stops the song of the cassette, and it is to go on for the others
        act = 'X' if toy == 'CASSETTE' else 'A'
        say(f'press A\nwait 400ms\nshot {n}-1-way\nwait 2s\nshot {n}-2-lies\n'
            f'touch 160 120 for 60ms\nwait 300ms\npress {act}\nwait 600ms\nshot {n}-3-played\npad 0.7 0.3 for 500ms\nwait 900ms\nshot {n}-4-later\n'
            f'touch 30 229 for 60ms\nwait 1800ms\nshot {n}-5-back')
        at = toy
    say('expect gaps 0\nlook\nclose')


main()
