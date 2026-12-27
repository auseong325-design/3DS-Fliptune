# 2단계 파일 형식과 디코더 연결

`ft_media::open`과 `probe`가 공통 입구다. 아래는 로컬 FFmpeg 9.1 소스의 입력 조건과 이 파서의 출력 규약이다. 목록에 있다고 3DS 빌드에 디코더가 들어 있는 것은 아니다. 현재 연결은 `codec/dec.c`의 이름 선택과 빌드 설정을 함께 확인한다.

## 패킷

표의 숫자는 `Codec` 값이다. 별도 설명이 없으면 `block_align`은 0, `Stream.extra`는 FFmpeg의 extradata다. 채널 수와 표본율은 `Stream.channels`와 `rate`를 쓴다. 압축 입력과 extradata 끝에 FFmpeg가 요구하는 0 패딩을 붙이되 길이에 넣지 않는다.

| 값 | FFmpeg 이름 | extra와 패킷 |
|---|---|---|
| 9 | tta | TTA1 헤더 22바이트 전체. 탐색표를 제외하고 한 프레임과 끝의 CRC까지. 마지막 표본 수는 헤더의 총 길이로 정한다. |
| 10 | wavpack | 버전 u16 LE. initial에서 final까지 32바이트 wvpk 헤더를 포함한 모든 채널 블록을 연결한다. hybrid는 .wv만 읽고 보정 파일은 열지 않는다. float와 32비트 정수 구별은 블록 플래그에 있다. |
| 11 | ape | 버전·압축 단계·플래그를 각각 u16 LE로 나열한 6바이트. 패킷은 표본 수와 바이트 이동량을 각각 u32 LE로 쓰고 첫 오디오 바이트 기준으로 4바이트 경계에 맞춘 데이터가 이어진다. bits_per_coded_sample은 Stream.bits. Rust 어댑터가 C 호출에만 12바이트를 앞에 붙인다. |
| 12 | mpc7 | 소리가 481프레임 늦게 나와 `Stream.start`가 481이다(mpc8은 여기에 헤더의 앞 무음을 더한다). 길이는 그것을 뺀 것이다. 파일의 8번 바이트부터 16바이트. 패킷은 건너뛸 비트 수 1바이트, 0 세 바이트, 겹칠 수 있는 LE 32비트 단어들. 탐색 시 앞선 32개 프레임에서 시작한다. |
| 13 | mpc8 | SH의 두 설정 바이트. AP의 본문만 보낸다. 한 AP에서 여러 1152프레임 출력이 온다. 엔진은 하나씩 받는다. |
| 14 | tak | STREAMINFO 본문에서 CRC를 뺀 값. 0xff 0xa0 동기어부터 다음 유효 헤더 전까지 한 프레임이다. 형식이 적힌 프레임은 드물어서 디코더를 열 때 `dec.c`가 이 extra로 만든 프레임을 한 번 넣는다. |
| 15·16 | ac3 · eac3 | extra 없음. 0x0b77로 시작하는 한 동기 프레임. 종속 E-AC-3 서브스트림은 거절한다. MP4의 `ac-3`·`ec-3`는 1536프레임짜리 패킷이다. |
| 17 | dca | extra 없음. 16비트 대·소엔디언 DTS 코어 프레임 전체. DTS-HD와 14비트 패킹은 대상 밖이다. 읽기만 하고 앱에 디코더는 없다(`codec/README.md`). |
| 18·19 | amrnb · amrwb | extra 없음. 파일 서명을 제외하고 ToC 바이트를 포함한 20ms 한 프레임. 단일 채널이다. MP4·3GP의 `samr`·`sawb`는 한 패킷에 여러 프레임이 들어 있을 수 있다. |
| 20 | speex | 첫 Speex 헤더 전체. 주석과 추가 헤더를 지나 Ogg 오디오 패킷 하나씩. |
| 21·22 | dsd_lsbf_planar · dsd_msbf_planar | DSF. extra 없음. 채널별 평면, 끝의 채널별 패딩은 제외한다. 명목 block_align은 채널당 블록 크기 × 채널 수. |
| 23 | dsd_msbf | DFF의 비압축 DSD. extra 없음. 채널 교차 순서로 최대 채널당 4096바이트. |
| 24~28 | wmav1 · wmav2 · wmapro · wmalossless · wmavoice | 아래 ASF 규약을 따른다. |
| 2·7 | aac · alac | CAF의 kuki에서 각각 AudioSpecificConfig 또는 ALAC 설정 24바이트를 얻는다. 기존 MP4용 디코더와 같은 형식이다. 한 패킷은 data의 한 압축 단위다. |

ASF는 `Stream.extra` 앞 12바이트에 block_align, bits_per_coded_sample, bit_rate를 u32 LE로 저장한다. `dec_open`이 이 세 값을 읽은 다음의 cbSize 바이트가 FFmpeg extradata다. WMA1은 보통 4바이트, WMA2는 10바이트, Pro·Lossless는 18바이트 이상, Voice는 46바이트다. 패킷은 선택한 스트림의 미디어 객체 하나다. 조각을 합치고 Audio Spread의 순서를 복원한다. 여러 블록이 들어 있으면 block_align을 지키고 출력이 빌 때까지 받는다. 파일 끝에는 지연 출력을 받는다(`Decoder::end`).

WMA1·2의 첫 블록은 곡으로 들어가는 겹침이라 `Stream.start`가 한 블록이고, 비트 저장소를 쓰는 인코더는 그 앞에 한 블록을 더 두므로 두 블록이다. Windows의 디코더도 이만큼 자른다. 파일 끝에는 마지막 패킷에서 시작한 블록이 하나 더 있고, 그 뒤로 마지막 블록이 사라지기 시작하는 곳까지가 온전한 소리다. FFmpeg는 이 둘을 빠뜨리므로 `codec/wma.patch`가 고친다. 비트 저장소를 쓰는 파일은 블록이 패킷에 걸쳐 있고, 패킷 첫 바이트의 아래 네 비트가 그 안에서 끝나는 블록 수다. 그래서 이 둘은 프레임 단위로 정확히 찾아간다. Pro·Lossless·Voice는 시각을 밀리초에서 표본으로 환산하고 패킷의 frames를 0으로 둔다. Pro와 Lossless의 블록은 128의 배수에서 시작하므로 올림하면 정확한 자리가 된다. 이 둘은 첫 바이트의 0x08 비트가 선 패킷에서만 해독을 시작할 수 있어 탐색이 1.5초, 안 되면 12초 앞에서 그런 패킷을 찾는다. Voice는 1 ms까지다.

DSD는 8비트씩 센다. DSD64와 128의 rate는 352800과 705600이다. `codec/rs`의 필터가 88200 Hz로 바꾸며 6프레임 늦으므로 `Stream.start`가 그만큼이다(`DSD_DELAY`). DSD256은 거절한다. APE와 Musepack 8의 패킷은 2^20프레임, 나머지는 131072프레임까지다. APE는 디코더가 4608프레임씩 내주므로 출력 버퍼는 작다. APE 32비트는 Rust 어댑터가 받지 않는다.

## Rust 경로

W64·CAF·AU·VOC의 PCM과 G.711은 기존 pcm 모듈을 거친다. WAV·W64 IMA와 MS ADPCM, AIFC·CAF ima4는 Rust에서 PCM16으로 푼다. 콘솔 스트림도 PCM16 LE 교차 패킷을 돌려준다. `Stream::loop_points()`의 끝 프레임은 포함하지 않는다. `track_count()`와 `ft_media::stream::open_track(src, index)`의 트랙 번호는 0부터다. 일반 open은 첫 트랙을 고른다. 이 API가 메뉴나 반복 정책을 바꾸지는 않는다.

`ft_media::cue::parse`는 여러 FILE의 상대 경로, 가수와 제목, INDEX 01을 읽는다. `start`와 `end`는 1/75초 단위이며 같은 파일에서만 다음 트랙의 시작을 끝으로 쓴다. 경로 해석은 호출자가 한다. `apev2::read_end`는 뒤쪽 태그를 제외한 끝 위치와 선택한 태그를 반환한다. MPEG 경로에는 이미 id3::back이 있어 추가로 부르지 않는다.

## 재현

프로젝트 루트에서 아래 순서로 실행한다. 만든 벡터는 CARGO_TARGET_DIR에만 있다.

```sh
python3 tools/formats2.py
cargo test -q -p ft-media
env CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true cargo test --release -p ft-media --test formats2 -- --ignored --nocapture --test-threads=1
```

FFmpeg로 쓴 파일은 ffprobe의 패킷 길이와 바이트 또는 FFmpeg의 s16le 출력과 비교한다. 나머지는 직접 조립한 헤더와 예상 바이트를 비교한다. 뒤에서 앞으로 여러 지점의 탐색 결과를 연속 읽기와 대조한다. 변형 시험은 파일별 10만 번 한 비트를 바꾸고 일부는 길이도 잘라 probe, open, 첫 패킷, 탐색, 다음 패킷을 시도한다. CUE는 10만 번 한 바이트를 바꾼다. 오디오 디코더의 출력 지연, 실제 기기의 속도와 메모리, 청음은 이 시험에 포함되지 않는다.
