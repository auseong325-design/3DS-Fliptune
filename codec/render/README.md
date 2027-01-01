# 계산해서 내는 음악

악보나 게임 프로그램으로 된 곡을 연주한다. 파일에 소리가 들어 있지 않으므로 길이는 열어 봐야 안다.
출력은 32비트 좌우 쌍이다. 출처와 라이선스는 [SOURCES.md](SOURCES.md).

|번호|폴더|파일|무엇|
|---:|---|---|---|
|1|`xmp/`, `hively/`|mod xm s3m it mtm 669 med stm amf gdm ult uni asy imf okt stx far ptm dbm mmd mmd0–3 nst wow psm mdl umx rtm liq sfx dsm mt2 ahx hvl ims digi dtm mptm|트래커|
|2|`midi/`|mid midi rmi kar rcp r36 g36 g18 mus xmi hmi hmp|MIDI, Recomposer|
|3|`gme/`|nsf nsfe gbs spc hes ay sap kss|패미컴, 게임보이, 슈퍼패미컴, PC 엔진, 스펙트럼, 아타리, MSX|
|4|`vgm/`|vgm vgz gym s98 mdx ym vtx dro cmf|사운드 칩에 쓴 값의 기록|
|5|`sid/`|sid psid rsid|코모도어 64|
|7|`sdat/`|sdat sseq ncsf minincsf 2sf mini2sf|닌텐도 DS|
|8|`gsf/`|gsf minigsf|게임보이 어드밴스|
|9|`psf/`|psf minipsf|플레이스테이션 1|
|10|`usf/`|usf miniusf|New 3DS 전용, 닌텐도 64|
|11|[`atari/`](atari/README.md)|cmc cm3 cmr cms dmc dlt mpt mpd md1 md2 rmt tmc tm8 tm2|Atari 8비트|
|12|[`qsf/`](qsf/README.md)|qsf miniqsf|New 3DS 전용, Z80·SMP 구획만 사용|
|13|[`sega/`](sega/README.md)|ssf minissf|New 3DS 전용, 세가 새턴|
|14|[`sega/`](sega/README.md)|dsf minidsf|New 3DS 전용, 드림캐스트의 PSF 0x12|
|15|[`psf2/`](psf2/README.md)|psf2 minipsf2|New 3DS 전용, IOP·SPU2 일부 지원|

## DS·DSi판과 공유하는 시험

아래 두 명령은 3DS 저장소 루트에서 실행한다. 첫 명령은 원본 회귀 시험의 목록만 읽고 두 번째는 콘솔 음원 파일과 기대값만 만든다. 컴파일이나 디코더 실행은 없다. 별도 체크아웃에서는 첫 번째 경로를 DS·DSi의 `player/tests/formats` 폴더로 바꾼다.

```sh
ds=../../release-054/src/player/tests/formats
python3 -B codec/render/suite.py "$ds" --list mdx sap_more s98 xmi hvl
python3 -B tools/test_console_streams.py --ds-formats "$ds" --fixtures-only
```

실행 검증 시 `FT_DS_TESTS`에 위 폴더의 절대 경로를 지정하고 `bash codec/render/suite.sh mdx sap_more s98 xmi hvl`로 호스트와 ASan 시험을 실행한다. 기본 시험은 DS·DSi 기준 표본과 비교하고, `HERE=1`을 더하면 3DS의 32,728 Hz를 사용한다. 콘솔 녹음은 두 번째 명령의 `--fixtures-only`를 `--record /path/to/examples/record`로 바꿔 3DS 판독기의 출력과 비교한다.

- MDX의 9·16파트 악보는 PDX의 ADPCM 두 음을 동시에 낼 수 있다. 소프트웨어 LFO와 페이드는 근삿값이다.
- S98은 비압축 v1·v3와 v2 기기 표를 읽는다. 같은 칩을 두 개까지 쓰며 클록과 채널 마스크를 분리한다.
- SAP는 구형 M, COVOX D600과 R의 두 가지 헤더 끝을 읽는다. AHX와 HVL은 [합성기 설명](hively/README.md)의 기준값으로 대조한다.
- XMIDI는 XDIR가 있는 곡 목록과 바로 시작하는 FORM·CAT XMID를 읽는다. 중첩 유한 반복은 8단, 무한 반복은 한 구간까지다.


6은 비어 있다. SDAT 안의 스트림은 `crates/media/src/sdat.rs`가 STRM 디코더로 넘긴다. 확장자 목록은
`crates/media/src/render.rs`의 `TYPES`, 라이브러리가 읽는 제목과 가수는 `chips.rs`에 있다.

## 부르는 법

`render.h`가 전부다. `rnd_open_with` → `rnd_info` → `rnd_read`, `rnd_approach` → `rnd_close`. 한 스레드에서 부른다. 곡을
둘 이상 함께 열어도 서로 섞이지 않는다.

- 곡이 여럿인 파일은 `song`이 1부터의 번호다. 0이면 파일이 정한 첫 곡이고, 경로에는 `곡.nsf*3`으로 적는다.
- `rate`는 8000–96000. 칩이 내는 그대로 받으려면 32728이다. SPC는 32000, PSF는 44100, PSF2는 48000. 다르면 두 점 사이를 곧게 이어
  맞춘다.
- `budget`은 곡 하나가 쓰는 메모리의 한도다. 기본 32 MB. 넘으면 `RND_MEMORY`로 열리지 않는다.
- `why`에 열지 못한 까닭이 온다. 상함, 메모리 모자람, 옆 파일 없음, 지원하지 않음(칩이나 프로그램의 종류).
- 탐색은 `rnd_approach`를 1이 올 때까지 부른다. 0이면 아직 가는 중이라 그 사이에 그만두고 다른 곳으로 갈 수 있다. 소리를
  내지 않고 프로그램만 돌린 뒤 끝부분을 소리와 함께 돌려 필터와 메아리를 채운다.
  쉬지 않는 PSF·GSF 프로그램은 그래도 연주할 때의 8–9할을 계산한다. 지나온 곳은 남겨 두어 되돌아갈 때는 빠르다.
  `rnd_place`가 어디까지 왔는지 말하고, 화면은 그것을 `1:20까지 가는 중 · 41 %`로 보인다.
- 1–6은 파일 전체를 메모리로 받는다(8 MB까지, 압축된 VGM은 푼 크기도). 7부터는 `*self`를 열어 필요한 곳만 읽는다.

### 곁에 있는 파일

여는 동안에만 `open`으로 묻는다. 곡이 적어 둔 이름은 바이트 그대로 넘긴다. `ft_media::render::names`가 일본어·한국어·중국어
윈도우의 글자로 읽어 있는 파일을 찾고, `\`와 `/` 뒤의 하위 폴더까지 본다. 곡의 폴더 밖으로는 나가지 않는다.

|곡|찾는 것|
|---|---|
|MIDI|`곡.sf2`, 없으면 `soundfont.sf2`(곡의 폴더, `/3ds/Fliptune`, `/_dsimusic`, 카드 맨 위 차례)의 악기. 한 곡에 6 MB까지 쓰고 넘으면 악기의 표본을 줄인다. 곡 전용, 공통 파일 순으로 각각 SF2 다음에 SF3도 찾는다. SF3 모노 Vorbis는 임시 PCM 6 MiB까지 푼다. 없으면 `*bank`: 앱에 든 악기(`assets/midi.bank`)|
|NSF, HES, KSS 등|`곡.m3u`: 제목과 길이|
|SID|`Songlengths.md5`: 길이. 앱은 곡의 폴더부터 위로 올라가며 폴더와 그 안의 `DOCUMENTS`를 본다|
|SSEQ|`곡.sbnk`와 `곡.swar`, 아니면 `곡.sdat`, 아니면 이 악보가 든 폴더의 SDAT(`*0.sdat`–`*3.sdat`: 앞의 네 개)|
|2SF, NCSF, GSF, PSF, PSF2, USF, SSF, DSF, QSF|`_lib`, `_lib2` …에 적힌 이름|

### 길이

파일이나 곁의 파일이 말하면 그대로 쓴다. 되풀이하는 곳을 찾으면 두 번 연주하고 8초 동안 줄인다. VGM은 헤더에 적힌 횟수를
따른다(0x7E, 0x7F). 어느 쪽도 아니면 150초
뒤에 줄인다. 6초 동안 조용하면 끝난 것으로 본다.

## 드는 힘

`python3 cost.py`가 시험 곡의 ARM 명령을 QEMU로 센 값이다. 한 명령에 2.5사이클(ARCHITECTURE.md 2장)로 쳐서 구형의
268 MHz 가운데 몇 %인지 **어림한 값**이다. 기기에서 잰 값이 아니다. 여는 시간에는 카드에서 읽는 시간이 빠져 있다. 메모리는 시험 곡으로 잰 가장 큰 값이고, 1–6은 여기에 파일 크기가 더해진다.

|종류|보통|가장 무거운 시험 곡|여는 데|메모리|
|---|---:|---:|---:|---:|
|트래커|2 % (소리 1)|45 % (소리 32)|0.02 s|516 KB|
|MIDI|6 % (소리 1)|27 % (여러 악기의 곡), 18 % (16채널)|0.11 s|464 KB|
|NSF, GBS|2 %|2 %|0.00 s|552 KB|
|SPC|6 % (소리 1)|13 % (소리 8, 메아리)|0.01 s|1464 KB|
|VGM, GYM|3 % (PSG, PCM)|8 % (OPN2)|0.01 s|80 KB|
|SID|4 %|10 % (칩 셋)|0.06 s|1024 KB|
|SDAT, SSEQ, NCSF, 2SF|6 %|15 % (16트랙이 쉬지 않음)|0.07 s|148 KB|
|GSF, 닌텐도 표준 드라이버|2 %|6 % (메아리)|0.52 s|1512 KB|
|GSF, 다른 드라이버||**98 %** (쉬지 않는 프로그램)|0.05 s|1372 KB|
|PSF|21 % (메아리)|**86 %** (쉬지 않는 프로그램)|0.70 s|4012 KB|

### 구형에 벅찬 곡

GSF와 PSF는 게임의 프로그램을 한 명령씩 해석한다. DSi판에 있던 번역기는 가져오지 않았다. 앱은 실행하면서
코드를 만들지 않는다.

- GSF의 대다수가 쓰는 닌텐도의 표준 드라이버(MP2K)는 알아보고 우리 믹서로 바꾼다. 가볍다. 나머지 드라이버는 소리를 섞는
  일까지 해석하므로 구형에서 **끊길 수 있다**. 드라이버가 쉬는 시간이 길수록 낫다. 위의 98 %는 한 번도 쉬지 않는 가장
  나쁜 곡이다.
- PSF는 칩이 섞으므로 대개 20 %대다. 시퀀서가 음마다 많이 계산하거나 소리를 스스로 만드는 곡은 구형에서 끊길 수 있다.
- 트래커는 소리가 많이 겹치면 작은 소리부터 보간을 줄인다(`xmp/libxmp/mixer.c`의 `BUDGET`).

New 모델은 클록이 세 배이고 앱이 끊김을 보면 빠른 클록으로 바꾼다. 위의 곡 모두에 여유가 있을 것으로 보지만 기기에서 재지
않았다. 구형에서 계속 끊기면 앱이 그 곡이 무겁다고 알린다.

### 빠진 것

- [PSF2](psf2/README.md)의 전체 시스템 환경, EE 소프트웨어 합성, 블록 스트리밍, 일부 IOP 기능과 효과 설정
- 압축된 S98과 일부 v2 변형, HES 외부 CD-DA 트랙, AY의 ZXAYEMUL이 아닌 파일
- 14 MB가 넘는 GSF
- SID의 BASIC 곡, 6581 필터의 일그러짐
- VGM의 YM2608 리듬 음은 저작물이라 우리가 만든 소리로 대신한다

## 시험

```sh
bash codec/render/test.sh              # PC, ARM(qemu), 새니타이저가 같은 샘플을 내는가
bash codec/render/damage.sh sid sdat hostile
bash codec/render/suite.sh vgm sid     # DSi판의 시험으로 채점
python3 codec/render/cost.py psf       # 드는 힘과 메모리
bash codec/render/build.sh share                                  # 앱과 cargo가 찾는 PC용 라이브러리
```

- `fixtures.py`가 곡을 모두 만든다. 받은 곡이나 게임의 자료는 쓰지 않는다. `SONGS=폴더`를 주면 앱에서 들어 볼 파일도
  남긴다.
- `test.c`는 곡을 둘 열고 크기가 다른 조각으로 읽어 견주고, 2/3 지점으로 바로 뛴 소리와 거기까지 연주한 소리를 견준다.
  말한 길이와 실제 길이도 같아야 한다. 가장 큰 소리에 견준 차이는 0–0.6 %, SPC의 메아리는 1.6 %다. 4 %까지 나는 것은
  MIDI의 잔향과, PSG가 막 켜졌을 때 치우친 값이 가라앉는 동안이다.
- `damage.sh`는 파일과 곁의 파일을 망가뜨리고, 메모리를 모자라게 하고, 열린 것은 재생하고 탐색한다. `hostile`은 게임기
  프로그램이 밖을 읽고 쓰려는 경우다.
- `PLAY=1 host/test < 곡`은 곡 전체를 32비트로 낸다. DSi판 0.54의 PC 빌드와 이렇게 견주었다. 트래커와 SPC는 샘플까지
  같다. VGM, SID, SDAT, SSEQ, NCSF, 2SF, GSF, PSF는 반올림만큼(-59 dB 아래, DSi판은 16비트) 다르다. NSF와 GBS는 시작이
  8프레임 다르다. FM 칩은 DSi판의 줄인 방식 대신 하드웨어의 속도로 돈다.

## ZX Spectrum

PT3와 02TS는 첫 PT3의 제목과 작곡자를 UTF-8 또는 CP866으로 읽는다. 두 칩은 각자 반복하며 처음 한 바퀴가 긴 쪽을 두 번 재생한 뒤 음량을 줄인다.
최대 두 시간, 한 패턴에 256행, 한 채널의 한 행에 명령 64개까지 변환한다. 생성하는 VGM은 8 MiB 이하다.
PSG는 16바이트 머리말과 4바이트 머리말을 읽는다. MPEG-TS 영상은 그대로 영상 목록에 둔다.

PT3 and 02TS use UTF-8 or CP866 metadata from the first module. Each chip loops independently. The longer first pass determines which chip plays two passes before the fade.
Limits are two hours of PT3, 256 rows per pattern, 64 commands per channel row and 8 MiB of VGM.
PSG accepts both header lengths. MPEG transport streams stay in the film list.
`old_compare.py - path/to/ayumi` compares only the first tone of PT3 and PSG, not tracker effects or the dual arrangement.
PT3와 PSG는 ayumi로 첫 음만 대조했다. PT3는 별도로 ayfly로 매 프레임의 레지스터를 대조한다.
`python3 codec/render/zx_compare.py path/to/ayfly/src/libayfly/players` compares complete register
traces of generated PT3 arrangements, including mirrored patterns and two unequal streams.
Use the ayfly revision in NOTICES. To regenerate the packed editor data run
`python3 codec/render/zx_tables.py path/to/players/PT3Play.h`. No reference code is linked into the app.

두 번째 인자로 ZXTune r5112의 zxtune123 경로를 넘기면 FTC와 GTR도 비교한다. 출력 마지막 한 프레임은 빠져 있다.
Pass the path of zxtune123 r5112 as the second argument to zx_compare.py to check FTC and GTR as well.
The comparison covers the first 39 of 40 frames, since the exported dump stops one frame early.

AdPlug 2.4의 개발용 패키지와 libbinio를 개인 빌드 폴더에 푼 뒤 old.py, ad_compare.py 순으로 실행한다.
Run old.py and ad_compare.py after extracting the AdPlug 2.4 and libbinio packages as described in ad_compare.py.
The generated arrangements cover OPL writes in one pass, excluding the unused second bank reset on RAD 1 and the first repeated row in HSC and PSI.

## 옛 컴퓨터 형식의 별도 시험

프로젝트 루트에서 `bash codec/render/old.sh`로 직접 만든 입력 88개를 쓴다. 각 입력은 PC와 qemu-arm(arm11mpcore)의
출력을 대조하고 탐색을 시험한다. ASan과 UBSan을 켜고 입력별로 2,500개를 변형한다. 압축을 푼 VTX를 C에 넘긴다.
LH5 해제와 여러 곡이 든 XMI는 ft-media의 별도 시험이다. `python3 codec/render/old_compare.py`는 libopenmpt.so.0으로
IMS·DIGI·DTM·MPTM을 재생한다. NOTICES.md에 명시한 HivelyTracker의 Replayer_Windows 폴더 경로를 인자로 주면 AHX·HVL도
대조한다. 대조 범위는 첫 음이 지속되는 90 ms의 주파수이며, 효과와 전체 편곡의 일치 여부는 확인하지 않았다.

TFMX_REF에 비교용 libtfmxaudiodecoder 공유 라이브러리의 경로를 지정하면 Future Composer와 Hippel, TFHD의 첫 음과
TFMX 세 포장 방식의 전체 출력 일치 여부도 확인한다. `st_compare.py`의 인자는 SOURCES.md에 적은 Musashi 소스 폴더다.
SNDH와 SC68에서 각각 YM 쓰기 304회, 타이머 A에서 388회의 순서와 값이 맞았다. 이 시험은 인터럽트의 시각까지 비교하지 않는다.
Atari ST는 곡을 열 때 전용 RAM 1 MiB에서 재생 코드를 실행하고 레지스터 기록으로 변환한다. 호출당 65,536개, 곡당 1,200만 개의
68000 명령과 기록 8 MiB가 한도다. 재생 중의 수치는 이 초기 작업을 제외한다.

Set TFMX_REF to a private libtfmxaudiodecoder shared library for the first-note tests and the whole-output comparison of
the three TFMX wrappers. Pass the Musashi source folder from SOURCES.md to `st_compare.py`. Both SNDH and SC68 matched
304 YM writes, timer A matched 388. The comparison covers order and values only. Atari ST replay runs at open in 1 MiB
of private RAM, with at most 65,536 instructions per call, 12 million per tune and an 8 MiB register log. Playback costs
exclude this conversion.

|입력|초당 ARM 명령 수(백만)|추가한 ARM 오브젝트(바이트)|
|---|---:|---:|
|PT3, TS, PSG|2.8, 2.9, 2.8|20421 (ZX 공용)|
|PT1, PT2, STC, STP|6.8, 4.0, 4.0, 4.3|위와 공유|
|ASC, AS0, PSC, SQT, FTC, GTR|6.6, 6.6, 3.2, 4.1, 2.8, 2.8|위와 공유|
|S98 및 공용 VGM 변환|3.1|6707|
|MDX, PDX|10.0, 3.9|4245|
|YM6, YM3, VTX|2.8|1634|
|SAP R, S|2.1, 38.6|766|
|HES의 CD ADPCM|2.2|0|
|DRO, IMF, WLF, HSC|7.4|7056 (MKJ, KSM 포함)|
|MKJ, KSM, KSM 타악기|7.7, 7.4, 13.7|위와 공유|
|ROL, ROL 타악기|9.2, 12.7|4304|
|D00 1·4|7.7|5609|
|RIX, MKF|7.7|4740|
|SF3 MIDI|7.5|8037 (sf2.c 전체), compressed.c 공유|
|SNDH, MFP, SC68|2.8|75599|
|TFMX (MDAT, TFHD, TFMX-MOD)|1.4|6037|
|FC 1.3/1.4, Hippel, COSO|1.2|7852|
|SymMOD|2.5–2.6|4075|
|J2B / Galaxy AM, AMFF|2.4|4498|
|PLM, C67 PCM, DMF, AMS 1, GT2|2.4–2.5|13624 (dosmod_load.c)|
|MO3 PCM, delta, prediction, MP3, Vorbis|2.4|7116 + 1762 (compressed.c)|
|XAD Hypnosis, PSI, Flash|7.4, 16.8, 7.4|3041|
|RAD 1, RAD 2|6.3, 6.5|10895|
|LDS|7.3|8156|
|A2M 1·4, A2M 5·8, AMD, MAD, DFM|7.0, 8.0, 7.4, 6.8, 7.4|14747|
|CMF, CMF 리듬 모드|7.4, 16.7|2689|
|IT 호환 MPTM|2.4|0|
|MUS, XMI, HMP, HMI|7.4|3709|
|AHX, HVL|1.1|4108|
|IMS, DIGI, DTM|2.4, 2.5, 2.5|1552, 1727, 4527|

SAP는 기존 4475바이트를 뺀 값이다. Rust와 공용 진입점 변경, 링크 때 제거되는 코드는 반영하지 않았다.
CPU 사용률은 위 수에 2.5를 곱해 구형 268, New 804로 나눈 추정치다. 파일을 열 때와 화면, 다른 스레드의 비용은
제외한다. HES는 기존 MSM5205에 프로그램으로 표본을 올려 재생했다. 외부 CD의 오디오 트랙은 읽지 않는다.

New 기종의 별도 비용 시험에는 [Highly Theoretical](https://github.com/kode54/Highly_Theoretical/tree/2998a4bf550949cd2daee249e725a64462cf15e0/Core)
(GPLv3, Core/COPYING.txt)의 yam, arm, dcsound만 PC에서 사용했다. 앱에 넣지 않았다.
44.1 kHz에서 직접 만든 반복 파형을 16개와 32개 채널에 서로 다른 속도로 걸고, 첫 128프레임 이후 1024프레임을
계산했다. DSF용 AICA와 제자리 분기 중인 ARM 코어가 초당 194.8, 340.5백만 명령(60.6%, 105.9%)을 썼다.
SSF용 SCSP만으로 141.8, 296.7백만(44.1%, 92.3%)이었다. 이 값에는 68000이 빠졌다. 두 시험 모두 실제 곡이나
PSF 파일을 읽은 결과가 아니다. SSF와 DSF용 확장자는 등록하지 않았다.

`old_compare.py`의 두 번째 인자는 선택 사항이다. NOTICES.md의 ayumi 경로를 주면 S98·YM·YM3·VTX 시험에
사용한 발진기 설정과 같은 첫 음을 ayumi에 직접 지정해 주파수를 비교한다. 독립 파일 파싱 시험과 구분한다.
MPTM은 IT 호환 부분만 읽으며, CMF의 기본 악기 대신 자체 FM 음색을 쓴다. 리듬 모드는 탐색한 다음 타악기
소리가 처음부터 들었을 때와 다를 수 있다. YM 이름은 Atari ST, VTX 이름은 CP866으로 읽고 유효한 UTF-8을 우선한다.

`bash codec/render/packed_samples.sh`는 ffmpeg로 펄스를 압축해 앱과 같은 libdec를 붙여 검사한다. libopenmpt와 첫 음을 대조했다. MO3의 MP3는 164.5/164.5 Hz, Vorbis는 164.75/164.75 Hz다.

## New 3DS와 New 2DS XL의 USF

PSF 0x21의 음악 프로그램을 본체에서 실행한다. miniUSF 파일이 가리키는 공용 파일과 하위 폴더를 원래대로 유지한다.
곡 이름과 길이는 외부 파일을 열지 않고 읽는다. 재생할 때는 공용 파일부터 읽은 다음 곡마다 달라지는 부분을 덮어 쓴다.
실행에 필요한 저장 상태와 ROM의 사용 중인 페이지만 남기고 SD 파일은 닫는다.
폴더 이동이나 곡 전환으로 요청이 바뀌면 읽기와 연산을 중단할 수 있다. 뒤로 탐색할 때는 초기 상태부터 다시 계산한다.

곡마다 계산량과 필요한 메모리가 다르다. USF 렌더러의 할당 상한은 48 MiB이며 실행할 수 없는 프로그램은 건너뛴다.
실제 재생에 필요한 시간은 최초 초기화, 오디오 명령의 종류와 호출 빈도, 출력 주파수에 따라 다르다.
[재현 시험](../../tools/usf/README.md)은 직접 만든 신호로 ARM과 호스트의 재생, 탐색, 취소와 오류 복구를 검사한다.
개발용 호스트 라이브러리는 `bash codec/render/build.sh share`로 만든다. 콜백 구조가 달라져
`~/ctr/codec/host/render-127-v2/`에 설치한다. 개인 빌드의 `FT_RENDER_LIB`에는 같은 소스에서 만든 라이브러리를 지정한다.
