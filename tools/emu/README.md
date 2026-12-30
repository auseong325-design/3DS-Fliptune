# 3DS Fliptune · Azahar에서 돌리기

프로젝트 루트에서 Windows PowerShell로 실행한다. Python 3.12 x64와 NumPy·Pillow, WSL의 FFmpeg와 devkitARM이 필요하다. 상위 폴더에 전용 휴대용 Azahar 2127.1을 `emu/a/azahar.exe`로 준비한다.

~~~powershell
$p = 'python'
$e = 'tools/emu/emu.py'
& $p $e run tools/emu/smoke.txt --app dist/fliptune.3dsx --card '~/ctr/card' --out shots/old --old
& $p $e monkey --minutes 30 --seed 37 --new --lang en --depth 80 --copy a --out shots/long
& $p $e look hidSharedMem:u32 ft_look+16:u32 --at 5s --out shots/peek
& $p $e compare shots/desk shots/old --out shots/diff
& $p $e listen shots/old/audio.wav --reference tone.wav --at 0
& $p -m unittest discover -s tools/emu
~~~

- 기본값은 구형·한국어·평면·비어 있는 첫 사본·위 예시의 앱과 카드다. 카드는 시험용 폴더만 쓴다. C 드라이브의 빈 결과 폴더를 매번 새로 준다. 기본 사본 a는 포트 45987을 쓴다. 한 번에 한 실행만 연다. 별도 Windows 데스크톱에서 창을 열고 오디오 장치는 Null로 둔다. 가상 SD는 매번 복사하며 종료할 때 원래 설정과 언어를 돌려놓는다.
- `--model 3ds|3dsxl|2ds|new3ds|new3dsxl|new2dsxl`: 본체가 스스로 대는 기종 번호를 그 실행에서만 바꾼다(PC 연결의 그림이 이 번호를 따른다). `--lang`은 본체의 언어 열둘(`ja en fr de it es zh-Hans ko nl pt ru zh-Hant`)이고 지역도 함께 맞춘다. 처음 켤 때의 말은 이것을 따른다.
- `python tools/emu/toys.py`는 장난감 전부, `… pages`는 서랍의 쪽 전부, `… themes`는 테마 전부를 도는 대본을 쓴다.
- `--installed`: 앱 옆의 같은 이름 `.cia`를 그 실행의 카드에 설치하고 거기서 시작한다(HOME 메뉴에서 연 것과 같은 길). 심볼은 같은 `.elf`에서 읽는다. 카드는 끝나면 사라지므로 아무것도 남지 않는다. 구형의 진짜 메모리 한도(64 MB)는 이 길에서만 걸린다. `.3dsx`에는 Azahar가 96 MB를 준다. HOME 메뉴 자체와 배너는 에뮬레이터에 없다.
  이 옵션이 없어도 `trouble.log`와 `measured.log`의 머리에는 `cia`라고 적힌다. 플레이어는 런처가 넘겨주는 값으로 둘을 가리는데 에뮬레이터는 그 값을 주지 않는다. 본체에서는 홈브루 런처로 연 것이 `3dsx`로 적힌다(Luma3DS `loader/source/3dsx.c`)
- 한 줄에 한 동작. 예시는 [smoke.txt](smoke.txt), 모든 화면과 덮개·이어폰·소등·종료까지 한 번에 도는 것은 [tour.txt](tour.txt), 카메라·마이크를 노래와 함께 쓰며 HOME과 덮개를 오가는 것은 [senses.txt](senses.txt)(--sees 그림.png), 깨진 파일과 아주 길거나 다른 문자로 된 이름은 [odd.txt](odd.txt)(카드는 `tools/clips/odd.sh`). 버튼 셋에 쪽지·서랍·위 화면을 손으로 맡기고 눌러 보는 것은 [duties.txt](duties.txt). 시간은 ms, s, f(화면 한 장). 약 59.83 Hz로 올림하고 234 Hz HID 시계로 기다린다. 입력 뒤 두 장은 뗀다. `stroke x y x y … for 500ms`는 펜을 대고 그 자리들을 지나 긋는다. RPC와 캡처 중에도 시간이 간다. 실제 시작 시각은 events.jsonl의 frame을 본다. home과 back은 모두 HOME을 한 번 누르지만, 시스템 메뉴가 없는 Azahar 2127.1은 이것을 앱에 전하지 않는다(음악이 그대로 이어진다). 대신 careful 빌드의 away home과 away asleep이 libctru의 apt.c와 같은 순서로 2초 동안 HOME과 잠자기를 다녀온다: 훅, 화면을 그릴 권리, DSP까지 진짜이고 시스템에 묻는 것만 빠진다. 그 2초 안의 close는 HOME 메뉴에서 닫은 것과 같다([away.txt](away.txt)). 화면 끄기의 기본값은 1분이라, 그보다 오래 기다린 뒤의 첫 입력은 화면만 켠다. 긴 wait 뒤에는 `touch 160 120`을 한 번 먼저 넣는다. lid open|close, plug in|out, battery 0~5, charging 0~5, volume 0~63, slider 0~100(입체 손잡이. --depth를 준 실행에서만 두 눈의 그림이 찍힌다)은 앱의 ft_poke에 값을 써서 흉내 내므로 careful 빌드에서만 된다. chip late|stops는 그림 칩이 한 번 또는 잇달아 두 번 돌아오지 않는 것을 흉내 낸다([chip.txt](chip.txt)). 카드에 chip.bin이 남는다. [stop.txt](stop.txt)는 멈춘 채로 끝내고, 그 출력 폴더를 `--after`로 준 [again.txt](again.txt)가 그다음 시작(단순하게 그리는 판)이다. hang decoder|reader|sound|worker는 그 스레드의 다음 걸음이 끝나지 않는 것을, hang screens는 화면의 박자가 오지 않는 것을, hang card는 카드가 다시는 대답하지 않는 것을 흉내 낸다([hang.txt](hang.txt), [hang-reader.txt](hang-reader.txt), [hang-sound.txt](hang-sound.txt), [hang-card.txt](hang-card.txt)). slower pictures|decoder 0~99는 그림 한 장이나 풀기 한 걸음마다 그만큼의 계산(ms)을 더한다: 가장 바쁠 때 뒷일이 어떻게 되는지 본다. close는 HOME 메뉴의 “닫기”처럼 libctru의 aptFlags에 종료 요청을 적고, 앱이 스스로 사라질 때까지 기다린 시간을 events.jsonl의 closed_after에 남긴다. 그 뒤의 줄은 읽지 않는다. 이들은 monkey가 쓰지 않는다.
- 어긋난 일(검사용 빌드): `card full`은 카드에 쓸 자리가 없는 척, `card out`은 카드를 뽑은 척하고 `card in`이 되돌린다. `camera refuses`는 본체가 카메라를 내주지 않는 척하고 `camera obeys`가 되돌린다.
- shot 이름마다 -top.png(왼눈), -bottom.png, 입체에서 -right.png. 같은 이름끼리 RGB 절댓값 차이와 바뀐 점 수·최댓값·평균을 남긴다. 파일이나 크기가 다르거나 한 채널이라도 --tolerance(기본 0)를 넘으면 종료 코드 1이다.
- audio.wav는 영상 덤프의 32,728 Hz 스테레오 PCM이다. DSP가 출력을 안 낸 구간은 파일에서 빠질 수 있다. 0프레임은 audio.log에 적는다. listen은 3 ms 이상 무음(DSP의 한 박자는 4.9 ms다), 약 5 ms 조각 반복, 급격한 변화 후보를 프레임 번호로 보인다. --reference는 ~/ctr/clips/manifest.json의 파일명, --at는 녹음에서 그 신호가 시작하는 초다. 기준 디코드의 앞뒤 여분을 빼고 125 ms마다 주파수 봉우리의 차이를 센트로 잰다. 무음·박자·시험 펄스나 시작점 오차도 잡힌다. 에뮬레이터의 DSP, 속도, 덤프 누락과 실기 끊김을 구별하려면 앱의 gaps와 실기 녹음도 필요하다.
- --dsp는 OpenDSP 프로그램 자체를 흉내 DSP에서 돌린다. 없으면 Azahar가 DSP의 일을 대신해서 우리 펌웨어는 한 줄도 돌지 않고, 줄을 비운 뒤 다시 시작할 때 앞 소리의 두 표본이 남는 등 실제와 다르다. 소리의 이음매는 --dsp로 본다. CSND(47.6 kHz)는 어느 쪽에서도 소리가 난다. 2127.1에서 같은 곡의 크기가 DSP와 같았다.
- 같은 빌드의 ELF를 옆에 놓거나 --elf로 지정한다. look은 심볼[+바이트]:u8/u16/u32/u64/i8/i16/i32/i64/f32를 읽는다. 인수를 빼면 ft_look을 읽는다. 형식은 `app/src/look.rs`에 있고 작은 자리부터 u32 아홉 개(frames, page, song, position_ms, gaps, free_bytes, trouble, playing, heartbeat), 이어서 UTF-8 title[128]이다. heartbeat는 그리지 않을 때도 메인 루프에서 갱신한다. expect playing, expect title 첫 곡, expect gaps 0처럼 검사한다.
- monkey는 시작과 매분 화면을 찍고 상태 저장 완료를 확인한다. 메인 루프 8초 정지(ft_look 필요), HID 시계 6초 정지, 예외나 프로세스 종료 때 멈춘다. run.json에 실행 조건과 앱 해시, last.txt에 마지막 저장 뒤 최대 200동작, events.jsonl에 전체를 남긴다. 같은 사본·앱·카드·옵션으로 run 경로/last.txt --load 경로/checkpoint.cst를 쓴다. 상태에 SD 절대 경로가 들어 있어 사본을 바꿀 수 없다. saved에 보관한 앱 폴더를 덧씌우며, 열려 있던 파일과 시점까지 똑같이 복원되지는 않는다. Azahar가 상태를 불러올 때 영상 덤프와 충돌해 --load에서는 WAV를 만들지 않는다. 예외가 있으면 azahar.log와 trouble.log에서 레지스터를 찾아 crash.txt에 함수와 위치를 붙인다. 중단된 덤프는 끝이 잘릴 수 있다.

## 상태를 기다리는 순회

`expect playing within 3s`처럼 끝에 `within 시간`을 붙이면 HID 시계로 그 시간 안에 조건이 맞는 첫 순간에 다음 줄로 간다. 붙이지 않은 `expect`는 그 자리에서 검사한다. `expect seen changes within 5s`는 새 파인더 그림을, `expect heartbeat changes within 5s`는 다음 메인 루프를 기다린다. 검사 빌드의 `away` 값은 HOME 준비가 끝나면 1, 잠들면 2, 돌아오면 0이다. `exposures`는 일반 사진 촬영을 시작한 횟수이고, `shots`는 흑백도 포함해 성공한 횟수다.

`mark`는 현재 재생 위치를 기억한다. `expect position_ms start within 5s`는 곡의 첫 3초 안으로 돌아왔는지 확인한다. `expect position_ms -2000 within 60s`와 `expect position_ms +2000 within 8s`는 기억한 위치의 2초 전과 2초 후까지 재생되기를 기다린다.

## 소등과 깨우기

검사용 빌드에서 `wake.txt`를 `--new`와 `--old --installed`로 각각 실행한다. 짧은 시험 재생목록이 덮개를 닫는 순간에 끝나지 않게 재생 화면의 전체 반복을 먼저 켠다. 처음부터 설정한 가상 카드를 쓴다. `lcd model`은 해당 실행에서만 켜는 모의 응답으로, `lcd miss`는 한 번, `lcd stuck`은 세 번 점등 요청에 성공이라고 답하고 실제 상태를 바꾸지 않는다. 첫 터치에서 페이지와 재생을 유지하고, 다음에는 HOME 전까지 전체 점등 경로가 작동하는지 본다. 이 모형의 `expect lcd 7`은 양쪽 램프와 패널을 뜻한다. Azahar 자체는 물리 점등을 확인해 주지 않는다.

`forced-sleep.txt`는 이어폰으로 재생 중 덮개를 닫고, 평소에는 앱이 허용하지 않을 절전을 강제로 보낸다. 음악이 일시 정지되고 A로 다시 재생되며, 앱이 응답한 채 닫히는지 본다. 이 시험의 성공은 DSP를 열거나 닫는 바로 그 순간의 동시 요청까지 보증하지 않는다.

### 유선 이어폰

`headset on|off`와 `autopause on|off`는 설정 화면과 같은 경로로 리모컨과 분리 정책을 바꾼다. `remote up|down|missing|real`은 각각 버튼을 뗀 상태, 누른 상태, 서비스 실패, 실제 서비스 호출을 뜻한다. 1.2.0부터의 careful 빌드에서만 단자 입력을 흉내 낸다. `headset.txt`는 긴 시험 곡이 있는 한 번 사용한 카드로 시작해 비활성 상태, 켜기, 재생·일시 정지, 덮개, 재연결과 스피커 정책을 확인한다. 실물 접점 시험은 별도로 한다.
