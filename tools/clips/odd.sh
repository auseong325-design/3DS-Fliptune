#!/bin/bash
# SPDX-License-Identifier: MIT
# A card of corner cases for tools/emu/odd.txt: names in many scripts and far too long, no tags, three hours, a fifth of a
# second, broken and empty files. Inside WSL:   bash tools/clips/odd.sh        makes ~/ctr/card-odd, 27 MB
set -e
c=~/ctr/card-odd; rm -rf $c; mkdir -p $c/Music $c/3ds
f() { ffmpeg -v error -y -f lavfi -i "$1" "${@:2}"; }
S="aevalsrc='0.3*sin(2*PI*440*t)|0.3*sin(2*PI*660*t)':s=44100:d="
L="$c/Music/아주 아주 긴 이름을 가진 폴더라서 한 줄에도 두 줄에도 들어가지 않는 그런 폴더 이름 2011-2024 라이브 녹음 모음집 완전판"; mkdir -p "$L" "$c/Music/빈 폴더" "$c/Music/日本の歌" "$c/Music/Русские песни" "$c/Music/라디오" "$c/Music/깨진 것"
f "${S}20" "$L/정보 없는 곡.mp3"
f "${S}20" -metadata title="세상에서 가장 긴 제목을 가진 노래인데 아무리 줄여도 이 화면에는 도저히 다 들어가지 않습니다 (Remastered 2024 Live Version)" -metadata artist="이름이 아주아주 긴 밴드와 오케스트라 그리고 합창단" -metadata album="그 앨범의 이름도 역시 길어서 자르거나 굴려야 한다" "$L/02.flac"
f "${S}20" -metadata title="夜明けの駅で待っている" -metadata artist="青い自転車" -metadata album="日本の歌" "$c/Music/日本の歌/夜明け.mp3"
f "${S}20" -metadata title="ｶﾀｶﾅとひらがな 髙橋﨑" -metadata artist="青い自転車" -metadata album="日本の歌" "$c/Music/日本の歌/カタカナ.flac"
f "${S}20" -metadata title="Ночной поезд" -metadata artist="Тихий двор" -metadata album="Русские песни" "$c/Music/Русские песни/Ночь.mp3"
f "${S}20" -metadata title="Щёлкунчик, Ёлка и Йод" -metadata artist="Тихий двор" -metadata album="Русские песни" "$c/Music/Русские песни/Ёлка.mp3"
f "${S}20" -metadata title="🎸 Emoji 🎶 مرحبا שלום ไทย" -metadata artist="Žluťoučký kůň" -metadata album="🌙" "$c/Music/emoji 🎸.mp3"
f "${S}0.2" -metadata title="아주 짧음" "$c/Music/짧음.mp3"
f "aevalsrc='0.2*sin(2*PI*300*t)*(0.5+0.5*sin(2*PI*2*t))':s=16000:d=10920" -ac 1 -b:a 16k -metadata title="라디오극 · 세 시간의 밤" -metadata artist="극단 등대" -metadata album="라디오" "$c/Music/라디오/긴 밤.mp3"
: > "$c/Music/깨진 것/빈 파일.mp3"; echo "not music" > "$c/Music/깨진 것/글.flac"; head -c 3000 "$c/Music/日本の歌/カタカナ.flac" > "$c/Music/깨진 것/잘린 것.flac"
python3 - "$c/Music" <<'P'
import sys,unicodedata,shutil,os
d=sys.argv[1]; shutil.copy(d+'/짧음.mp3', os.path.join(d, unicodedata.normalize('NFD','풀어 쓴 이름.mp3')))
P
find $c -type f | wc -l
