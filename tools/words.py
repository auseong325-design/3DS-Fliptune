#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The words of the screens (lang/README.md). Needs nothing but Python.

    python tools/words.py list           collects them from the source into lang/words.tsv
    python tools/words.py check [de …]   looks through the translations; without names through all that are there
    python tools/words.py new [de …]     lang/de.tsv with every word that is still to be translated, the others as they are, without
                                         the lines of words that are gone; without names all that are there
    python tools/words.py ask OUT [de …] a short sheet, numbered, with what one of these languages still lacks; without names every word
    python tools/words.py take OUT de T  puts the lines of T (number, tab, translation; # term: …) into lang/de.tsv
    python tools/words.py fits [de …]    how much wider they are than Korean and English, the worst first
    python tools/words.py settle         resolves concurrent changes to translation tables during a rebase
    python tools/words.py pack OUT       the files of the languages that are complete, for the app (the build calls it)
    python tools/words.py xx OUT         the languages whose words are the longest of all, for the test of the room: body/xx.ftw,
                                         small/xx.ftw, pen/xx.ftw, each the longest in these letters
    python tools/words.py cut FOUND      what tools/fits.sh has found, without what tools/fits.tsv knows; more than that is an error

In the source a word is a pair of string literals, Korean and English:
    tr("노래", "Song")    trf("{0}에서", "from {0}", …)    trn("{0}곡", "{0} song|{0} songs", n)    Pair("노래", "Song")
and the pairs of `said! { … }` in crates/view/src/words.rs. A pair with two equal halves is a sign, not a word. In `said!` a third
literal tells two words apart whose Korean and English are the same: ("5월", "May", "short").
Notes for translators: `// tr: …` at the end of the line or on the lines above it, in `said!` also the comment of the field. On a
line with several words it names its own by the English: `// tr(Left): …`, or `// tr(*): …` for all of them.
"""
import os, re, struct, subprocess, sys, unicodedata, zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LANG = os.path.join(ROOT, "lang")
HANGUL = re.compile("[\u1100-\u11ff\u3130-\u318f\uac00-\ud7a3]")
# Where a word is seen: all a translator knows beside its note
PLACES = [
    ("crates/view/src/words.rs", "player"),
    ("crates/view/src/sheets.rs", "settings"),
    ("crates/view/src/scene/saver", "screen saver"),
    ("crates/view/src/toy", "toy"),
    ("crates/view/src", "player"),
    ("crates/table/src/pc", "PC link page: small displays and keys, very narrow"),
    ("crates/table/src/mix", "mixtape page"),
    ("crates/table/src/reader", "book page"),
    ("crates/table/src/film", "film page"),
    ("crates/table/src/voice", "voice recorder page"),
    ("crates/table/src/qr", "QR code page"),
    ("crates/table/src/photos", "photo page"),
    ("crates/table/src/booth", "photo booth page"),
    ("crates/table/src/paint", "drawing page"),
    ("crates/table/src/flip", "flipbook page"),
    ("crates/table/src/chart", "page with the songs of the month"),
    ("crates/table/src/top/calculator", "calculator"),
    ("crates/table/src/top/calendar", "calendar page"),
    ("crates/table/src/top/date", "calendar"),
    ("crates/table/src/top/clock", "alarm clock"),
    ("crates/table/src/top/slips", "to-do list"),
    ("crates/table/src/top/timer", "timer"),
    ("crates/table/src/top/watch", "stopwatch"),
    ("crates/table/src/search", "page that finds notes"),
    ("crates/table/src/heap", "page with the old notes"),
    ("crates/table/src/bin", "tin for things thrown away"),
    ("crates/table/src", "drawer"),
    ("crates/toys", "toy"),
    ("app", "console"),
]
# The one line that the HOME menu shows below the name (app/smdh.py)
ABOUT = ("SD 카드의 음악을 모아 듣는 플레이어", "Plays the music on your SD card")


def key(ko, en, sense=""):
    """As ft_text::words::key_in: FNV-1a over both with 0x1F between them, and over what tells two such pairs apart"""
    h = 0x811C9DC5
    for b in "\x1f".join([ko, en] + [sense] * bool(sense)).encode():
        h = (h ^ b) * 0x01000193 & 0xFFFFFFFF
    return h


TOKEN = re.compile(
    r"""(?P<note>//[^\n]*)|(?P<block>/\*.*?\*/)|(?P<raw>b?r(?P<h>\#*)".*?"(?P=h))|(?P<str>[bc]?"(?:[^"\\]|\\.)*")"""
    r"""|(?P<char>b?'(?:[^'\\\n]|\\[^\n])[^'\n]{0,8}?'(?!\w))|(?P<name>[A-Za-z_]\w*!?)|(?P<line>\n)|(?P<sign>[^\s\w])""",
    re.S,
)
ESCAPES = {"n": "\n", "t": "\t", "r": "\r", "0": "\0", "\\": "\\", '"': '"', "'": "'"}


def text(literal):
    """What a Rust string literal says"""
    out, s, i = [], literal[1:-1], 0
    while i < len(s):
        if s[i] != "\\":
            out.append(s[i])
            i += 1
        elif s[i + 1] == "u":
            end = s.index("}", i)
            out.append(chr(int(s[i + 3 : end].replace("_", ""), 16)))
            i = end + 1
        elif s[i + 1] == "\n":
            i += 2
            while i < len(s) and s[i].isspace():
                i += 1
        else:
            out.append(ESCAPES[s[i + 1]])
            i += 2
    return "".join(out)


class Source:
    """The tokens of a file without comments and tests, and what a translator is told about each line"""

    def __init__(self, path):
        self.path = path
        with open(os.path.join(ROOT, path), encoding="utf-8") as source:
            s = source.read()
        s = re.split(r"\n#\[cfg\(test\)\]\nmod \w+ \{", s)[0]
        self.tokens, self.told, self.docs, self.full, line = [], {}, {}, set(), 1
        for m in TOKEN.finditer(s):
            kind, t = m.lastgroup, m[0]
            if kind == "h":
                kind = "raw"
            if kind == "note":
                if n := re.match(r"// tr(?:\(([^)]*)\))?: (.*)", t):
                    self.told[line] = (n[2].strip(), line in self.full, n[1])
                elif n := re.match(r"///? ?(.*)", t):
                    self.docs[line] = (n[1].strip(), t.startswith("///"))
            elif kind not in ("line", "block"):
                self.tokens.append((kind, t, line))
                self.full.add(line)
            line += t.count("\n")

    def note(self, line, en, alone=True):
        """`// tr:` at the end of the line, or on the lines above it, for the word `en`. Where a line has several words
        (`alone` is false) the note names its own: `// tr(Left): …`, or `// tr(*): …` for all of them."""
        if line in self.told and self.told[line][1]:
            notes = [self.told[line]]
        else:
            notes = []
            while (line := line - 1) in self.told and not self.told[line][1]:
                notes.insert(0, self.told[line])
        if not alone and any(n[2] is None for n in notes):
            self.wrong.append(f"{self.path}:{line}: which word is the note about? // tr({en}): … or // tr(*): …")
        return " ".join(n[0] for n in notes if n[2] in (None, "*", en))

    def doc(self, line):
        """The `///` above a field"""
        above = []
        while (line := line - 1) in self.docs and self.docs[line][1]:
            above.insert(0, self.docs[line][0])
        return " ".join(above).replace("`", "")


WAYS = {"tr": "word", "Pair": "word", "trf": "values", "trf_short": "values", "trn": "count", "trn_short": "count"}


def pairs(path, wrong):
    """Every pair of a file: Korean, English, way, line, note, sense"""
    src = Source(path)
    src.wrong = wrong
    t = src.tokens
    words = {}  # how many different ones stand on a line
    for a, b, c in zip(t, t[1:], t[2:]):
        if a[0] == c[0] == "str" and b[1] == "," and a[1] != c[1] and HANGUL.search(a[1]) and not HANGUL.search(c[1]):
            words.setdefault(a[2], set()).add(a[1])
    alone = lambda line: len(words.get(line, ())) < 2
    inside = None  # depth of brackets in said! { … }
    field = (0, "")
    for i, (kind, s, line) in enumerate(t):
        if s == "said!" and t[i + 1][1] == "{":
            inside = 0
        if inside is not None:
            inside += (s in "([{") - (s in ")]}")
            if s == "}" and inside == 0:
                inside = None
                continue
            if inside == 1 and kind == "name" and t[i + 1][1] == ":":
                field = (line, src.doc(line))
            if s == "(" and t[i + 1][0] == "str" and t[i + 2][1] == "," and t[i + 3][0] == "str":
                own = src.note(t[i + 1][2], text(t[i + 3][1]), alone(t[i + 1][2]))
                sense = text(t[i + 5][1]) if t[i + 4][1] == "," and t[i + 5][0] == "str" else ""
                yield text(t[i + 1][1]), text(t[i + 3][1]), "word", line, " · ".join(n for n in (field[1], own) if n), sense
            continue
        if kind != "name" or s not in WAYS or t[i + 1][1] != "(" or (i and t[i - 1][1] in ("fn", "struct", "macro_rules!")):
            continue
        a, comma, b = t[i + 2 : i + 5]
        if a[0] == "str" and comma[1] == "," and b[0] == "str" and t[i + 5][1] in (",", ")"):
            note = src.note(line, text(b[1]), alone(a[2])) or (src.note(a[2], text(b[1]), alone(a[2])) if a[2] != line else "")
            yield text(a[1]), text(b[1]), WAYS[s], line, note, ""
        elif not (a[0] == comma[0] == b[0] or a[0] == b[0] == "name" and handed(t[:i], a[1], b[1])):
            wrong.append(f"{path}:{line}: {s}(…) wants two string literals, Korean and English")


def handed(before, ko, en):
    """`let tr = |ko, en| w.tr(ko, en)` and `fn tr(&self, ko: …, en: …)` hand on what others give them; those are looked at"""
    near = [s for _, s, _ in before[-60:]]
    return any(near[i : i + 3] == [ko, ",", en] or near[i : i + 2] == [ko, ":"] for i in range(len(near)))


def sources():
    for top in ("crates", "app/src"):
        for d, folders, files in os.walk(os.path.join(ROOT, top)):
            folders[:] = sorted(f for f in folders if f not in ("tests", "examples", "target"))
            for f in sorted(files):
                p = os.path.relpath(os.path.join(d, f), ROOT).replace(os.sep, "/")
                if f.endswith(".rs") and f not in ("tests.rs", "regression.rs") and p != "crates/text/src/words.rs":
                    yield p


class Word:
    def __init__(self, ko, en, way):
        self.ko, self.en, self.way, self.where, self.notes, self.places = ko, en, way, [], [], []


def collect(wrong):
    """All words of the source by their key, in the order of the places above and then of the source"""
    found, order = {}, []
    for p in sources():
        for ko, en, way, line, note, sense in pairs(p, wrong):
            order.append((next((i for i, q in enumerate(PLACES) if p.startswith(q[0])), len(PLACES)), p, line, ko, en, way, note, sense))
    order.append((len(PLACES) - 1, "app/smdh.py", 0, *ABOUT, "word", "what the program is, below its name in the HOME menu of the console", ""))
    for rank, p, line, ko, en, way, note, sense in sorted(order, key=lambda o: o[:3]):
        at = f"{p}:{line}"
        # the name of a button is the same everywhere, but a unit has its own letters and a date its own order
        if ko == en and not re.search(r"\d", ko):
            continue
        if ko != en and not (HANGUL.search(ko) or re.fullmatch(r"(D[-+](Day)?)?[^\w]*(\{\d\}[^\w]*)*", ko)) or HANGUL.search(en):
            wrong.append(f"{at}: ({ko!r}, {en!r}) is not Korean and English")
        if sorted(places(ko)) != sorted(places(en.split("|")[0])):
            wrong.append(f"{at}: the places of {ko!r} and {en!r} differ")
        k = key(ko, en, sense)
        w = found.setdefault(k, Word(ko, en, way))
        if (w.ko, w.en) != (ko, en):
            wrong.append(f"{at}: ({ko!r}, {en!r}) has the key of ({w.ko!r}, {w.en!r}): change a letter")
        if w.way != way:
            wrong.append(f"{at}: {en!r} is used with and without a number")
        if way == "count" and (len(en.split("|")) != 2 or "|" in ko):
            wrong.append(f"{at}: {en!r} wants the two forms of English and one of Korean")
        if way != "word" and not note and not any(w.notes):
            wrong.append(f"{at}: {en!r} has places for values: say with `// tr:` what they are")
        w.where.append(p.replace("crates/", "").replace("/src/", "/").removesuffix(".rs"))
        place = PLACES[rank][1] if rank < len(PLACES) else ""
        if note and note not in [n for _, n in w.notes]:
            w.notes.append((place, note))
        w.places += [place] if place not in w.places else []
    return found


def places(s):
    return re.findall(r"\{\d\}", s)


def tongues():
    """Code, plural and signs of the languages, from crates/text/src/tongue.rs"""
    with open(os.path.join(ROOT, "crates/text/src/tongue.rs"), encoding="utf-8") as source:
        s = source.read()
    forms, body = {}, s[s.index("fn forms") : s.index("/// The form for")]
    for names, n in re.findall(r"((?:Plural::\w+(?: \| )?)+) => (\d)", body):
        forms.update({p: int(n) for p in re.findall(r"::(\w+)", names)})
    rows = re.findall(r'^    t\("([\w-]+)", "([^"]+)", "([^"]+)", (\w+), P::(\w+), (\w+)\)', s, re.M)
    return {code: dict(name=name, english=en, script=sc, forms=forms[pl], plural=pl) for code, name, en, sc, pl, _ in rows}


def rows(path, heads=1):
    """Lines of a table, without the first and without remarks (# term: …)"""
    with open(path, encoding="utf-8") as f:
        for n, line in enumerate(f, 1):
            if n > heads and line.strip() and not line.startswith("#"):
                yield n, line.rstrip("\n").split("\t")


def tell(wrong, what):
    if wrong:
        print("\n".join(wrong), file=sys.stderr)
        sys.exit(f"{what}: {len(wrong)} wrong")


def do_list():
    wrong = []
    found = collect(wrong)
    tell(wrong, "words in the source")
    os.makedirs(LANG, exist_ok=True)
    with open(os.path.join(LANG, "words.tsv"), "w", encoding="utf-8", newline="\n") as f:
        f.write("key\tKorean\tEnglish\tkind\tseen in\tnote\twhere\n")
        for k, w in found.items():
            note = " / ".join(f"{place}: {n}" if len(w.notes) > 1 else n for place, n in w.notes)
            f.write("\t".join([f"{k:08x}", w.ko, w.en, w.way, "; ".join(w.places), note, " ".join(sorted(set(w.where))[:4])]) + "\n")
    print(f"{len(found)} words, {sum(len(w.en.split('|')[0].split()) for w in found.values())} English words of text")


# Signs that a language writes in its own way: opening and closing quotation marks
QUOTES = {
    "de": "„“", "cs": "„“", "sk": "„“", "sl": "„“", "hr": "„“", "bg": "„“", "is": "„“", "mk": "„“", "sr": "„“", "et": "„“", "lt": "„“",
    "pl": "„”", "hu": "„”", "ro": "„”", "nl": "“”", "sv": "””", "fi": "””", "fr": "«»", "ru": "«»", "uk": "«»", "be": "«»", "el": "«»",
    "nb": "«»", "it": "«»", "es": "«»", "ja": "「」", "zh-Hant": "「」", "da": "»«",
}  # fmt: skip


# The forms that stand for one number only, 1 or 2 or none: they may leave it out ("one day", "two days" in a word of its own).
ALONE = {
    "One": (0,), "Polish": (0,), "Czech": (0,), "Romanian": (0,), "Hebrew": (0, 1), "Arabic": (0, 1, 2), "Irish": (0, 1), "Welsh": (0, 1, 2, 3, 4),
}  # fmt: skip


# One line of the search page has all seven (`KINDS` and `WIDE` in crates/table/src/search.rs), so they count together,
# with room for a pencil ring between them (`GAP`).
KINDS = [("메모", "Note"), ("쪽지", "Sticky"), ("그림", "Draw"), ("일기", "Diary"), ("플립북", "Flip"), ("음성", "Voice"), ("사진", "Photo")]
KINDS_ROOM = 301 - 7 * 6


def check(code, found, about):
    """Everything that is wrong with one translation, and how many words it has"""
    wrong, seen, path = [], {}, os.path.join(LANG, code + ".tsv")
    say = lambda n, s: wrong.append(f"lang/{code}.tsv:{n}: {s}")
    forms = about["forms"]
    for n, r in rows(path):
        if len(r) != 3:
            say(n, f"{len(r)} columns, not key, English, translation")
            continue
        k, en, t = r
        w = found.get(int(k, 16) if re.fullmatch(r"[0-9a-f]{8}", k) else -1)
        if w is None:
            say(n, f"stale: {k} ({en}) is no longer a word of the source")
            continue
        if k in seen:
            say(n, f"{k} ({en}) stands here twice")
        seen[k] = t
        if en != w.en:
            say(n, f"stale: the English is now {w.en!r}")
        if not t:
            continue
        if t != t.strip() or "  " in t.replace("  ", " ", w.en.count("  ")):
            say(n, f"{t!r} has blanks too many")
        parts = t.split("|") if w.way == "count" else [t]
        if w.way == "count" and len(parts) != forms:
            say(n, f"{t!r} has {len(parts)} forms, {about['english']} wants {forms} ({about['plural']} in tongue.rs)")
        for p in parts:
            if sorted(places(p)) != sorted(places(w.en.split("|")[0])) and not (w.way == "count" and not places(p)):
                say(n, f"{p!r}: the places are not those of {w.en!r}")
        silent = [i for i, p in enumerate(parts) if w.way == "count" and "{0}" not in p and i not in ALONE.get(about["plural"], ())]
        if silent and len(parts) == forms:
            say(n, f"{t!r}: form {silent[0] + 1} stands for more than one number and has to say it: {{0}}")
        if re.search(r"\{(?!\d\})", t):
            say(n, f"{t!r}: a bracket that is no place")
        if "..." in t:
            say(n, f"{t!r}: write … as one sign")
        if '"' in t or (code in QUOTES and re.search("[«»„“”「」]", t) and not set(re.findall("[«»„“”「」]", t)) <= set(QUOTES[code])):
            say(n, f"{t!r}: quotation marks are {QUOTES.get(code, '“”')} here")
        if HANGUL.search(t) and code != "ko":
            say(n, f"{t!r} has Korean letters")
        for c in set(re.findall(r"[↑←→↓©·%]", w.en.split("|")[0])):
            if c not in t:
                say(n, f"{t!r} has lost {c}")
        wrong += letters(code, n, t)
    kinds = {k: wide(seen.get(k) or w[1], "small") for w in KINDS for k in [f"{key(*w):08x}"]}
    if sum(kinds.values()) > KINDS_ROOM:
        # said of the longest: without it the program can go on
        n = next((n for n, r in rows(path) if r[0] == max(kinds, key=kinds.get)), 1)
        say(n, f"the kinds of the search page, Note to Photo, are {sum(kinds.values()) - KINDS_ROOM} points too long together")
    for n, r in rows(path):
        if r[0] in kinds and len(r) == 3 and r[2] and any(seen.get(k) == r[2] for k in list(kinds)[: list(kinds).index(r[0])]):
            say(n, f"{r[2]!r}: another kind of the search page has the same name")
    return wrong, {k: seen[f"{k:08x}"] for k in found if seen.get(f"{k:08x}")}


def one(code, ko, en):
    """One word in one language, English where it is missing"""
    path = os.path.join(LANG, code + ".tsv")
    if code == "ko":
        return ko
    said = {r[0]: r[2] for _, r in rows(path) if len(r) == 3} if os.path.exists(path) else {}
    return said.get(f"{key(ko, en):08x}") or en


def there():
    """The languages somebody has begun"""
    return sorted(f[:-4] for f in os.listdir(LANG) if f.endswith(".tsv") and f != "words.tsv")


class Letters:
    """The characters in a font file, first or second, and how wide they are; its parts stand at the head of crates/draw/src/text.rs"""

    def __init__(self, name):
        with open(os.path.join(ROOT, "assets/fonts", name + ".ftf"), "rb") as f:
            font = f.read()
        self.wide = {}
        if font[:4] == b"FTF1":
            pages, shapes = struct.unpack_from("<2H", font, 8)
            letters = struct.unpack_from("<I", font, 12)[0]
            shape = 276 + 44 * pages + 4096
            code = shape + 6 * shapes + 4 * ((letters + 15) // 16)
            for hi, p in enumerate(font[20:276]):
                if p:
                    at = 276 + 44 * (p - 1)
                    for i, c in enumerate(self.chars(font, hi, at + 12), struct.unpack_from("<H", font, at)[0]):
                        self.wide[c] = font[shape + 6 * struct.unpack_from("<H", font, code + 2 * i)[0] + 4]
        else:
            pages, widths, beyond = struct.unpack_from("<3H", font, 8)
            table = 20 + 40 * pages + 4 * beyond + 4 * (struct.unpack_from("<H", font, 14)[0] + 1)
            for i in range(pages):
                hi, _, step = struct.unpack_from("<3H", font, 20 + 40 * i)
                for n, c in enumerate(self.chars(font, hi, 28 + 40 * i)):
                    self.wide.setdefault(c, step if step < 256 else font[table + step - 256 + n])

    @staticmethod
    def chars(font, hi, bits):
        """In the order of the file"""
        words = enumerate(struct.unpack_from("<8I", font, bits))
        return [hi << 8 | word << 5 | bit for word, b in words for bit in range(32) if b >> bit & 1]


FONTS = {}


def width(c, font="body"):
    """Points in the font for reading, and `None` for a letter that neither of its files has"""
    if font not in FONTS:
        FONTS[font] = [Letters(f).wide for f in (font, "more-" + font)]
    return next((f[ord(c)] for f in FONTS[font] if ord(c) in f), None)


def wide(t, font="body"):
    """Points of the longest of the forms, its places three digits long"""
    return max(sum(width(c, font) or 0 for c in re.sub(r"\{\d\}", "888", p)) for p in t.split("|"))


def letters(code, n, t):
    """Letters that the font for reading does not have, not even in its second file"""
    gone = sorted({c for c in t if ord(c) > 0x7E and width(c) is None and c not in "\u00a0\u202f"})
    return [f"lang/{code}.tsv:{n}: no font has {' '.join(gone)} in {t!r}"] if gone else []


def checked(codes, wrong, found):
    """The languages without a mistake, and their words"""
    about, good = tongues(), {}
    for code in codes:
        if code not in about:
            wrong.append(f"lang/{code}.tsv: no such language in crates/text/src/tongue.rs")
            continue
        bad, words = check(code, found, about[code])
        wrong += bad
        if not bad:
            good[code] = words
    return good


def do_check(codes):
    wrong = []
    found = collect(wrong)
    tell(wrong, "words in the source")
    listed = {r[0] for _, r in rows(os.path.join(LANG, "words.tsv"))}
    if listed != {f"{k:08x}" for k in found}:
        wrong.append("lang/words.tsv is not that of the source: python tools/words.py list")
    for code, words in checked(codes or there(), wrong, found).items():
        gone = [w.en for k, w in found.items() if k not in words]
        print(f"{code}: " + (f"{len(words)} words, {len(gone)} missing: {', '.join(gone[:3])} …" if gone else "complete"))
    tell(wrong, "translations")


# With more words missing a language has only been begun and is not offered. A language that somebody uses does not go away because
# the program has learned new words: it says those in English until they are translated.
MISSING = 1 / 4


def packable(wrong, found):
    """The languages and their words without the lines that have a mistake: the program speaks English there"""
    about, good = tongues(), {}
    for code in there():
        bad, words = check(code, found, about[code])
        lines = {int(m[1]) for m in (re.match(r"lang/[\w-]+\.tsv:(\d+):", b) for b in bad)}
        keys = {r[0] for n, r in rows(os.path.join(LANG, code + ".tsv")) if n in lines}
        good[code] = {k: t for k, t in words.items() if f"{k:08x}" not in keys}
        # a line of a word that is gone does nothing: `check` names it, the build goes on
        wrong += [b for b in bad if ": stale: " not in b]
    return good


def do_pack(out):
    """Into `out`: one file for each language that is complete, and the list of them. crates/text/src/words.rs reads the files."""
    wrong = []
    found = collect(wrong)
    tell(wrong, "words in the source")
    good = packable(wrong, found)
    if wrong and os.environ.get("FT_RELEASE") == "1":
        tell(wrong, "translations")
    os.makedirs(out, exist_ok=True)
    whole = {c: w for c, w in good.items() if len(w) >= len(found) * (1 - MISSING)}
    for code, words in whole.items():
        pack(os.path.join(out, code + ".ftw"), words)
    with open(os.path.join(out, "all.txt"), "w", encoding="ascii", newline="\n") as f:
        f.write("\n".join(c for c in tongues() if c in whole or c in ("ko", "en")) + "\n")
    gaps = {c: len(found) - len(w) for c, w in good.items() if len(w) < len(found)}
    print(f"words: Korean, English and {len(whole)} more" + "".join(f"; {c} lacks {gaps[c]}, not offered" for c in good if c not in whole))
    if gaps:
        print(f"words: {len(gaps)} languages say some things in English, up to {max(gaps.values())} of {len(found)} ({max(gaps, key=gaps.get)})")


def sided(text):
    """A sentence in Hebrew, Arabic or Persian that begins with the name of a button (`A מתחבר ל־TENA`) runs from right to left
    all the same: a sign that is not seen says so, or it would be set out as an English one. Two blanks behind the name: that is no
    sentence but the button of a hint, which stands in front."""
    ways = [w for w in map(unicodedata.bidirectional, text) if w in ("L", "R", "AL")]
    return "\u200f" + text if ways[:1] == ["L"] and len(set(ways)) > 1 and "  " not in text else text


def pack(path, words):
    keys = sorted(words)
    pool = [sided(words[k]).encode() for k in keys]
    ends = [sum(map(len, pool[:i])) for i in range(len(pool) + 1)]
    if ends[-1] > 0xFFFF:
        sys.exit(f"{path}: {ends[-1]} bytes of words, 65535 is the most")
    b = struct.pack(f"<H{len(keys)}I{len(ends)}H", len(keys), *keys, *ends) + b"".join(pool)
    with open(path, "wb") as f:
        f.write(b"FTW1" + struct.pack("<I", zlib.crc32(b)) + b)


def do_fits(codes):
    """How much wider the words are than the wider one of Korean and English, the worst first"""
    wrong = []
    found = collect(wrong)
    good = checked(codes or there(), wrong, found)
    all = [(wide(t) / max(wide(found[k].ko), wide(found[k].en), 24), c, k, t) for c, words in good.items() for k, t in words.items()]
    for r, code, k, t in sorted(all, reverse=True)[:60]:
        print(f"{r:4.1f}  {wide(t):3} points  {code:7} {found[k].en} = {t}")
    tell(wrong, "translations")


# A sign without width that is in no font. The words of the language `xx` end with it: a text without it has lost its end.
MARK = "\ue000"
ACCENTS = str.maketrans("aceinosuyzACEINOSUYZ", "áçëîñöšûýžÁÇËÎÑÖŠÛÝŽ")
# From so many translations on the longest of them stands for all to come, before that English is made longer
ENOUGH = 7
KINDS_OF_LETTERS = ("body", "small", "pen")


def longest_words(codes=(), font="body"):
    """The language for the test of the room (tools/fits.sh): the longest word of all languages, for a tongue with one form; or
    of those of `codes` alone. One such language for each of `KINDS_OF_LETTERS`: a word of Georgian is the longest in the small
    letters and one of Arabic in handwriting, while in the ordinary ones another is."""
    wrong = []
    found = collect(wrong)
    tell(wrong, "words in the source")
    good = packable([], found)

    def longest(k, w):
        far = lambda t: (wide(t, font), wide(t))
        one = lambda t: max(t.split("|"), key=far)
        said = [one(t[k]) for c, t in good.items() if k in t and (not codes or c in codes)]
        if codes and said:
            return max(said, key=far)
        if len(said) < ENOUGH:
            t = one(w.en).translate(ACCENTS)
            more = "".join(" " + "éàüø"[i % 4] * 5 for i in range(9))
            said.append(t + more[: round(0.6 * len(re.sub(r"\{\d\}", "", t)))].rstrip())
        return max([one(w.en), one(w.ko)] + said, key=far)

    return {k: longest(k, w) for k, w in found.items()}, good


def search_row(good, codes, font):
    """The seven names borrow space from each other. Try the widest whole row that can actually appear."""
    english = {key(ko, en): en for ko, en in KINDS}
    rows = [{k: words.get(k, en) for k, en in english.items()} for c, words in good.items() if not codes or c in codes]
    if not codes or not rows:
        rows.extend([english, {key(ko, en): ko for ko, en in KINDS}])
    return max(rows, key=lambda row: sum(wide(t, font) for t in row.values()))


def do_xx(out, codes=()):
    for font in KINDS_OF_LETTERS:
        os.makedirs(os.path.join(out, font), exist_ok=True)
        longest, good = longest_words(codes, font)
        for name, words in [("xx", longest), ("search", longest | search_row(good, codes, font))]:
            pack(os.path.join(out, font, name + ".ftw"), {k: t + MARK for k, t in words.items()})


# A row that is pulled aside uncovers its word little by little.
SLIDES = ("change-list-out", "change-list-pulled", "queue-swiped")


def do_cut(path, codes=()):
    """What tools/fits.sh has found: by place and word, without what tools/fits.tsv knows"""
    known = {tuple(r[:2]) for _, r in rows(os.path.join(ROOT, "tools/fits.tsv"))}
    found = {}
    for where, state, letters, points, how, text in (r for _, r in rows(path, 0)):
        text = text.replace(MARK, "")
        if how == "over the edge" and state in SLIDES:
            continue
        at = found.setdefault((where, text), [0, how, set()])
        at[0] = max(at[0], int(points))
        at[2].add(state + ("" if letters == "xx" else " " + letters.removeprefix("xx-")))
    new = {k: v for k, v in found.items() if k not in known}
    keys = {}
    for font in KINDS_OF_LETTERS:
        longest, good = longest_words(codes, font)
        for k, t in longest.items():
            keys.setdefault(t, {})[k] = None
    for (where, text), (points, how, states) in sorted(new.items(), key=lambda n: (n[0][0], -n[1][0])):
        print(f"{where}\t{text}\t{points} points {how}\t{', '.join(sorted(states)[:3])}")
        # after a shorter word the next longest would be cut, so all are told at once; the letters tried last are the small ones
        room = wide(text, "small") - points
        for k in keys.get(text, []):
            also = ", ".join(f"{c} {w[k]}" for c, w in good.items() if wide(w.get(k, ""), "small") > room)
            print(f"\t{k:08x} has {room} points: {also}")
    print(f"{len(found)} words cut, {len(found) - len(new)} of them known", file=sys.stderr)
    sys.exit(bool(new))


def do_new(code, found=None):
    wrong, about = [], tongues()
    found = found or collect(wrong)
    tell(wrong, "words in the source")
    if code not in about:
        sys.exit(f"{code}: no such language in crates/text/src/tongue.rs")
    path = os.path.join(LANG, code + ".tsv")
    old, remarks = {}, []
    if os.path.exists(path):
        old = {r[0]: r[2] for _, r in rows(path) if len(r) == 3}
        with open(path, encoding="utf-8") as f:
            remarks = [line for line in f if line.startswith("#")]
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(f"key\tEnglish\t{about[code]['english']}\n")
        f.writelines(remarks)
        for k, w in found.items():
            f.write(f"{k:08x}\t{w.en}\t{old.get(f'{k:08x}', '')}\n")
    print(f"lang/{code}.tsv: {sum(not old.get(f'{k:08x}') for k in found)} of {len(found)} words to translate")


def do_ask(out, codes):
    """The words by the place where they are seen, with their notes. OUT.keys knows what the numbers mean."""
    wrong = []
    found = collect(wrong)
    tell(wrong, "words in the source")
    have = [{int(r[0], 16) for _, r in rows(p) if len(r) == 3 and r[2]} if os.path.exists(p := os.path.join(LANG, c + ".tsv")) else set() for c in codes]
    asked = [k for k in found if not codes or any(k not in h for h in have)]
    with open(out, "w", encoding="utf-8", newline="\n") as f, open(out + ".keys", "w", encoding="ascii", newline="\n") as keys:
        place = None
        for n, k in enumerate(asked, 1):
            w = found[k]
            if place != (place := "; ".join(w.places)):
                f.write(f"## {place}\n")
            f.write("\t".join([str(n), w.ko, w.en, " / ".join(dict.fromkeys(x for _, x in w.notes if x))]).rstrip() + "\n")
            keys.write(f"{k:08x}\n")
    print(f"{out}: {len(asked)} words")


def settled(before, one, other):
    """Three times the text of a table: the lines of both, each as it was changed last, and what is translated before what is not"""
    split = lambda s: ([x for x in s.split("\n") if x.startswith("#")], {r[0]: r for r in (x.split("\t") for x in s.split("\n")) if len(r) == 3})
    (_, a), (remarks, b), (more, c) = split(before), split(one), split(other)
    lines = dict(b)
    for k, r in c.items():
        if r != a.get(k) and (r[2] or not b.get(k, "  ")[2].strip()):
            lines[k] = r
    head = lines.pop("key")
    return "\n".join(["\t".join(head), *dict.fromkeys(remarks + more), *("\t".join(r) for r in lines.values())]) + "\n"


def do_settle():
    """In the middle of a rebase: conflicting changes to translation tables. `lang/words.tsv` is written anew."""
    git = lambda *a: subprocess.run(("git", *a), cwd=ROOT, capture_output=True, encoding="utf-8").stdout
    torn = [f for f in git("diff", "--name-only", "--diff-filter=U").split() if re.fullmatch(r"lang/[\w-]+\.tsv", f)]
    for f in torn:
        if f != "lang/words.tsv":
            with open(os.path.join(ROOT, f), "w", encoding="utf-8", newline="\n") as out:
                out.write(settled(*(git("show", f":{n}:{f}") for n in (1, 2, 3))))
    if "lang/words.tsv" in torn:
        do_list()
    if torn:
        git("add", "--", *torn)


def do_take(sheet, code, path):
    with open(sheet + ".keys", encoding="ascii") as f:
        keys = f.read().split()
    new, remarks = {}, []
    with open(path, encoding="utf-8") as f:
        for n, line in enumerate(f, 1):
            m = re.fullmatch(r"(\d+)\t(.+)", line := line.rstrip("\r\n"))
            if line.startswith("#"):
                remarks.append(line + "\n")
            elif m and 1 <= int(m[1]) <= len(keys):
                new[keys[int(m[1]) - 1]] = m[2].strip(" ")
            elif line.strip():
                sys.exit(f"{path}:{n}: not a number, a tab and a translation: {line[:60]!r}")
    do_new(code)
    table = os.path.join(LANG, code + ".tsv")
    with open(table, encoding="utf-8") as f:
        head, *lines = f
    old = [x for x in lines if x.startswith("#")]
    lines = [x.rstrip("\n").split("\t") for x in lines if not x.startswith("#")]
    with open(table, "w", encoding="utf-8", newline="\n") as f:
        f.writelines([head, *(remarks or old), *("\t".join([k, en, new.get(k, t)]) + "\n" for k, en, t in lines)])
    print(f"lang/{code}.tsv: {len(new)} taken, {sum(not new.get(k, t) for k, _, t in lines)} still missing")


def main(a):
    match a:
        case ["list"]:
            do_list()
        case ["check", *codes]:
            do_check(codes)
        case ["new", *codes]:
            wrong = []
            found = collect(wrong)
            for code in codes or there():
                do_new(code, found)
        case ["ask", out, *codes]:
            do_ask(out, codes)
        case ["take", sheet, code, path]:
            do_take(sheet, code, path)
        case ["settle"]:
            do_settle()
        case ["pack", out]:
            do_pack(out)
        case ["fits", *codes]:
            do_fits(codes)
        case ["cut", path, *codes]:
            do_cut(path, codes)
        case ["xx", out, *codes]:
            do_xx(out, codes)
        case _:
            sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
