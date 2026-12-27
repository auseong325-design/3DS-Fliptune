# 3DS Fliptune

## 1.1.0

- The upper screen can show photos, comics and book text in 800 × 240 instead of 400 × 240, on every model except the original 2DS. Choose **800** under Settings → Screen → Upper screen. Book text is then set in a serif typeface, and the Y menu of a book switches back to pixel letters.
- Scanned PDFs open like comics.
- CD+G karaoke pictures play on the lyrics page. Keep `song.cdg` next to `song.mp3`.
- The public build finds 54 film extensions, up from 38. The new ones are films from PlayStation, Saturn and older PC games, VP4 and VP7, and screen recordings.
- In the queue or an open playlist, hold SELECT and press up, down or left to move or remove a song.
- The rainbow spring starts walking down the stairs when you swing it over the next step.
- Large JPEG photos show a rough picture first. Opening and turning pages takes less work, measured on a PC so far.
- If reading or writing the card fails partway, more pages keep what they had and try again.

## 1.0.2

- Books open even if the card does not report a file size.
- Very flat films, such as 320×64 or 640×96, show their picture. Several older formats used to play only the sound at these sizes.
- The night sky screen saver uses stars from the HYG 4.4 catalogue, and the pitch table for ROL songs has been worked out again. They replace data whose terms of use were unclear.

## 1.0.1

- If power is lost while saving, the player can finish a playlist rename, a lyric edit or a drawer save on the next start. The player waits for enough buffered audio before writing to the card.
- Books open even when one bookmark file cannot be read. New bookmarks wait until both files can be read and merged.
- Two recordings or photos made close together keep separate files. A photo finished just before you press HOME is kept. The camera can recover when it is busy or fails to reopen. Photos and films can still update if the graphics chip refuses the first request. Tilt controls resume after sleep.
- If the card cannot be read while a diary page, note, list or lyric file opens, the player shows the error. It used to open an empty page, and saving that page could replace the original.
- With Korean menus, older tags containing Hanja are less likely to appear in the wrong alphabet. A very short final track can start even if the previous song stopped with an error.
- For patent reasons, the public build leaves out some decoders. See [supported files](docs/GUIDE.en.md#files-it-opens) before updating.

## 1.0.0

Play music from an SD card on Nintendo 3DS. Browse by album, artist or folder, search, make playlists and keep listening with headphones when the lid is closed. The drawer holds sixteen toys, notes, a recorder, photos, books and films.

A preview ran on an original 3DS XL and a New 3DS XL on 26 December 2026. Testing after that preview, including the final 1.0.0 build and the 1.0.1 changes, took place on PC and in Azahar. The installed version has only been tested in the emulator.

# 변경 내역

## 1.1.0

- 위 화면의 사진과 만화, 책 본문을 400 × 240 대신 800 × 240으로 볼 수 있습니다. 구형 2DS를 뺀 모든 기종에서 됩니다. 설정 → 화면 → 위 화면에서 **800**을 고르세요. 800에서는 책 본문이 바탕체로 나오고, 책에서 Y를 눌러 도트 글씨로 되돌릴 수 있습니다.
- 스캔한 PDF가 만화처럼 열립니다.
- 가사 화면에서 CD+G 노래방 그림이 나옵니다. `노래.mp3` 옆에 `노래.cdg`를 두세요.
- 공개판이 찾는 영상 확장자가 38종에서 54종으로 늘었습니다. 플레이스테이션과 새턴, 옛 PC 게임의 영상, VP4와 VP7, 화면 녹화 파일입니다.
- 대기열이나 열린 재생목록에서 SELECT를 누른 채 위아래로 곡을 옮기고 왼쪽으로 뺍니다.
- 무지개 스프링을 아래 칸 위로 흔들면 계단을 내려가기 시작합니다.
- 큰 JPEG 사진은 거친 그림이 먼저 나옵니다. 쪽을 열고 넘길 때 할 일을 줄였습니다. 아직 PC에서만 쟀습니다.
- 카드를 읽거나 쓰다 실패해도 더 많은 화면이 원래 내용을 지키고 다시 시도합니다.

## 1.0.2

- 카드가 파일 크기를 알려 주지 않아도 책이 열립니다.
- 320×64나 640×96처럼 아주 납작한 영상도 그림이 나옵니다. 전에는 옛 형식 몇 가지가 이런 크기에서 소리만 재생했습니다.
- 화면 보호기의 밤하늘에 HYG 4.4 별 목록을 쓰고, ROL 음악의 음높이 표를 새로 계산했습니다. 이용 조건이 분명하지 않던 자료를 대신합니다.

## 1.0.1

- 재생 목록의 이름을 바꾸거나 가사와 서랍 자료를 저장하다 전원이 끊기면 다음에 켰을 때 남은 작업을 마칩니다. 카드에 쓸 때마다 재생할 소리가 충분히 남았는지 확인합니다.
- 책갈피 파일 하나를 읽지 못해도 책이 열립니다. 양쪽 파일을 모두 읽을 수 있을 때 새 책갈피와 합쳐 저장합니다.
- 연달아 녹음하거나 사진을 찍어도 파일이 따로 남습니다. 사진이 찍히자마자 HOME을 눌러도 그 사진이 남습니다. 카메라가 사용 중이거나 다시 열리지 않을 때 복구하는 과정을 고쳤습니다. 그래픽 칩이 화면 갱신 요청을 거절하면 다른 방법으로 사진과 영상을 표시합니다. 절전에서 깨어나면 기울기 조작도 다시 켜집니다.
- 일기나 메모, 목록, 가사를 여는 동안 카드를 읽지 못하면 오류를 알립니다. 전에는 빈 화면이 열려서, 거기에 저장하면 원래 내용을 덮어쓸 수 있었습니다.
- 한국어 화면에서 옛 문자표로 적은 한자 제목을 다른 문자로 잘못 읽는 일을 줄였습니다. 앞 곡에 오류가 있어도 아주 짧은 마지막 곡이 재생됩니다.
- 특허 문제로 공개판에서는 일부 디코더를 뺐습니다. 업데이트 전에 [열 수 있는 파일](docs/GUIDE.ko.md#열리는-파일)을 확인하세요.

## 1.0.0

닌텐도 3DS에서 SD 카드의 음악을 듣습니다. 음반과 음악가, 폴더별로 곡을 찾고 재생 목록을 만듭니다. 이어폰을 꽂으면 덮개를 닫아도 음악이 이어집니다. 서랍에는 장난감 열여섯 개와 메모장, 녹음기, 사진, 책, 영상이 있습니다.

2026년 12월 26일 구형 3DS XL과 New 3DS XL에서 시험판을 실행했습니다. 그 뒤의 1.0.0 완성판과 1.0.1 변경 사항은 PC와 Azahar에서만 검사했습니다. 설치판은 에뮬레이터에서만 실행했습니다.
