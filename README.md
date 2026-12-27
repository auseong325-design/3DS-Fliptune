# 3DS Fliptune

닌텐도 3DS에서 SD 카드의 음악을 듣는 홈브루 앱입니다. 이어폰을 꽂으면 본체를 덮은 채로도 듣고, 서랍에는 노래를 틀어 두고 만지는 장난감과 사진·책·동영상이 들어 있습니다.

[사용법](docs/GUIDE.ko.md) · [English](README.en.md)

![위 화면에는 앨범 표지, 아래 화면에는 곡 이름과 재생 단추](docs/images/ko/play.png)

| 앨범 | 가사 | 테마 |
| :---: | :---: | :---: |
| ![상자에서 앨범을 꺼내고 아래에서 곡을 고르는 화면](docs/images/ko/albums.png) | ![위 화면에 지금 부르는 줄이 뜬 가사](docs/images/ko/lyrics.png) | ![작은 그림으로 테마를 고르는 화면](docs/images/ko/themes.png) |

테마는 26종이고, 화면에 나오는 말은 58개 언어에서 고릅니다.

## 재생하는 것

- 음악 파일: MP3, AAC, FLAC, Ogg Vorbis, Opus, WMA, ALAC, APE, WavPack, Musepack, DSD, WAV
- 연주하는 파일: MIDI, MOD·XM·S3M·IT 같은 트래커, 옛 게임기와 컴퓨터의 음악(NSF, SPC, VGM, SID, GSF, PSF 등), 게임 안에 녹음된 음악(BRSTM, ADX 등)
- 묶음: CD 이미지(CUE, CHD), 앨범을 압축한 ZIP·7Z·RAR. 카드에 풀지 않고 앨범 한 장으로 보입니다.
- 서랍에서 여는 것: 사진, 전자책과 문서(EPUB, PDF, HWP 등), 만화(CBZ), 동영상(MP4, MKV, AVI 등)

찾는 확장자와 변환이 필요한 파일은 [사용법 끝](docs/GUIDE.ko.md#열리는-파일)에 적었습니다. 무거운 파일은 구형 3DS에서 끊기거나 재생하지 못합니다. 재생하지 못하면 까닭을 띄우고 다음 곡으로 넘어갑니다.

공개판은 음악 확장자 285종을 엽니다. 특허 문제로 일부 디코더를 뺐습니다. HE-AAC는 재생되지만 높은 소리가 빠져 둔하게 들리고, H.264 영상은 New 기종에서만 볼 수 있습니다. 빠진 형식은 [형식별 차이](docs/FORMATS.md#공개판과-전체판)에 적었습니다. 모든 디코더를 넣으려면 `FT_CODECS=all bash build-app.sh`로 직접 빌드합니다.

## 서랍

아래 화면 위쪽의 **서랍**을 누르면 나무 서랍이 열립니다. 카세트, 플로피 디스크, 일회용 카메라, 오르골, 스노 글로브 같은 장난감 열여섯 개와 크레용, 녹음기, 사진 봉투, 책, 비디오테이프, 달력이 있습니다. 하나를 톡 하면 손에 올라오고 B로 한 단계씩 돌아갑니다. 그린 그림과 찍은 사진, 만든 테이프도 서랍에 쌓입니다.

| 서랍 | 카세트 | 책 |
| :---: | :---: | :---: |
| ![장난감과 물건이 담긴 나무 서랍](docs/images/ko/drawer.png) | ![연필을 구멍에 끼운 카세트](docs/images/ko/cassette.png) | ![두 화면에 이어서 펼친 책](docs/images/ko/book.png) |

## 설치

[Luma3DS](https://github.com/LumaTeam/Luma3DS)가 설치된 본체에서 씁니다. 둘 중 하나만 넣으면 됩니다.

- **Homebrew Launcher에서 열기**: `fliptune.3dsx`를 카드의 `/3ds/fliptune/`에 넣습니다.
- **HOME 메뉴에서 열기**: `fliptune.cia`를 카드 아무 데나 두고 FBI 같은 설치 프로그램으로 설치합니다.

카드 맨 위에 `Music` 폴더를 만들고 앨범 하나를 넣어 보세요. **목록 → 앨범**에서 표지와 곡을 고르고 A를 누릅니다. 새 판을 넣을 때는 설정과 서랍이 든 `/3ds/Fliptune` 폴더를 지우지 마세요. DSP 펌웨어(`dspfirm.cdc`)는 필요 없습니다.

2026년 12월 26일에 구형 3DS XL과 New 3DS XL에서 시험판을 실행했습니다. 완성판은 PC와 Azahar에서만 시험했습니다. 2DS 계열은 아직 시험하지 않았고, `.cia`는 에뮬레이터에서만 확인했습니다. 설치하기 전에 카드의 중요한 파일을 PC에 복사해 두세요.

## 만들기

WSL이나 Linux의 리눅스 파일 시스템에서 만듭니다. 처음 복제했다면 최상위 폴더의 `BUILD.md`에서 도구 버전과 준비 명령을 확인하세요. devkitARM, libctru 2.7.0, citro3d, 3DS용 zlib, [rust-toolchain.toml](rust-toolchain.toml)에 적힌 Rust가 필요합니다. [libctru](https://github.com/devkitPro/libctru) 2.7.0 소스도 `~/ctr/libctru`에 둡니다. `~/ctr/libctru/libctru/source/services/csnd.c`를 빌드에 씁니다. [OpenDSP](https://github.com/Cellenseres/OpenDSP)는 커밋 `7302b7a`를 `~/ctr/opendsp`에 받아 `library` 폴더에서 `make`를 한 번 돌려 둡니다.

```sh
bash codec/fetch.sh        # 디코더 소스
./build-app.sh             # dist/fliptune.3dsx
bash tools/cia/get.sh      # .cia를 묶는 프로그램. 처음 한 번
./build-app.sh cia         # dist/fliptune.cia까지
```

`cargo test`는 PC에서 돌아갑니다. 소스의 짜임은 [ARCHITECTURE.md](docs/ARCHITECTURE.md), 에뮬레이터로 돌리는 법은 [tools/emu](tools/emu/README.md)에 있습니다. [probe](probe/README.md)는 플레이어를 만들기 전에 기기에서 무엇이 되는지 재던 앱입니다.

## 라이선스

[GPL-3.0-only](LICENSE)입니다. 함께 쓴 디코더, 글꼴, 소리와 그 라이선스는 [NOTICES.md](NOTICES.md)에 있습니다. 닌텐도와는 관계없는 개인이 만든 앱입니다.
