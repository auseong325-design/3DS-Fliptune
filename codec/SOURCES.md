# Stage 0 source pins

Checked 2026-12-24 against the [FFmpeg download page](https://ffmpeg.org/download.html) and [Opus releases](https://opus-codec.org/downloads/). SHA-256 covers each download before extraction. All third-party source and build trees stay under `~/ctr/codec` in WSL.

| Input | SHA-256 |
|---|---|
| [FFmpeg 9.1](https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz) | `1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433` |
| [Opus 1.6.1](https://downloads.xiph.org/releases/opus/opus-1.6.1.tar.gz) | `6ffcb593207be92584df15b32466ed64bbec99109f007c82205f0194572411a1` |
| [Ubuntu fdkaac 1.0.0-1build1 amd64](https://archive.ubuntu.com/ubuntu/pool/multiverse/f/fdkaac/fdkaac_1.0.0-1build1_amd64.deb) | `d286ed21e510c3af09f1e895fc80368474748ae866e17064b1d56c91d73a5868` |
| [Debian libfdk-aac2 2.0.2-1 amd64](https://deb.debian.org/debian/pool/non-free/f/fdk-aac/libfdk-aac2_2.0.2-1_amd64.deb) | `65312f10cc6cb28bb1a2ee02153181500769b5ceef54f1fe74390bc47cabd297` |

## Local build edits

- FFmpeg 9.1, modified 2026-12-24 by fetch.sh. Start libavutil/log.c with a null log callback. Use AV_TX_NB as the private transform wildcard in tx_priv.h because ARM short enums truncate INT32_MAX. Public transform IDs remain unchanged. The ARM build disables strict aliasing and allows pointer-type diagnostics as warnings for 32-bit int versus newlib's 32-bit long in AAC and MPEG audio. GCC also warns about the two VLC union widths in add_level. The recursion limit depends on the selected width.
- Opus 1.6.1, modified 2026-12-24 by fetch.sh and opus-exact.sed. Use the full product for MULT16_32_Q15 and the generic complex FFT multiplies. The original optimized versions drop low bits. The remaining EDSP, Media and ARM assembly paths stay enabled. The standard archive contains encoder objects. The app references only the decoder and the final smoke link contains no opus_encode symbols.

## Host only

Ubuntu FFmpeg/ffprobe 8.0.1-3ubuntu2 supplies libmp3lame, FLAC, libopus and packet extraction. It lacks an HE encoder. Ubuntu libfdk-aac2 2.0.2-3~ubuntu5 rejected profile 5. The optional Debian package above supports both profiles via fdkaac. Both packages are unpacked locally, without installation. The fdkaac frontend is zlib-licensed and FDK uses the separate Fraunhofer FDK AAC license. No encoder executable or FDK code is linked or copied to the app.

NumPy 2.5.3 generates a seeded nonmusical stereo measurement signal. Each input is exactly six seconds. MP3 is 320 kb/s CBR at 44.1 kHz. HE-AAC v1 and v2 target 64 and 32 kb/s at 44.1 kHz with dual-rate SBR. FLAC stores the full 24-bit source at 96 kHz. Opus uses 128 kb/s CBR, 48 kHz and 20 ms frames. Only complete raw access units are kept. No recording or existing music was used.

## 플레이어

같은 FFmpeg 소스의 LGPL 구성에 vorbis와 alac를 추가했다. mp3는
`mpegaudiodec_template.c`의 layer 분기로 I·II도 푼다. Opus는 기존 정적
라이브러리 안의 multistream도 연결한다. 추가 외부 의존성은 없다.

2단계 기본 구성은 wavpack, ape, tta, tak, wmav1, wmav2, wmapro, wmalossless,
wmavoice, ac3, eac3, amrnb, amrwb, speex, adpcm_ima_wav, adpcm_ms, mpc7, mpc8,
atrac3다. CONFIG_GPL, CONFIG_NONFREE,
CONFIG_VERSION3이 0이다. Cook/RealAudio나 외부 디코더를 켜지 않는다.

2026-12-24 ARM 전용 변경. arm.sh가 빌드 폴더의 사본에서만
libavcodec/aacsbr_template.c의 10개 창 연산과 sbrdsp_template.c의
sum64x5를 자체 qmf.S로 교체한다. 보조 함수에 -funroll-loops를 사용한다.
qmf.S는 LGPL-2.1-or-later다. 원래 libavcodec.a는 빌드 폴더의
ff/libavcodec에 남는다. 비교 방법과 개별 링크 비용은 README.md에 있다.
2026-12-26부터 lossless_audiodsp_init_arm.c를 새로 쓰고 wmalosslessdec.c에서
샘플마다 지우는 memset과 길이 올림을 뺀다. 새 필터 taps.S도 LGPL-2.1-or-later다.
같은 날부터 host·asan·arm 모두 wma.sh가 wmadec.c, wmaprodec.c, wmalosslessdec.c의 사본에 wma.patch를 적용한다. 곡의 끝에서
빠지던 소리를 내고, 잘린 파일의 마지막 잡음을 버린다.

2026-12-26 앱 크기. 모든 FFmpeg 파일은 quiet.h를 먼저 읽는다. small.sh가 libavutil의 tx.c와 tx_template.c 사본을 고치고,
부르는 곳이 없는 오브젝트(목록은 small.sh)를 빼고 small.c를 넣는다. 영상 쪽은 video/small.sh가 H.264 파일들, videodsp.c,
pixdesc.c, msmpeg4dec.c, msmpeg4_vc1_data.c, mpeg4videodec.c, ituh263dec.c의 사본을 고친다. 새로 쓴 small.c, quiet.h, room.h도 LGPL-2.1-or-later다.

2026-12-26 드문 파일. 같은 FFmpeg 소스의 LGPL 구성에 dca, truehd, mlp, atrac1, atrac3p, atrac9, hca, xma1, xma2, mp4als, shorten,
ra_144, ra_288, cook, sipr, ralf, qdm2, qdmc, mace3, mace6, qcelp, twinvq, gsm, gsm_ms, g722, g723_1, g726, g726le, g728, g729, ilbc,
evrc, truespeech, dss_sp, nellymoser, sbc, aptx, aptx_hd, qoa, osq, rka, wavarc, bonk, dfpwm, msnsiren, interplay_acm과 ADPCM 39종을
더했다(정확한 목록은 build.sh). more.sh가 빌드 폴더의 사본에서만 다음을 고친다. 큰 변환표는 파일이 열려 있는 동안만 힙에
둔다(room.h, sound_room.h). DTS는 core만 푼다(XLL·LBR 오브젝트를 뺀다). TrueHD·MLP는 스테레오용 substream만 푼다. Cook이 처음 두
패킷을 버리던 것을 없애고 앱이 잘라낸다. GPL·nonfree·version3 구성은 여전히 0이고 외부 라이브러리는 없다. RKA·Bonk·Interplay ACM의 사본에는 rare.patch를 적용한다:
나눗셈과 필터를 rare.h와 rare.S로 옮겨 RKA는 110 %에서 62 %로 줄었고, RKA와 Bonk가 한 번도 다 쓰지 않던 메모리 3–4 MB를 뺐고, 큰 소리의
ACM 덩어리가 버퍼보다 길어 끊기던 것을 고쳤다(libacm과 모든 샘플이 같다). OKI ADPCM은 두 가지 계산법을 모두 안다. rare.h, rare.S, rare.patch는
LGPL-2.1-or-later다. WavPack 디코더가 풀어낸 DSD 비트는 앱의 DSD 필터로 간다. ilbcdec.c에는 WebRTC에서 온
상수와 그 BSD 고지가 있다. 파일을 읽는 쪽(crates/media)은 형식의 사실만 보고 새로 쓴 MIT 코드다.
