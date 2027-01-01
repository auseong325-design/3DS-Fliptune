# 플레이어 디코더

기본값은 `FT_CODECS=free`다. [지원 형식](../docs/FORMATS.md#공개판과-전체판)에서 세 구성을 비교할 수 있다. 개인용 `FT_CODECS=audio`는 HE-AAC의 고음·스테레오와 WMA Pro·Lossless를 추가한다. 전체판은 `FT_CODECS=all bash build-app.sh`로 만든다. 아래의 이전 측정값과 비교 시험은 전체판 기준이다.

The default is `FT_CODECS=free`. The local `audio` edition restores HE-AAC SBR/PS and WMA Pro/Lossless. Set `FT_CODECS=all` for the [full decoder set](../docs/FORMATS.md#public-and-full-builds) used for the historical measurements below. `free.py` prepares separate FFmpeg sources for `free` and `audio`. Both omit AAC-LD, ELD, USAC and enhanced AC-3. Only `free` removes SBR and PS. The original sources stay intact.

`tools/codecs.py`는 링크한 공개판에서 빠져야 할 심벌을 찾는다. AC-3의 옵션과 결합 대역 표, WMV 1·2의 VLC, SVQ3·RealVideo·VP8이 공유하는 예측·변환·픽셀 연산과 표는 남는다.

`tools/codecs.py` checks the linked public executable. Its list of shared symbols covers AC-3’s options and coupling bands, the VLCs for WMV 1 and 2, and prediction, transform, pixel operations and tables used by SVQ3, RealVideo and VP8.

`ft_codec::Libs`는 Cook에서만 쓴다. PCM은 ft-media에 맡긴다. PC는
3DS도 `codec/build.sh`가 만든 `~/ctr/codec/lib/<host|arm|asan>-<free|all>-<합>/`에서
찾는다. 합은 소스와 스크립트에서 나오므로 소스가 바뀌면 다른 폴더가 되고,
없으면 그 자리에서 만든다(30초 안팎, 처음은 몇 분). 옛 디코더가 링크되는
일은 없다. `FT_CODEC_LIB`로 경로를 정할 수도 있다. FFmpeg 소스가 없는 경우 `NATIVE == false`이며 압축 형식을 열 때
Unsupported가 온다. C를 직접 부르는 쪽도 한 스레드에서만 쓴다.

## 앞뒤 자르기와 탐색

`dec_packet`은 완전한 패킷 하나를 받아 자르기 전 좌우 쌍 개수를 돌려준다.
시작점과 길이는 **출력** 속도의 프레임 수다. Cook에서 한 번만 자른다.
아래는 `cd codec && python3 timeline.py --all`로 시험 파일의 패킷을
ffprobe로 꺼내 잰 값이다. 준비는 세 패킷 뒤 1/3 지점까지 건너뛰고 flush한 뒤 연속 출력과 비교해
전 구간 차이가 -100 dBFS 이내가 될 때까지 버린 패킷 수다. MP3만 16비트
한 단계까지 허용했다. 임의 파일의 보장값은 아니다.

|형식·시험 파일|첫 출력|시작점|준비|ARM 힙 / 스택 B|
|---|---:|---|---:|---:|
|MP3 cbr128|1152|Xing 제외, LAME 576 + 529 = 1105|2|45056 / 13656|
|MP3 mpeg2|576|1105|3|40960 / 13656|
|AAC-LC smpb|1024|1024|1|696320 / 17988|
|AAC-LC adts|1024|측정 1024, 기록 없으면 자르지 않음|1|696320 / 17044|
|HE-AAC he|2048|2529 × 2 = 5058|미수렴|692224 / 17988|
|HE-AAC v2 hev2|2048|3553 × 2 = 7106|3|692224 / 17988|
|Opus 96|960|OpusHead pre-skip 312|1|77824 / 15884|
|Vorbis q3|0|0, 이어서 128·576|1|622592 / 15708|
|FLAC cd|4608|0|0|73728 / 836|
|FLAC eight|4608|0|0|290816 / 836|
|ALAC alac24|4096|0|0|126976 / 860|
|PCM|바이트 수 ÷ 프레임 너비|0|0|C 미사용|

- LAME의 끝 패딩에서는 529를 뺀다. 예시 1529 → 1000. 길이는 오디오
  패킷 전체에서 원래 delay와 padding을 뺀 값이다. 탐색은 비트 저장소까지
  거슬러 올라가 준비한다. 고정소수점 디더가 다시 시작해 1단계 차이가 남는다.
- AAC는 edit list나 iTunSMPB 중 하나만 쓴다. FDK 두 시험 파일의 iTunSMPB는
  코어 속도 22050 단위다. 길이도 66340 × 2다. 첫 펄스의 최대점은 각각
  5057·7104로 메타데이터와 조금 다르다. Apple 인코더 자체는 시험하지 않았다.
  HE v1은 준비 4패킷 후에도 최대 0.0301 FS 차이가 남았다. 임의 탐색에서
  연속 재생과 정확히 같아야 하면 새 문맥으로 처음부터 디코딩한다.
  SBR 헤더·잡음 상태에 따라 준비 길이가 달라지므로 헤더 전부터 읽는다.
- Opus는 48 kHz에서 탐색 전 최소 3840프레임을 준비한다. gain은 C에서
  적용한다. Vorbis는 직전 패킷을 먼저 넣는다. Ogg의 마지막 granule로 끝낸다.
- 손상 시 음수가 오거나 일부를 복구해 정상 길이가 올 수 있다. 0은 준비 중에도
  나온다. 실패한 패킷은 다시 보내지 않는다. C가 FFmpeg 입력과 부가 자료를
  복사하고 AV_INPUT_BUFFER_PADDING_SIZE만큼 0을 붙인다. 패킷 2 MiB, 부가 자료 1 MiB,
  FFmpeg의 기본 출력 한도는 채널 합산 131072샘플이다. 최대 192 kHz 모노·스테레오에서
  TTA는 고정 블록 하나(최대 채널당 200620샘플), WavPack PCM은 채널당 최대
  131072샘플까지 허용한다. 실제로는 파일의 주파수와 채널 수에 맞춰 제한한다.
  헤더와 8채널까지의 배치를 확인한다. 압축 블록이 본체의 읽기 버퍼 한도를 넘으면
  재생을 시작하지 않는다.
  중앙과 서라운드는 0.7071, LFE는 0, 큰 쪽 가중치 합으로 양쪽을 나눈다.
  `dec_clipped`는 float에서 i32로 바꿀 때 포화된 샘플의 누계다.
- 열 때 문맥과 부가 자료, 첫 패킷에서 출력 풀, 더 큰 패킷에서 입력 버퍼,
  매번 참조·프레임 관리에 힙을 쓴다. Opus 출력은 열 때 잡는다. 이 표는
  QEMU의 newlib 힙 확장 최대치와 칠한 스택 기준이다. 호출자 버퍼와 BSS는
  별도다. Cook 스택은 64 KiB 이상으로 잡고 앱을 연결한 뒤 다시 잰다.

## 시험 명령

기존 패킷은 `bash test.sh --verify`로 PC·ARM의 프레임 수와 CRC를 각각
확인하고 ASan에서 짧은 입력과 변조를 시험한다. `python3 timeline.py --all`
뒤 `bash damage.sh clips/{mp3,heaac,opus,flac}.fpk ~/ctr/codec/{q3.ogg,alac24.m4a,smpb.m4a}.fpk`
는 파일당 변조 10만 건이다. ASan 통과는 모든 손상 파일에 대한 보장이 아니다.

## 크기

앱에 들어가는 것만 남긴다. 고정된 소스는 그대로 두고 `small.sh`가 사본만 고친다.
변환표는 쓰는 크기까지만, float만 만든다. `quiet.h`는 로그 호출과 그 문장을 컴파일러가 버리게 한다. 부르는 곳이 실제로 닿지 않는
exif·sha·eval·pixdesc 등은 `small.c`가 거절로 답한다. 영상은 `video/small.sh`에서 8비트 H.264만 남기고(10비트는 전과 같이 거절),
큰 표 넷은 영상이 열려 있는 동안만 힙에 둔다(`video/room.h`). 영상은 -O3 대신 -O2다. 명령은 조금 늘지만 16 KB 명령 캐시에 드는
줄이 크게 준다.

디코더를 고친 뒤에는 `ab.sh`로 옛것과 새것을 견준다. 같은 소리와 화면인지, 명령과 캐시 줄이 얼마나 다른지 나온다. 주기는 추정이다.

## 2단계 형식

`dec.h`의 9번부터다. 공용 `Codec`의 번호를 따른다. 한 패킷에서 소리가 여러 번 나올 수 있어
`dec_more(d,0,…)`를 0까지 부르고, 파일 끝에서 `dec_more(d,1,…)`를 0까지 부른다. 엔진에서는 `Decoder::piece`가 한 번에
받을 프레임 수를 알리고 `more`와 `end`가 그 두 호출이다. APE는 4608, Musepack 8은 1152, WMA Pro는 8192프레임씩 받으므로
29만 프레임짜리 APE 패킷도 출력 버퍼는 37 KB다. WMA가 물고 있던 마지막 블록은 `end`로 나온다.
APE·WMA·ADPCM·ATRAC3 계열은 extra 앞에 block_align, bits_per_coded_sample, bit_rate를 각각 u32 LE로 붙인다.
Rust는 APE 6바이트 extra와 Stream.bits를 이 형식으로 조합한다. 나머지는 FFmpeg extradata 그대로다.

용량은 2단계를 더할 때(2026-12-24) 잰 링크 크기의 증가다. 1단계(text 1214560, BSS 1623480)에
하나씩 더했고 공통 코드가 있어 합산하면 안 된다. 전부 넣으면 text 505 KB, BSS 121 KB, 합해서 **626 KB**가 는다.
힙과 스택은 파일 하나를 끝까지 푼 최대치, 명령 수는 음악 1초에 드는 백만 개다(`cost.py`, 아래). 비율은 **추정**이다.

|번호·형식|증가 KB (text + BSS)|힙 KB / 스택 B|시험 파일|백만 명령/초|268 MHz의 %|804 MHz의 %|
|---|---:|---:|---|---:|---:|---:|
|9 TTA|5|632 / 652|44.1 kHz 16비트|23.0|21|7|
||||44.1 kHz 24비트|26.8|24|8|
|10 WavPack|28|504 / 772|44.1 kHz 24비트|36.4|33|11|
||||48 kHz float|50.8|45|15|
|11 APE|34|536 / 5280|Fast (1000)|62.0|56|19|
||||Normal (2000)|74.3|67|22|
||||High (3000)|85.4|77|26|
||||Extra High (4000)|146|131|44|
||||Insane (5000)|약 500¹|약 450|약 150|
|12 Musepack 7|12 + 31|76 / 12632|44.1 kHz|10.0|9|3|
|13 Musepack 8|21 + 37|104 / 12888|44.1 kHz|10.4|9|3|
|14 TAK|27|196 / 1608|44.1 kHz 16비트|27.7|25|8|
|15 AC-3|73 + 5²|256 / 15772|44.1 kHz 스테레오|11.6|10|3|
|||284 / 15772|44.1 kHz 5.1|36.3|33|11|
|16 E-AC-3|73 + 5²|256 / 15772|48 kHz 스테레오|11.7|11|4|
|18 AMR-NB|57|20 / 2976|8 kHz|5.2|5|2|
|19 AMR-WB|52|28 / 3272|16 kHz|17.4|16|5|
|20 Speex|30|52 / 4964|32 kHz|14.4|13|4|
|24·25 WMA 1·2|41²|276 / 17964|44.1 kHz|10.8|10|3|
|26 WMA Pro|38 + 38|688 / 15852|44.1 kHz 스테레오|13.4|12|4|
|||724 / 15852|48 kHz 5.1|39.4|35|12|
|27 WMA Lossless|24|884 / 820|44.1 kHz 16비트|64.7|58|19|
|28 WMA Voice|70 + 1|36 / 18052|16 kHz|21.5|19|6|
|21~23 DSD 2.8 MHz|C 없음|힙 약 10|DSF / DFF|42.3 / 49.8|38 / 45|13 / 15|
|21~23 DSD 5.6 MHz|C 없음|힙 약 16|DSF / DFF|67.9 / 84.1|61 / 75|20 / 25|
|WavPack의 DSD 2.8 MHz, 푸는 데만|(10에 든다)|288 / 772|빠르게 묶음|86.9|78|26|
||||강하게 묶음 (`-h`)|417|**373**|**124**|

¹ High와 Extra High의 차이를 필터 길이(1552탭)로 늘려 계산했다. ² 두 형식이 같은 코드를 쓴다.
3000 이상의 APE는 같은 비트를 더 긴 필터로 푼 것이다. 소리는 아니지만 하는 일의 양은 같다.

### 드문 형식 (2026-12-26)

DTS core와 `dec.h`의 29번부터다. extra 앞에 언제나 세 단어(블록 바이트, 비트 수와 ADPCM 종류, 초당 비트)가 붙는다. 큰 변환표는 `more.sh`가
전역에서 꺼내 파일이 열려 있는 동안만 힙에 둔다(`sound_room.h`). 그래서 늘 차지하는 것은 코드와 상수뿐이다. 증가는 하나씩 더해 잰 KB
(코드·상수 + 변수)이고 공통 코드가 있어 합산하면 안 된다. 명령 수는 `cost.py`, 비율은 **추정**이며 속도 변환은 빠져 있다.

|형식|증가 KB|힙 KB|백만 명령/초|268 MHz의 %|804 MHz의 %|
|---|---:|---:|---:|---:|---:|
|DTS core 스테레오 / 5.1|258 + 0|224 / 232|21 / 60|19 / 55|6 / 18|
|TrueHD·MLP의 스테레오|76 + 8|44|20–29|18–26|6–9|
|ATRAC1 / ATRAC3 / ATRAC3+|2 / 0 / 62|128 / 100 / 840|28 / 35 / 21–26|25 / 31 / 19–23|8 / 10 / 6–8|
|XMA 2 / xWMA|5 / 0|6016 / 480|16–17 / 11|14–15 / 10|5 / 3|
|QDMC|64|1928|23|20|7|
|MPEG-4 ALS|33|60|15|13|4|
|QOA|1|40|4–6|3–6|1–2|
|TwinVQ 22 kHz 모노|197|200|3.7|3|1|
|RALF|104|6270|13|11|4|
|RKA³|10|1532|69|62|21|
|Bonk³ 무손실 / 손실, 필터 512탭|5|772|54 / 468|48 / **419**|16 / **140**|
|OSQ / Shorten / WavArc / ACM³|5 / 14 / 11 / 7|36 / 56 / 44–56 / 544|23 / 11 / 10–19 / 13|21 / 10 / 9–17 / 12|7 / 3 / 3–6 / 4|
|G.729 / iLBC / EVRC (8 kHz)³|16 / 24 / 33|12 / 16 / 12|10 / 6 / 10|9 / 5 / 9|3 / 2 / 3|
|Cook / QDesign 2|16 / 39|328 / 296|17 / 28|15 / 25|5 / 8|
|Sipr|28|20|3–6|3–5|1–2|
|14.4 / 28.8 / G.728|17 / 5 / 5|84 / 8 / 28|1.7 / 9 / 18|2 / 8 / 16|1 / 3 / 5|
|GSM / G.722 / G.723.1 / DSS / QCELP|10 / 2 / 34 / 10 / 13|8–20|1.4–5.5|1–5|0–2|
|SBC / aptX·HD|13 / 9|12 / 20|33 / 63|30 / **57**|10 / 19|
|MACE 3 / 6|3|12|6 / 5|6 / 5|2|
|ADPCM 39종|약 30|8–28|0.4–7|0–6|0–2|
|AAC Main 5.1 / LD 5.1 / ELD 스테레오|0|2908 / 2360 / 676|54 / 33 / 14|49 / 30 / 13|16 / 10 / 4|

³ 증가가 아니라 오브젝트의 크기다. RKA와 Bonk는 나눗셈과 필터를 `rare.h`·`rare.S`로 바꾼 뒤의 값이다(전에는 110 %, 64 %와 721 %). Bonk의
부하는 필터 탭에 비례해서 `work.rs`가 파일마다 어림한다. ATRAC9 27, HCA 7, Nellymoser 3 KB는 크기만 쟀다.

넣지 않은 것: MetaSound(표 251 KB, 파일을 구하지 못함), DTS의 XLL과 Express, DST(한 비트에 약 100명령이라 New에서도 제때 못 푼다는
추정), xHE-AAC(특허. FFmpeg의 그 코드 54 KB는 `more.sh`가 뺀다).

`broken.sh`는 실제 파일과 `crates/media/src/rare.rs`가 만든 파일을 Rust가 읽어 준 그대로 싸서, 바꾼 패킷을 ASan 아래의 디코더에 넣는다.

### 어느 본체에서 되나 (추정)

디코딩 뒤에 속도 변환이 더 든다. 44.1 kHz에서 약 7%, 88.2 kHz(DSD)에서 약 12%다(268 MHz 기준).

- 옛 본체(268 MHz): APE Extra High와 Insane은 못 따라간다. Extra High는 재생하되 두 번째 끊김부터 소리를 1초 넘게 모은 뒤
  이어서 낸다(4초쯤 나고 1.5초 쉰다). 0.3초마다 더듬지 않고 버튼도 바로 듣는다. DSD 5.6 MHz는 변환까지 73~87%라 화면을 그릴 틈이 거의 없다.
  APE High와 Normal, WMA Lossless는 65~85%로 빠듯하다. 나머지는 된다.
- New(804 MHz): APE Insane만 안 된다. 그래서 Insane은 어디서나 "지원하지 않는 형식"으로 거절한다.
- APE는 덩어리 가운데부터 풀 수 없다. 덩어리는 High까지 1.7초, Extra High(와 3.98보다 옛 파일)는 6.7초다. 그 끝 가까이로 뛰면
  앞을 모두 먼저 풀어야 해서 소리가 늦게 난다. 옛 본체의 High에서 최대 1.3초, New의 Extra High에서 최대 3초쯤이다(추정).
- DSD는 카드도 많이 읽는다. 5.6 MHz는 초당 1.4 MB라서 옛 본체의 3 MB 버퍼가 약 2초, New의 10 MB가 약 7초를 버틴다.
  카드가 그보다 오래 멈추면 소리가 끊긴다.
- 11.3 MHz(DSD256)는 받지 않는다.

### DSD에서 PCM으로

`rs/src/dsd.rs`가 전부 한다. 1비트 8개씩 표에서 찾아 더하는 FIR로 176.4 kHz까지(2.8 MHz는 96탭, 5.6 MHz는 192탭),
이어 23탭 반대역 필터로 88.2 kHz까지 내린다. 44.1 kHz로 가는 마지막 급한 자름은 어차피 도는 엔진의 속도 변환이 맡는다.
0~20 kHz에서 -85 dB 안으로 평탄하고, 그리로 접혀 드는 대역은 -100 dB 아래다. 계수는 `python3 dsd.py`가 만든다.
필터의 반은 비트 순서를 뒤집은 같은 표를 읽어 표가 6 KB(5.6 MHz는 12 KB)로 캐시에 든다.

### ARM용으로 바꾼 것

`arm.sh`가 빌드 폴더의 사본에서만 바꾼다. APE와 WMA Lossless의 긴 필터를 ARMv6의 두 개씩 곱하는 명령으로 다시 썼고(`taps.S`),
WMA Lossless가 샘플마다 1 KB씩 지우던 것을 뺐다. 명령 수가 WMA Lossless 202.8 → 64.7, APE Extra High 320 → 146으로 줄었다.
PC와 비트까지 같다.

### 실제 파일 시험

`tools/songs`가 파일마다 `ft_media::open` + `ft_codec`의 출력을 PC의 FFmpeg 8.0.1과 비교하고, 길이, 앞뒤 열 곳 탐색, 같은
형식 두 곡 동시 재생, 엔진 전체를 거친 소리까지 본다.

```sh
bash tools/songs/get.sh                    # FATE 파일과 만든 파일, 약 30 MB
bash -c 'cargo run --release -p ft-songs -- check ~/ctr/songs/*'
```

- 무손실(TTA, WavPack, APE, TAK, WMA Lossless)과 Musepack은 **비트까지 같다**. WMA 1·2·Pro -140 dB, AMR·Speex -124 dB,
  AC-3·E-AC-3는 최대 -88 dB(평균 -111 dB. 해독기가 무작위 디더를 섞는다), DSD -104 dB(22 kHz까지 비교).
- 탐색 뒤에도 같다. 다만 AC-3·E-AC-3는 디더, Musepack 8은 잡음 대체 때문에 -33~-84 dB가 다르고, 음성용 AMR·Speex는
  반 초를 미리 풀어도 -16~-100 dB가 남는다. 이들은 FFmpeg에 비우는 함수가 없어 탐색할 때 해독기를 새로 연다.
  WMA Voice는 1 ms쯤 어긋난다. 파일에 적힌 시각이 밀리초이기 때문이다.
- WMA Voice의 잡음은 무작위라 FFmpeg의 두 판끼리도 -50 dB쯤 다르다. FATE의 정답과는 둘 다 같은 거리(-28~-33 dB)다.
- 잘려 나간 파일의 마지막 조각은 다를 수 있다(luckynight-partial.wma). APE와 WMA Lossless는 잘린 마지막 프레임을 내지 않는다.
- **곡의 처음과 끝은 FFmpeg를 따르지 않는다.** FFmpeg는 Musepack을 481프레임 늦게 시작해 그만큼 끝을 자르고, WMA 1·2의 마지막
  블록과 WMA Pro의 마지막 수백 프레임을 빠뜨린다. `wma.patch`(세 빌드 모두, 빌드 폴더의 사본에만)와 `Stream.start`가 바로잡는다.
  `check`의 "FFmpeg +N"과 "shift"가 그 차이다. 원래 인코더가 받은 녹음과는 `ft-songs from 녹음.wav 파일…`이 비교한다.
  `tools/songs/frames.txt`는 Windows의 디코더와 mpcdec이 내는 길이이며 `check`가 이것과 다르면 적는다. 2026-12-26에
  Windows 디코더의 출력과 표본마다 비교해 23개 파일 모두 길이가 같았고 소리는 16비트 반올림까지 같았다. 잡음을 섞는
  낮은 비트레이트와 여러 채널을 섞는 방법, 아래의 WMA 10 Pro만 다르다.
- **WMA 10 Professional의 낮은 비트레이트(Windows의 64 kbps 아래로 확인)는 어둡고 거의 모노로 들린다.** 위쪽 절반과 좌우 차이를 따로 적는
  확장이 있는데 FFmpeg에는 그것을 푸는 코드가 없다. 64 kbps는 11 kHz, 32 kbps는 8 kHz까지만 난다. 끊기거나 틀리지는 않는다.

### 비용 재기

`ft-songs pack FILE OUT`이 패킷을 FPK1로 쓴다. `bash test.sh`가 ARM 프로그램을 만든 뒤 `python3 cost.py --top OUT.fpk`가 힙,
스택, 1초당 명령 수와 어느 함수에서 쓰는지를 보인다. `--level 4000`은 APE를 그 세기의 필터로 돌린다. DSD는 `ft-songs`의
ARM 빌드(`FT_SONGS`)로 잰다. 명령 하나를 2.4주기로 쳤다. 실기에서 잰 MP3(11%)와 같은 방법으로 센 1250만 명령의 비다.
카드와 캐시 사정은 들어 있지 않다. 무손실 형식은 ARM의 소리가 PC와 비트까지 같은지도 확인한다.

손상 시험은 `bash damage.sh 30000 *.fpk`(패킷마다 비트를 바꾸거나 자르고 `dec_more`까지)와
`bash tools/hostile/run.sh asan songs ~/ctr/songs --count 4000`(파일째로 엔진까지)이다. 정렬은 `bash tools/align/decoders.sh 300 *.fpk`가 본다.
2026-12-26에 `wma.patch`가 든 빌드로 2단계 파일 23개를 10만 번씩 바꿔 ASan이 멈춘 일이 없었다. WMA Lossless는 바뀐 것을 거의
알아채지 못하므로(1000번에 3번) 상한 파일은 잡음으로 들린다.

### FATE에 파일이 없는 것

`python3 timeline.py --second`와 `rare.py`는 C만 따로 시험하던 예전 방법이다. ADPCM은 모두 78번이고 어느 것인지는
extra의 여섯째 바이트다. 흔한 IMA·MS WAV는 앱에서 Rust가 푼다.

## ARM11 비교

`bash compare.sh`는 위 시험 자료를 사용해 libctru의 FPSCR 초기값
0x03000000에서 QEMU arm11mpcore로 두 실행 파일의 PCM을 비교한다.
패킷마다 LEN·STRIDE가 0으로 돌아왔는지도 확인한다. 12개가 바이트 단위로
같았다. `profile.py`는 QEMU 10.2.1의 in_asm,exec,nochain 추적에서
번역 블록의 ARM 명령 수를 세고 처음 8패킷과 2패킷의 차를 구한다.
PC 경과 시간은 속도 추정에 사용하지 않았다.

- ARMV5TE·ARMV6·VFP 활성, VFPv3·NEON·실행 중 감지 비활성. FFmpeg의
  컴파일 옵션 끝에 이미 -O3가 붙는다. MP3 창 함수는 ARMv6, 역순 곱셈은
  VFP가 실제로 실행됐다. FFT·MDCT와 SBR 합성의 곱셈 덧셈은 C였다.
  SBR 초기화 함수의 전용 구현은 NEON만 있다.
- HE-AAC 6패킷은 8781632 → 6887488명령(-21.6%). 원래 MDCT 1766880,
  vector_fmul_add 1565568, sum64x5 295680명령이었다. QMF의 10번 읽고
  쓰던 출력은 레지스터에 모아 한 번 쓴다. 8개씩 계산하는 VFPv2와
  SBR 보조 함수 루프 펼치기만 적용했다. 원래 SBR은
  `ff/libavcodec/libavcodec.a`에 있다. MP3는 좌우를 한 번에 묶어 1994674 → 1956538명령(-1.9%).
- 예전 실기 2.8배·9.0배에 명령 비율만 대입하면 3.57배·9.18배다.
  벡터 명령 하나도 여러 주기를 쓰므로 이 값은 낙관적인 추정이다.
  같은 프레임에서 float→i32를 포함한 dec_more 전체 443196명령은 HE의
  약 6.4%다. float 경로로 바꾸어도 이 전부가 없어지지는 않는다.
  현재 엔진의 i32 계약을 유지했다. 실제 선점·클록·캐시 영향은 미확인이다.
- 최종 smoke.3dsx 1644428 B, text 1622836, data 7624, BSS 1746696 B.
  이 중 BSS는 디코더의 힙·스택 예산과 별도로 메모리 배치에서 뺀다.
  전체 플레이어를 연결한 크기는 별도다.

## Build from source

Run from this directory in Ubuntu WSL with devkitARM GCC 16.1, libctru 2.7.0, devkitPro tools, GCC with ASan, make, curl, tar, dpkg-deb, Python 3, NumPy and qemu-arm. See [SOURCES.md](SOURCES.md) for pins and edits.

```sh
bash fetch.sh --clips
bash build.sh arm
bash build.sh host
bash build.sh asan
bash test.sh --verify
bash link.sh
```

Omit `--clips` to skip host encoder downloads. Use `bash test.sh --verify` for this distribution. The two HE-AAC packs are checked against the AAC-LC core at 22.05 kHz in `free`, with independent output lengths and CRCs in verify.py. The full-band numbers in expected.txt apply to an extended build. Regenerating the original full-band reference packs with `FT_CODECS=audio bash test.sh` requires the extended development tree with host encoders and ffprobe installed. Set QEMU_ARM if qemu-arm is outside PATH and ~/qemu/root/usr/bin. build.sh prints the folder it made or found: lib, include, licenses, and ff, the build of FFmpeg before our changes. Folders unused for four days are removed. SHA256SUMS records the stage 0 build only.

## Integration

Include dec.h from the folder that `bash build.sh arm` prints. Link app objects before these libraries. See link.sh for the complete smoke command. It writes ~/ctr/codec/smoke.3dsx. No production shims are required.

```sh
arm-none-eabi-gcc -march=armv6k -mtune=mpcore -mfloat-abi=hard -mfpu=vfp -mtp=soft -marm -O2 -specs=3dsx.specs app.o -L"$(bash build.sh arm)/lib" -L/opt/devkitpro/libctru/lib -ldec -lavcodec -lavutil -lopus -lctru -lm -o app.elf
```


FPK1 uses little-endian u32 values after the four magic bytes. Fields are codec, rate, channels, packet count, decoded frames, largest packet and extra length. Read the extra bytes and align once to four bytes. Each packet has a length and payload without padding. No gapless trim is applied.

## Stage 0 measurements in bytes (historical)

| Link | text | data | BSS | peak heap | touched stack |
|---|---:|---:|---:|---:|---:|
| Empty libctru | 33184 | 2764 | 14424 | – | – |
| MP3 fixed | 509944 | 7624 | 275056 | 45056 | 13632 |
| AAC float | 932424 | 7624 | 1282344 | 692224 | 17964 |
| AAC fixed | 987672 | 7624 | 1222056 | 782336 | 17964 |
| FLAC | 478280 | 7616 | 49336 | 221184 | 844 |
| Opus fixed | 196832 | 7504 | 14440 | 77824 | 15892 |
| All via dec.h | 1270028 | 7624 | 1623480 | – | – |

Single-codec links use direct API calls and a filtered FFmpeg registry. They include shared code and cannot be added together. The last row is the actual wrapper link. Heap and stack come from separate newlib runs of the full wrapper under qemu-arm 10.2.1 with arm11mpcore. test.c measures peak heap expansion via _sbrk_r and paints 512 KiB below main's stack pointer. Caller buffers are static. These are observed values for the supplied packets. Start with at least 64 KiB of decoder thread stack and remeasure with the app. No hardware timing or device run.

[expected.txt](clips/expected.txt) records CRC32 over little-endian stereo PCM, delay in frames, aligned normalized correlation and memory. The clips are six seconds of music from clips/tune.py, because the app plays them aloud. MP3, AAC and FLAC matched the host byte for byte. Opus rounds differently in about a third of its samples on the current clip, by at most 512 of 2^31 (two steps of 24-bit sound), so the app compares it with the ARM checksum. An earlier noise clip happened to match exactly. ASan checks a half-length and a single-bit mutation per packet, short output capacity, bad lengths and dual-rate AAC. This is a finite regression test.

## Licensing

The local glue, tests and generated fixtures follow the app's GPL-3.0-only terms. FFmpeg is built as LGPL-2.1-or-later with no GPL, version3 or nonfree components. Opus uses the BSD three-clause terms in licenses/Opus.txt of the build folder. Preserve notices and disclaimers and avoid implied endorsement.

For a static GPL-3.0-only distribution, supply the complete corresponding source, including exact library sources, changes, notices, license texts, build and relink scripts, and installation information where required. Allow library modification, relinking and debugging. If electing GPLv3 for a particular FFmpeg copy under [LGPL 2.1 section 3](https://spdx.org/licenses/LGPL-2.1-only.html), update the applicable notices for that copy. This local build keeps the upstream licenses. See [GPLv3 section 6](https://spdx.org/licenses/GPL-3.0-only.html) and [FFmpeg licensing](https://ffmpeg.org/legal.html). The output directory alone is not a distribution kit.
