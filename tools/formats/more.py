#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""A second synthetic card for the lists, lyrics, SoundFont, load and drawer tests.

    python3 tools/formats/more.py '~/ctr/card-formats-more'

Use a new folder. The existing synthetic card can be tested without regenerating it.
"""
import shutil
import subprocess as sp
import sys
from pathlib import Path

import numpy as np

import card

REPO = card.HERE.parents[1]
COPIED = "ico cur psd xpm wbmp sun ras xbm rgba dds qoi pcx tif apng".split()
DRAWN = "jpg jpeg jpe jfif mpo png gif webp bmp dib tiff tga icb vda vst ppm pgm pbm pnm sgi rgb bw".split()


def lists(music):
    titles = ["one", "두울", "trois é"]
    for i, title in enumerate(titles):
        card.ffmpeg(card.tone(200 + i, 12, 44100), 44100, music / "Songs" / f"{title}.mp3", "-b:a 128k -id3v2_version 3", dict(title=title, artist="Somebody", album="Lists"))
    at = music / "Lists"
    at.mkdir()
    there = [f"../Songs/{t}.mp3" for t in titles]
    (at / "m3u.m3u").write_bytes("\r\n".join(there[:2]).encode("cp949"))
    (at / "m3u8.m3u8").write_text("#EXTM3U\n" + "".join(f"#EXTINF:12,{t}\n{p}\n" for t, p in zip(titles, there)), "utf-8")
    back = [p.replace("/", "\\") for p in there]
    (at / "wpl.wpl").write_text('<?wpl version="1.0"?><smil><head><title>wpl</title></head><body><seq>' + "".join(f'<media src="{p}"/>' for p in back) + "</seq></body></smil>", "utf-8")
    (at / "asx.asx").write_text('<asx version="3.0">' + "".join(f'<entry><ref href="{p}"/></entry>' for p in back) + "</asx>", "utf-8")
    (at / "pls.pls").write_text("[playlist]\r\n" + "".join(f"File{i}={p}\r\nTitle{i}={t}\r\n" for i, (t, p) in enumerate(zip(titles, back), 1)) + "NumberOfEntries=3\r\nVersion=2\r\n", "utf-8")
    card.ffmpeg(card.tone(210, 30, 44100), 44100, music / "Sheet" / "disc.flac", "", {})
    (music / "Sheet" / "disc.cue").write_text('PERFORMER "Somebody"\nTITLE "Sheet"\nFILE "disc.flac" WAVE\n' + "".join(
        f'  TRACK {i:02} AUDIO\n    TITLE "track {i}"\n    INDEX 01 00:{10 * (i - 1):02}:00\n' for i in (1, 2, 3)), "utf-8")


def words(music):
    at = music / "Words"
    lines = ["one line", "둘째 줄", "third"]
    timed = "".join(f"[00:{3 * i:02}.00]{line}\n" for i, line in enumerate(lines))
    for name, args, tags in (("lrc", "-c:a libmp3lame", {}), ("in the tag", "-c:a aac", {"lyrics": "\n".join(lines)}), ("timed in the tag", "-c:a flac", {"LYRICS": timed})):
        ending = {"lrc": "mp3", "in the tag": "m4a", "timed in the tag": "flac"}[name]
        card.ffmpeg(card.tone(220, 12, 44100), 44100, at / f"{name}.{ending}", args, dict(title=name, artist="Somebody", album="Words", **tags))
    (at / "lrc.lrc").write_text(timed, "utf-8")


def fonts(root):
    """Four songs of the same notes: the font beside the song is a square, the one for the card a sine, one is as large as fonts
    get and one is packed (SF3)."""
    import test_midi as m
    at = root / "Music" / "Fonts"
    at.mkdir()
    wave = np.sin(np.arange(4000) * 2 * np.pi / 100)
    many = np.tile(wave, 5000)
    def write(path, x, times=1):
        x = np.round(x * 9000).astype("i2")
        zones = [[(43, (128 * i // times, 128 * (i + 1) // times - 1)), (54, 1), (53, i)] for i in range(times)]
        m.soundfont(path, [(x, 44100, 60, 0, len(x))] * times, [zones], [(0, 0, [[(41, 0)]])])
    song = card.midi("mid")
    for i, name in enumerate(["for the card", "own", "large", "packed"]):
        (at / f"{name}.mid").write_bytes(song(5, name))
    write(at / "own.sf2", np.sign(wave) * .5)
    write(at / "large.sf2", many * .5 + np.sign(many) * .2, 4)
    write(at / "packed.sf2", np.sign(wave) * .5)
    data = bytearray((at / "packed.sf2").read_bytes())
    for i in range(2):
        data[data.index(b"shdr") + 8 + 46 * i + 44] |= 0x10  # the kind of the sample: Vorbis
    (at / "packed.sf2").write_bytes(data)
    (root / "_dsimusic").mkdir()
    write(root / "_dsimusic" / "soundfont.sf2", wave)


def heavy(music):
    at = music / "Heavy"
    at.mkdir()
    pcm = card.tone(230, 20, 44100)
    (at / "ape 4000.ape").write_bytes(card.ape(pcm, 44100, 4000))
    data = bytearray(card.ape(pcm[:44100], 44100, 2000))
    data[52:54] = (5000).to_bytes(2, "little")
    (at / "ape 5000.ape").write_bytes(data)
    shutil.copy(at / "ape 4000.ape", at / "renamed.mp3")


def pictures(root):
    from PIL import Image, ImageDraw
    at = root / "Pictures"
    at.mkdir()
    for ending in DRAWN:
        image = Image.new("RGB", (400, 240), (245, 240, 225))
        d = ImageDraw.Draw(image)
        d.rectangle((0, 150, 400, 240), fill=(40, 110, 130))
        d.ellipse((290, 30, 360, 100), fill=(230, 100, 60))
        d.text((30, 60), ending, fill=(30, 30, 40), font_size=70)
        kind = {"jpg": "JPEG", "jpeg": "JPEG", "jpe": "JPEG", "jfif": "JPEG", "mpo": "JPEG", "dib": "DIB", "tiff": "TIFF", "icb": "TGA", "vda": "TGA",
                "vst": "TGA", "pnm": "PPM", "pgm": "PPM", "pbm": "PPM", "rgb": "SGI", "bw": "SGI"}.get(ending, ending.upper())
        image.convert({"pgm": "L", "bw": "L", "pbm": "1"}.get(ending, "RGB")).save(at / f"{ending}.{ending}", kind, **({"lossless": False} if kind == "WEBP" else {}))
    for ending in COPIED:
        found = sorted((REPO / "crates/image/tests/data").glob(f"*.{ending}"))
        if found:
            shutil.copy(max(found, key=lambda f: f.stat().st_size), at / f"{ending}.{ending}")
    frames = [Image.effect_noise((160, 120), 20 * i).convert("RGB") for i in (1, 2, 3)]
    frames[0].save(at / "apng.apng", "PNG", save_all=True, append_images=frames[1:], duration=300)
    (at / "broken.jpg").write_bytes(b"\xff\xd8\xff\xe0" + bytes(300))
    (at / "heic.heic").write_bytes(b"\0\0\0\x18ftypheic" + bytes(300))


def books(root):
    at = root / "Books"
    at.mkdir()
    for f in sorted((REPO / "crates/books/tests/data").iterdir()):
        if f.stem in ("test", "v3", "layout", "hwp-text", "hwp-password", "locked", "sheets", "slides"):
            shutil.copy(f, at / (f"{f.suffix[1:]}{f.suffix}" if f.stem in ("test", "v3") else f.name))
    for ending in "txt md html csv".split():
        (at / f"{ending}.{ending}").write_text({"html": "<h1>제목</h1><p>본문</p>", "csv": "a,b\n1,2\n", "md": "# 제목\n본문\n"}.get(ending, "첫 줄\nsecond line\n" * 40), "utf-8")
    (at / "cbr.cbr").write_bytes(b"Rar!\x1a\x07\0" + bytes(100))


def films(root):
    at = root / "Films"
    at.mkdir()
    picture = "testsrc=size=400x240:rate=24:duration=12"
    old = "-c:v mpeg4 -vtag XVID -q:v 5 -bf 0 -g 24 -c:a libmp3lame -ar 48000 -ac 2 -b:a 128k"
    new = "-c:v libx264 -profile:v baseline -crf 23 -g 48 -c:a aac -b:a 128k"
    for name, args in (("avi.avi", old), ("mp4.mp4", new), ("mkv.mkv", new), ("webm.webm", "-c:v libvpx -b:v 500k -c:a libopus"), ("3gp.3gp", "-c:v mpeg4 -q:v 6 -c:a aac"), ("mpg.mpg", "-c:v mpeg1video -b:v 800k -c:a mp2")):
        sp.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", picture, "-f", "lavfi", "-i", "sine=600:duration=12", "-pix_fmt", "yuv420p", *args.split(), at / name], check=True)
    line = lambda i, a, b: f"{i}\n00:00:{a:02},000 --> 00:00:{b:02},000\n"
    (at / "avi.srt").write_text(line(1, 1, 6) + "자막 srt\n\n" + line(2, 6, 11) + "second\n", "utf-8")
    (at / "mp4.smi").write_bytes("<SAMI><BODY><SYNC Start=1000><P Class=KRCC>자막 smi<SYNC Start=11000><P Class=KRCC>&nbsp;</BODY></SAMI>".encode("cp949"))
    (at / "mkv.vtt").write_text("WEBVTT\n\n00:01.000 --> 00:11.000\n자막 vtt\n", "utf-8")
    (at / "webm.ass").write_text("[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:11.00,Default,,0,0,0,,자막 ass\n", "utf-8")


def main():
    root = Path(sys.argv[1]).expanduser()
    root.mkdir(parents=True, exist_ok=False)
    music = root / "Music"
    for folder in ("Songs", "Sheet", "Words"):
        (music / folder).mkdir(parents=True)
    lists(music)
    words(music)
    fonts(root)
    heavy(music)
    pictures(root)
    books(root)
    films(root)
    print(sum(1 for f in root.rglob("*") if f.is_file()), "files,", sum(f.stat().st_size for f in root.rglob("*")) >> 20, "MB")


if __name__ == "__main__":
    main()
