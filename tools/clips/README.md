# 시험 신호와 가상 카드

리눅스에서 프로젝트 최상위 폴더로 이동해 실행한다.
시험 파일이 이미 있으면 검사부터 한다. 새로 만들 때는 생성기와 검사기에 각각
`--out 경로`, `--root 경로`를 주면 기존 파일과 분리된다.

```sh
python3 tools/clips/make.py
python3 tools/clips/check.py
python3 tools/clips/check.py --codec
python3 tools/clips/check.py --player cbr128.mp3 smpb.m4a
python3 tools/clips/card.py
python3 tools/clips/card.py --tiny
python3 tools/clips/mka.py
```

`mka.py`는 FFmpeg로 MKA·WebM 18개를 `~/ctr/clips/mka`에 만들고, ft-media와 ft-codec으로 푼
소리를 원본 신호와 길이·위치·오차로 비교한다.

- WSL의 Python 3, NumPy, Pillow, FFmpeg·FFprobe 8.0.1, libmp3lame.so.0,
  fdkaac 1.0.0(`~/ctr/codec/tools/usr` 또는 PATH)을 썼다. 별도 다운로드는 없다.
- 기본 출력은 `~/ctr/clips/manifest.json`과 97개 파일이다. `--basic`은 처음 여섯 개만
  담은 매니페스트를 쓰므로 기존 전체 세트와 다른 폴더를 쓴다.
- `check.py`는 매니페스트 파일명을 하나 이상 받는다. 생략하면 전체 검사다.
  SHA-256, 형식, 태그, 원본 신호, 디코딩한 펄스의 위치와 높이를 대조한다.
  CP949·ID3v1·APEv2는 FFprobe가 읽지 못하는 값이 있어 파일 속 문자열 바이트를 확인한다.
  `--codec`은 FFprobe로 나눈 압축 패킷을 ft-codec에 넣는다. PCM은 제외한다.
  `--player`는 실제 ft-media로 열어 ft-codec으로 푼다. 지원하지 않는 파일은 실패로 나온다.
  두 방식 모두 속도 변환과 출력 장치 전의 PCM을 비교한다. 플레이어 UI나 실기 시험은 별도다.
- `card.py`는 새 폴더에만 쓴다. 기본 `~/ctr/card`는 260장 3,000곡이며 5~7.54초
  시험 신호 10종을 돌려 쓴다. `--tiny`의 `~/ctr/card20k`는 1,000장 20,000곡에
  0.27~0.31초 신호 2종을 쓴다. 파일마다 ID3v2.4 태그를 넣고 표지는 첫 곡 APIC나
  앨범 옆 JPEG다. 외부 그림 없이 th_crate의 도안을 다시 그린다. Galmuri14.ttf가
  외부 글꼴 폴더에 있을 때만 글자가 들어간다. 첫 곡 모음은 UTF-8 M3U8이다.

## 단위와 판정

`files[]`의 `path`는 매니페스트 기준이다. 0부터 세는 출력 프레임 하나는 모든 채널의
값 한 벌이다. `frames`는 인코딩 전 길이, `start`와 `end_padding`은 헤더 전용 패킷을
빼고 압축 패킷을 그대로 풀었을 때의 앞뒤 여분이다. 기록이 없는 파일의 이 값은
시험용 정답으로만 쓴다. `reference_frames`와 `reference_start`는 FFmpeg 명령이 이미
일부를 자른 뒤의 전체 길이와 남은 앞 여분이다.

`pulses[].at`와 `heights`는 양자화 전 위치와 채널별 값(최대 1)이다.
`reference_at`과 `reference_heights`는 FFmpeg 출력에서 ±32프레임 안의 가장 큰 점을
찾은 값이다. HE는 위치 오차 4프레임, 그 외는 2프레임까지 생성 시 허용한다.
`cover.at`과 `size`는 JPEG 원본의 바이트 위치와 길이다. `gapless`가 같으면
`offset` 순으로 이으며 `whole`이 자르기 전 신호다. 두 조각은 437 Hz 사인파,
다섯 조각은 위상이 연속인 주파수 단계 신호다. 모두 158,003프레임이다.
검사는 합친 길이와 RMS 오차, 각 경계 양쪽 4,096프레임에서 ±3프레임 시차 중
오차가 가장 작은 곳이 0인지 확인한다. 실제 트랙 전환을 구동하지 않는다.

## 이 파일에서 확인한 앞뒤 여분

|인코더|앞쪽|뒤쪽과 확인 방법|
|---|---:|---|
|LAME 3.101|576 + 529 = 1,105|Info/Xing 뒤 LAME의 12비트 두 수를 라이브러리 값과 대조했다. 뒤는 padding − 529로 cbr128은 1,000이다. MPEG-2와 2.5도 같은 식이다.|
|FFmpeg AAC-LC|1,024|원본 길이를 1,024의 배수로 올린 차이다. smpb는 441, front는 5다. 직접 넣은 iTunSMPB와 FFprobe를 대조했다. 일반 M4A는 FFmpeg가 앞만 자르고 ADTS와 frag는 앞도 남긴다.|
|FDK HE-AAC / v2|5,058 / 7,106|SBR 지연을 포함했다. iTunSMPB의 22,050 Hz 단위 앞 2,529 / 3,553, 뒤 763, 본문 66,340을 두 배로 바꾼다. FFmpeg는 앞을 절반만 잘라서 2,529 / 3,553이 남는다.|
|libopus|312|OpusHead 값을 읽었다. 960 또는 2,880프레임 경계까지 원본과 앞 여분을 채운다. 96.opus는 269다. FFmpeg에서 libopus를 지정했다. 내장 Opus와 32 kbps 첫 펄스 높이가 달랐다.|
|libvorbis|0|첫 패킷은 준비만 한다. 마지막 granule 뒤 여분은 FFprobe discard_padding으로 기록했다. q3와 q8은 57이다. 짧은 분할 파일은 한 페이지에서 잘리는 현상을 피하려고 페이지 간격을 100 ms로 뒀다.|
|PCM, ALAC, FLAC|0|뒤도 0이다. 양자화 오차 안에서 원본과 비교한다. 가변 FLAC은 4,096과 2,048을 번갈아 쓰고 마지막은 나머지 길이다.|

`bare.mp3`는 헤더가 없어 앞뒤가 그대로 나온다. `junk.mp3`는 FFprobe가 Info까지
패킷으로 보아 1,152프레임 더 나온다. `cut.mp3`는 끝 900바이트를 잘라 두 펄스를
잃었다. 매니페스트에 원본 길이를 유지하고 없어진 펄스에는 `lost`를 표시했다.
