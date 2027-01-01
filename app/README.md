# 앱 만들고 돌려 보기

- libctru 2.7.0의 소스도 필요하다. 기본은 `~/ctr/libctru/libctru`이고, 다르면 `source/services/csnd.c`가 있는 쪽을 `CTR_LIBCTRU`로 정한다. 출력이 닫힐 때 남던 핸들을 이 앱에서만 고친다.
- 만들기: `./build-app.sh` → `dist/fliptune.3dsx`(사람이 쓰는 것)와 옆에 `.elf` `.map` `.sizes`. 약 1분. `./build-app.sh careful`은 넘침 검사와 소리 스레드의 메모리 요청 검사를 켠 `dist/fliptune-careful.3dsx`를 만든다. 시험은 이것으로 한다. 뒤에 `cia`를 붙이면 같은 프로그램으로 설치판도 만든다(아래).
- 카드: `python3 tools/clips/card.py --out ~/ctr/card` 로 만든 카드를 그대로 쓴다. 다른 카드는 `Music` 폴더가 든 폴더면 된다.
- 돌리기: `python tools/emu/emu.py run tools/emu/tour.txt --app dist/fliptune-careful.3dsx --card '~/ctr/card' --out shots/old --old` (New는 `--new`). 대본 쓰는 법은 [tools/emu/README.md](../tools/emu/README.md), 앱이 밖에 보이는 숫자는 `src/look.rs`.
- 탈이 나면: 결과 폴더의 `trouble.log`(앱이 적은 것)와 `azahar.log`. 얼마나 빠른지는 `measured.log`(`src/gauge.rs`, 뜻은 `docs/HARDWARE.md#measured`). 예외의 주소는 `arm-none-eabi-addr2line -fipe dist/fliptune-careful.elf <pc>`. `a thread stands still` 줄의 자리들도 같은 명령으로 읽는다(첫 수는 빼고, `docs/HARDWARE.md` §14).
- 콘솔에서만 되는 것과 그 까닭, 부르는 서비스 하나하나의 점검은 [docs/HARDWARE.md](../docs/HARDWARE.md) 13장에 있다.

## 설치판 (.cia)

| | `fliptune.3dsx` | `fliptune.cia` |
|---|---|---|
| 여는 곳 | Homebrew Launcher | HOME 메뉴의 아이콘 |
| 넣는 법 | 카드의 `3ds` 폴더에 복사 | FBI 같은 설치 앱에서 고르기. 카드에 설치된다 |
| 새 판 | 파일을 덮어쓰기 | 새 `.cia`를 그 위에 설치. 번호가 같으므로 새로 생기지 않고 바뀐다 |
| 없애기 | 파일 지우기 | 본체 설정 → 데이터 관리 → 닌텐도 3DS → 소프트웨어(System Settings → Data Management → Nintendo 3DS → Software), 또는 설치 앱 |
| 끝내면 | Homebrew Launcher | HOME 메뉴 |

둘은 같은 ELF, 그림, 파일에서 나오고 같은 메모리와 코어를 받는다. 커스텀 펌웨어(Luma3DS)가 있어야 하는 것도 같다.

- **내 자료**: 둘 다 카드의 `/3ds/Fliptune` 하나를 쓴다. 둘이 함께 있어도 설정, 보관함, 듣던 자리가 이어지고, 한쪽을 지워도 자료는 남는다(처음으로 돌리려면 이 폴더를 지운다). 동시에 켜질 수는 없다. 다만 판을 맞춰 둔다: 보관함의 형식이 다른 판을 번갈아 열면 열 때마다 카드를 다시 훑는다. 설정은 옛 판이 모르는 것도 지우지 않는다.
- **만들기**: 처음 한 번 `bash tools/cia/get.sh`(makerom, ctrtool, bannertool을 `~/ctr/tools/bin`에), 그 뒤 `./build-app.sh cia`. 같은 소스는 언제나 같은 바이트가 된다.
- **번호**: 타이틀 `000400000FBEA700`. 바꾸면 옛 판 옆에 따로 설치되므로 바꾸지 않는다. 타이틀 판은 `Cargo.toml`의 판에서 나온다. `a.b.c`가 `a×1024 + b×16 + c`라서 b는 63, c는 15까지다. `careful`로 만든 것도 번호가 같으니 사람에게 주지 않는다.
- **권한**: [app.rsf](app.rsf)는 Luma3DS가 `.3dsx`에 주는 조건을 따른다. 커널 호출, 서비스, 모듈은 `tools/cia/rsf.py`가 완성된 ELF에서 읽어 채운다. 새 서비스를 쓰기 시작해도 고칠 것이 없고, 표에 없는 이름이면 만들기가 멈추고 그 이름을 말한다. 에뮬레이터는 권한을 보지 않으므로 빠진 것은 여기서만 잡힌다.
- **확인**: 만들기 끝에 `tools/cia/check.py`가 `.cia`를 도로 풀어 판, 권한, 프로그램, 아이콘, 파일 하나하나를 원본과 대고, `tools/cia/banner.py`가 배너의 오프셋, 크기, 정렬, 그림, 소리를 읽는다. 이 도구들의 시험은 `python3 -m unittest discover -s tools/cia`. 에뮬레이터에 설치해 돌리기는 `emu.py run … --installed`.
- **HOME 선택 배너**는 R4 입체 카세트와 음반을 사용한다. 9개 부품이 하나의 256×256 텍스처를 공유하고 540틱 동안 한 번 움직인다. 9·45·57·69틱에 잠금쇠와 글자판 소리가 난다. 선택음은 32,728Hz 스테레오 PCM 72,000프레임이다. 일반 빌드는 `app/r4.cgfx`와 `app/r4.wav`를 읽는다. `FT_STATIC_BANNER=1 bash build-app.sh cia`로 기존 정지판과 기존 선택음이 든 복구판을 만든다.
- **실행 이름**은 본체의 모든 언어에서 `3DS Fliptune`, 긴 설명은 `3DS Fliptune Music Player`다. 빌드 도구가 3DSX와 CIA 안의 SMDH 16개 언어 칸을 각각 확인하고 설치용 모델의 크기와 SHA-256을 확인한다.
- **실행 화면**은 HOME이 읽는 ExeFS 로고와 앱이 그리는 인트로 B로 나뉜다. 앱은 화면 제어권을 얻는 즉시 양쪽을 검게 하고, 첫 화면 버퍼를 검게 초기화한 뒤 LCD를 켠다. `tools/cia/black.py`는 별도로 400×240과 320×240 검은 시작 화면의 DARC 원본을 만든다. 이 파일에는 HOME 인증이 없어 직접 설치할 수 없다. 기본 CIA는 기존 Homebrew 로고를 유지하며, 누락되거나 달라진 로고를 검사에서 거부한다.
