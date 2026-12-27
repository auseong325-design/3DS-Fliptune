# SPDX-License-Identifier: GPL-3.0-only
"""A budget for each opening on the ARM desk. Run with tools/count/openings.sh."""
from statistics import mean
import sys

# Page or item in the drawer, and a ceiling in thousands of ARM instructions per frame.
PAGES = {1: "lists", 2: "queue", 3: "search", 4: "drawer", 5: "settings"}
THINGS = {2: "phone", 3: "lying", 4: "keys", 14: "kaleido", 32: "notes", 37: "flip", 50: "book"}
# Keep room for small code-generation differences. Check the first few pictures
# separately when a later transition, stroke or LCD change is more expensive.
LIMIT = {
    "lists": 593, "queue": 485, "search": 705, "drawer": 915, "settings": 1110,
    "phone": 995, "lying": 1550, "keys": 617, "kaleido": 995,
    "notes": 540, "flip": 610, "book": 1480,
    "drawer-open": 370, "flip-open": 350, "phone-open": 815,
    "lists-open": 195, "settings-open": 800,
    "lists-rows": 370, "queue-open": 375, "settings-theme": 675, "drawer-back": 680,
    "book-column": 595, "phone-flight": 680, "lying-flight": 1040,
    "keys-flight": 425, "kaleido-flight": 770,
}


def frames(path):
    with open(path + ".steps", encoding="utf-8") as f:
        steps = [s.split("\t", 1)[0].split()[2:] for s in f if s.startswith("step 3 ")]
    places = {}
    opening = {"drawer": 6, "flip": 6, "phone": 4, "lists": 4, "settings": 4}
    # Count the next pictures even if the key has been released. The album rows
    # often arrive after the fade. In the reader the first A selects the toy,
    # and the next A, already on the shelf, raises the first sheet.
    orders = []
    confirm = False
    with open(path + ".frames", encoding="utf-8") as f:
        for line in f:
            if line.startswith("> ") and not line.startswith("> wait "):
                confirm = line.startswith("> press A ")
            elif line.startswith("frame "):
                orders.append((line.split()[1:], confirm))
    flights = ("phone", "lying", "keys", "kaleido")
    previous = None
    for step, (order, confirm) in zip(steps, orders, strict=True):
        number, instructions, misses = map(int, step)
        now, top, bottom, _, _, _, page, toy = map(int, order)
        if not top and not bottom:
            continue
        name = PAGES.get(page) if toy == 255 else THINGS.get(toy)
        if name != previous:
            start, came_from, previous = now, previous, name
        if not name:
            continue
        ms = (2.5 * instructions + 45 * misses) / 268100
        picture = (instructions, ms, number)
        group = places.setdefault(name, [])
        if len(group) < opening.get(name, 0):
            places.setdefault(name + "-open", []).append(picture)
        group.append(picture)

        age = now - start
        if name == "lists" and age < 500:
            places.setdefault("lists-rows", []).append(picture)
        elif name == "queue" and age < 300:
            places.setdefault("queue-open", []).append(picture)
        elif name == "settings" and confirm:
            places.setdefault("settings-theme", []).append(picture)
        elif name == "drawer" and came_from in flights and age < 350:
            places.setdefault("drawer-back", []).append(picture)
        elif name == "book" and confirm and 600 <= age < 1500:
            places.setdefault("book-column", []).append(picture)
        elif name in flights and age < 330:
            places.setdefault(name + "-flight", []).append(picture)
    return places


def check(path):
    places = frames(path)
    failed = False
    print("page         pictures   mean ms   peak ms   max insns  frame")
    for name, limit in LIMIT.items():
        pictures = places.get(name)
        if not pictures:
            print(f"{name}: missing")
            failed = True
            continue
        insns, _, frame = max(pictures)
        times = [row[1] for row in pictures]
        print(f"{name:13} {len(times):7} {mean(times):9.2f} {max(times):9.2f} {insns:11} {frame:6}")
        if insns > limit * 1000:
            print(f"{name}: exceeded {limit}k instructions")
            failed = True
    return int(failed)


if __name__ == "__main__":
    sys.exit(check(sys.argv[1]))
