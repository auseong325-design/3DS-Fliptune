# 3DS Fliptune 동영상

공개판은 MPEG-4 Part 2를 구형과 New에서 모두 재생한다. H.264는 New의 MVD 칩으로만 재생한다. 칩이 열리지 않거나 재생 중 멈추면 지원하지 않는 형식으로 알린다. 공개판에는 WMV 9·VC-1·Mobiclip이 없다. 소리만 지원하지 않는 영화는 영상만 나온다. 아래 소프트웨어 H.264와 옛 형식의 측정값은 전체판(`FT_CODECS=all`) 기준이다.

The public build plays MPEG-4 Part 2 on both models. H.264 needs the New model’s MVD chip. If the chip fails, playback stops. WMV 9, VC-1 and Mobiclip require the full build. Earlier measurements below used that build.

MPEG-TS의 BSSD 표시가 있는 SMPTE 302M 소리는 두 판에서 모두 48 kHz 스테레오(16·20·24비트)로 들을 수 있다. 잡음으로 만든 파일에서 소리를 꺼내 재생하는 데 구형 약 9%, New 약 3%가 들었다(QEMU 추정).

Both builds play BSSD-tagged SMPTE 302M stereo in MPEG-TS at 48 kHz, with 16, 20 or 24 bits per sample. QEMU counts on generated noise put sound demultiplexing and decoding at about 9% of an old core and 3% of a New core.

## PC에서 변환

Windows Fliptune 1.1의 3DS 설정은 변환이 필요한 영화를 MPEG-4와 MP3로 만든다. 일부 파일은 그대로 복사하므로 그때는 아래 명령을 쓴다. 이 변환기는 음악 파일만 따로 받지 않는다.

Windows Fliptune 1.1 can convert films to MPEG-4 and MP3 with the 3DS preset. If it copies a film unchanged, use the first command below. Its converter does not accept standalone songs.

구형은 400×240 MPEG-4 Simple Profile 24장, New는 854×480 H.264 Constrained Baseline 30장부터 쓴다. 두 설정 모두 참조 순서가 단순하고 탐색 간격이 1초 이하다. 내용을 자르거나 늘이지 않고 모자란 자리는 검게 채운다. 원본과 출력은 서로 다른 파일로 둔다. 아래는 정사각 픽셀 입력용이다.

```sh
ffmpeg -n -i input.mkv -map 0:v:0 -map 0:a:0? -vf "fps=24,scale=400:240:force_original_aspect_ratio=decrease:force_divisible_by=2,pad=400:240:(ow-iw)/2:(oh-ih)/2,setsar=1" -pix_fmt yuv420p -c:v mpeg4 -vtag XVID -q:v 5 -bf 0 -g 24 -c:a libmp3lame -ar 48000 -ac 2 -b:a 128k old.avi

ffmpeg -n -i input.mkv -map 0:v:0 -map 0:a:0? -vf "fps=30,scale=854:480:force_original_aspect_ratio=decrease:force_divisible_by=2,pad=854:480:(ow-iw)/2:(oh-ih)/2,setsar=1" -pix_fmt yuv420p -c:v libx264 -profile:v baseline -level 3.1 -refs 1 -crf 21 -preset veryfast -maxrate 3M -bufsize 3M -bf 0 -g 30 -movflags +faststart -c:a libmp3lame -ar 48000 -ac 2 -b:a 128k new.mp4
```

자막은 `old.ko.srt`, `new.smi`처럼 곁에 둔다. 구형에서 무거우면 320×240으로, New에서 MVD가 열리지 않으면 우선 구형 설정으로 바꾼다. 두 눈의 영상은 한 그림에 나란히 넣은 800×240이 흔하다. 원본이 이미 좌우로 붙은 영상이면 구형은 MPEG-4, New는 H.264로 바꾼다. 위아래로 붙은 것은 `400:480`과 `.TAB.`이다.

```sh
ffmpeg -n -i input.SBS.mkv -map 0:v:0 -map 0:a:0? -vf "fps=24,scale=800:240,setsar=1" -pix_fmt yuv420p -c:v mpeg4 -vtag XVID -q:v 6 -bf 0 -g 24 -c:a libmp3lame -ar 48000 -ac 2 -b:a 128k old.SBS.avi

ffmpeg -n -i input.SBS.mkv -map 0:v:0 -map 0:a:0? -vf "fps=24,scale=800:240,setsar=1" -pix_fmt yuv420p -c:v libx264 -profile:v main -level 3.1 -refs 2 -crf 21 -preset veryfast -g 48 -movflags +faststart -c:a libmp3lame -ar 48000 -ac 2 -b:a 128k new.SBS.mp4
```

좌우를 붙였으면 이름에 `.SBS.` 또는 `.HSBS.`, 위아래면 `.TAB.`을 넣는다. `.3D.`는 좌우로 본다.

WSL FFmpeg의 testsrc2와 무음 스테레오 48 kHz를 60초씩 변환했다. 같은 조건을 만드는 명령은 `codec/video/convert-test.sh`에 있다. 구형 8,563,886바이트, New 15,224,739바이트였다. 장면에 따라 달라진다. 3DS 녹화나 상용 영상 용량 예측값으로 쓰지 않는다.

## 연결

- 선반에서 필름을 살피거나 여는 동안에는 곡을 그대로 둔다. 첫 그림을 준비하고 재생을 시작할 때만 곡을 멈춘다(`shell::cinema`). 영상 소리도 곡과 같은 엔진을 쓴다. 마지막 그림과 소리가 모두 끝나거나 그 전에 나갈 때 재생하던 곡은 그 자리에서 한 번만 이어지고 이미 멈춰 있던 곡은 멈춰 있다.
- 읽기 스레드가 `Film::open(source, path)` → `info()` → `plan(new, mvd_available)`을 부른다. `Refuse`면 `Limit`의 크기와 `what`(`MPEG-4`, `30 fps`, `MP4`, `MPEG-4 + MP3`)으로 같은 모양에서 무엇이 되는지 한 줄로 표시한다. 적힌 대로 바꾸면 반드시 재생으로 판정되는 말만 한다(모든 조합을 도는 시험이 있다). 소리를 바꾸라는 말은 그것 없이는 안 될 때만 한다. 줄이 짧으면 원래 크기를 빼고 될 것만 적는다. 디코더로 넉넉하면(`Software`) New도 칩을 쓰지 않는다. 칩이 열리지 않거나 도중에 실패하면 두 번째 인자를 false로 다시 판단한다. `Skip`이면 늦을 때 참조하지 않는 그림부터 생략한다.
- 1초에 몇 장인지는 부담을 셈하는 데 쓴다. MP4는 시각 표의 처음 64줄의 평균이다(전화기와 화면 녹화는 첫 장만 길거나 간격이 들쭉날쭉하다). H.264가 든 TS·PS는 적힌 곳이 없어서, 묶음 시각 사이의 가장 짧은 간격으로 짐작한다. B 그림이 있으면 이웃한 묶음의 시각이 두세 장씩 떨어져 있기 때문이다.
- `Film::packet(&mut bytes)`는 트랙 번호, 표시 시각과 해독 시각, 길이(부호 있는 µs), 키 여부를 돌려준다. 파일 순서로 디코딩하고 표시 순서는 디코더 출력에 붙은 PTS를 따른다. MKV·AVI·PES에서 독립 DTS가 없을 때는 PTS를 함께 적으므로 DTS로 재정렬하지 않는다. TS·PS의 시각은 첫 영상 PTS가 0이 아닐 수 있다. 진행선과 탐색에는 첫 영상 PTS만큼 보정한다.
- `Track::audio_stream`은 음성 Cook의 `Decoders::make`용이다. 구분된 묶음을 PCM으로 풀고 장치에 실제로 들리는 첫 프레임의 PTS에서 누적 프레임 수를 절대 시간으로 환산한다. 소리를 우선 채우고 영상 풀기를 기다리지 않는다. 소리만 따로 열 때에는 `ft_media::mp4::open`으로 편집 목록과 처음 버릴 샘플 수를 읽을 수 있다. 영상용 MP4는 그 모듈의 비공개 표를 공유할 수 없어 따로 읽는다.
- 탐색할 때 `Sync::seek`로 세대를 올리고 소리·그림 디코더를 비운다. `Film::seek`로 키부터 풀어 목표 전 출력은 버린다. `Sync::tick`에 세대와 단조 시계, 소리의 절대 시각을 넘긴다. 무음이나 음성 종료 뒤에는 None을 쓴다. 정지·복귀에는 `pause`, 양쪽 끝까지 비우면 `finish`를 호출한다. `due`의 DecodeOnly는 참조용으로만 풀고 Skip은 풀기 전에도 버릴 수 있다. 늦은 B 그림도 참조용일 수 있다.
- 표시 순서로 나온 그림의 시각이 되돌아가거나 겹치거나, 마지막 그림과 소리 시계보다 8초 넘게 앞으로 뛰면 다음 한 장은 프레임 간격으로 잡는다. 원래 시각이 다시 맞으면 그대로 따른다. 긴 정지 장면과 깨진 시각을 완전히 구분할 수는 없다.
- TS와 PS에는 색인이 없어서, 파일을 반씩 갈라 PES의 시각을 보고 목표보다 1초 앞(그 사이에 키가 없으면 4·16·64초 앞)에서 읽기 시작한다. DPG는 뒤쪽의 GOP 목록(번호와 자리)이 실제 그림 머리를 가리킬 때만 믿는다. 목록 없는 DPG와 시각이 뒤섞인 파일은 처음부터 훑는다. `examples/jumps.rs`가 모든 키로 뛰어 순서대로 읽은 것과 바이트까지 견준다. 90초짜리 TS·MPG·VOB에서 한 번 뛰는 데 읽은 양은 최대 1 MB다.
- `Words::beside`는 선택 언어와 같은 이름 순으로 SRT, SMI, ASS, SSA, VTT를 찾는다. `Words::embedded`에는 고른 언어의 묶음만 넣는다. 탐색하면 내장 자막을 새로 시작한다. 외부 파일 한도는 가사와 같은 512 KiB다. `shift(±1)`은 500 ms씩 최대 ±60초다. `at(ms)`의 top이면 위, 나머지는 아래에 양안 같은 위치로 그린다. `Stereo::eye`가 주는 원본 사각형을 자른 뒤 표시 비율을 적용한다.
- 한 필름의 원본 읽기는 32 KiB씩 10쪽이다. MP4 표는 파일에 두고 AVI 키는 최대 1,024곳, MKV 키는 최대 4,096곳만 남긴다. 어느 쪽이든 페이지와 표를 합쳐 512 KiB 이내다. 코덱 초기화 자료와 최대 1 MiB인 개별 묶음은 별도다. 위치는 u64다. 긴 파일의 첫 탐색은 표나 헤더를 훑는다. MPEG은 앞에서부터 최대 두 번 지나가므로 긴 영상의 즉시 탐색은 미해결이다.

- 읽는 그릇: MP4·M4V·MOV·F4V·3GP, MKV·WebM(머리 줄임과 zlib로 묶은 트랙 포함), AVI, MPG·VOB·TS, DPG, FLV, IVF. 소리: AAC, MP3·MP2, AC-3(전체판은 E-AC-3도), Opus, Vorbis, FLAC, AMR, PCM(정수·실수·A-law·µ-law), AVI의 ADPCM 두 가지. 풀 수 없는 소리는 `Kind::Mute`로 남아 영상은 소리 없이 나온다. `Sound`는 그릇이 아무 데서나 자른 소리를 프레임 단위로 다시 나눈다. Y4M, 날 스트림, 무압축 AVI는 넣지 않았다. 320×240 24장만 해도 카드에서 초당 2.8 MB를 읽어야 한다.

- 입체 영상: `Info::stereo`는 한 그림에 두 눈이 좌우나 위아래로 든 것(그릇의 표시, 없으면 이름의 `sbs`·`hsbs`·`tab`·`3d`), `Info::other`는 오른쪽 눈의 흐름이 따로 있는 것이다. 본체의 카메라가 찍는 AVI가 그렇다(MJPEG 480×240 두 줄, 초당 20장, IMA ADPCM). 이때 텍스처는 두 배로 높고 오른쪽 눈이 아래 반에 놓인다. 슬라이더가 `ft_table::DEPTH`보다 낮으면(`Link::deep`) 오른쪽은 풀지 않는다. 한쪽이 빠진 순간에는 왼쪽만 평면으로 보인다(`Link::both`). 480×240은 위 화면을 채우도록 점의 비율을 5:6으로 본다. 본체가 만든 파일로 확인하지는 못했다. 추정 명령 수로 구형은 두 눈을 다 풀면 초당 20장에 못 미치고 늦은 그림을 뺀다.

## 영상 디코더와 본체

`codec/video/build.sh`는 음성 쪽에서 해시를 확인한 FFmpeg 9.1 소스가 필요하다. LGPL 2.1 이상, CONFIG_GPL=0이다. FFmpeg 내부 기호에 접두사를 붙여 음성 쪽 레지스트리와 분리한다. 넣은 디코더는 `build.sh`의 목록이고 옛 형식은 [옛 형식](#옛-형식)에 적었다. 색이 4:2:2·4:4:0·4:4:4인 JPEG는 `video.c`가 4:2:0으로 줄여 보인다. ARMv6 hpeldsp·idct·simple_idct·vp8 어셈블리를 포함하며 NEON은 껐다. ARMv6 전용 H.264 qpel 오브젝트는 없다. libctru에 pthread를 전제하지 않고 두 기종 모두 디코더 한 스레드를 쓴다. New는 별도 코어에서 영상 작업을 할 수 있다. 프레임 스레딩을 켜면 참조 화면 외에 처리 중인 화면과 스레드별 문맥·스택이 추가된다.

`video.h`의 send가 0이면 receive로 비우고 같은 패킷을 다시 보낸다. 끝에는 NULL과 0을 보낸다. 세 평면은 다음 receive 전까지 유효하다. 재사용 전 flush한다. `hw.h`는 한 소유자에서만 사용한다. `ftv_y2r_send`는 입력을 복사하고 PICA용 8×8 타일 순서로 여덟 줄씩 전송하므로 다음 영상을 풀 수 있다. pitch는 2의 거듭제곱인 텍스처 폭이다. 완료와 수신 확인 전에는 텍스처를 그리지 않는다. MVD는 아래 절에 있다.

HOME·덮개에서는 주 스레드가 `Link::shut`을 세우고 영상 스레드가 끝날 때까지 2.5초까지 기다린다. 서비스는 그 스레드가 스스로 닫고, 돌아오면 새 스레드가 다시 열어 있던 자리로 간다. 훅에서 서비스를 부르는 곳은 없다.

### New의 영상 칩 (`mvd.c`)

에뮬레이터에 없는 칩이다. 근거는 3dbrew(MVD_Services, CalculateWorkBufSize, ProcessNALUnit), libctru의 소스, 실기에서 오래 쓰인 재생기의 동작, 그리고 G1 디코더(Hantro, 지금은 VeriSilicon)의 공개 소스다. 서비스의 번호와 설정이 G1의 API와 칸마다 맞는다: 대답 0x17000+n은 `H264DecRet`의 n이고, 설정 0x11C바이트는 `PPConfig`, 출력 17곳은 `PP_MAX_MULTIBUFFER`다. 같은 디코더라는 것은 이 일치에서 나온 **추정**이다. 거기서는 사실만 얻었고 코드는 가져오지 않았다. PC의 대역(`mvd-test.sh`)으로만 돌렸고 실기에서 본 적은 없다.

| 대답 | G1의 이름 | 뜻 |
|---|---|---|
| 0x17000 | OK | 그림을 청했을 때: 더 없다 |
| 0x17001 | STRM_PROCESSED | 묶음을 다 먹었고 그림은 아직이다 |
| 0x17002 | PIC_RDY | 그림을 청했을 때: 하나 나왔다. libctru의 이름은 BUSY다 |
| 0x17003 | PIC_DECODED | 그림 하나나 **반쪽 하나**를 풀었다. 남은 것이 있으면 다시 줘야 한다 |
| 0x17004 | HDRS_RDY | 첫 슬라이스를 보고 준비만 했다. 그 슬라이스부터 다시 줘야 한다 |

- 묶음 하나는 `00 00 01`로 이어 한 번에 준다. SPS와 PPS만 따로 먼저 준다. 묶음마다, 그리고 그림이 나올 때마다 다음 출력 자리를 알린다(`MVDSTD_SetConfig`). 반쪽 둘 사이에는 알리지 않는다. 후처리기가 도는 중이면 설정을 받지 않으므로 50 ms까지 다시 알린다. 칩은 묶음을 받는 동안에도 그림을 쓸 수 있다.
- 대답은 그림이 나왔는지 말해 주지 않는다. 출력의 네 귀퉁이에 서로 다른 표시를 쓰고 flush한 뒤, 볼 때마다 invalidate해서 없어졌는지 본다. 표시는 4:2:0 영상에서 나올 수 없는 이웃한 두 점이다. 일부만 없어졌으면 10 ms까지 기다리고, 끝내 안 쓰이는 귀퉁이가 있으면 다음부터는 세지 않는다.
- 묶음을 준 뒤에는 더 없다고 할 때까지 그림을 청한다. 칩은 꺼내 가지 않은 그림을 몇 장만 두고 오래된 것부터 버린다. BUSY인데 그림이 없으면 1 ms마다 다시 보고 50 ms 뒤에는 다음 묶음으로 간다. 그림이 없는 것은 오류가 아니다.
- 남은 것이 `00 00 01`로 시작하면 그림을 다 꺼낸 뒤 이어서 준다. 비월 영상의 둘째 반쪽이 그렇고, 깨진 그림 다음 묶음은 칩이 앞의 것을 메우느라 통째로 남긴다. 여덟 번 연거푸 하나도 먹지 않으면 그 묶음은 버린다.
- 칩이 첫 묶음에 ‘파라미터 세트’나 ‘준비만 했다’(0x17004)고 답하면서 남은 것도 그림도 말하지 않으면 그 묶음을 한 번 더 준다. 두 번 주어 그림이 둘 나오면 뒤의 모든 그림이 소리보다 한 장 늦기 때문에 늘 두 번 주지는 않는다. 짝이 없는 그림은 버린다.
- 그림은 보이는 순서로 나온다. 기다리는 시각 중 가장 이른 것을 붙인다. 실기에서 순서를 확인해야 한다. 칩 안에서 잃은 그림 때문에 계속 밀리지 않도록, 영상이 붙들 수 있는 장수(SPS)보다 둘 넘게 남은 시각은 버린다.
- 끝에서는 `mvdstdRenderRest`(끝을 알리는 렌더링)로 붙들고 있던 마지막 몇 장을 한 장씩 꺼낸다. 그 뒤에는 서비스를 새로 열어야 하므로 되감으면 닫고 다시 연다.
- 자리를 옮길 때 나오지 않은 그림이 있으면 서비스를 닫고 다시 연다. 그러지 않으면 옛 자리의 그림이 새 시각을 달고 나온다.
- 작업 메모리는 브라우저처럼 세 표시(0x7)를 켜서 묻는다. 0x2는 6분의 1을 더하고 0x4의 뜻은 알려지지 않았다. libctru가 4,096바이트를 더 잡는다. 0으로 지운 것은 빌려주기 전에 flush한다. 영상이 적은 레벨로는 붙들 그림이 다 안 들어가면 맞는 레벨로 올려 묻는다.
- 그림은 가로세로가 16의 배수인 줄 단위 BGR565다. 낱말의 위 다섯 비트가 빨강이라 텍스처의 RGB565, Y2R의 출력과 같다. 보이는 부분은 왼쪽 위에서 시작하고(854×480은 864×480의 왼쪽 854점), SPS가 왼쪽이나 위를 잘라 내는 영상은 디코더로 간다. 전체 범위(full range)는 `H264 range`(설정의 0x08)로, 색은 설정의 0x6C로 알린다: 1은 BT.601, 2는 BT.709(G1의 `rgbTransform`에서 추정). SPS에 색이 안 적힌 영상은 BT.601이다.
- 세션 오류, 메모리 부족, 1초치(그리고 18장 넘게) 넣어도 그림이 없으면 칩이 실패한 것이다. 전체판에서만 이미 읽어 둔 다음 온전한 그림부터, 없으면 지금 자리 앞의 것부터 디코더로 잇는다. 너무 무거우면 그렇게 말한다. `trouble.log`에 `film: video chip: 단계 번호`가 남고, 앱을 다시 켤 때까지 칩에 묻지 않는다. 묶음 하나가 깨진 것은 그 그림만 잃는다.
- 두 눈의 흐름이 따로 있는 H.264도 전체판만 받는다. 칩은 한 번에 흐름 하나만 받는다.
- `mvdstd.patch`는 libctru의 호출에 `mvdstdRenderRest`와 끝을 준다: 닫기 0.2초, 세션이 하나뿐이라 앞의 것이 아직 안 놓였을 때 0.2초. 닫았다는 대답이 없으면 칩의 메모리는 돌려주지 않고 칩도 다시 쓰지 않는다.
- `measured.log`의 `film: chip, 854x480, …` 줄에 길(chip, decoder), 보인 장수, 버린 장수, 한 장에 든 가장 긴 시간(텍스처로 옮기는 일까지)이 있다. 칩이었으면 처음 대답들이 뒤에 붙는다: `p4 p3 r2* r0`에서 p는 묶음을 줬을 때, r은 그림을 청했을 때, 숫자는 대답의 끝자리(x는 오류), `*`는 그림이 온 것이다. 실기에서 한 번 틀면 위 표가 맞는지 이 줄로 안다.

칩이 받는 입력은 avcC와 길이 접두사가 있는 H.264(Baseline·Main·High, 레벨 4.1까지, 4:2:0 8비트)뿐이다. TS와 AVI의 H.264는 전체판에서만 소프트웨어로 푼다. 무거워서 거절할 때는 `MP4`로 바꾸라고 한다.

## 측정과 판정

QEMU arm11mpcore에서 번호를 넣은 testsrc2의 첫 다섯 장을 풀었다. 입력이 없는 실행의 명령 수를 빼고 다섯으로 나눈 값이다. 힙은 테스트용 _sbrk_r 최고점이다. 시간이나 장기 평균이 아니며, 출력 변환과 카드 읽기는 제외했다.

| 영상 | 크기 | 초당 장 | 명령/장 | 힙 바이트 | 구형 + MP3 추정 |
|---|---:|---:|---:|---:|---|
| MPEG-4 | 320×240 | 24 | 1,168,910 | 675,840 | 재생 |
| MPEG-4 | 320×240 | 30 | 1,117,278 | 675,840 | 재생 |
| MPEG-4 | 400×240 | 24 | 1,439,846 | 835,584 | 재생 |
| MPEG-4 | 400×240 | 30 | 1,364,990 | 835,584 | 재생 |
| MPEG-4 | 800×240 | 24 | 2,585,412 | 1,609,728 | 늦은 그림 생략 |
| MPEG-4 | 400×480 | 24 | 2,482,132 | 1,400,832 | 늦은 그림 생략 |
| H.264 Baseline | 256×144 | 24 | 1,469,480 | 815,104 | 재생 |
| H.264 Baseline | 400×224 | 24 | 2,456,373 | 1,085,440 | 늦은 그림 생략 |
| H.264 Baseline | 400×240 | 24 | 2,988,653 | 1,134,592 | 늦은 그림 생략 |
| H.264 Baseline | 320×240 | 30 | 2,179,418 | 1,011,712 | 늦은 그림 생략 |
| Motion JPEG 4:2:2 | 256×192 | 15 | 2,025,529 | 159,744 | 재생 |
| Motion JPEG 4:2:2 | 320×240 | 24 | 2,939,819 | 225,280 | 재생(PCM 소리) |
| Motion JPEG 4:2:2 | 400×240 | 24 | 3,623,595 | 282,624 | 늦은 그림 생략 |
| FLV1 | 320×240 | 24 | 1,173,211 | 667,648 | 재생 |

Motion JPEG는 그림마다 독립이라 늦은 그림은 풀지도 않고 버린다. 그래서 어림한 부담이 150%일 때까지 받는다.

`can.rs`는 명령마다 평균 2클록을 가정하고 268 MHz 중 화면·카드 등에 18%를 둔다. 실기 진단판 MP3 9.0배, HE-AAC 2.8배, Opus 4.7배에서 소리 몫을 각각 12%, 36%, 22%로 올려 잡았다. 새 본체 고속 모드는 세 배로 계산한다. 72% 초과면 생략을 허용하고 90% 초과면 거절한다. 너비와 높이는 판단에 쓰지 않는다. 텍스처의 한도(1024×512, 두 눈의 흐름이 따로면 높이는 반)와 60장만 따로 본다. 칩에는 854×480 30장과 같은 넓이까지 맡긴다. 그보다 무거운데 ‘그래도 틀기’를 고르면 칩으로 해 본다. 줄여도 텍스처에 담을 수 없으면 이 단추를 끄고, 강제로 열어도 필름을 돌리지 않는다.

M 칩, S 디코더로 모두, s 늦은 그림 생략, - 거절. 24·30·60장 순서이고 소리는 MP3다.

| | 320×240 | 400×240 | 800×240 | 400×480 | 640×360 | 640×480 | 854×480 |
|---|---|---|---|---|---|---|---|
| 구형 MPEG-4 | S S s | S S - | s s - | s s - | s s - | s - - | - - - |
| 구형 H.264 | S s - | s - - | - - - | - - - | - - - | - - - | - - - |
| New MPEG-4 | S S S | S S S | S S S | S S S | S S S | S S s | S S s |
| New H.264, 칩 없이 | S S S | S S S | S S - | S S - | S S - | s - - | - - - |

칩이 맡는 것은 New H.264의 640×480과 854×480(24·30장)이다. 나머지는 디코더로 넉넉하다. 프로필 밖의 추정과 복잡한 장면의 편차는 실기로 보정해야 한다.

ARM 링크 시험의 text/data/bss는 2,241,136 / 9,512 / 753,320바이트다. 개별 text는 영상 C 경계 1,084, MVD 2,109, Y2R 1,340바이트였다. 최종 앱과 차이가 있다. Y2R 전용 선형 입력 622,080바이트, MVD 입력 1 MiB + 128바이트, MVD 작업 공간은 서비스 반환값 16 MiB 이하와 libctru 여유분이다. 별도 출력 텍스처와 H.264 참조 화면 수에 따른 변동을 더해야 한다. New 854×480의 실제 선형 메모리 여유는 미측정이다.

## 옛 형식

DVD 이전과 플래시, 게임기 시절의 영상이다. 그릇마다 읽기 코드 하나(`asf.rs`, `rm.rs`, `ogg.rs`, `game.rs`)를 두고, 앞에서 뒤로 읽는 그릇은 `row.rs`가 색인과 탐색을 함께 맡는다. 색인이 없으면 읽으면서 만든다.

| 묶음 | 디코더 | 프로그램 크기 |
|---|---|---:|
| Windows Media | WMV1·2, MS MPEG-4 v1·v2 | 16 KB |
| | WMV3(WMV9), VC-1 | 200 KB |
| RealVideo | RV10·20·30·40 | 125 KB |
| Theora·VP3 / VP5·VP6(FLV의 6F·6A) | | 33 / 45 KB |
| Sorenson 1·3 | | 54 KB |
| Indeo 2·3 / 4·5 | | 28 / 42 KB |
| 옛 PC와 Mac | Cinepak, MS Video 1, RLE, RPZA, SMC, Animation, 8BPS, H.261, MJPEG-B | 29 KB |
| HuffYUV·FFVHUFF / DV | | 22 / 13 KB |
| 게임 | Bink 1·Smacker / THP·Mobiclip(MOFLEX·MODS) / RoQ·id CIN·CDXL·FLIC | 33 / 16 / 20 KB |

큰 표는 `video.c`의 `tables()`가 종류마다 크기를 알고 필름이 열려 있는 동안에만 빌린다. 소리에는 Smacker, Bink(DCT·RDFT), RoQ, FastAudio, AMV의 디코더를 더했다. 나머지는 음악 쪽 것을 그대로 쓴다.

이전 FFmpeg 시험에서는 FFV1(66 KB), VP9(1,287 KB)를 크기 때문에 제외했다. 이후 [libvpx로 따로 시험한 VP9](../tools/new-only/README.md)는 400×240, 초당 24장에 잡음을 넣은 영상에서 ARMv6 필터를 써도 New 두 코어의 134.2%가 필요한 것으로 추정됐다. SMV는 넣지 않았다. 날 DV(`.dv`)와 NSV 그릇은 읽지 않는다.

### CD와 화면 녹화 · Console discs and screen recordings

두 판 공통이다. STR은 2352바이트 CD 섹터(맨 앞에 RIFF/CDXA가 붙은 것도 가능)와 동기부를 뺀 2336바이트 섹터를 읽는다. 첫 영상과 첫 4비트 XA 채널을 쓴다. 처음 256섹터에서 소리 길이로 초당 장수를 추정하며, 단서가 적으면 15장으로 본다. FILM은 Cinepak과 8·16비트 PCM을 읽는다. ADX 소리는 재생하지 않는다.

Both builds use the first picture stream and first 4-bit XA channel in STR. The reader accepts raw 2352-byte sectors, RIFF/CDXA and stripped 2336-byte sectors. Timing is estimated from XA in the first 256 sectors, defaulting to 15 fps. FILM accepts Cinepak with mono or stereo planar 8- or 16-bit PCM. ADX sound is skipped.

QEMU ARM11 명령 수를 화소당으로 나눈 값이다. 오른쪽 두 열은 재생 전 판정의 한 코어 사용률이다. 소리와 표시 여유분을 포함한다. *는 합성 입력이다. 실기 속도는 아직 모른다.

Instructions per pixel from the ARM11 test, usually pictures two through five. The last two columns are the player's estimates with sound and display allowance, in percent of one core. An asterisk marks generated input. These are not console timings.

| 입력 / Input | 크기 / Size · fps | 명령 / pixel | Old % | New % |
|---|---|---:|---:|---:|
| VP4 | 608×256 · 24 | 83.7 | 252 | 84 |
| VP7 * | 320×192 · 15 | 17.8 | 38 | 12 |
| ZMBV 16-bit | 320×200 · 6 | 39.3 | 32 | 10 |
| ZMBV * | 320×200 · 15 | 48.6 | 53 | 17 |
| TSCC | 548×400 · 15 | 30.1 | 96 | 32 |
| CamStudio | 300×300 · 28 | 49.3 | 124 | 41 |
| Flash SV * | 320×200 · 15 | 48.3 | 53 | 17 |
| Flash SV2 * | 320×200 · 15 | 57.5 | 59 | 19 |
| MSZH | 352×240 · 30 | 44.6 | 103 | 34 |
| ZLIB * | 320×200 · 15 | 52.3 | 55 | 18 |
| FFVHUFF * | 320×200 · 15 | 27.4 | 37 | 12 |
| FILM Cinepak + PCM | 320×224 · 15 | 29.2 | 41 | 13 |
| STR MDEC + XA | 320×160 · 30 | 28.1 | 59 | 19 |

VP4 24장, MDEC 59장, FFVHUFF 15장, 단색 VP7 12장은 FFmpeg와 같은 YUV였다. VP7은 실제 움직이는 표본이 없어 판정에는 최소한 VP8만큼의 여유를 둔다. RGB 입력은 색변환이 달라 밝기를 비교했다. CamStudio의 시간 단위가 초당 200개여도 작은 색인에서 실제 화면이 들어 있는 칸만 세어 판정한다.

The VP4, MDEC, FFVHUFF and flat VP7 pictures matched FFmpeg exactly. For VP7 the estimate reserves at least the VP8 budget because a moving sample remains untested. For RGB sources the comparison covers luma after conversion. CamStudio retains the original timestamps while a small AVI index can identify empty slots.

MSS1의 1024×768 표본과 FFV1·Ut Video·Lagarith·DNxHD·Dirac의 720p 이상 영상은 1024×512 텍스처를 넘는다. 이 해상도에서는 디코더 실행 전에 걸러지므로 따로 시간을 재지 않았다. MSS2에는 VC-1이 필요하다. Fraps·ProRes·RV60은 검토한 허용 목록에 없다.

VP3·VP4·Theora의 공통 VLC 표 9,552바이트는 영상을 열 때만 확보한다. 표를 옮긴 뒤 VP4 24장과 합성 Theora 15장이 FFmpeg와 일치했다.

VP3, VP4 and Theora allocate their shared 9,552 bytes of VLC tables only when opened. The 24 VP4 and 15 generated Theora pictures still matched FFmpeg after the change.

### Game movies · 옛 게임 영상

위와 같은 방법으로 FFmpeg FATE 영상의 앞부분을 쟀다. 720×496 MAD는 구형 기기에서 허용 범위를 넘는다. TQI는 .wve 안의 영상도 포함한다. 같은 확장자의 Psion 소리와 .mad 음악 모듈은 파일 머리로 구분한다. 4XM은 첫 화면의 소리 선행분을 빼고 16개 구간에서 소리 길이가 표시된 시간의 절반과 맞으면 초당 장수를 두 배로 보정한다.

These are the same estimates for FFmpeg FATE movies. The harness can time a picture that playback would decline on the original model, such as 720×496 MAD. The EA reader handles EACS μ-law, SEAD, EA ADPCM and EA R1, where specified in the tested headers. Escape uses integer rates and unsigned 8-bit or signed 16-bit PCM. VMD with Indeo pictures is excluded. Jumping through a movie built from cumulative palette or codebook updates can require decoding from the first picture.

| 입력 / Input | 크기 / Size · fps | 명령 / pixel | Old % | New % |
|---|---|---:|---:|---:|
| Sierra VMD | 320×240 · 10.00 | 7.6 | 30 | 10 |
| Interplay MVE | 432×320 · 14.99 | 10.8 | 43 | 14 |
| 4XM | 240×112 · 12.50 | 39.8 | 36 | 12 |
| Xan WC4 | 320×165 · 15.00 | 46.3 | 53 | 17 |
| TrueMotion 2 | 320×240 · 15.00 | 118.1 | 120 | 40 |
| EA CMV | 200×200 · 10.00 | 28.2 | 26 | 8 |
| EA MAD | 720×496 · 30.30 | 20.4 | 193 | 64 |
| EA TGQ | 208×112 · 15.00 | 8.3 | 22 | 7 |
| EA TGV | 320×200 · 15.00 | 27.7 | 46 | 15 |
| EA TQI | 400×192 · 15.00 | 24.9 | 47 | 15 |
| Escape 124 | 320×240 · 25.00 | 32.9 | 67 | 22 |
| Escape 130 | 320×160 · 15.00 | 35.4 | 40 | 13 |
| Delphine CIN | 320×160 · 12.00 | 13.2 | 32 | 10 |
| Deluxe Paint ANM | 320×200 · 30.00 | 8.3 | 30 | 10 |
| Westwood VQA | 320×200 · 15.00 | 17.0 | 38 | 12 |
| TrueMotion 1 | 144×160 · 15.00 | 58.7 | 41 | 13 |

따로 잰 비 PCM 음성 10개는 초당 41만~299만 명령(구형 0.4~2.7%, New 0.1~0.9%)이었다. FATE 음성 13개는 겹치는 구간에서 FFmpeg와 표본 단위 시차가 없었다. 불완전한 4XM과 Xan 파일은 마지막 소리가 각각 약 0.08초, 0.07초 짧다. 끊긴 파일에서는 헤더가 원래 전체 길이를 가리킬 수도 있다. Deluxe Paint의 마지막 반복용 화면은 건너뛴다.

Measured separately, the ten compressed sound tracks took 0.41–2.99 million instructions per second (Old 0.4–2.7%, New 0.1–0.9%). The reference comparison uses all complete packets. Xan, MAD, TGQ, TQI and Escape 130 matched in YUV. TrueMotion 1, TQI and Delphine have one fewer picture than FFmpeg at a torn end. For RGB and indexed colour the worst luma comparison was 32 dB (4XM). The player omits the final ANM loop delta. The thirteen audio comparisons had zero sample offset, with shorter tails in the 4XM and Xan excerpts. Timing, sustained decoding and seeking from SD still need both consoles.

### 무게

QEMU arm11mpcore에서 센, 한 점에 드는 명령 수다. 표본마다 다르므로 `can.rs`는 대개 위쪽 값을 쓴다. 판정은 WMA 소리가 있을 때다. S 모든 그림, s 늦은 그림 생략, h 절반 크기로 그림 생략, H 절반 크기로 모두, - 무거움.

구형에서 느린 형식은 본체용 디코더를 다시 연결해 QEMU arm11mpcore에서 셌다(`codec/video/samples.py cost`, 앞 16묶음까지, 앞쪽 약 1/4을 뺀 값). CDXL 다섯 편 64.9~161.1, Motion JPEG B 134.4, Indeo 5 50.2명령/점이었다. 계획값은 각각 162, 135, 51이다. 268 MHz에 명령당 2.5클록으로 보면 영상 풀기만 CDXL 176×128(가장 무거운 표본) 1장 33.9 ms, Motion JPEG B 160×120 24.1 ms, Indeo 5 240×180 20.3 ms로 추정한다. 소리, 색 변환, 카드, 화면, 캐시 손실은 빠져 있다.

같은 방식으로 윈도 미디어 9도 세 편을 다시 쟀다. 320×240 두 편은 52.6, 54.4명령/점(한 장 404만, 418만 명령, 위 가정으로 약 37.7, 39.0 ms), 640×480 한 편은 33.9였다. 작은 화면에만 들던 비용까지 큰 화면에 곱하지 않도록 한 점에 55명령으로 보되 한 장 418만 명령부터는 종전 값(점마다 38명령)과 비교해 큰 쪽을 쓴다.

플래시 VP6F는 112×80에서 한 점 96.3명령으로 CDXL, Motion JPEG B 다음이었다. 한 장으로는 86만 3천 명령(약 8.1 ms)이다. 이 비용도 작은 화면에 한해 반영한다. 투명도가 있는 VP6A는 300×180에서 한 점 70.7명령(한 장 382만 명령, 약 35.6 ms)이라 71로 잡았다. 표본 하나씩이므로 다른 크기의 실측은 남아 있다.

| 종류 | 점마다 | 구형 320×240·15 / 24장 | 구형 400×240·24장 | 구형 640×480·15장 | New 640×480·24 / 30장 | New 720×576·25장 |
|---|---:|---|---|---|---|---|
| WMV 7 | 6 | S / S | S | h | S / S | H |
| MS MPEG-4 1·2, RealVideo 1 | 5–26 | S / S | S | h | S / S | H |
| RealVideo 2(G2) | 11–24 | S / S | s | - | S / S | H |
| WMV 8, Sorenson 1·3, Indeo 3, MOFLEX·MODS, Bink | 7–39 | S / S | s | - | S / S | - |
| Smacker | 14 | S / S | S | - | S / S | - |
| RealVideo 3(8), VP5, Cinepak, THP, DV | 24–30 | S / s | s | - | S / s | -, DV는 H |
| Motion JPEG | 13–39 | S / s | s | h | s / s | h |
| Theora, VP3, MS Video 1, RPZA, Animation, AMV | 9–39 | S / s | - | - | s / s | - |
| VP6, Indeo 4 | 20–42 | S / s | - | - | s / - | - |
| VP6A | 70.7 | - / - | - | - | - / - | - |
| WMV 9 | 33.9–54.4 | s / - | - | - | s / - | - |
| VC-1, RealVideo 4(9·10) | 34–54 | S / - | - | - | s / - | - |
| Indeo 5 | 50.2 | s / - | - | - | - / - | - |

DVD 크기 MPEG-2나 640×480 MPEG-4처럼 너무 무거우면 `Info::halve`가 가로세로를 반으로 해서 풀게 한다(`lowres`). MPEG-2 13.5 → 9.7, MPEG-4 56 → 36, RealVideo 2 10 → 5.9, MJPEG 22 → 13으로 준다. FFmpeg 디코더가 이것을 할 줄 아는 종류만 된다. 화면보다 크지 않은 필름은 줄이지 않는다. 라벨에는 `640×480 → 320×240`로 적힌다.

### 견준 것

`codec/video/samples.sh`가 FFmpeg의 시험 모음에서 받은 파일 72개와 PC에서 새로 만든 파일로 견주었다. `samples.py compare`는 그림마다 PC의 FFmpeg와 비교하고, `asan`은 온전한 묶음과 깨뜨린 묶음을 주소 검사기로 풀고, `damage`는 필름마다 묶음과 머리를 여러 방법으로 망가뜨려(비트, 토막, 잘림, 뒤바뀜, 거짓 크기) 정한 시간 동안 되풀이해 넣고(`codec/video/damage.c`), `cost`는 명령 수를 센다. 저장소에는 `crates/video/tests/old`의 작은 필름 일곱 개만 있다.

- 비트까지 같음: MS MPEG-4 1·2, WMV 7·8, VC-1, RealVideo 1–4, Theora, VP3, VP5, VP6, Bink, THP, MOFLEX(2,130장), H.263, FLV1, DV 4:1:1, FFVHUFF, MJPEG, MPEG-1·4, Sorenson 1, RoQ, AMV.
- 색을 4:2:0으로 바꾸면서 생긴 차이만 있음(46 dB 이상): Cinepak, RLE, RPZA, FLIC, Smacker, id CIN, 8BPS, Indeo 3·4·5, CDXL. 15비트 색의 MS Video 1과 Animation은 34–37 dB다.
- SMC는 영화 다섯 편으로 견주었다. 모든 그림이 있고 차이는 색 변환뿐이다(49–70 dB). MODS는 시험 파일을 구하지 못해 FFmpeg의 읽는 법과 글로만 견주었다.
- MPEG-4 인코더마다 틀리게 쓴 것이 있고, 디코더는 누구의 것인지 알아야 고쳐 읽는다. 그림 안에 이름이 없으면 AVI·ASF·MKV의 네 글자만이 그것을 말한다. `Track::letters`가 XVID·DIVX·MP4S·XVIX·UMP4·WV1F를 가려 `ftv_open`에 넘긴다. MP4S는 그림에 적힌 크기가 틀려서 전에는 깨진 그림이 나왔다. 지금은 두 카메라의 필름이 비트까지 같다.
- 소리도 견주었다. `samples.py sound`가 우리 디코더의 소리를 FFmpeg의 소리에 맞추어 겹쳐 보고 어긋난 시간, 크기, 차이를 적는다. PCM·ADPCM 129–168 dB, WMA·Cook 약 140 dB, Vorbis 136 dB, AC-3 91–98 dB, MP3 74–78 dB. 버린 묶음은 없다. 소리가 나지 않는 것은 Voxware MetaSound와 AVI 안의 Speex다.
- 안 되는 것: 머리에 설정이 없는 WMV3, 워터마크가 든 Sorenson 3, 도중에 색표가 바뀌는 AVI, 오른쪽 눈이 먼저 오는 MOFLEX의 입체.

## 테이프 위의 스틸

선반에서 테이프를 고르고 0.25초쯤 쉬면 비디오 프린터로 뽑은 사진 한 장이 위 화면의 테이프 위로 들어온다(`crates/table/src/film/print.rs`). 보다 만 필름은 멈춘 자리 앞의 온전한 그림이고, 아니면 길이의 10, 25, 45 % 순서로 찾는다. 거의 한 가지 색(검은 첫 장면)이면 다음 자리로 간다. 모든 자리가 처음으로 돌아오는 파일은 거기서 60장까지 이어서 푼다.

일은 작업 스레드의 `Job`이 하고, 디코더는 `Bench::lens`가 빌려준다. `video.c`의 방이 하나라서 디코더도 전체에 하나다. 본체에서는 `film.rs`의 `STATE`가 `LOOKS`인 동안이 그것이고, 필름을 열면 스틸을 멈추고 주 스레드는 다음 화면마다 빈 디코더를 예약한다(`RESERVED`). 화면 안에서 기다리지 않는다. 한 번에 카드를 4 MB까지만 읽고, 구형은 640×480점, New는 1024×576점을 넘으면 찍지 않는다. 최근 8장을 기억한다. 못 찍은 필름에는 사진이 없다.

`codec/video/stills.sh`가 실제 디코더로 파일마다 스틸을 PPM으로 적는다. 시험 필름 69개 가운데 65개에서 나왔고, 나머지 넷은 열 수 없는 파일이다. PC에서 가장 긴 한 걸음은 4 ms, 구형 본체의 시간은 재지 않았다.

## 재현

전용 사본에서 아래 명령을 실행한다. 병합용 스크립트는 필요하지 않다. 영상 FFmpeg 빌드 전에 음성 빌드의 고정 소스가 준비돼 있어야 한다.

```sh
cargo test -q -p ft-video
cargo clippy -q -p ft-video --no-deps --all-targets
cargo build -q -p ft-video --examples
python3 crates/video/tests.py
bash codec/video/build.sh host
bash codec/video/build.sh asan
bash codec/video/build.sh arm
bash codec/video/sizes.sh
bash codec/video/check.sh
bash codec/video/check.sh asan
bash codec/video/mvd-test.sh
bash codec/video/samples.sh
bash -c 'python3 codec/video/samples.py compare ~/ctr/codec/samples/film/*'
bash -c 'EACH=20 python3 codec/video/samples.py damage ~/ctr/codec/samples/film/*'
bash -c 'python3 codec/video/samples.py sound ~/ctr/codec/samples/film/*'
bash codec/video/audio.sh
python3 codec/video/profile.py
bash codec/video/convert-test.sh
bash -c 'cd "$CARGO_TARGET_DIR/films" && ../debug/examples/damage b.mp4 x.avi a.mkv o.webm h.3gp'
```

- `mvd-test.sh`: `mvd.c`와 고친 libctru 호출을 대역 서비스와 함께 돌린다. FFmpeg로 만든 H.264 여섯(B 그림 없음, B 3장, 슬라이스 4개와 15개, 피라미드 B 8장, 전체 범위의 BT.709)을 처음부터 끝까지, 그리고 모든 키로 뛰며 풀어 그림의 내용과 시각, 순서를 견준다. 대역은 G1처럼 답하고, 달리도 답한다: 그림이 받는 동안 오는 경우, 청할 때 오는 경우, 그림과 함께 OK, BUSY, 첫 묶음을 바로 받거나 다시 바라는 칩, 반쪽씩 받는 칩, 한 부분씩 받는 칩, 설정을 미루는 칩, 마지막 그림을 안 주는 칩, 가장자리를 안 쓰는 칩, 깨진 묶음과 다음 묶음에서야 드러나는 깨진 묶음, 그림이 끊기는 칩, 그림이 끝없이 나오는 칩, 죽은 세션, 꽉 찬 세션, 없는 서비스, 끝에서 영영 BUSY를 흉내 낸다. 대역은 캐시를 따로 두어 빠진 flush와 invalidate를 잡는다. 모든 호출이 2초 안에 돌아온다. SPS와 PPS는 한 비트씩 뒤집고 한 바이트씩 잘라도 넘어가지 않는다.
- PC에서 시계·자막·입체·기종 판정·MKV 묶음 분리 8개 시험을 통과했다. 59.83 Hz에서 23.976~60장 여섯 가지 속도를 2시간씩 모의 실행했다. 중간에 10초간 화면만 늦춰도 끝 오차가 반 장 이내다. 파일에서 실제 소리를 출력한 장기 시험은 아니다.
- MP4, MOV, M4V, 3GP, AVI, MKV, WebM, TS, PS의 14개 입력에서 ffprobe와 트랙별 패킷 수·크기·표시 시각(±2 µs)·영상 키를 대조했다. DPG는 직접 묶은 MPEG-1과 MP2 67개 패킷을 읽고 원래 영상과 대조했다. AVI 선택 색인 삭제·손상 후에도 같은 패킷이 나왔다. 키 시각과 그 1 ms 뒤를 역순으로 탐색했다.
- FFmpeg와 순서대로 비교한 YUV 15개 중 11개는 일치, MPEG-4 네 개는 96.94 dB였다. PC FFmpeg에서 MKV 원시 영상 출력 시 중복 DTS와 WebM Opus 헤더 경고가 있었다. ASan은 정상 영상 전체와 첫 묶음의 절단·반전 8가지와 API 경계를 확인했다. Rust 읽기 쪽은 입력 15개 각각 10만 건씩 변형·절단해 열기, 앞 네 묶음까지, 일부 탐색을 검사했다. 3시간 길이의 30장/초 가상 MP4에서 co64로 4 GiB 경계의 마지막 묶음까지 두 번의 원본 읽기로 탐색했다. 4 GB 실파일과 모든 변형의 끝까지 재생은 시험하지 않았다.
- PC에서 같은 15개 파일의 무음 트랙을 ft-codec으로 열어 한 파일마다 48,000~49,536쌍을 오류 없이 얻었다. 출력 장치나 지연 보정은 포함하지 않는다. MP4와 MKV의 내장 자막은 ffprobe의 시작 시각과 본문 묶음 크기가 일치했다. MP4 끝의 빈 자막도 반환한다. 가변 비트율 MP3 설정으로 다시 묶은 AVI는 전체 68개 패킷으로 수가 일치했다.
- QEMU에서 15개 입력을 각각 24~25장 디코딩했다. ARM 시험기는 출력 장수와 힙을 기록한다. 픽셀 일치 판정은 PC에만 해당한다.
- 분할 MP4, 여러 편집 구간 조합, AVI의 복잡한 B 그림, 특수 TS·PS와 여러 프로그램, AUD 없는 H.264 전송 스트림, 동적 규격 변경은 보장하지 않는다. 영상 페이지와 본체 출력 연결, 실기·3DS 에뮬레이터에서의 조작은 이 부품의 시험에 포함하지 않았다. 기존 DSi 디코더 코드나 표를 옮기지 않았다.

## 화면과 재생 연동

영상 모듈은 화면에 크기와 권장값을 전달한다. 시계 정지·재개·반복, 늦은 그림 건너뛰기와 자막 경계를 시험했다. 실제 글자 폭과 출력은 재생 화면에서 확인한다.
