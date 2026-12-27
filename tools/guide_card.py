# SPDX-License-Identifier: GPL-3.0-only
"""A small bilingual edition of the test card, with long tracks, timed lyrics, a book and five tapes."""
from pathlib import Path
import shutil
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from art.demo import covers

ALBUMS = [
    ("바다 쪽 창문", "Seaside Window", "막배", "Last Ferry", 2009, covers.room, [
        ("등대까지", "To the Lighthouse", 214), ("파도 세 번", "Three Waves", 187)]),
    ("옥상의 라디오", "Rooftop Radio", "다섯 번째 화분", "Fifth Flowerpot", 2008, covers.disc, [
        ("빨래 너는 날", "Laundry Day", 190), ("옥상의 라디오", "Rooftop Radio", 221), ("늦은 점심", "Late Lunch", 166)]),
    ("퇴근길 모음", "The Way Home", "오후네시", "Four O'Clock", 2011, covers.bus, [
        ("여름 끝의 버스", "The Last Bus of Summer", 200), ("유리창 자리", "Window Seat", 245),
        ("두 정거장 전", "Two Stops Early", 228), ("우산은 없지만", "No Umbrella", 271),
        ("불 켜진 약국", "Pharmacy Lights", 177), ("골목 끝 집", "End of the Lane", 252)]),
]
LINES = [
    ("해가 조금 짧아진 저녁에", "On an evening a little shorter"),
    ("바람이 먼저 내리고", "the wind gets off before us"),
    ("이어폰을 나눠 낀 채로", "One pair of earphones for two"),
    ("아무 말 없이 창밖의", "and nobody says a word"),
    ("불빛을 하나씩 세어 보는 우리", "We count the lights in the windows"),
    ("다음 정거장은 가을", "Next stop, autumn"),
]
FILMS = [
    ("눈 온 날", "Snow day", 95), ("등대까지 가는 길", "The road to the lighthouse", 1500),
    ("생일 1997", "Birthday 1997", 610), ("여름 바다 2009", "Beach 2009", 40), ("학예회", "School play", 324),
]


def ffmpeg(*args):
    subprocess.run(["ffmpeg", "-nostdin", "-loglevel", "error", *args], check=True)


def make(work):
    # Only the sweep from tools/clips/card.py. Discard the short track's tags and any embedded art.
    library = Path.home() / "ctr/card"
    source = library / "Music/가로등측량소/새벽의 편지/01 첫차를 기다리며.mp3"
    tone = work / "tone.mp3"
    ffmpeg("-i", source, "-map_metadata", "-1", "-vn", "-ar", "44100", "-b:a", "128k", tone)
    for i, lang in enumerate(("ko", "en")):
        card = work / f"card-{lang}"
        for ko, en, singer, band, year, draw, tracks in ALBUMS:
            album, artist = (ko, en)[i], (singer, band)[i]
            folder = card / "Music" / album
            folder.mkdir(parents=True)
            draw().done(0).save(folder / "cover.png")
            for number, track in enumerate(tracks, 1):
                song = folder / f"{number:02} {track[i]}.mp3"
                ffmpeg("-stream_loop", "-1", "-i", tone, "-t", str(track[2]), "-c", "copy",
                       "-metadata", f"title={track[i]}", "-metadata", f"artist={artist}", "-metadata", f"album={album}",
                       "-metadata", f"date={year}", "-metadata", f"track={number}", song)
                if draw == covers.bus and number == 1:
                    lyrics = "".join(f"[00:{n*8:02}.00]{line[i]}\n" for n, line in enumerate(LINES))
                    song.with_suffix(".lrc").write_text(lyrics, encoding="utf-8", newline="\n")
                    drawer = card / "3ds/Fliptune/Drawer/2026-12"
                    drawer.mkdir(parents=True)
                    shutil.copyfile("tools/emu/guide-drawing.png", drawer / "1226-2110.png")
                    (drawer / "month.ini").write_text(
                        "[1226-2110.png]\nkind=paint\ndate=2026-12-26 21:10\nlen=200\n"
                        f"song=/{song.relative_to(card)}\ntitle={track[i]}\nartist={artist}\n", encoding="utf-8", newline="\n")
        (card / "Books").mkdir()
        shutil.copyfile(f"tools/desk/books/{lang}/story.epub", card / "Books/story.epub")
        (card / "Videos").mkdir()
        walk = Path("tools/emu/guide.txt").read_text(encoding="utf-8").replace(f"#{lang} ", "")
        (work / f"{lang}.txt").write_text(walk, encoding="utf-8", newline="\n")
    for ko, en, duration in FILMS:
        tape = work / f"card-ko/Videos/{ko}.avi"
        ffmpeg("-f", "lavfi", "-i", "color=s=320x240:r=1", "-t", str(duration), "-c:v", "mpeg4", "-threads", "1", tape)
        shutil.copyfile(tape, work / f"card-en/Videos/{en}.avi")


if __name__ == "__main__":
    make(Path(sys.argv[1]))
