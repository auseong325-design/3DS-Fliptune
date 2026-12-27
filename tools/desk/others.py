#!/usr/bin/env python3
"""What ffprobe and mutagen read of the songs that `ft-desk library` has listed, and where the player reads something else.

  others.py CARD OUT     CARD: the folder that was the card; OUT: the folder with songs.tsv

Writes others.tsv beside it, and prints how often each column differs; the songs themselves go to differences.tsv,
with their number in the order of the paths, so that one can speak of them without naming them.
"""
import csv, json, re, subprocess, sys, unicodedata
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import mutagen
from mutagen.id3 import ID3

FIELDS = ["title", "artist", "album", "album_artist", "track", "disc", "year", "ms", "rate", "channels", "cover"]


def number(s):
    m = re.match(r"\s*(\d+)", s or "")
    return int(m[1]) if m else 0


def ffprobe(path):
    words = ["ffprobe", "-v", "error", "-print_format", "json", "-show_format", "-show_streams", str(path)]
    try:
        j = json.loads(subprocess.run(words, capture_output=True, timeout=60).stdout or b"{}")
    except (subprocess.TimeoutExpired, ValueError):
        j = {}
    streams = j.get("streams", [])
    sound = next((s for s in streams if s.get("codec_type") == "audio"), {})
    tags = {k.lower(): v for t in (sound, j.get("format", {})) for k, v in t.get("tags", {}).items()}
    year = re.search(r"(?:19|20)\d\d", tags.get("date", "") or tags.get("year", ""))
    return {
        "title": tags.get("title", ""),
        "artist": tags.get("artist", ""),
        "album": tags.get("album", ""),
        "album_artist": tags.get("album_artist", "") or tags.get("albumartist", ""),
        "track": number(tags.get("track", "") or tags.get("tracknumber", "")),
        "disc": number(tags.get("disc", "") or tags.get("discnumber", "")),
        "year": int(year[0]) if year else 0,
        "ms": round(float(j.get("format", {}).get("duration", 0)) * 1000),
        "rate": int(sound.get("sample_rate", 0)),
        "channels": sound.get("channels", 0),
        "cover": int(any(s.get("codec_type") == "video" for s in streams)),
    }


def with_mutagen(path):
    empty = dict.fromkeys(FIELDS, "") | {"ms": 0, "cover": 0, "track": 0, "disc": 0, "year": 0}
    try:
        f = mutagen.File(path)
    except mutagen.MutagenError:
        return empty
    if f is None:
        return empty
    t = f.tags or {}

    def text(*keys):
        for k in keys:
            try:
                v = t[k]
            except (KeyError, ValueError):  # Vorbis comments have no names beyond ASCII
                continue
            v = getattr(v, "text", v)
            v = v[0] if isinstance(v, (list, tuple)) and v else v
            v = v[0] if isinstance(v, tuple) else v
            return str(v)
        return ""

    year = re.search(r"(?:19|20)\d\d", text("TDRC", "TDRL", "\xa9day", "date", "year"))
    pictures = getattr(f, "pictures", None) or ("covr" in t and t["covr"]) or "metadata_block_picture" in t
    if isinstance(t, ID3):
        pictures = t.getall("APIC")
    return {
        "title": text("TIT2", "\xa9nam", "title"),
        "artist": text("TPE1", "\xa9ART", "artist"),
        "album": text("TALB", "\xa9alb", "album"),
        "album_artist": text("TPE2", "aART", "albumartist"),
        "track": number(text("TRCK", "trkn", "tracknumber")),
        "disc": number(text("TPOS", "disk", "discnumber")),
        "year": int(year[0]) if year else 0,
        "ms": round(f.info.length * 1000),
        "rate": getattr(f.info, "sample_rate", 0),
        "channels": getattr(f.info, "channels", 0),
        "cover": int(bool(pictures)),
    }


def same(key, a, b):
    if key == "ms":
        return abs(int(a) - int(b)) < 60
    if key == "cover":
        return bool(int(a)) == bool(int(b))
    flat = lambda s: " ".join(unicodedata.normalize("NFC", str(s)).split())
    return flat(a) == flat(b)


def main():
    card, out = Path(sys.argv[1]), Path(sys.argv[2])
    with open(out / "songs.tsv", encoding="utf-8") as f:
        songs = sorted(csv.DictReader(f, delimiter="\t", quoting=csv.QUOTE_NONE), key=lambda s: s["path"])
    songs = [s for s in songs if (card / s["path"][1:]).is_file() and (card / s["path"][1:]).stat().st_size]
    with ThreadPoolExecutor(3) as pool:
        ff = list(pool.map(lambda s: ffprobe(card / s["path"][1:]), songs))
    mu = [with_mutagen(card / s["path"][1:]) for s in songs]
    counts = {}
    with open(out / "others.tsv", "w", encoding="utf-8") as o, open(out / "differences.tsv", "w", encoding="utf-8") as d:
        o.write("\t".join(["n", "path"] + [f"{w}:{k}" for w in ("ffprobe", "mutagen") for k in FIELDS]) + "\n")
        for n, (s, a, b) in enumerate(zip(songs, ff, mu), 1):
            line = [n, s["path"]] + [r[k] for r in (a, b) for k in FIELDS]
            o.write("\t".join(" ".join(str(v).split()) for v in line) + "\n")
            for who, r in (("ffprobe", a), ("mutagen", b)):
                for k in FIELDS:
                    if k == "album_artist":
                        continue
                    if not same(k, s[k] or 0 if k in ("ms", "cover") else s[k], r[k]):
                        counts[k, who] = counts.get((k, who), 0) + 1
                        d.write(f"{n}\t{k}\t{who}\t{s[k]}\t{' '.join(str(r[k]).split())}\t{s['path']}\n")
    print(len(songs), "songs;", ", ".join(f"{k} ({who}): {n}" for (k, who), n in sorted(counts.items())) or "no differences")


main()
