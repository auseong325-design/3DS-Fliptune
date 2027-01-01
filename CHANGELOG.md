# 3DS Fliptune

## 1.1.27 · 2027-01-01

- **재생**　구형 3DS·2DS에서 음악 확장자 374개, New 계열에서 383개를 인식합니다. New 전용 9개에는 USF와 miniUSF가 포함됩니다. [지원 형식과 제한](docs/FORMATS.md#한국어)
- **보관함**　같은 제목의 곡이 여러 개일 때의 위치 복원, 긴 재생목록과 이름을 바꾼 목록의 이어듣기, 현재 폴더와 하위 폴더의 재생 범위를 고쳤습니다. 손상된 내장 표지를 건너뛰고 다음 그림을 확인합니다. 일부 Ogg 파일의 탐색과 구형 본체의 큰 TTA 블록 처리도 개선했습니다.
- **화면**　테마 36종과 메뉴 언어 58개를 제공합니다. 위 화면에 표지, 스펙트로그램과 물방울 시계를 띄울 수 있습니다. 테마가 다르게 표시되면 설정에서 한 번 다시 선택하세요.
- **Windows**　F5에서 QR / PIN을 열고 본체 서랍의 PC에서 X로 QR을 읽거나 PC를 선택하고 A로 여섯 자리를 입력합니다. 기존 등록은 유지됩니다. 원격 재생 목록이 배포판의 지원 확장자를 따릅니다.
- **업데이트**　앱은 1.1.27, CIA 설치 번호는 1088(1.4.0)입니다. 아래 1.3.x와 1.2.x는 이전 미리보기판의 기록입니다.

### English

- **Playback**　The original 3DS and 2DS recognize 374 music extensions. New models recognize 383, including USF and miniUSF. See [formats and limits](docs/FORMATS.md#english).
- **Library**　Returning to tracks with identical titles, resuming long or renamed playlists and remembering the scope of folder playback are more reliable. The player skips damaged embedded art when looking for a usable image. This release also improves seeking in some Ogg files and handles larger TTA blocks on older models.
- **Display**　Choose from 36 themes and 58 menu languages. Cover view, the spectrogram and the Water clock use the upper screen. If a saved theme looks different, select it again once.
- **Windows**　Choose QR / PIN under F5. In Drawer → PC, press X to scan or select the computer and press A to enter six digits. Existing registrations still work. Remote playback follows the formats supported by this release.
- **Update**　The app displays 1.1.27 and the CIA uses installation version 1088 (1.4.0). The 1.3.x and 1.2.x entries below document earlier previews.

## 1.3.7 · 2026-12-30

- 서랍 → PC에서 전후면 QR과 카메라 없는 여섯 자리 입력을 지원합니다. 기존 SD 등록과 재접속을 유지합니다.
- Switch cameras with X while scanning, or choose a PC and enter the six digits from Windows. Previous pairings and SD setup remain available.

## 1.3.6 · 표지 화면과 시계

재생 중 **메뉴 → 위 화면 → 표지**를 고르면 위 화면 한가운데에 표지가 정사각형으로 표시됩니다. 29가지 테마마다 양옆에 그림을 새로 그렸습니다. 시각, 배터리, 음량은 표지 옆에 표시됩니다. 메트로 FM의 음반 진열대와 스펙트로그램에서 달이 겹쳐 보이던 문제와 여러 테마의 장식 배치를 고쳤습니다.

**설정 → 화면 → 화면 보호기 → 물방울 시계**는 자동 멈춤을 예약하지 않아도 작동합니다. 위쪽 물통은 매분 60 눈금에서 시작하고 1초에 한 방울씩 떨어집니다. 자동 멈춤을 예약하면 남은 시간을 보여주고, 예약이 끝나면 다시 시각을 알려 줍니다. 넘김 시계와 물방울 시계, 아날로그 시계의 숫자도 새로 그렸습니다.

During playback choose **Menu → Upper screen → Cover**. The square cover sits in the centre. Each of the 29 themes has new illustrations on either side, with the time, battery and volume beside the cover. Metro FM now has a single moon over the shelves and spectrogram. Several other themes have clearer spacing around the decorations.

Choose **Settings → Screen → Screen saver → Water clock** with or without a sleep timer. The upper glass starts at 60 each minute and releases a drop every second. A sleep timer shows the remaining time. When it finishes the same water clock returns to the time of day. The flip clock, water clock and analogue clock have newly drawn numerals.

## 1.3.5 · Tracks and covers

목록에서 **선택**을 누르고 원하는 순서로 곡을 고릅니다. **재생**으로 바로 듣거나 **저장**으로 재생목록을 고릅니다. **새 목록**에 이름을 붙이면 고른 곡이 한 번에 담깁니다. 저장할 곳을 고르다가 B를 누르면 선택한 곡으로 돌아갑니다. 열린 재생목록은 **고치기**에서 손잡이를 끌거나 SELECT를 누른 채 ↑↓로 순서를 바꿉니다.

듣고 있는 곡에서 **메뉴 → 표지**를 엽니다. **곡 표지** 또는 **앨범 표지**의 **사진**을 눌러 사진첩에서 고릅니다. 자동으로 되돌리려면 같은 범위의 **자동**을 고릅니다. 원본 파일은 그대로 두며, 지정한 사진은 카드에 같은 경로로 남아 있어야 합니다. 일부 FLAC의 앞표지, 여러 그림 중 올바른 그림, 댓글 태그 안의 그림, 점진 JPEG 인식을 개선했습니다.

**메뉴 → 위 화면 → 스펙트로그램**에서는 오른쪽이 지금, 한 칸이 1초입니다. 아래쪽은 저음, 위쪽은 고음이며 색으로 세기를 표시합니다. 최근 8초를 보관하고 일시정지 중에는 멈춥니다. 곡과 앨범을 고르는 진열대와 분석 화면에는 테마별 배경이 따로 있습니다.

Tap **Select** in a list, then pick tracks in playback order. Tap **Play** to listen or **Save** to choose a playlist. Pick **New playlist** to name a new one. Press B while choosing the destination to return to the selection. Open a playlist for editing, then drag the handles or hold SELECT and press up or down to reorder it.

Open **Menu → Cover** for the playing song. Choose **Photos** for the song or album and select a photo. Choose **Auto** for that scope to remove the choice. Keep the image at the same location on the card. Fliptune leaves the original files untouched. The player now recognizes more FLAC covers, including front covers among multiple pictures, pictures in comments and progressive JPEGs.

In **Menu → Upper screen → Spectrogram**, the right edge is now. Each division is one second. Low frequencies are at the bottom, high frequencies at the top. Colour shows the strength of the signal. The last eight seconds freeze on pause. Each theme has its own backgrounds for the record shelves and the analyser.

## 1.3.4 · 2027 Edition

**첫빛 2027**은 새해 첫날 항구에서 부친 연하장입니다. 해가 뜬 바다를 돛단배가 건너고 우표를 눌러 재생합니다. **눈밤 2027**은 겨울 마을을 담은 스노글로브입니다. 눈 내리는 다리 위를 기차가 달립니다.

**Dawn 2027** is a New Year postcard. A sailboat crosses the harbour at sunrise. Press the postage stamp to play. **Snowfall 2027** is a snow globe with a clock tower and a train crossing the bridge.

Existing theme IDs are unchanged. The two new IDs are appended to the library.

## 1.3.3 Wheel Collection

- 펼침책이 재생 시간에 맞춰 여섯 구간을 달립니다. 곡을 바꿀 때만 책장을 넘기고, 계절과 하늘이 다른 장면을 네 장 더했습니다.
- 폴더 스카이의 객차 여섯 색이 양쪽으로 순환합니다. 기본 표지 네 가지와 테이프 덱의 릴, 유리창과 인쇄물을 다듬었습니다.
- 다이너 45, 매트릭스 MD, 메트로 FM, 스튜디오 11, 루나 XP, 비트 아케이드, 소다 비치, 크리스털, 스트라이드, 이온 웨이브의 재질과 세부 요소를 다듬었습니다. 테마 번호와 저장 형식은 유지됩니다.
- Pop-up Book follows a six-section route across eight scenes. Only a song change turns a page. Folder Sky cycles six cabin colours on two tracks and has four new cover prints.
- Refined the cassette deck and ten other themes. Existing theme numbers, settings, pairing and library files are preserved.

## 1.3.2 Wheel Collection

- The PC remote shows confirmed volume and mute, and enables controls reported by the Windows app. Windows 1.2.1-preview can receive commands without sharing song details.
- The HOME cassette opens, spins and rewinds at 30 distinct poses per second on the animation timeline. Install this CIA to update HOME.
- PC 리모컨이 PC 앱의 음량과 음소거 상태를 표시하고 실제로 쓸 수 있는 버튼을 켭니다. Windows 1.2.1 미리보기부터 곡 정보를 공유하지 않아도 조작할 수 있습니다.
- HOME에서 카세트가 열리고 음반이 돌다가 되감기는 동작을 초당 30장으로 구성했습니다. CIA를 설치해야 HOME에 반영됩니다.

## 1.3.1 Wheel Collection

- PC discovery, QR pairing and reconnect now handle a pending socket status that can persist after connection on Old and New 3DS. The worker verifies the peer before TLS. The log records the last failed network stage without addresses or pairing data.
- A compact animated HOME banner replaces the still image. Install the new CIA to update HOME. The title ID and card files are unchanged.
- PC 검색 후 연결, QR 등록 및 재접속 중 구형 및 New 3DS에서 연결이 끝나도 진행 중으로 남을 수 있는 상태를 처리합니다. PC를 확인한 뒤 TLS를 시작합니다. 실행 기록에는 주소와 등록 정보 없이 마지막으로 실패한 통신 단계가 남습니다.
- HOME 메뉴에 가벼운 카세트와 음반 애니메이션을 적용했습니다. 새 CIA를 설치해 주세요. 타이틀 ID와 카드 자료는 그대로 유지됩니다.

## 1.3.0 Wheel Collection

- New Nintendo 3DS, New Nintendo 3DS XL and New Nintendo 2DS XL can play Nintendo 64 USF and miniUSF tracks. Keep the matching .usflib beside the tracks. Playback depends on the program and available memory.
- New Nintendo 3DS·New Nintendo 3DS XL·New Nintendo 2DS XL에서 닌텐도 64의 USF와 miniUSF 곡을 재생합니다. miniUSF는 함께 제공된 .usflib 파일을 같은 폴더에 넣어 주세요. 일부 곡은 처리 속도나 메모리에 따라 재생이 어려울 수 있습니다.

- Wheel Black sits next to Wheel Classic on the first page. Saved themes and PC link IDs stay the same.
- 휠 블랙을 첫 페이지의 휠 클래식 바로 옆으로 옮겼습니다. 저장한 테마와 PC 연동 키는 그대로입니다.

## 1.2.2 Wheel Collection

- The Credits Room now has a full LP on a fixed turntable. Only the bus insert slides in from the side. The record spins at 33⅓ rpm while playing, holds its angle on pause and follows the reduced motion setting. The stylus follows playback and lifts on the way out.
- 크레딧 룸의 턴테이블을 아래 화면 오른쪽에 고정했습니다. 버스와 속지가 왼쪽에서 들어올 때도 음반 전체가 보입니다. 재생 중에는 음반이 분당 33⅓회 돌고 바늘이 안쪽으로 이동합니다. 일시정지하면 그 자리에서 회전이 멈춥니다.

## 1.2.1 Wheel Collection

- HOME now uses a static cassette and record image. The animated model is excluded from the CIA. Both launchers use the same short English name in every language.
- In Library or search results, choose **Select**, pick songs in order, then press **Play** or SELECT. The queue opens on the first song. **Save** keeps the order as a playlist. **Cancel** leaves the original queue in place.
- 같은 타이틀의 이전 CIA 위에 설치할 수 있습니다. HOME 배너를 정지 그림으로 바꾸고 실행 이름을 영문으로 통일했습니다.
- **목록 → 선택**에서 여러 곡을 고른 뒤 **재생** 또는 SELECT를 누르면 선택한 순서로 재생합니다. 대기열에서 **저장**을 누르면 재생목록으로 남습니다.

## 1.2.0 preview

- Choose **Settings → Controls** to turn on a compatible wired headset button. Click once to play or pause, twice for the next song and three times for the previous one. The microphone circuit supplies power for detection. The app never reads or saves its input for this feature.
- Pausing on unplug is on by default. With it off, playback can switch to the speakers while the console is open. Unplugging with the lid closed always pauses.
- Open **Wi-Fi · QR** on the Windows connection tab and choose **PC** in the drawer. The console can find nearby invitations or read the PC's QR code with X. Check the six digits and approve on the PC. Existing SD registrations still work.
- Give the PC a nickname in Windows. Search and approval show the PC's name and IP address, so two computers with the same name stay distinct.
- Added the new controls and connection instructions in all 58 languages. Physical headset and wireless compatibility still need testing on a console.

## 1.1.1

- The cassette and record on the HOME Menu face the screen throughout the animation. The title and the corners of the cassette fit inside the curved display area.
- Fixed flickering where the counter meets the back wall in the Credits Room. The brass trim, latch and small objects on the counter also have cleaner seams.
- The sign stays fixed to the back wall as you look around the Credits Room. The view settles when you hold the system still and keeps its angle when you replay the credits.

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

## 1.2.0 미리보기

- **설정 → 조작**에서 호환되는 유선 이어폰의 리모컨을 켤 수 있습니다. 한 번 누르면 재생·일시 정지, 두 번은 다음 곡, 세 번은 이전 곡입니다. 버튼 감지에 마이크 회로를 쓰며 이 기능으로 받은 소리를 앱이 읽거나 저장하지 않습니다.
- **이어폰 분리 시 멈춤**은 기본으로 켜져 있습니다. 끄면 본체를 열어 둔 동안 스피커로 이어 듣습니다. 덮은 채 이어폰을 빼면 항상 멈춥니다.
- Windows 연결 탭에서 **Wi-Fi · QR**을 켜고 서랍의 **PC**를 열면 등록할 PC를 자동으로 찾습니다. X로 QR을 읽어도 됩니다. 두 화면의 여섯 자리를 비교한 뒤 PC에서 승인하세요. 기존 SD 등록도 유지됩니다.
- Windows에서 PC 닉네임을 정할 수 있습니다. 3DS의 검색과 등록 확인 화면에 이름과 IP 주소가 함께 표시되어 같은 이름을 쓰는 컴퓨터도 구분할 수 있습니다.
- 새 설정과 등록 화면을 58개 언어에 반영했습니다. 실물 이어폰과 본체의 무선 연결은 아직 확인 중입니다.

## 1.1.1

- HOME 메뉴에서 카세트와 음반이 펼쳐지는 동안 정면을 향합니다. 곡선 모양의 표시 영역 안에 제목과 카세트 모서리가 들어오도록 크기와 위치를 조정했습니다.
- 크레딧 룸에서 오르골 뒤의 상판과 뒷벽이 만나는 부분이 깜빡이는 문제를 고쳤습니다. 오르골의 금속 장식, 걸쇠와 주변 소품의 겹치는 면도 정리했습니다.
- 간판을 뒷벽에 고정했습니다. 본체를 가만히 들고 있을 때의 미세한 떨림을 줄였고, 크레딧을 다시 재생해도 보고 있던 각도를 유지합니다.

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
