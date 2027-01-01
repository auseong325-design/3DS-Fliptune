# 음악 형식 · Music formats

[한국어](#한국어) · [English](#english)

## 한국어

3DS Fliptune은 New 기종에서 음악 확장자 **383종**, 구형에서 **374종**을 지원한다. DSi Fliptune 1.1.1과 1.1.27의 음악 확장자 176개는 구형에서도 모두 인식한다. 일반 음악 폴더에 넣으면 된다. 시스템 폴더와 일부 앱 폴더는 검색에서 제외한다.

기존 합성 카드로 **106종**을 PC 엔진에서 끝까지 재생하고 각각 한 번씩 탐색했다. 그 뒤에 더한 형식은 [드문 파일](#드문-파일)에 따로 적었다. 구형·New 열은 이전 설치판을 에뮬레이터로 실행한 기록이다. 두 설정에서 각각 105곡이 시작됐다. 실제 기기와 최신 통합판의 결과는 아직 없다.

### 공개판과 전체판

**1.1.27 배포판의 집계 기준**

음악 파일의 확장자를 중복 없이 센 수치다. 하나의 디코더가 여러 확장자를 처리할 수 있고 같은 확장자라도 파일 안의 코덱에 따라 재생 여부가 달라진다. `.m4a`에는 AAC와 ALAC가 모두 쓰인다. 영상 55종, 앨범·디스크, 재생목록, 가사·악기·라이브러리 파일은 이 수에 더하지 않는다.

| 본체 | 음악 확장자 | 지원 범위 |
|---|---:|---|
| 3DS · 3DS XL/LL · 2DS | 374개 | 두 세대 공통 |
| New 3DS · New 3DS XL/LL · New 2DS XL/LL | 383개 | 공통 374개와 New 전용 9개 |

New 전용 확장자는 `usf miniusf ssf minissf minidsf psf2 minipsf2 qsf miniqsf`다. mini 파일이 참조하는 라이브러리와 폴더 구조를 유지한다. Windows의 전송 목록에는 음악 외의 동반 파일과 전송 전용 확장자도 보인다.

기본값인 공개판(`free`)은 New 기종에서 음악 확장자 **383종**, 구형에서 **374종**, 영상 확장자 **55종**을 지원한다. AAC Main·LC·LTP를 재생한다. HE-AAC와 HE-AAC v2는 LC 부분만 원래 길이로 나온다. 고음 확장은 빠지고 v2는 모노로 들릴 수 있다. H.264는 New의 영상 칩이 받는 파일만 볼 수 있다. 소리만 지원하지 않는 영상은 무음으로 재생한다.

배포 파일과 동봉 소스는 `free` 구성만 제공한다. 아래의 이전 전체판 수치는 과거 호환성 시험 기록이다.

`ec3 eac3 at9 xma lc3 lc3plus mha mhas`는 전송할 수 있으나 이 배포판에서는 재생할 수 없다. `moflex mods`도 재생 대상에서 제외한다. 목록에 일부 파일이 남아 있어도 재생 가능하다는 의미는 아니다.

아래 확장자 목록은 공개판 기준이다. 기존 재생·탐색·부하 시험 수치와 드문 파일 및 게임 녹음의 비교 결과는 이전 전체판 기준이다. 추가 형식은 합성 입력과 호스트·ARM11 명령어 시험으로 검증했다. 실기에서의 재생과 부하 측정은 남아 있다.

### 한눈에 보기

구형은 3DS·3DS XL·2DS, New는 New 3DS·New 3DS XL·New 2DS XL이다. ○는 재생 시작을 확인한 예시, △는 시작했지만 [무거운 설정](#무거운-파일)이 있는 형식, —는 이 카드에서 재생 미확인이다. 두 파일의 표시 정보가 겹친 GBS·SAP는 †로 묶었다.

| 종류 | 확장자 | 구형 | New | 뛰기 | 끊김 없이 이어짐 | 한 파일에 여러 곡 |
|---|---|:---:|:---:|---|---|---|
| MPEG | mp3 | ○ | ○ | 정확 | ○ (LAME 정보가 있을 때) | |
| | mp2 mp1 mpa m2a m1a | ○ | ○ | 15 ms 이내 | 시작 9–15 ms 지연 | |
| AAC | m4a m4b m4r mp4 mov | ○ | ○ | 정확 | ○ | |
| | aac adts | ○ | ○ | 23 ms 이내 | 시작 20–23 ms 지연 | |
| Ogg | ogg oga | ○ | ○ | 정확 | ○ | |
| | opus | △ | ○ | 정확 | ○ | |
| | spx | ○ | ○ | 0.02초 안 | 앞에 0.01초 | |
| Windows Media | wma asf wmv | ○ | ○ | 정확 | 끝의 0.03초가 빠질 수 있음 | |
| 무손실 | flac tta | ○ | ○ | 정확 | ○ | |
| | alac wv caf | △ | ○ | 정확 | ○ | |
| | ape mac | △ | ○ | 정확 | ○ | |
| | tak | — | — | 미확인 | 미확인 | |
| Musepack | mpc mp+ mpp | ○ | ○ | 정확 | ○ | |
| DSD | dsf dff | △ | ○ | 정확 | ○ | |
| PCM | wav wave w64 aif aiff aifc au snd voc | ○ | ○ | 정확 | ○ | |
| 영상의 소리 | ac3 | ○ | ○ | 0.01초 안 | 뒤에 0.03초까지 | |
| | mka mkv webm weba | ○ | ○ | 정확 | WebM 끝 20 ms 길어짐 | |
| 전화기 | amr awb | ○ | ○ | 6 ms 이내 | 끝 8–11 ms 짧음 | |
| 게임기의 녹음 | brstm bcstm bfstm | ○ | ○ | 정확 | ○ | 트랙 정보가 있을 때 |
| | brwav bcwav bfwav bwav dsp strm swav vag ast adx | ○ | ○ | 정확 | ○ | |
| 트래커 | mod xm s3m it mtm stm 669 uni umx dsm nst | ○ | ○ | 정확 | ○ | UMX 35–83은 IT·XM·S3M·MOD·WAV·MP2·Ogg를 수록 순서대로 엽니다. 내보내기 항목은 최대 256개이며 같은 위치는 한 번만 읽습니다. 다른 재생기와 대조하지 않았습니다. |
| 트래커 | mdat tfx | 첫 설명 줄 | — | 정확 | 파일별 | 4채널 TFMX. 같은 폴더의 .smpl(최대 4 MiB) 또는 TFHD·TFMX-MOD 합본을 읽고 여러 곡을 앨범으로 표시합니다. 7채널 믹싱·SID 명령과 일부 효과는 지원하지 않습니다. 세 입력의 전체 출력은 같았고 TFHD의 첫 음만 libtfmxaudiodecoder와 대조했습니다. |
| 트래커 | fc fc13 fc14 smod hip hipc | — | — | 정확 | 파일별 | Future Composer 1.3·1.4와 4채널 Hippel 원본·COSO. 여러 곡은 앨범으로 표시합니다. 실행 파일·7채널·SSMP는 지원하지 않으며 일부 효과가 다릅니다. libtfmxaudiodecoder와 첫 음만 대조했습니다. |
| 트래커 | symmod | — | — | 정확 | 파일별 | Symphonie의 내장 모노 원시 표본과 PACK 압축. 여러 시퀀스를 차례로 재생합니다. 가상 악기·외부 표본·DSP는 지원하지 않으며 일부 효과가 다릅니다. libopenmpt와 첫 음만 대조했습니다. |
| 트래커 | j2b | — | — | 정확 | 파일별 | Galaxy AM·AMFF 모듈. 압축 전후 각각 8 MiB까지. 악기 엔벌로프와 일부 효과는 빠집니다. 두 예제의 첫 음만 libopenmpt와 대조했습니다. |
| 트래커 | plm c67 dmf ams gt2 | — | — | 정확 | 파일별 | Disorder Tracker 2, Composer 670 PCM 전용, X-Tracker 5–10, Extreme’s Tracker 1.x, Graoumf Tracker의 내장 PCM 샘플 모드. 생성 예제의 첫 음만 libopenmpt와 대조했습니다. 일부 효과와 반복 방식은 다르며 외부 표본, C67 FM, Velvet Studio는 지원하지 않습니다. |
| 트래커 | mo3 | — | — | 정확 | 파일별 | PCM, 델타 압축 2종, 개별 MP3·Vorbis 샘플. v4·5의 XM 예제에서 첫 음 높이를 libopenmpt와 대조했습니다. 공유 샘플과 공유 Vorbis 헤더는 지원하지 않으며 일부 효과와 IT·S3M 재생 방식은 다릅니다. |
| 트래커 | ims digi dtm mptm | — | — | 정확 | 파일별 | |
| 아미가 | ahx hvl | — | — | 정확 | 반복과 페이드 | ○ |
| | med amf gdm ult asy imf okt stx far ptm dbm mmd mmd0 mmd1 mmd2 mmd3 wow psm mdl rtm liq sfx mt2 | — | — | 미확인 | 미확인 | |
| MIDI · 레코포저 | mid midi rmi kar rcp r36 g36 g18 | ○ | ○ | 정확 | 끝의 울림까지 | |
| DOS | mus xmi hmi hmp | — | — | 잔향 차이 | 마지막 음까지 | XMI |
| 옛 게임기 · 컴퓨터 | nsf nsfe ay sid psid rsid | ○ | ○ | 정확 | 곡이 정한 끝까지 | ○ |
| | gbs sap | † | † | 정확 | 곡이 정한 끝까지 | ○ |
| | hes kss | ○ | ○ | 정확 | 곡이 정한 끝까지 | KSSX의 곡 수가 있을 때 |
| | spc vgm vgz gym | ○ | ○ | 정확 | 곡이 정한 끝까지 | |
| AdLib | cmf | — | — | 타악기 잔향 차이 | 파일의 시간 | |
| 애드립 | rad hsc wlf lds a2m amd mad dfm rol d00 mkj ksm rix mkf xad | — | — | — | 기록 시간 또는 반복 | D00, MKF |
| ZX 스펙트럼 | pt3 ts psg pt1 pt2 stc stp asc as0 psc sqt ftc gtr | — | — | 파일 기준 | PT3 반복, PSG 기록 시간 | |
| 칩 기록 | sndh sc68 | 제목·작곡가 | — | 정확 | 파일별 | 68000 재생 코드가 든 비압축 Atari ST YM2149 곡. 여러 곡은 앨범으로 표시합니다. MFP 지연 타이머를 지원합니다. 외부 재생기·ICE·STE DMA·Paula·운영체제 호출은 지원하지 않습니다. 생성한 예제의 YM 쓰기만 Musashi와 대조했고 타이머 시각과 실제 파일은 확인하지 않았습니다. |
| 칩 기록 | s98 dro ym vtx mdx | — | — | 정확 | 파일의 시간과 반복 | |
| 닌텐도 DS | sdat ncsf | ○ | ○ | 정확 | 곡이 정한 끝까지 | SDAT 및 곡 번호 없는 NCSF |
| | sseq minincsf 2sf mini2sf | ○ | ○ | 정확 | 곡이 정한 끝까지 | |
| GBA · PlayStation | gsf minigsf psf minipsf | △ | ○ | 정확, 먼 곳은 기다림 | 곡이 정한 끝까지 | |
| 닌텐도 64 · New 전용 | usf miniusf | — | △ | 먼 구간은 기다림 | 길이와 페이드 태그 | miniUSF에 필요한 .usflib를 함께 두세요. |

[106종의 엔진 측정값](FORMATS-engine.txt)에서 ‘정확’은 PC 엔진이 표시한 위치와 출력 파형의 차이가 5 ms 미만이었다는 뜻이다. 녹음은 합성 원음, 연주하는 음악은 처음부터 연주한 출력과 견줬다. 이어짐의 ○는 이 예시에서 버퍼가 비지 않았고 녹음의 시작·끝 차이가 각각 5 ms 이내였다는 뜻이다. 연주 형식에는 따로 비교할 원음이 없다. 파일에 든 무음과 페이드가 남을 수 있다. MP3·M4A·FLAC의 시험용 표지는 태그에서 위치와 크기를 확인했다.

† GBS와 SAP의 합성 제목이 같아 일반 곡 목록에서 한 항목만 확인했다. 0.9초 뒤 탐색 상태를 확인했을 때 구형은 이 항목이 아직 재생 중으로 표시되지 않았다. 총 105곡 중 구형 104곡, New 105곡에서 탐색 뒤 재생 상태를 확인했다. 두 기록 모두 버퍼 부족 횟수는 0이었다. 첫 소리가 실제로 나온 시각은 이 기록만으로 알 수 없다.

잘못 붙은 확장자도 파일 머리에서 형식을 알아내면 열 수 있다. 검색 대상인 이름이어야 하며, 표시가 없는 DSP와 일부 트래커는 올바른 확장자가 필요하다. 연주하는 음악은 먼 곳을 찾을 때 앞에서부터 계산하므로 기다릴 수 있다.

### 3DS 추가 음악 형식

같은 확장자에서도 내부 형식과 연산량에 따라 재생 가능 여부가 달라진다. 아래 표는 3DS용 개발판의 목록이다. 실제 본체 재생 시험은 남아 있다.

| 추가 음악 | 확장자 | 범위 |
|---|---|---|
| 닌텐도 시퀀스 | bcseq cseq brseq rseq bfseq fseq bcwsd cwsd ssar | 필요한 악기·파형을 함께 둔다. 일부 명령과 뱅크 구조만 지원한다. |
| 게임 녹음 | sadl sad mdsp ste mpdsp ddsp dspw iadp csmp g1l dtk svag kwa itl lstm mcadpcm ndp adpcmx wsd was isws trk switch_audio | 확인된 헤더, 블록 구조와 채널 배치만 재생한다. |
| 게임 악보와 재생 지시 | bms txtp | TXTP는 같은 폴더와 하위 폴더에서 한 음원과 곡 번호를 읽는다. PCM 일부 편집과 원래의 반복 해제도 가능하다. 빈 파일이면 이름에서 대상을 읽는다. |
| Atari 8비트 | cmc cm3 cmr cms dmc dlt mpt mpd rmt tmc tm8 tm2 md1 md2 | POKEY 모듈이며 다른 형식의 동명 확장자는 제외한다. |
| 트래커 | oxm m15 stk gtk ice st26 dsym 667 fmt sfx2 mms pt36 puma xmf itp cba etx ftm gmc | FMT는 FMTracker 1.1이다. FTM은 FTMN 계열이며 FamiTracker 프로젝트는 열지 않는다. |
| 트래커 압축 | mmcmp pp pp20 xpk | 압축을 푼 뒤 모듈 형식을 검사한다. XPK는 SQSH를 지원한다. |
| 휴대폰 | mmf mld mfi rtttl rttl rtx imy imelody emy ott | MMF 단일 ATR 및 MTR 일부, MFi 공통 악보, 단음 벨소리. 기기 효과는 실행하지 않는다. MFi·MTR 탐색 직후에는 잔향이 달라질 수 있다. |
| 음성·전송 형식 | dfpwm 3ga 3gp 3g2 latm loas | DFPWM은 48 kHz 모노다. 3GPP 계열은 내부 트랙을 확인한다. LATM은 단일 프로그램·레이어·서브프레임이다. |
| New 전용 | ssf minissf minidsf | 새턴과 드림캐스트 음악. 일반 DSF는 파일 앞부분으로 DSD 녹음과 구별한다. 참조하는 .ssflib와 .dsflib를 함께 둔다. |
| New 전용 | psf2 minipsf2 | PS2 BIOS를 쓰지 않는 IRX·SPU2 부분 구현이다. 참조하는 .psf2lib도 필요하다. 지원하는 모듈과 효과만 재생한다. |
| New 전용 | qsf miniqsf | Z80·SMP만 들어 있는 지원 형식에 한정한다. 참조하는 .qsflib를 함께 둔다. |

같은 폴더에 두는 파일의 예시는 다음과 같다. 번호는 악보가 지정한 슬롯·파형 ID에 맞춘다.

- `stage.bcseq`는 `stage.bcbnk`와 `stage.bcwar`를 사용한다. 악기 은행의 0번 슬롯은 번호를 생략할 수 있다. 2번 파형 묶음은 `stage.2.bcwar`이다. R·F 계열도 해당 접두어를 쓴다. 한 파형만 참조하면 대응 WAV 계열의 게임 파형을 따로 둘 수 있다.
- `stage.ssar`에는 대응하는 `stage.sdat`를 둔다. 한 은행만 쓰는 경우 `stage.sbnk`와 필요한 경우 0번 슬롯의 `stage.swar`도 쓸 수 있다. SDAT의 기존 SSEQ·STRM 순서를 유지하고 SSAR 곡을 이어서 나열한다.
- JAudio 2의 `stage.bms`에는 `stage.wsys`, `stage.ibnk` 또는 `stage.0.ibnk`, 참조하는 `stage.0.aw` 등을 둔다. 한 파형 묶음에서는 `stage.aw`도 쓸 수 있다. 리듬 게임용 텍스트 BMS는 지원하지 않는다.
- Atari MD1에는 같은 이름의 D15 또는 D8 뱅크를, MD2에는 D8 뱅크를 둔다. mini 파일은 참조된 라이브러리의 이름과 상대 경로를 유지한다.

전체판은 헤더가 있는 `lc3 lc3plus`와 정수 하이브리드 WavPack의 같은 이름 `.wvc` 보정 파일도 읽는다. 목록에는 `.wv`만 나온다. 보정 파일이 없거나 기기의 연산 예산을 넘으면 기본 음원을 재생한다. 잘못 짝지은 파일은 보정 재생을 중지한다. 재생 화면의 `WV+WVC`는 보정 적용, `DTS core`는 호환 코어 재생을 뜻한다.

### 확장자 찾아보기

위 표에 없는 음악과 서랍에서 찾는 파일이다. 디스크와 묶음 파일은 [별도 표](#디스크와-묶음-파일)에 있다. 목록에 보여도 파일 안의 형식에 따라 변환이 필요할 수 있다. 변환한 사진은 같은 이름의 `dspg` 파일을 옆에 둔다. 책 폴더의 예는 `/Books/`다. 동영상 자막은 `srt smi vtt ass ssa`, 디스크 설명서가 가리키는 파일은 `bin img raw`도 읽는다.

| 그 밖의 파일 | 확장자 |
|---|---|
| 그 밖의 음악 | dts dtshd thd truehd mlp oma aa3 at3 aea hca xwma xwm shn osq rka wa bonk acm vqf qoa sbc msbc ra rm rmvb gsm g722 g723 g723_1 tco rco g728 g729 vox lbc ilbc qcp dss aptx aptxhd nist sph pvf paf fap wve iss xa xai 8svx svx 16sv ircam htk avr hcom aud adp |
| 게임 녹음 | lopus nop idsp hps bns mca str ads ss2 vgs msf xvag ktss kns rwsd brwsd fsb bank fev afs aax acb bcsar bfsar brsar rwar bcwar bfwar xwb sgxd sgd sgh sgb kvs nus3bank bnk pck wem thp |
| 재생 목록 | m3u m3u8 wpl asx pls xspf jspf b4s zpl aimppl4 |
| 동영상 | mp4 m4v mov mkv webm avi divx xvid mpg mpeg vob ts mts m2ts 3ga 3gp 3g2 dpg flv f4v ivf wmv asf rm rmvb rv ogv ogm smk bik thp roq cin cpk film str xa mve vqa 4xm vmd anm rpl cmv mad tgq tgv tqi wve cdxl xl fli flc flx amv |
| 사진 | jpg jpeg jpe jfif mpo jps png apng gif webp bmp dib tif tiff dspg qoi wbmp ico cur tga icb vda vst pcx psd dds ppm pgm pbm pnm xbm xpm sgi rgb rgba bw sun ras dng arw sr2 cr2 nef nrw pef srw rw2 orf raf cr3 kra ora xcf jp2 j2k j2c jpc jpf jpx ilbm lbm iff pict pct mac macp pntg xwd ani hdr rgbe pfm fits fit fts dpx pcd ktx jls avif avifs jxl |
| 변환이 필요한 사진 | heic heif hif icns exr jxr wdp hdp djvu djv |
| 책과 만화 | epub kepub fb2 fbz mobi azw azw3 kf8 prc pdb pdf hwp hwt hwpx hml docx odt fodt rtf tcr pptx pptm ppsx xlsx xlsm cbz cbt cbr cb7 dspg |
| 글과 표 | txt text md markdown mdown html htm xhtml xht csv tsv |
| 책 폴더에서만 | log nfo srt vtt ass lrc ini json xml yaml yml toml rst zip tar rar 7z |

### 되는 것과 안 되는 것

| 형식 | 되는 것 | 안 되는 것 |
|---|---|---|
| MPEG | 1·2·2.5, 층 1–3, 고정·가변 비트 | 비트율이 적히지 않은 free format |
| AAC | AAC-LC, 5.1, 전체판 New의 MP4 xHE-AAC | 구매 보호가 걸린 파일 |
| MP4 | AAC, ALAC, MP3, Opus, FLAC, AC-3 | 소리 없는 파일 |
| Ogg | Vorbis, Opus, FLAC, Speex | Theora 영상만 있는 파일 |
| WMA | 1·2, Voice | Pro, Lossless, DRM |
| FLAC · ALAC · WavPack · TTA | 24비트, 192 kHz까지. WavPack은 하이브리드와 부동소수점도 | WavPack 3 이전, 암호가 걸린 TTA |
| APE | Fast·Normal·High·Extra High, 3.93부터 | Insane은 어느 본체에서도 거절한다. 3.93보다 오래된 파일 |
| DSD | DSD64·128, New에서 WavPack DSD. 전체판의 New에서는 DSF·DFF DSD256 모노·스테레오와 DSD512 모노, DST 압축 DFF의 DSD64 모노·스테레오 | DSD512 스테레오, 48 kHz 계열, 복잡한 DST 프레임 |
| Matroska · WebM | 첫 소리 트랙 | 통째로 압축된 파일 |
| DTS · TrueHD · MLP | DTS 코어, 전체판의 부하 범위 내 XLL, TrueHD·MLP의 스테레오 부분 | DTS Express, Atmos 정보 |
| AAC의 다른 갈래 | Main, LTP | LATM 안의 xHE-AAC |
| 게임기의 녹음 | 스테레오 두 채널, 반복 구간, 모노 파일 짝 | 암호가 걸린 ADX |
| MIDI | SMF 0·1·2, 레코포저, SoundFont 2, SF3, XMI의 FORM·CAT XMID와 FOR·NEXT | 다채널 Vorbis 샘플, XMI 무한 반복 중첩 |
| NSF · KSS · VGM · S98 | S98 v1·v3와 비압축 v2 일부, SN76489, 같은 종류의 칩 두 개에 독립 클록·채널 지정 | 압축 S98, 같은 종류의 칩 세 개 이상 |
| SAP · SID | SAP B·C·D·M·R·S, COVOX D600, 빈 줄 또는 FF FF로 헤더를 구분하는 R | 압축·다곡 R, BASIC으로 된 SID |
| GSF · PSF | GBA, PlayStation 1, New에서 PSF2 일부 | PSF2의 미구현 모듈, 14 MB보다 큰 GSF |

스테레오보다 채널이 많은 파일은 스테레오로 섞는다. 48 kHz든 192 kHz든 3DS가 내는 32.7 kHz로 바꿔서 나온다.

### Nintendo 64 · New 전용

New Nintendo 3DS·New Nintendo 3DS XL·New Nintendo 2DS XL에서 USF를 직접 연다. miniUSF 곡이 참조하는 `.usflib`의 이름과 하위 폴더 구조를 유지한다. 공용 파일은 음악 목록에서 제외한다. 구형에서는 목록에 넣지 않으며, 예전 색인이나 압축 파일에서 발견해도 재생을 건너뛴다.

길이 표시가 없으면 기본 2분 30초에 8초 동안 소리가 작아진다. 먼 곳을 찾을 때는 원래 프로그램이 그 위치까지 소리를 계산하므로 시간이 걸린다. 디코더의 동시 할당 한도는 48 MiB이고, 남은 메모리가 부족하면 파일을 건너뛴다. 파일과 음원 처리 방식에 따라 느리거나 지원하지 않는 곡이 있다. [시험 기록](../tools/new-only/README.md)의 첫 성능 추정은 단순한 신호에 한정된다.

구형에서는 확장자만으로 구분할 수 있는 New 전용 파일을 검색에서 제외한다. MP4·M4A·DSF·DFF 등 내부 코덱과 표본률에 따라 지원이 갈리는 파일은 목록에 남을 수 있다. 직접 재생할 때 부하 한도를 넘으면 그 이유를 알리고 건너뛴다.

전체판의 New에서 채널 기반 MPEG-H LC를 읽는다. 동기 정보가 있는 `mhas mha`와 한 가지 구성을 쓰는 비분할 MP4·M4A의 `mha1 mhm1`을 지원한다. 44.1·48 kHz의 1·2·6채널을 스테레오로 출력한다. 주파수 영역 코어만 지원하며 객체, HOA, 외부 공간음향 정보는 지원하지 않는다.

전체판의 New는 일반 MP4·M4A의 xHE-AAC 단일 채널과 스테레오를 48 kHz까지 재생한다. 현재 디코더는 최대 여섯 지점의 상태를 보관한다. 다음 곡 파일을 미리 연 뒤에도 원래 곡의 경로와 구성, 건너뛸 프레임까지의 입력이 같으면 그 상태를 재사용한다. 아직 지나지 않은 먼 곳을 처음 찾을 때는 앞부분부터 복원하므로 시간이 걸릴 수 있다. 일반 DTS-HD MA와 MP4에 들어 있는 XLL은 헤더를 확인한다. 허용 부하를 넘으면 호환 코어가 있는 경우 DTS로 재생한다. 곡 정보에 실제로 선택한 형식이 표시된다. 출력은 스테레오다.

### New에서도 빠진 형식

- VP9 — [400×240, 초당 24장 시험](../tools/new-only/README.md)에서 잡음을 넣은 영상은 New 두 코어가 일을 똑같이 나눠도 156.4%, ARMv6 필터를 써도 134.2%가 필요한 것으로 추정됐다.

### 드문 파일

인텔 IMC(모노)와 IAC(한두 채널)는 WAV와 AVI에서 읽는다. 11.025 kHz 모노 IMC 표본으로 확인한 소리 디코딩 부하는 구형 약 3%, New 약 1%다. IAC는 IMC 시험 블록을 IAC로 표시해 비교했다. 실제 IAC 녹음과 스테레오는 확인하지 못했다.

두 판에서 모두 3DO AIFC(SDX2·CBD2, 모노와 스테레오), 웨스트우드 AUD(SND1 모노와 IMA), 옛 매킨토시의 HCOM(MacBinary)을 읽는다. HCOM은 파일에 적힌 첫 표본까지 들려준다. FFmpeg는 그 한 표본을 건너뛴다. 생성한 잡음으로 QEMU에서 센 구형/New 한 코어의 예상 부하는 44.1 kHz 스테레오 SDX2와 CBD2가 각각 3%/1%, 22.05 kHz 모노 HCOM이 2%/1%, SND1이 1%/1% 미만이다.

2026년 12월 26일에 더했다. FFmpeg의 시험 파일과 libsndfile의 시험 파일을 PC 엔진에서 끝까지 재생하고, PC의 FFmpeg 8 출력과 샘플 단위로 견주고, 가운데로 뛰어 보았다. ‘같음’은 샘플이 모두 같거나 차이가 -120 dB보다 작다는 뜻이다. 본체에서는 아직 듣지 않았다. 구형 열은 QEMU에서 센 명령 수로 **어림한 부하**(268 MHz 기준, 속도 변환 7 % 제외)다. New는 그 3분의 1이다.

| 종류 | 확장자 | 들어 본 것 | 구형 | 한계 |
|---|---|---|---:|---|
| DTS | dts dtshd, wav·mkv·mp4 안 | 같음 | 19 %, 5.1은 55 % | core만 |
| TrueHD · MLP | thd truehd mlp, mkv 안 | 같음 | 18–26 % | 스테레오 부분 |
| ATRAC1 · 3 · 3+ | aea oma aa3 at3, wav 안 | 같음 | 19–31 % | 잠긴 파일. OMA 안의 MP3는 연다 |
| ATRAC9 · HCA | at9 hca | HCA 합성 파일 비교, ATRAC9 미확인 | HCA 10 % | 암호가 걸린 HCA |
| XMA 1·2, xWMA | xma xwma xwm | XMA 2와 xWMA 같음. XMA 1은 파일이 없음 | 10–15 % | 여러 스트림은 첫 쌍만, 소리 미확인 |
| MPEG-4 ALS | mp4 m4a | 같음 | 13–28 % | 통째로 한 덩어리인 파일 |
| 무손실 | shn osq rka | 같음 | 10 · 21 · 62 % | shn·osq는 뛸 때 처음부터 다시 풀어 기다림 |
| | wa bonk acm | 원래 인코더와 자유 인코더로 만든 파일에서 같음. ACM은 libacm과 비교 | 9–17 · 48 · 12 % | 뛸 때 처음부터 다시 풂. 손실 Bonk는 필터가 길수록 무거워 512탭은 어느 본체에서나 “이 3DS에는 너무 무거운 파일”로 건너뛰고, 구형은 약 75탭까지 |
| QOA · DFPWM | qoa, wav 안 | 같음 | 6 % | |
| TwinVQ | vqf | 같음 | 4 % | MetaSound는 없음 |
| RealAudio | ra rm rmvb | 14.4, 28.8, Cook, Sipr 네 속도, ATRAC3, AAC, 무손실(RALF), AC-3 같음 | 2–15 % | 다중 채널 Cook. RALF는 뛴 자리가 0.001초 어긋날 수 있음 |
| 옛 QuickTime | mov aifc caf | PCM, A-law, µ-law, IMA4, MACE 3·6, MS ADPCM, GSM, QDesign 1·2 같음 | 1–25 % | |
| 전화기 · 녹음기 | gsm g722 g723 g728 qcp dss tco, wav·au 안 | GSM, G.722, G.723.1, G.726, G.728, QCELP, TrueSpeech, DSS SP·LP 같음 | 1–16 % | |
| | g729 lbc vox, EVRC | 같음. G.729는 bcg729, iLBC는 libilbc, vox는 SoX로 만든 파일 | 9 · 5 · 1 · 9 % | vox는 8000 Hz로 보고, 계산을 자르는 두 방식 가운데 맞는 쪽을 소리로 고른다. 3g2·mp4 안의 QCELP와 EVRC도 연다 |
| 블루투스 | sbc msbc aptx aptxhd | 같음 | 30 %, aptX **57 %** | aptX는 늘 48 kHz로 본다 |
| 게임의 ADPCM | aud iss xa adp, voc·wav 안 | Westwood, ISS, Maxis XA, CD-ROM XA, DTK, Creative, OKI, Yamaha, Sanyo, Xbox, DK3, DK4, Rhetorex, Citrix 같음 | 1–7 % | XA는 4비트 채널별 |
| 작업용 · 아미가 | nist sph pvf paf fap ircam htk avr 8svx 16sv svx wve | 같음. htk는 SoX와 비교 | 1 % | Shorten으로 묶은 NIST. 압축된 8SVX는 앞의 네 비트를 먼저 푼다(FFmpeg는 순서가 반대) |

LDAC은 자유로운 디코더가 없다. Audible aa는 넣지 않았다.

### 게임에 쓰인 녹음

여러 곡이 든 파일은 앨범처럼 열린다. 재생 목록의 `music.fsb*2`는 두 번째 곡이다. 한 파일에서 최대 10,000개를 읽는다. 큰 BNK·PCK는 곡을 열기 전까지 일부 길이가 비어 있다. 녹음 단위라 효과음도 섞일 수 있다.

| 파일 | 읽는 내용 | 한계 |
|---|---|---|
| bcsar bfsar brsar bcwar bfwar rwar | 안에 든 스트림과 파형, 파일에 직접 연결된 곡명, 지원 SAR의 일부 시퀀스·파형 이벤트 | 외부 스트림 및 지원하지 않는 뱅크·명령은 제외. 여러 파형을 조합한 소리에는 곡명이 없을 수 있음 |
| fsb 3/4/5, fev bank | 이름이 붙은 표본, PCM과 일부 IMA·DSP·PS ADPCM·XMA·ATRAC9 | CELT, FMOD Vorbis와 암호화 파일은 제외. FEV 안에 뱅크가 있어야 함 |
| acb awb afs aax | 내장 AWB 또는 이름이 같은 옆 파일, 직접 연결되거나 신시사이저 한 단계를 거치는 큐 이름, AFS 파일과 AAX 구간별 재생 | 복잡한 큐 연결과 AAX 구간을 끊김 없이 잇는 기능은 없음 |
| xwb xsb nus3bank sgd sgxd sgh sgb | XACT 35–46, 같은 이름의 최신 XSB에서 단순 큐 이름, NUS3 음색과 SGXD 파형 | 일부 부호화 방식, 큐 명령과 뱅크 버전은 제외 |
| wem bnk pck | PCM, 36바이트 IMA 블록, Opus 3041, 헤더가 셋이거나 코드북이 온전히 들어 있는 초기 Vorbis, ATRAC9 | 이름은 미디어 번호. 외부·축약 코드북은 제외 |
| adx hca lopus nop opus idsp hps bns mca ktss kns rwsd brwsd | 암호 없는 ADX v3–5 방식 2–4, HCA, Switch Opus, KTSS DSP 트랙별 선택, 가변 HPS 블록과 반복, BNS의 두 섹션 순서 | MCA 3–5, RWSD·BRWSD 1.02의 단일 파형. KVS는 평문 Ogg 헤더 필요 |
| xa str ads ss2 vgs msf xvag thp | 4비트 CD-ROM XA의 채널별 곡, ADS·SS2 반복, PS ADPCM과 일부 PCM·ATRAC3·ATRAC9, 동영상 소리 | XA는 처음 512섹터에서 최대 32개를 찾음. VGS는 같은 표본율, THP는 영상 다음에 소리가 있는 형식 |
| ogg opus | 표본 번호로 적힌 LOOPSTART와 LOOPEND 또는 LOOPLENGTH | 지원하는 반복 구간은 두 번 재생한 뒤 8초 동안 소리가 줄어듦. 일부 뱅크 부호화에서는 반복되지 않음 |

모노 DSP·VAG·ADX·IDSP·닌텐도 파형이 `_l`과 `_r`, `_L`과 `_R` 또는 `(channel 0)`과 `(channel 1)`로 짝을 이루면 함께 재생한다. 파일 두 개 모두 목록에 남는다. 여러 채널인 게임 스트림은 대체로 첫 두 채널을 쓴다. 암호 키는 시도하지 않는다.

**PC에서 확인한 범위**  `tools/game_recordings.py`로 시험 파일을 직접 만들었다. PCM·IMA·PS·DSP 예제와 ADX 아홉 조합, THP 소리는 탐색 뒤까지 vgmstream과 표본 단위로 같았다. VGAudio 2.2.1로 만든 스테레오 HCA는 vgmstream과 시작점과 길이가 같았고 RMS 오차는 −93 dB였다. Switch·Wwise Opus와 초기 Wwise Vorbis는 원래 Ogg를 FFmpeg로 푼 결과와 비교했다. 각 형식 중 일부 배치만 확인했고 새 기능은 두 기종 모두 실기 미확인이다.

**아직 소리를 확인하지 못한 형식**  ATRAC9, XMA1, 여러 스트림을 담은 XMA2. XMA 시험은 패킷 순서와 프레임 수를 확인한다. 실제 게임의 복잡한 큐 연결을 비롯해 합성 시험이 없는 뱅크 변형은 미확인이다.

### 길이

- aac, adts, ec3처럼 길이가 적혀 있지 않은 파일은 크기로 어림해서 목록에 보인다. 목록과 엔진 재생 길이 차이는 시험 파일에서 AAC +1,694 ms, ADTS +1,408 ms, EC3 +59 ms였다.
- 트래커, MIDI와 DS 음악은 열어야 길이를 안다. 목록에는 비어 있고 재생 화면에는 나온다.
- 게임기 음악에 길이도 되풀이하는 곳도 없으면 2분 30초로 보고, 6초 동안 조용하면 끝낸다. 되풀이하는 곡은 두 번 연주하고 8초 동안 작아진다.
- 시험용 ALAC CAF의 표시 길이는 출력보다 61 ms 길었다. NSF·GBS·SID·PSID·RSID의 기본 길이는 무음 종료 시점보다 약 129초 길었다.

### 무거운 파일

3DS가 파일을 풀고 속도를 바꾸는 데 드는 힘이다. 100 %가 넘으면 소리가 끊기고, 그 전에도 화면을 그릴 틈이 모자란다. **모두 어림한 값**이다. [초기 진단판](ARCHITECTURE.md)의 속도와 기존 QEMU 명령 수를 바탕으로 한 추정이다. [녹음 디코더](../codec/README.md)는 명령당 2.4주기, [연주 디코더](../codec/render/README.md)는 2.5주기를 적용한 자료다. 녹음에는 속도 변환 비용을 더했다. New는 804 MHz에서 구형 268 MHz의 3배로 계산했다. 파일과 클록에 따라 달라진다.

| 파일 | 구형 | New |
|---|---:|---:|
| MP3 320k, AAC 256k, WMA, Musepack, AC-3 스테레오 | 17–21 % | 6–7 % |
| FLAC 16/44 · 24/96 · 24/192 | 12 · 29 · 57 % | 4 · 10 · 19 % |
| HE-AAC | 46 % | 15 % |
| Opus 128k · 510k · 5.1 510k | 31 · 49 · **96 %** | 10 · 16 · 32 % |
| Vorbis q10 · 5.1 | 23 · 47 % | 8 · 16 % |
| AAC 5.1, AC-3 5.1 | 38–41 % | 13–14 % |
| ALAC 24/96 · 24/192 | 61 · **121 %** | 20 · 40 % |
| WavPack 24/44 · 24/96 · 24/192 | 40 · 69 · **137 %** | 13 · 23 · 46 % |
| TTA, TAK | 28–32 % | 9–11 % |
| WMA Lossless | 65 % | 22 % |
| APE Fast · Normal · High | 63 · 74 · 84 % | 21 · 25 · 28 % |
| APE Extra High | **138 %** | 46 % |
| DSD64 · DSD128 | 50–57 · 73–**87 %** | 17–19 · 24–29 % |
| WavPack에 묶은 DSD64 · DSD128 | **135 · 243 %** | 45 · 81 % |
| 강하게 묶은 것 (`wavpack -h`) | **430 %** | **143 %** |
| 트래커, MIDI, 옛 게임기, DS | 2–45 % | 1–15 % |
| GSF: 닌텐도의 드라이버 · 다른 드라이버 | 2–6 · **98 %까지** | 2 · 33 % |
| PSF | 21–**86 %** | 7–29 % |

구형에서 앱이 예상한 부하가 85 %를 넘으면 재생 시작 시 “이 3DS에는 무거운 파일이라 끊길 수 있음”이라고 한 줄로 알리고 계속 재생한다. 앱의 예측식은 파일 정보를 쓰므로 위 표와 값이 다를 수 있다. 다른 알림이 먼저 뜨면 표시가 늦어지기도 한다. WavPack에 묶은 DSD와 필터가 긴 Bonk는 기다려도 나아지지 않으므로, 어림한 부하가 그 본체의 90 %를 넘으면 “이 3DS에는 너무 무거운 파일”이라고 알리고 다음 곡으로 간다. GSF와 PSF는 곡마다 달라 미리 경고하지 않는다. 카드에 읽어 둔 데이터가 충분한데도 소리가 세 번 끊기면 알린다. New에서는 무거운 곡에 빠른 클록을 요청한다.

### 디스크와 묶음 파일

한 파일이 앨범 한 장으로 나온다. 풀 필요가 없다. 만든 예제로 PC에서 모든 곡의 표본을 원음과 하나씩 견줬다.

| 한 파일이 앨범 | 확장자들 | 되는 것 | 안 되는 것 |
|---|---|---|---|
| CD 이미지 | chd cue ccd nrg mds toc cdi gdi | 소리 트랙. CHD는 zlib·LZMA·Zstandard·FLAC, 앞선 트랙의 틈까지 이어짐, CD-Text와 CUE의 제목 | 데이터 트랙, 부모가 따로 있는 CHD |
| 묶음 | zip 7z rar rsn lzh lha tar tgz tbz tbz2 txz gz bz2 xz iso | zip의 저장·Deflate·LZMA·Zstandard·bzip2와 4 GB가 넘는 ZIP64의 목차, 7z의 LZMA·LZMA2·Deflate·bzip2, RAR 3–5, LHA의 lh0과 lh4–7, 안의 표지, 긴 곡 하나와 그 CUE | 암호, 여러 조각으로 나뉜 것, PPMd, RAR 2, 묶음 안의 묶음과 CD 이미지 |
| 트래커 한 곡 | mdz mdr s3z xmz itz | zip으로 묶인 한 곡 | |

- 묶음 안의 곡은 폴더와 이름 순서로 선다. 만화책처럼 그림이 훨씬 많거나 다른 파일이 더 많은 묶음은 음악으로 치지 않는다.
- 압축하지 않고 넣은 곡은 그 자리에서 튼다. 1 MB까지는 메모리에 풀고, 큰 곡은 들으면서 푼다. 카드에 따로 풀어 놓지 않는다.
- 7z·RAR에서 앞쪽이나 앞 곡으로 가면 사전에 남아 있는 만큼은 바로 이어지고, 그보다 멀면 묶음의 처음부터 다시 푼다. 한 덩어리로 묶은(solid) 앨범은 차례로 들으면 풀던 자리에서 이어 풀고, 가운데 곡을 고르면 그 앞을 모두 푸는 동안 얼마나 됐는지 보인다. 사전이 메모리에 다 들어가지 않으면 들어가는 만큼만 두고 풀다가, 그보다 먼 곳을 베끼는 곡에서 ‘너무 큰 파일’이라고 말한다. 큰 앨범은 압축 없는 zip이 가장 가볍고, 7z는 solid를 끄면 된다.
- 열지 못하는 묶음은 재생할 수 없는 곡으로 목록에 서고, 누르면 까닭(암호, 나뉜 파일, 지원하지 않는 형식, 너무 큰 파일)을 말한다.
- 더 드는 힘은 구형에서 CHD의 LZMA가 11–13 %, 7z에 든 WAV가 약 13 %, zip은 2 % 아래다. **모두 명령 수로 어림한 값**이다.

### 재생 목록, 가사, 여러 곡이 든 파일

- 재생 목록은 m3u, m3u8, wpl, asx, pls, xspf, jspf, b4s, zpl, aimppl4를 읽는다. 안에 적힌 `C:\`나 `\` 길도 카드의 파일 이름으로 찾는다. 웹 주소는 건너뛴다.
- `앨범.flac`과 `앨범.cue`가 함께 있으면 트랙이 한 곡씩 나온다. 녹음된 음악이면 어느 형식이든 된다. 파일 안에 든 cue와 장도 읽는다: FLAC, Ogg, WavPack·APE의 태그, MP3, MP4, Matroska.
- 가사는 `노래.lrc`나 파일의 태그에서 읽는다. 시간이 적혀 있으면 노래를 따라간다.
- CD+G는 MP3·WAV·FLAC·OGG 또는 ZIP 속 곡 옆의 같은 이름 `.cdg`를 읽는다. 300×216, 16색, 초당 75섹터다. 다섯 초마다 화면을 저장해 이동한다. 최대 10분이며 저장 화면이 256개나 3 MiB를 넘으면 그림만 생략한다. CUE로 나눈 곡은 제외한다. 합성 CD+G로 ARM11 명령을 세어 추정한 첫 화면 준비는 구형 7.05 ms, New 2.35 ms였다. 한두 칸의 강조는 0.04~0.06 ms와 0.01~0.02 ms, 뒤로 이동은 1.19 ms와 0.40 ms였다. 파일 읽기와 기기의 화면 전송 시간은 빠져 있다.
- NSF, GBS, SAP, SID, SDAT 같은 파일은 안에 든 곡이 앨범처럼 펼쳐진다. 재생 목록에는 `game.nsf*3`처럼 적는다.
- 옆에 두는 `_lib` 파일(2SF, NCSF, GSF, PSF, miniUSF, miniQSF, miniSSF, miniDSF, miniPSF2)과 `노래.sbnk`·`노래.swar`(SSEQ)는 곡과 같은 폴더에 있어야 한다.

### MIDI의 악기

앱에 기본 악기가 있다. 다른 악기를 쓰려면 곡 전용 악기를 먼저 찾고 그다음 공통 악기를 찾는다. 각 단계에서 SF2 다음에 SF3를 찾는다.

- 한 곡만: `노래.mid` 옆에 `노래.sf2` 또는 `노래.sf3`
- 공통 파일은 곡 폴더의 `soundfont.sf2`, `/3ds/Fliptune/soundfont.sf2`, `/_dsimusic/soundfont.sf2`, `/soundfont.sf2` 순으로 처음 열린 것을 쓴다.

곡이 쓰는 악기만 읽는다. 한 곡에 6 MB를 넘으면 악기의 표본을 줄여서 맞춘다. SF3는 모노 Vorbis 표본을 열 때 풀며 표본 하나에 압축 데이터 4 MiB, 전체에 압축 데이터 16 MiB와 풀린 표본 6 MiB까지 읽는다. 한도를 넘거나 압축을 풀지 못하면 재생을 중단한다. 합성 SF3와 FFmpeg로 푼 SF2의 출력 상관계수는 0.995였다. 다른 MIDI 재생기와 대조하지 않았다. 탐색 후 잔향과 음량은 달라질 수 있다.

PC에서 같은 MIDI의 출력을 비교했다. 전용 SF2는 공통 파일이 있어도 그대로 나왔고, PCM에 압축 표지만 붙인 시험 파일은 공통 악기와 같은 출력이 나왔다. 160,000,966바이트짜리 합성 SF2도 소리가 났다. 대용량 파일의 실기 메모리 사용량은 재지 않았다.

### 동영상

영화 보관함이 찾는 확장자는 mp4 m4v mov mkv webm avi divx xvid mpg mpeg vob ts mts m2ts 3ga 3gp 3g2 dpg flv f4v ivf, 그리고 wmv asf rm rmvb rv ogv ogm smk bik thp roq cin cpk film str xa mve vqa 4xm vmd anm rpl cmv mad tgq tgv tqi wve cdxl xl fli flc flx amv다. wmv·asf·rm·rmvb·ts·mp4·mov·mkv·webm은 안을 보고 그림이 없으면 음악에 넣는다.

| 무엇 | 되는 것 | 넣지 않은 것 |
|---|---|---|
| Windows Media | WMV 7·8, MS MPEG-4 1·2·3(DivX 3), WMA, MS·IMA ADPCM | 암호가 걸린 파일, WMV9 화면 녹화(MSS), Voxware 소리 |
| RealMedia | RealVideo 1·2·3·4, Cook·AC-3·AAC | ATRAC3 말고 다른 옛 소리 일부 |
| 웹 | Theora, VP3, VP4, VP5, VP6(투명 포함), VP7, VP8, FLV1, Flash Screen Video 1·2 | VP9, AV1 |
| QuickTime | Sorenson 1·3, Cinepak, Animation, RPZA, SMC, 8BPS, MJPEG-B, 압축된 머리 | Sorenson 3의 워터마크 |
| 옛 AVI | Indeo 2·3·4·5, Cinepak, MS Video 1, RLE, HuffYUV, FFVHUFF, DV, H.261, H.263, ZMBV, TSCC, CamStudio, MSZH, ZLIB | FFV1, Ut Video, Lagarith, 도중에 바뀌는 색표 |
| 게임과 기기 | Smacker, Bink 1, THP, RoQ, id CIN, CDXL, FLI·FLC, AMV, PlayStation STR (MDEC/XA), Sega FILM (Cinepak/PCM), MVE, VQA, VMD, 4XM, TrueMotion 1·2, Xan WC4, Delphine CIN, ANM, Escape 124·130, EA CMV·MAD·TGQ·TGV·TQI | Bink 2, SMV |

구형은 320×240 안팎, New는 640×480 안팎까지가 알맞다. 종류마다 무게가 다르다. 너무 크면 라벨에 무엇까지 되는지 적히고, 절반 크기로 풀 수 있는 종류(MPEG-1·2·4, H.263, WMV 7, RealVideo 1·2, MJPEG, DV)는 `640×480 → 320×240`처럼 줄여서 보여 준다. 판정은 PC에서 센 명령 수로 한다. 실기에서는 확인하지 않았다. 측정값은 [VIDEO.md](VIDEO.md)에 있다.

### 함께 읽는 파일

| 대상 | 합성 파일로 확인한 범위 | 확인하지 않은 부분 |
|---|---|---|
| PT1 · PT2 · STC · STP · ASC · AS0 · PSC · SQT · FTC · GTR | ZX용 컴파일 모듈과 CP866 제목 | 실행 코드가 붙은 파일, 모든 편집기 변형과 효과는 미확인 |
| PT3 · TS · PSG | 50 Hz PT3, 6채널 PT3, 길이가 다른 PT3를 묶은 02TS, PSG 레지스터 | PT3 3.3~3.7의 합성 시험곡으로 대조. PSG는 첫 음만 대조 |
| YM · VTX | YM2·3·3b·5·6 레지스터, VTX의 LH5 압축 | 디지드럼과 특수 효과 |
| MPTM | IMPM 헤더와 IT 호환 패턴·표본 | 플러그인, 확장 패턴, 별도 음계, 추가 시퀀스 |
| CMF | 1.0·1.1 파일 내 악기, 리듬 모드 | 기본 악기와 음량의 정확한 재현 |
| DRO · IMF · WLF | DOSBox 1·2, IMF 560 Hz, WLF 700 Hz | 280 Hz 자동 판별 |
| XAD | Hypnosis, PSI, Flash | BMF, RAT, Hybrid는 미지원 |
| KSM · MKJ · RIX · MKF | KSM과 같은 폴더의 insts.dat, MKJamz, RIX와 RIX 전용 MKF | 다른 자료가 섞인 MKF는 제외 |
| ROL · D00 | ROL과 같은 이름의 BNK 또는 standard.bnk, EdLib의 여러 곡 | 악기 누락, D00의 세부 반복점은 미확인 |
| A2M · AMD · MAD · DFM | AdLib Tracker II 1·4·5·8, AMUSIC 압축·일반, MAD+, Digital-FM | A2T와 후기 A2M, 일부 효과 미확인 |
| RAD · HSC · LDS | Reality 1·2, HSC-Tracker와 LOUDNESS의 FM 음원 | MIDI 출력, 디지털 샘플, 모든 효과는 미확인 |
| AHX · HVL | 최대 16채널, 필터, 링 변조, 노이즈, 악기 효과, 여러 곡 | 악보는 16비트 제목 위치 이전, 본편 30분 이내. 새 합성기 출력 비교는 대기 중 |
| MDX | 9·16파트, FM 8채널과 같은 폴더의 PDX에서 ADPCM 동시 2채널, 발음 지연, 변조와 반복 | 선형 PCM과 PCM8 전용 명령은 제외. 소프트웨어 LFO와 페이드는 근사 |
| 목록 | M3U의 두 곡, M3U8·WPL·ASX·PLS의 세 곡을 원래 순서대로 읽고 CUE 3개 구간의 시작과 끝을 확인 | 외부 주소 재생 |
| 가사 | LRC, M4A의 일반 가사, FLAC의 시간 가사에서 세 줄과 한글, 시간 유무 확인 | 전체 화면의 글줄 배치 |
| CD+G | 합성 표본의 245개 화면을 FFmpeg와 비교해 점과 색 확인, 뒤로 이동, ZIP 속 같은 이름 구별 | 실기에서 소리와 맞는지, 읽는 속도 |
| 사진 | [36종](../crates/table/tests/formats.rs)의 첫 화면을 RGB로 변환. 깨진 JPEG와 HEIC 모형은 거절 | MPO의 양쪽 눈, 애니메이션 전체 |
| 문서 | TXT, MD, HTML, CSV, CBT, CBZ, DOCX, EPUB, FBZ, FODT, HML, HWP, HWPX, PDF, MOBI, ODT, PDB, RTF, XLSX, PPTX, TCR의 첫 장에서 내용 확인 | 글꼴과 원본 배치의 일치. 잠긴 PDF·HWP와 불완전한 CBR은 거절 |
| 스캔 PDF | JPEG, JPEG 2000 Part 1, Flate(1·2·4·8비트, TIFF·PNG 예측), CCITT G3·G4, JBIG2(공통 사전 포함). 회색·RGB·CMYK·색인, 소프트 마스크와 스텐실, 회전과 잘라낸 쪽, 띠와 타일, 폼 안의 글과 그림, 인라인 이미지 | 폼 6단계, 쪽당 펼친 명령과 인라인 데이터 합계 1 MiB까지. ICC는 성분 수로만 읽는다. 암호화한 파일은 빈 암호여도 열지 않는다. 벡터 악보에는 경로·채움·선·클리핑과 글꼴을 그릴 별도 렌더러가 필요하다. |
| 영상 | AVI, MP4, MKV, WebM, 3GP, MPG에서 영상·음성 패킷 확인. SRT, SMI, VTT, ASS에서 2초 지점의 한글 자막 확인 | 화면 전체 재생과 본체의 영상 가속 |

---

## English

3DS Fliptune supports **383 audio extensions** on New models and **374** on older models, including all 176 music extensions recognized by DSi Fliptune 1.1.1 and 1.1.27. Use a regular music folder. The scanner skips system folders and some application folders.

The PC engine played **106 synthetic files** to the end and sought once in each. Later additions are listed under [rare files](#rare-files). The Old and New columns refer to an earlier installed build in the emulator, with 105 starts on each model. No physical console or current integrated build was tested here.

### Public and full builds

**What 1.1.27 counts**

The totals count distinct music file extensions. One decoder can handle several extensions, and a single extension such as `.m4a` can carry AAC or ALAC. The totals exclude the 55 video extensions, albums and discs, playlists, lyrics, instruments and supporting libraries.

| Console | Music extensions | Availability |
|---|---:|---|
| 3DS · 3DS XL/LL · 2DS | 374 | Common to both generations |
| New 3DS · New 3DS XL/LL · New 2DS XL/LL | 383 | The same 374 plus nine for New models |

The nine New-only extensions are `usf miniusf ssf minissf minidsf psf2 minipsf2 qsf miniqsf`. Keep mini files with the libraries they reference and preserve their relative paths. The Windows transfer dialog also lists companion files and extensions that can only be copied.

The default public build (`free`) supports **383 audio extensions** on New models and **374** on older models and **55 film extensions**. It plays AAC Main, LC and LTP. HE-AAC and HE-AAC v2 play at their original speed and duration using the LC core. The extra high frequencies are absent and v2 may sound mono. H.264 requires the video chip on a New model. A film with unsupported sound plays silently.

The downloadable player and source contain only the `free` profile. References below to earlier full builds describe past compatibility tests.

Files ending in `ec3 eac3 at9 xma lc3 lc3plus mha mhas` can be transferred, but this release cannot play them. The player also excludes `moflex mods` from video playback. Some unavailable files can still appear in lists.

The extension lists below describe the public build. Playback, seeking, load and recording comparisons refer to the earlier full build. Additional formats were checked with synthetic inputs, host tests and ARM11 instruction counts. Console playback and hardware measurements are pending.

### At a glance

Old covers 3DS, 3DS XL and 2DS. New covers New 3DS, New 3DS XL and New 2DS XL. ○ means playback started. △ also started, but some settings can be [demanding](#heavy-files). — means untested on this card. † marks two files sharing a title.

| Kind | Endings | Old | New | Seeking | Without a gap | Several songs in a file |
|---|---|:---:|:---:|---|---|---|
| MPEG | mp3 | ○ | ○ | exact | ○ (with LAME's data) | |
| | mp2 mp1 mpa m2a m1a | ○ | ○ | within 15 ms | starts 9–15 ms late | |
| AAC | m4a m4b m4r mp4 mov | ○ | ○ | exact | ○ | |
| | aac adts | ○ | ○ | within 23 ms | starts 20–23 ms late | |
| Ogg | ogg oga | ○ | ○ | exact | ○ | |
| | opus | △ | ○ | exact | ○ | |
| | spx | ○ | ○ | within 0.02 s | 0.01 s in front | |
| Windows Media | wma asf wmv | ○ | ○ | exact | the last 0.03 s may be missing | |
| Lossless | flac tta | ○ | ○ | exact | ○ | |
| | alac wv caf | △ | ○ | exact | ○ | |
| | ape mac | △ | ○ | exact | ○ | |
| | tak | — | — | untested | untested | |
| Musepack | mpc mp+ mpp | ○ | ○ | exact | ○ | |
| DSD | dsf dff | △ | ○ | exact | ○ | |
| PCM | wav wave w64 aif aiff aifc au snd voc | ○ | ○ | exact | ○ | |
| Sound of films | ac3 | ○ | ○ | within 0.01 s | up to 0.03 s behind | |
| | mka mkv webm weba | ○ | ○ | exact | WebM ends 20 ms late | |
| Telephones | amr awb | ○ | ○ | within 6 ms | ends 8–11 ms early | |
| Console recordings | brstm bcstm bfstm | ○ | ○ | exact | ○ | with a track table |
| | brwav bcwav bfwav bwav dsp strm swav vag ast adx | ○ | ○ | exact | ○ | |
| Trackers | mod xm s3m it mtm stm 669 uni umx dsm nst | ○ | ○ | exact | ○ | UMX 35–83 lists IT, XM, S3M, MOD, WAV, MP2 and Ogg in export order. Up to 256 exports, skipping duplicate offsets. No second-player comparison for the package reader. |
| Trackers | mdat tfx | first comment line | — | exact | depends on file | Four-channel TFMX with a sibling .smpl (up to 4 MiB) or merged TFHD / TFMX-MOD. Subtunes form an album. No seven-channel mixing, SID commands or some effects. All three test inputs produced identical audio. Only the first TFHD pitch was checked against libtfmxaudiodecoder. |
| Trackers | fc fc13 fc14 smod hip hipc | — | — | exact | depends on file | Future Composer 1.3/1.4 and four-channel Hippel (raw or COSO). Subtunes appear as an album. No embedded players, seven-channel files or SSMP. Some effects differ. Only the first pitch was checked against libtfmxaudiodecoder. |
| Trackers | symmod | — | — | exact | depends on file | Symphonie with embedded raw mono samples and PACK compression. Plays sequences in order. No virtual instruments, external samples or DSP. Some effects differ. Compared only the first pitch with libopenmpt. |
| Trackers | j2b | — | — | exact | depends on file | Galaxy AM and AMFF, up to 8 MiB before and after decompression. Omits instrument envelopes and some effects. Compared only the first pitch of both examples with libopenmpt. |
| Trackers | plm c67 dmf ams gt2 | — | — | exact | depends on file | Disorder Tracker 2, Composer 670 PCM only, X-Tracker 5–10, Extreme’s Tracker 1.x, Graoumf Tracker with embedded PCM in sample mode. Compared only the first pitch of generated examples with libopenmpt. Some effects and loops differ. No external samples, C67 FM or Velvet Studio. |
| Trackers | mo3 | — | — | exact | depends on file | PCM, both delta encodings and separate MP3 and Vorbis samples. Compared the first pitch of generated v4 and v5 XM examples with libopenmpt. No shared samples or shared Vorbis headers. Some effects and IT and S3M playback rules differ. |
| Trackers | ims digi dtm mptm | — | — | exact | depends on file | |
| Amiga | ahx hvl | — | — | exact | loops and fade | ○ |
| | med amf gdm ult asy imf okt stx far ptm dbm mmd mmd0 mmd1 mmd2 mmd3 wow psm mdl rtm liq sfx mt2 | — | — | untested | untested | |
| MIDI · Recomposer | mid midi rmi kar rcp r36 g36 g18 | ○ | ○ | exact | until the last note has faded | |
| DOS | mus xmi hmi hmp | — | — | tail may differ | until the last note | XMI |
| Old consoles · computers | nsf nsfe ay sid psid rsid | ○ | ○ | exact | as the song ends | ○ |
| | gbs sap | † | † | exact | as the song ends | ○ |
| | hes kss | ○ | ○ | exact | as the song ends | KSSX with a song count |
| | spc vgm vgz gym | ○ | ○ | exact | as the song ends | |
| AdLib | cmf | — | — | drum tail may differ | file timing | |
| AdLib | rad hsc wlf lds a2m amd mad dfm rol d00 mkj ksm rix mkf xad | — | — | — | stream timing or loop | D00, MKF |
| ZX Spectrum | pt3 ts psg pt1 pt2 stc stp asc as0 psc sqt ftc gtr | — | — | from file | PT3 loops, PSG timing | |
| Chip logs | sndh sc68 | title, composer | — | exact | depends on file | Unpacked Atari ST YM2149 music with embedded 68000 replay code. Albums and MFP delay timers. No external players, ICE, STE DMA, Paula or OS calls. Only YM writes on generated cases were checked against Musashi. Timer timing and real files remain unverified. |
| Chip logs | s98 dro ym vtx mdx | — | — | exact | file timing and loops | |
| Nintendo DS | sdat ncsf | ○ | ○ | exact | as the song ends | SDAT and unnumbered NCSF |
| | sseq minincsf 2sf mini2sf | ○ | ○ | exact | as the song ends | |
| GBA · PlayStation | gsf minigsf psf minipsf | △ | ○ | exact, far places take a while | as the song ends | |
| Nintendo 64 · New only | usf miniusf | — | △ | distant seeks take time | length and fade tags | Keep the matching .usflib with miniUSF tracks. |

In the [106 engine results](FORMATS-engine.txt), “exact” means the PC engine position and output waveform differed by less than 5 ms. Recordings were checked against the synthetic input. Rendered music was checked against its own uninterrupted output. ○ for transitions means no underrun and, for recordings, less than 5 ms of offset at each end. Fades and recorded silence may remain. The MP3, M4A and FLAC samples had embedded covers with a reported location and size.

† The GBS and SAP fixtures share a title. Only one entry appeared in the song list. At the 0.9 s check after seeking, that entry had yet to report playback on Old. The post-seek check passed for 104 of 105 entries on Old and 105 on New. Both runs reported zero underruns. The log alone cannot establish the instant of first audible output.

The scanner looks for known extensions. File signatures can override a wrong one. Headerless DSP and some trackers need the right extension. Long seeks in rendered music can take time because the player may need to work forward from the beginning.

### Additional 3DS audio formats

Playback depends on the contents and processing cost within each extension. This table describes the 3DS development build. Hardware verification is pending.

| Additional audio | Endings | Scope |
|---|---|---|
| Nintendo sequences | bcseq cseq brseq rseq bfseq fseq bcwsd cwsd ssar | Keep the instrument and wave data together. Only supported event and bank layouts play. |
| Game recordings | sadl sad mdsp ste mpdsp ddsp dspw iadp csmp g1l dtk svag kwa itl lstm mcadpcm ndp adpcmx wsd was isws trk switch_audio | Only recognized headers, block layouts and channel arrangements play. |
| Game scores and playback instructions | bms txtp | TXTP selects one file in this folder or a subfolder and an optional subsong. Selected edits including loop removal work on supported PCM streams. An empty file uses its name as the directive. |
| Atari 8-bit | cmc cm3 cmr cms dmc dlt mpt mpd rmt tmc tm8 tm2 md1 md2 | POKEY modules only. Unrelated formats with the same ending are excluded. |
| Trackers | oxm m15 stk gtk ice st26 dsym 667 fmt sfx2 mms pt36 puma xmf itp cba etx ftm gmc | FMT is FMTracker 1.1. FTM is the FTMN family. FamiTracker projects are excluded. |
| Packed modules | mmcmp pp pp20 xpk | The unpacked module must also be supported. XPK uses SQSH. |
| Phone music | mmf mld mfi rtttl rttl rtx imy imelody emy ott | Single ATR and selected MTR types in MMF, common MFi scores and monophonic ringtones. Device actions are ignored. MFi and MTR reverb may differ briefly after a seek. |
| Recorded audio and transports | dfpwm 3ga 3gp 3g2 latm loas | Raw DFPWM uses 48 kHz mono. Actual tracks decide 3GPP playback. LATM is limited to one program, layer and subframe. |
| New only | ssf minissf minidsf | Saturn and Dreamcast. The header distinguishes Dreamcast .dsf from DSD recordings. Keep referenced .ssflib and .dsflib files. |
| New only | psf2 minipsf2 | A subset of IRX and SPU2 without a console BIOS. Keep referenced .psf2lib files. Only supported modules and effects play. |
| New only | qsf miniqsf | Only supported programs using Z80 and SMP sections. Keep referenced .qsflib files with the song. |

Keep companions in the same directory as the score. Numbers follow the slot or wave ID selected by the score.

- `stage.bcseq` can use `stage.bcbnk` and `stage.bcwar`. Bank slot zero can omit the number. Wave archive 2 is `stage.2.bcwar`. R and F families use their corresponding prefixes. A score using just one wave may use a single matching NintendoWare wave.
- Keep `stage.ssar` with its `stage.sdat`. Scores sharing one bank can also use `stage.sbnk` and, when required, `stage.swar` for slot zero. The player appends SSAR songs after the existing SSEQ and STRM entries of an SDAT.
- JAudio 2 `stage.bms` can use `stage.wsys`, `stage.ibnk` or `stage.0.ibnk` and referenced files such as `stage.0.aw`. A single archive may use `stage.aw`. Text BMS charts for rhythm games are unsupported.
- Atari MD1 needs a matching D15 or D8 bank. MD2 needs D8. For mini files keep the original names and relative paths of the referenced libraries.

The full build also reads framed `lc3 lc3plus` and a matching `.wvc` correction file for integer hybrid WavPack. Only the `.wv` appears as a song. An absent correction or one outside the console budget leaves the original audio playable. A mismatched pair stops correction playback. The playing screen shows `WV+WVC` during correction and `DTS core` for core-only playback.

### Extension index

These are the remaining audio endings and files listed in the drawer. [Discs and packed files](#discs-and-packed-files) have their own table. A listed file may need conversion depending on its contents. Put a converted picture beside the original with the same name and the ending `dspg`. A folder such as `/Books/` counts as a book folder. Film subtitles can end in `srt smi vtt ass ssa`. Disc sheets can also refer to `bin img raw` files.

| Other files | Endings |
|---|---|
| Other audio | dts dtshd thd truehd mlp oma aa3 at3 aea hca xwma xwm shn osq rka wa bonk acm vqf qoa sbc msbc ra rm rmvb gsm g722 g723 g723_1 tco rco g728 g729 vox lbc ilbc qcp dss aptx aptxhd nist sph pvf paf fap wve iss xa xai 8svx svx 16sv ircam htk avr hcom aud adp |
| Game recordings | lopus nop idsp hps bns mca str ads ss2 vgs msf xvag ktss kns rwsd brwsd fsb bank fev afs aax acb bcsar bfsar brsar rwar bcwar bfwar xwb sgxd sgd sgh sgb kvs nus3bank bnk pck wem thp |
| Playlists | m3u m3u8 wpl asx pls xspf jspf b4s zpl aimppl4 |
| Films | mp4 m4v mov mkv webm avi divx xvid mpg mpeg vob ts mts m2ts 3ga 3gp 3g2 dpg flv f4v ivf wmv asf rm rmvb rv ogv ogm smk bik thp roq cin cpk film str xa mve vqa 4xm vmd anm rpl cmv mad tgq tgv tqi wve cdxl xl fli flc flx amv |
| Pictures | jpg jpeg jpe jfif mpo jps png apng gif webp bmp dib tif tiff dspg qoi wbmp ico cur tga icb vda vst pcx psd dds ppm pgm pbm pnm xbm xpm sgi rgb rgba bw sun ras dng arw sr2 cr2 nef nrw pef srw rw2 orf raf cr3 kra ora xcf jp2 j2k j2c jpc jpf jpx ilbm lbm iff pict pct mac macp pntg xwd ani hdr rgbe pfm fits fit fts dpx pcd ktx jls avif avifs jxl |
| Pictures needing conversion | heic heif hif icns exr jxr wdp hdp djvu djv |
| Books and comics | epub kepub fb2 fbz mobi azw azw3 kf8 prc pdb pdf hwp hwt hwpx hml docx odt fodt rtf tcr pptx pptm ppsx xlsx xlsm cbz cbt cbr cb7 dspg |
| Text and tables | txt text md markdown mdown html htm xhtml xht csv tsv |
| Only in book folders | log nfo srt vtt ass lrc ini json xml yaml yml toml rst zip tar rar 7z |

### What works and what does not

| Format | Works | Does not |
|---|---|---|
| MPEG | 1, 2, 2.5, layers 1–3, constant and variable | free format |
| AAC | AAC-LC, 5.1, MP4 xHE-AAC on New with the full build | protected purchases |
| MP4 | AAC, ALAC, MP3, Opus, FLAC, AC-3 | files without sound |
| Ogg | Vorbis, Opus, FLAC, Speex | files with nothing but Theora |
| WMA | 1, 2, Voice | Pro, Lossless, DRM |
| FLAC · ALAC · WavPack · TTA | 24 bits, up to 192 kHz; hybrid and float WavPack | WavPack before 4, TTA with a password |
| APE | Fast, Normal, High, Extra High, from 3.93 on | Insane is refused on every console. Files older than 3.93 |
| DSD | DSD64 and 128, also in WavPack on New. The full build on New adds raw DSF and DFF at DSD256 mono/stereo and DSD512 mono, plus mono/stereo DSD64 in DST-compressed DFF | DSD512 stereo, multiples of 48 kHz, over-budget DST frames |
| Matroska · WebM | the first track with sound | files that are packed as a whole |
| DTS · TrueHD · MLP | DTS core, XLL within the full build's budget, the stereo part of TrueHD and MLP | DTS Express, Atmos data |
| Other kinds of AAC | Main, LTP | xHE-AAC inside LATM |
| Recordings of consoles | two sides, loops, matching mono files | encrypted ADX |
| MIDI | SMF 0, 1, 2, Recomposer, SoundFont 2, SF3, XMI FORM or CAT XMID and FOR/NEXT | Multichannel Vorbis samples, nested infinite XMI loops |
| NSF · KSS · VGM · S98 | S98 v1, v3 and some uncompressed v2 logs, SN76489, two chips per type with separate clocks and channel masks | Compressed S98, three or more chips of one type |
| SAP · SID | SAP B, C, D, M, R, S, COVOX D600, blank-line or FF FF separators for R | Compressed or multi-song R, SID tunes in BASIC |
| GSF · PSF | GBA, PlayStation 1, a PSF2 subset on New | unsupported PSF2 modules, GSF above 14 MB |

More than two channels are mixed down to two. Whatever the rate of a file is, 48 or 192 kHz, it comes out at the 32.7 kHz of the 3DS.

### Nintendo 64 on the New family

USF playback is available on New Nintendo 3DS, New Nintendo 3DS XL and New Nintendo 2DS XL. Keep the names and relative locations of the `.usflib` files referenced by miniUSF tracks. Shared libraries are hidden from the song list. Older models skip USF files, including tracks reached through a previously saved index or an archive.

A track without a length tag plays for 2 minutes 30 seconds and fades for 8 seconds by default. Seeking far ahead can take time because the original program must run to that point. The decoder has a 48 MiB allocation ceiling and skips files when memory runs short. Some programs may be too demanding or incompatible. The [initial estimates](../tools/new-only/README.md) used simple generated signals.

On older models, a New-only extension is skipped during scanning. Shared containers such as MP4, M4A, DSF and DFF can still appear in the library. When a track exceeds the performance limit, the player gives the reason and skips it.

On New, the full build reads channel-based MPEG-H LC in synchronized `mhas mha` streams and single-configuration `mha1 mhm1` tracks in unfragmented MP4 and M4A. Supported sources have one, two or six channels at 44.1 or 48 kHz. Playback is stereo. Only frequency-domain core frames are supported. Objects, HOA and external spatial metadata are unsupported.

On New, the full build plays mono and stereo xHE-AAC up to 48 kHz in unfragmented MP4/M4A. The active decoder keeps up to six seek states. After prefetching another file, seeking back in the current track can reuse a state if the path, configuration and preceding packet history match. A first jump to a distant position may need to rebuild prediction history from the start. Standalone DTS-HD MA and MP4 samples are checked for XLL. A stream above the CPU budget can play its compatible DTS core when present. The player shows the selected codec. Audio output is stereo.

### Left out even on New

- VP9 — at [400×240 and 24 fps](../tools/new-only/README.md), the noisy test clip required an estimated 156.4% of two New cores, or 134.2% with the ARMv6 filter, even with perfect sharing.

### Rare files

WAV and AVI can carry Intel IMC (mono) or IAC (one or two channels). The 11.025 kHz mono IMC example costs an estimated 3% of an old core and 1% of a New core. The IAC comparison used IMC test blocks labelled as IAC. Original IAC recordings and stereo remain unverified.

Both builds play 3DO AIFC (mono and stereo SDX2 and CBD2), Westwood AUD (mono SND1 and IMA) and Macintosh HCOM in MacBinary. HCOM plays the initial sample included in the file's declared length. FFmpeg skips that one sample. ARM instruction counts on generated noise give about 3%/1% of an old/New core for 44.1 kHz stereo SDX2 and CBD2, 2%/1% for 22.05 kHz mono HCOM and 1%/under 1% for mono SND1 at the same rate.

Added on 26 December 2026. Test files of FFmpeg and libsndfile were played to the end by the PC engine, compared with FFmpeg 8 on the PC sample by sample, and sought into the middle. “Same” means that all samples are alike or that they differ by less than -120 dB. Nobody has heard them on a console yet. The Old column is the **estimated load** from instructions counted under QEMU (at 268 MHz, without the 7 % for changing the rate). New consoles need a third of it.

| Kind | Endings | What was played | Old | Limits |
|---|---|---|---:|---|
| DTS | dts dtshd, in wav, mkv, mp4 | same | 19 %, 5.1 55 % | core only |
| TrueHD · MLP | thd truehd mlp, in mkv | same | 18–26 % | the stereo part |
| ATRAC1 · 3 · 3+ | aea oma aa3 at3, in wav | same | 19–31 % | locked files. MP3 in OMA opens |
| ATRAC9 · HCA | at9 hca | HCA compared, ATRAC9 unheard | HCA 10 % | encrypted HCA |
| XMA 1 and 2, xWMA | xma xwma xwm | XMA 2 and xWMA same, no file of XMA 1 | 10–15 % | first pair of multistream XMA, sound unverified |
| MPEG-4 ALS | mp4 m4a | same | 13–28 % | files that are one piece |
| Lossless | shn osq rka | same | 10 · 21 · 62 % | shn and osq jump by decoding from the beginning |
| | wa bonk acm | same, with files made by the original encoders and a free one. ACM was compared with libacm | 9–17 · 48 · 12 % | jump by decoding from the beginning. Lossy Bonk gets heavier with longer filters: 512 taps are skipped on every console as “Too heavy for this 3DS”, more than about 75 on an Old one |
| QOA · DFPWM | qoa, in wav | same | 6 % | |
| TwinVQ | vqf | same | 4 % | no MetaSound |
| RealAudio | ra rm rmvb | 14.4, 28.8, Cook, Sipr in four rates, ATRAC3, AAC, lossless (RALF), AC-3: same | 2–15 % | Cook of several channels. In RALF a jump may land 0.001 s beside |
| Old QuickTime | mov aifc caf | PCM, A-law, µ-law, IMA4, MACE 3 and 6, MS ADPCM, GSM, QDesign 1 and 2: same | 1–25 % | |
| Telephones · dictation | gsm g722 g723 g728 qcp dss tco, in wav, au | GSM, G.722, G.723.1, G.726, G.728, QCELP, TrueSpeech, DSS SP and LP: same | 1–16 % | |
| | g729 lbc vox, EVRC | same. The files were made with bcg729 for G.729, libilbc for iLBC and SoX for vox | 9 · 5 · 1 · 9 % | vox is taken for 8000 Hz; which of the two ways of rounding it was made with is told from the sound. QCELP and EVRC in 3g2 and mp4 open, too |
| Bluetooth | sbc msbc aptx aptxhd | same | 30 %, aptX **57 %** | aptX is always taken for 48 kHz |
| ADPCM of games | aud iss xa adp, in voc, wav | Westwood, ISS, Maxis XA, CD-ROM XA, DTK, Creative, OKI, Yamaha, Sanyo, Xbox, DK3, DK4, Rhetorex, Citrix: same | 1–7 % | 4-bit XA programmes separately |
| Workstations · Amiga | nist sph pvf paf fap ircam htk avr 8svx 16sv svx wve | same; htk was compared with SoX | 1 % | NIST packed with Shorten. In packed 8SVX the upper four bits come first (FFmpeg takes them the other way round) |

There is no free decoder for LDAC. Audible aa was left out.

### Recorded music in games

Open a bank like an album. In a playlist, `music.fsb*2` means its second recording. The directory is limited to 10,000 entries. Large BNK and PCK directories leave lengths blank until the song is opened. These are individual recordings and may include sound effects.

| Files | What opens | Limits |
|---|---|---|
| bcsar bfsar brsar bcwar bfwar rwar | Embedded streams, wave files, available sound names and some sequence and wave events in SAR | No external streams or unsupported bank structures and commands. A sound made from several waves need not have one name |
| fsb 3/4/5, fev bank | Ordinary named samples, PCM, selected IMA, DSP, PS ADPCM, XMA and ATRAC9 layouts | No CELT, FMOD Vorbis or protected data. FEV needs an embedded bank |
| acb awb afs aax | Embedded or same-stem AWB, names from direct cues or one synth level, AFS members, individual AAX segments | ACB event chains and a seamless AAX join are missing |
| xwb xsb nus3bank sgd sgxd sgh sgb | XACT 35–46, simple cue names from a matching modern XSB, NUS3 tones and SGXD waves | Not every encoding, cue script or bank version |
| wem bnk pck | PCM, 36-byte IMA blocks, Opus 3041, early Vorbis with three headers or full inline books, ATRAC9 | Media IDs for names. No external or simplified Vorbis books |
| adx hca lopus nop opus idsp hps bns mca ktss kns rwsd brwsd | Unlocked ADX v3–5 types 2–4, HCA, Switch Opus, separate KTSS DSP tracks, variable HPS blocks and loops, either BNS section order | MCA 3–5, single-wave RWSD and BRWSD 1.02. KVS needs a clear Ogg header |
| xa str ads ss2 vgs msf xvag thp | 4-bit CD-ROM XA programmes, ADS and SS2 loops, PS ADPCM, some PCM, ATRAC3 and ATRAC9 wrappers, video sound | XA looks for up to 32 programmes in the first 512 sectors. VGS needs matching rates. THP needs video then audio |
| ogg opus | LOOPSTART and LOOPEND or LOOPLENGTH in samples | Two passes and eight seconds of fade for supported tagged and game loops. Not every bank encoding loops |

Matching mono DSP, VAG, ADX, IDSP and Nintendo wave pairs with `_l` and `_r`, `_L` and `_R` or `(channel 0)` and `(channel 1)` play together. Both files remain listed. Multichannel game streams normally play their first pair. No keys are tried.

**PC evidence.** The writers in `tools/game_recordings.py` use no game files. The PCM, IMA, PS and DSP examples and all nine ADX combinations matched vgmstream sample for sample, including jumps. So did a THP sound track. A stereo HCA made with VGAudio 2.2.1 matched the vgmstream length with no shift and −93 dB RMS error. The Switch and Wwise Opus and early Wwise Vorbis cases were compared with their original Ogg streams decoded by FFmpeg. These tests cover selected layouts. The new readers have not been tried on either console.

**Still unheard here.** ATRAC9, XMA1 and multistream XMA2. The XMA test checks packet order and frame counts. Bank variants with no generated comparison, including real cue chains, remain unverified.

### Lengths

- Library estimates exceeded the measured output by 1,694 ms for AAC, 1,408 ms for ADTS and 59 ms for EC3.
- Trackers, MIDI and DS music have to be opened to know. The lists leave it out, the playing screen shows it.
- Game music with neither a length nor a loop counts as 2:30, and ends when it has been silent for 6 seconds. What loops is played twice and fades for 8 seconds.
- The ALAC CAF sample reported 61 ms too much. Default lengths for NSF, GBS, SID, PSID and RSID exceeded the silence cutoff by about 129 s.

### Heavy files

This is how much of its power a 3DS needs to decode a file and to change its rate. Above 100 % the sound skips, and even before that little is left for the screens. **All of it is estimated.** These figures use [early diagnostic measurements](ARCHITECTURE.md) and earlier QEMU counts at 2.4 cycles per instruction for [recorded audio](../codec/README.md) and 2.5 for [rendered music](../codec/render/README.md). Recorded audio includes a rate conversion allowance. The estimate assumes 268 MHz on Old and 804 MHz on New. Actual clocks and files vary.

| File | Old | New |
|---|---:|---:|
| MP3 320k, AAC 256k, WMA, Musepack, AC-3 stereo | 17–21 % | 6–7 % |
| FLAC 16/44 · 24/96 · 24/192 | 12 · 29 · 57 % | 4 · 10 · 19 % |
| HE-AAC | 46 % | 15 % |
| Opus 128k · 510k · 5.1 510k | 31 · 49 · **96 %** | 10 · 16 · 32 % |
| Vorbis q10 · 5.1 | 23 · 47 % | 8 · 16 % |
| AAC 5.1, AC-3 5.1 | 38–41 % | 13–14 % |
| ALAC 24/96 · 24/192 | 61 · **121 %** | 20 · 40 % |
| WavPack 24/44 · 24/96 · 24/192 | 40 · 69 · **137 %** | 13 · 23 · 46 % |
| TTA, TAK | 28–32 % | 9–11 % |
| WMA Lossless | 65 % | 22 % |
| APE Fast · Normal · High | 63 · 74 · 84 % | 21 · 25 · 28 % |
| APE Extra High | **138 %** | 46 % |
| DSD64 · DSD128 | 50–57 · 73–**87 %** | 17–19 · 24–29 % |
| DSD64 · DSD128 packed in WavPack | **135 · 243 %** | 45 · 81 % |
| the same packed strongly (`wavpack -h`) | **430 %** | **143 %** |
| Trackers, MIDI, old consoles, DS | 2–45 % | 1–15 % |
| GSF: Nintendo's driver · others | 2–6 · **up to 98 %** | 2 · 33 % |
| PSF | 21–**86 %** | 7–29 % |

When the in-app estimate exceeds 85 % on Old, the player displays “Heavy for this 3DS: it may skip” and keeps playing. The estimate uses file metadata and can differ from this table. An earlier notification may delay the message. Waiting does not help DSD in WavPack and Bonk with long filters: above 90 % of what the console can do they are passed over with “Too heavy for this 3DS”. GSF and PSF have no advance warning because their load varies by track. Three underruns with sufficient buffered input trigger a warning. New models request the faster clock for demanding tracks.

### Discs and packed files

One file is one album, without unpacking it first. With made-up files every song was compared with its source, sample by sample, on a PC.

| One file, one album | All endings | Works | Does not |
|---|---|---|---|
| Images of CDs | chd cue ccd nrg mds toc cdi gdi | tracks with sound; zlib, LZMA, Zstandard and FLAC in CHD; no gap between tracks; titles from CD-Text and CUE | tracks with data, CHD with a parent file |
| Packed files | zip 7z rar rsn lzh lha tar tgz tbz tbz2 txz gz bz2 xz iso | stored, Deflate, LZMA, Zstandard and bzip2 in ZIP, and the directory of ZIP64; LZMA, LZMA2, Deflate and bzip2 in 7z; RAR 3–5; lh0 and lh4–7 of LHA; the cover inside; one long song and its CUE sheet | passwords, split archives, PPMd, RAR 2, archives and images of CDs inside of archives |
| One song of a tracker | mdz mdr s3z xmz itz | one song in a ZIP | |

- Songs in a packed file stand in the order of folders and names. A file with far more pictures than songs, such as a comic, or with more files of other kinds is no album.
- Songs that were stored without packing play where they lie. Up to 1 MB is unpacked in memory, longer ones while they play. Nothing is unpacked to the card.
- Going back in a song of a 7z or RAR, or to the one before it, is immediate as far as the dictionary reaches; further back it is unpacked from the beginning of its block again. A solid album goes on from song to song where the last one ended; for a song in the middle everything before it is unpacked, and the screen says how far that is. If the dictionary does not fit into memory, as much of it is kept as fits, and a song that copies from further back is refused as too big. For large albums a ZIP without compression is the lightest, or a 7z that is not solid.
- A packed album that cannot be opened stands in the lists as a song that cannot be played; choosing it says why: a password, a split archive, a format that is not supported, too big.
- On the older consoles LZMA in a CHD takes another 11–13 %, WAV in a 7z about 13 %, ZIP less than 2 %. **All of it is estimated** by counting instructions.

### Playlists, lyrics, several songs in one file

- Playlists: m3u, m3u8, wpl, asx, pls, xspf, jspf, b4s, zpl, aimppl4. Paths with `C:\` or `\` are looked for among the files of the card. Web addresses are passed over.
- `album.flac` with `album.cue` beside it comes apart into its tracks, whatever format the recording has. Sheets and chapters inside of a file count as well: FLAC, Ogg, the tags of WavPack and APE, MP3, MP4, Matroska.
- Lyrics come from `song.lrc` or from the tags of the file, and follow the song if they have times.
- CD+G reads a matching `.cdg` beside MP3, WAV, FLAC or OGG and beside a song inside a ZIP. The picture has 300×216 dots in 16 colours at 75 sectors per second. Checkpoints are at most five seconds of commands apart. A file longer than ten minutes, over 256 checkpoints or over 3 MiB of saved pictures leaves the song and text available. CUE tracks are excluded. Counting ARM11 instructions for a synthetic disc gives 7.05/2.35 ms (Old/New) to prepare the first picture, 0.04–0.06/0.01–0.02 ms to highlight one or two cells and 1.19/0.40 ms to jump back. These sample estimates exclude card reads and hardware upload time. Busy pictures can take longer.
- NSF, GBS, SAP, SID, SDAT and the like open up into the songs inside, like an album. In a playlist they are written `game.nsf*3`.
- `_lib` files (2SF, NCSF, GSF, PSF, miniUSF, miniQSF, miniSSF, miniDSF, miniPSF2) and `song.sbnk`, `song.swar` (SSEQ) have to lie in the folder of the song.

### Instruments for MIDI

The app includes its own instruments. It tries a song-specific bank first, then shared banks. At each step SF2 precedes SF3.

- for one song: `song.sf2` or `song.sf3` beside `song.mid`
- The first shared file that opens wins. The search order is `soundfont.sf2` in the song folder, `/3ds/Fliptune/soundfont.sf2`, `/_dsimusic/soundfont.sf2`, then `/soundfont.sf2`.

The player loads the instruments the song needs and reduces samples to fit a 6 MB budget. SF3 unpacks mono Vorbis samples at open. Limits are 4 MiB compressed per sample, 16 MiB compressed in total and 6 MiB decoded. Exceeding a limit or failing to decode a selected sample stops playback. A generated SF3 and an SF2 decoded by FFmpeg gave a waveform correlation of 0.995. No comparison with another MIDI player. Reverb and level may differ after seeking.

With the same MIDI input on PC, the song-specific SF2 produced the same sound with or without a shared bank. A false compression flag on PCM led to the shared sound. A synthetic 160,000,966-byte SF2 also produced audio. Memory consumption on a physical console remains unmeasured.

### Films

The shelf of films looks for mp4 m4v mov mkv webm avi divx xvid mpg mpeg vob ts mts m2ts 3ga 3gp 3g2 dpg flv f4v ivf, and for wmv asf rm rmvb rv ogv ogm smk bik thp roq cin cpk film str xa mve vqa 4xm vmd anm rpl cmv mad tgq tgv tqi wve cdxl xl fli flc flx amv. It looks inside of wmv, asf, rm, rmvb, ts, mp4, mov, mkv and webm; those without a picture go to the music.

| What | Plays | Left out |
|---|---|---|
| Windows Media | WMV 7, 8, MS MPEG-4 1, 2, 3 (DivX 3), WMA, MS and IMA ADPCM | protected files, WMV9 Screen (MSS), Voxware sound |
| RealMedia | RealVideo 1, 2, 3, 4 with Cook, AC-3, AAC | some of the older kinds of sound |
| Web | Theora, VP3, VP4, VP5, VP6 (also with alpha), VP7, VP8, FLV1, Flash Screen Video 1 and 2 | VP9, AV1 |
| QuickTime | Sorenson 1 and 3, Cinepak, Animation, RPZA, SMC, 8BPS, MJPEG-B, packed headers | the watermark of Sorenson 3 |
| Old AVI | Indeo 2, 3, 4, 5, Cinepak, MS Video 1, RLE, HuffYUV, FFVHUFF, DV, H.261, H.263, ZMBV, TSCC, CamStudio, MSZH, ZLIB | FFV1, Ut Video, Lagarith, palettes that change on the way |
| Games and devices | Smacker, Bink 1, THP, RoQ, id CIN, CDXL, FLI and FLC, AMV, PlayStation STR (MDEC/XA), Sega FILM (Cinepak/PCM), MVE, VQA, VMD, 4XM, TrueMotion 1·2, Xan WC4, Delphine CIN, ANM, Escape 124·130, EA CMV·MAD·TGQ·TGV·TQI | Bink 2, SMV |

About 320×240 suits the old consoles and 640×480 the New ones; it depends on the kind. If a film is too much, its label says how far this console goes. Kinds that can be decoded at half their size (MPEG-1, 2 and 4, H.263, WMV 7, RealVideo 1 and 2, MJPEG, DV) are shown smaller, and the label says `640×480 → 320×240`. This is judged by instructions counted on a PC; no console has confirmed it yet. The numbers are in [VIDEO.md](VIDEO.md).

### Companion files

| Type | Synthetic checks | Outside these checks |
|---|---|---|
| PT1 · PT2 · STC · STP · ASC · AS0 · PSC · SQT · FTC · GTR | Compiled ZX modules, CP866 titles | No embedded player code. Some editor variants and effects untested |
| PT3 · TS · PSG | 50 Hz PT3, six-channel PT3, unequal PT3 streams in 02TS, PSG registers | Synthetic PT3 3.3–3.7 comparison. PSG first tone only |
| YM · VTX | YM2/3/3b/5/6 registers and LH5 in VTX | DigiDrums and special effects |
| MPTM | IMPM header with IT-compatible patterns and samples | Plug-ins, extended patterns, custom tuning and extra sequences |
| CMF | Embedded instruments in versions 1.0 and 1.1, rhythm mode | Original default bank and exact dynamics |
| DRO · IMF · WLF | DOSBox 1 and 2, IMF at 560 Hz, WLF at 700 Hz | No automatic 280 Hz detection |
| XAD | Hypnosis, PSI, Flash | BMF, RAT and Hybrid not supported |
| KSM · MKJ · RIX · MKF | KSM with insts.dat alongside, MKJamz, Softstar RIX and RIX-only MKF | Mixed MKF archives excluded |
| ROL · D00 | Matching BNK or standard.bnk beside ROL, multiple EdLib songs | Missing instruments rejected. D00 restarts at the beginning on loop |
| A2M · AMD · MAD · DFM | AdLib Tracker II 1, 4, 5, 8, packed or plain AMUSIC, MAD+, Digital-FM | No A2T or later A2M. Some effects untested |
| RAD · HSC · LDS | Reality 1 and 2, HSC-Tracker and LOUDNESS FM | No MIDI output or digital samples. Some effects untested |
| AHX · HVL | Up to 16 channels, filters, ring modulation, noise, instrument effects and subsongs | Score before the 16-bit title offset, 30 minutes before fade. New replay output comparison pending |
| MDX | 9 or 16 parts, eight FM channels and two simultaneous ADPCM voices from a nearby PDX, key delay, modulation and repeats | No linear PCM or PCM8-specific calls. Software LFO and fade are approximate |
| Playlists | Two M3U entries and three each in M3U8, WPL, ASX and PLS in order, plus three CUE track boundaries | Playback from remote URLs |
| Lyrics | Three lines, Korean text and timing flags in LRC, plain M4A lyrics and timed FLAC lyrics | Line layout on screen |
| CD+G | All dots and colours in 245 synthetic frames against FFmpeg, backwards jumps and duplicate names in a ZIP | Timing and card reads on the console |
| Photos | First frame decoded to RGB for [36 extensions](../crates/table/tests/formats.rs). A damaged JPEG and a HEIC stub were rejected | Stereo MPO and full animation |
| Books | First chapter produced content in TXT, MD, HTML, CSV, CBT, CBZ, DOCX, EPUB, FBZ, FODT, HML, HWP, HWPX, PDF, MOBI, ODT, PDB, RTF, XLSX, PPTX and TCR | Original typography and layout. Locked PDF and HWP files and an incomplete CBR were rejected |
| Scanned PDF | JPEG, JPEG 2000 Part 1, Flate (1, 2, 4 and 8 bits with TIFF or PNG prediction), CCITT G3/G4 and JBIG2 with global segments. Grey, RGB, CMYK, indexed colour, soft and stencil masks, crop, rotation, strips and tiles, nested form text and pictures, inline images | Up to six form levels and 1 MiB of expanded page and form commands including inline data per page. ICC uses the component count only. Encrypted files, including empty passwords, are refused. Vector scores would need path, fill, stroke, clipping and font rendering. |
| Films | Picture and audio packets in AVI, MP4, MKV, WebM, 3GP and MPG. Korean subtitles at 2 s in SRT, SMI, VTT and ASS | Full playback and hardware video acceleration |

The two builds share these image decoders. The openSUSE FFmpeg 8 decoder list used for the project names `jpeg2000` (OpenJPEG). It has no separate CCITT or JBIG2 entries. The PDF fixtures (`crates/books/tests/scans.py`) use original drawings, with pixel checks (`compare_scans.py`) against Pillow and jbig2dec. A page can use up to 256 axis-aligned image placements. The form and inline tests (`crates/books/tests/forms.py`) include qpdf overlays and object streams and compare native-size pages with Poppler via pdftocairo. The worker scales Flate and fax rows and common single-region JBIG2 scans as it reads them. Other JBIG2 layouts need packed bitmaps within the remaining budget.

### ZX Spectrum

PT1·PT2·STC·STP·ASC·AS0·PSC·SQT는 직접 만든 40프레임의 레지스터 14개를 ayfly와 대조했다. AS0는 같은 곡을 ASC로 바꾼 입력을 기준으로 삼았다.
FTC와 GTR은 ZXTune r5112가 내보낸 39프레임이 일치했다. 40번째 프레임은 덤프에 없어 대조하지 못했다.
10종 모두 2,500개씩 손상 시험을 통과했다. 탐색 직후 음파 위상은 처음부터 재생했을 때와 다를 수 있다.

PT1, PT2, STC, STP, ASC, AS0, PSC and SQT matched ayfly on all 14 registers across 40 generated frames each. AS0 used the equivalent ASC input as reference.
FTC and GTR matched the 39 frames exported by ZXTune r5112. Its dump omitted frame 40, which remains unverified.
All ten passed 2,500 mutations each. Waveform phase immediately after seeking can differ from uninterrupted play.

#### PT3, TS, PSG

직접 만든 세 곡으로 PC와 qemu-arm 출력, 앞뒤 탐색, 끝나는 시점을 확인했다. 각 형식에 손상 입력 2,500개를 시험했다.
PT3와 PSG의 첫 음은 ayumi와 각각 381 Hz로 같았다. PT3 3.3~3.7과 음정표 4종을 조합한 20곡은 7개 효과, 장식음, 잡음과 엔벌로프를 포함한다. 매 프레임의 레지스터 14개를 ayfly와 대조했다. 6채널과 길이가 다른 두 곡은 각 칩을 독립된 PT3로 풀어 같은 방법으로 확인했다. 실제 소장곡과 아날로그 출력은 대조하지 않았다.
기존 목록에서 TS가 영상으로 남아 있다면 다시 검사한다.

Three generated files passed host and qemu-arm output, seek and end checks, with 2,500 damaged variants apiece.
PT3 and PSG matched ayumi at 381 Hz on the first note only. For all four tunings across PT3 3.3–3.7, 20 generated arrangements exercised all seven effects, ornaments, noise and envelopes. All 14 registers matched ayfly on every frame. The six-channel and unequal paired cases used two separate ayfly replays for comparison. No commercial songs or analog output were compared.
Retry the scan if a TS song was previously indexed as a film.

### 시험 재현 · Reproducing the checks

[측정표](FORMATS-engine.txt)의 `begin`·`end`는 원음과의 시작·끝 차이, `said`는 표시 길이에서 재생 길이를 뺀 값, `joint`는 끝부분의 작은 소리와 무음, `jump`는 탐색 오차다. 단위는 ms다. `Render`의 시작과 끝에 적힌 0은 독립 측정값이 아니다. `alike`는 파형 일치도, 마지막 두 수는 첫 출력까지 요청한 KiB와 읽기 횟수다.

In the [results](FORMATS-engine.txt), `begin` and `end` are offsets from the input, `said` is reported minus played duration, `joint` includes quiet tails and silence, and `jump` is the seek offset, all in ms. The two zero offsets for `Render` are placeholders. `alike` indicates waveform correlation. The last two numbers are KiB requested and read calls before output.

기존 합성 카드만 사용한다. 아래 명령은 Git Bash에서 실행한다. The following commands use the two existing synthetic cards.

```sh
cargo test -q -p ft-media
bash -c 'FT_FORMATS_MORE="$HOME/ctr/card-formats-more" cargo test -q -p ft-table -p ft-library --test formats -- --ignored'
cargo test -q -p ft-shell --lib soundfonts_beside
bash codec/render/build.sh host lib
bash -c 'FT_RENDER_LIB="$CARGO_TARGET_DIR/render/host" python3 tools/formats/banks.py "$HOME/ctr/card-formats-more"'
bash -c 'FT_RENDER_LIB="$CARGO_TARGET_DIR/render/host" OPENBLAS_NUM_THREADS=1 python3 tools/formats/check.py "$HOME/ctr/card-formats"'
python3 tools/formats/tour.py judge shots/all 105
python3 tools/formats/tour.py judge shots/new 105
```

구형 기록은 위의 † 한 건으로 실패를 돌려준다. The Old log returns a failure for the single † observation. The earlier installed build has SHA-256 `52b71d0056247c6db868b895e9beef26d34da031856964cd5710fa2f3d67e2c9`.

### 사진 추가 시험

- JP2·J2K·J2C·JPC·JPF·JPX의 첫 연속 JPEG 2000 스트림을 OpenJPEG 2.5.4로 연다. 원점이 (0,0)이고 표본 간격이 같은 1~4채널 1~16비트용이다. JPX 합성·색 프로필·성긴 색차는 지원하지 않는다. 압축 데이터와 결과, 디코더 할당을 한 한도에서 차감하며, 해상도 단계가 있으면 1/32까지 줄인다. 디코딩은 뒷일 스레드에서 한 번에 한다.
- `crates/photo/tests/points.py 1000 large`는 직접 만든 96×64 무손실 세 파일을 FFmpeg의 jpeg2000과 점마다 비교한다. 세 파일 모두 차이 0, 형식마다 변형 1,000개. 6,000×4,000 타일 사진은 6,000,000바이트 한도에서 360×240으로 열었다. 압축 파일 자체가 한도를 넘으면 거절한다.
- `crates/photo/tests/points.sh`는 같은 표지 진입점을 ARM으로 빌드하고 tools/count로 센다. 작은 JP2 7,027,863명령, 구형 67.81 ms / New 22.60 ms 추정. ARM 예제의 text+data+bss는 801,042 → 997,666바이트(+196,624). 앱의 최종 증가량과 실기 시간은 별도다.
- AVIF·AVIFS는 기본 기능 avif-high로 연다. dav1d 1.5.5의 키 프레임 전용 C 코드(8비트와 10·12비트)와 자체 항목 판독기다. 주 이미지, 단일 범위의 항목, 1단 격자, 알파 보조 이미지, 정수 자르기, 회전·반전, nclx를 읽는다. 시퀀스의 기본 화면은 주 이미지다. 프레임 간 예측, 화면 안 블록 복사와 필름 그레인은 뺐다. 10·12비트를 빼려면 기본 기능을 `avif`로 바꾼다. 압축 바이트를 32 KiB씩, 격자는 타일 하나씩 처리한다. 사진을 넘기면 디코더도 블록 행 사이에서 취소 신호를 확인한다.
- avifenc 1.3.0으로 만든 96×64 4:4:4·알파·무손실과 640×480 4:4:4·2×2 격자를 avifdec(dav1d)와 비교했다. 채널 최댓값 차이는 무손실 0, 나머지 1. 작은 세 파일마다 변형 1,000개를 섞은 메모리 한도로 시험했다. 10·12비트는 FFmpeg의 libaom으로 만든 192×128 여덟 파일(4:4:4와 4:2:0)을 FFmpeg의 디코더와 비교했다. 채널 최댓값 차이 2~3, 평균 0.16~0.46.
- CR3은 [Canon PRVW](https://github.com/exiftool/exiftool/blob/master/lib/Image/ExifTool/QuickTime.pm) UUID 안의 JPEG를 연다. DNG·ARW·SR2·CR2·NEF·NRW·PEF·SRW·RW2·ORF·RAF는 기존 미리 보기, PSD는 기존 합성 그림을 유지한다. RAW 현상은 하지 않는다.
- KRA·ORA의 mergedimage.png는 표준 ZIP(저장 또는 Deflate)에서 꺼낸다. [XCF](https://developer.gimp.org/core/standards/xcf/)는 화면 크기 레이어 하나, 마스크 없음, RGB·회색과 알파, 8·16비트 감마 정수, 압축 없음·RLE·zlib까지다. 다른 레이어가 있으면 거절한다.
- 합성 파일 네 종류는 ARM 예제 +24,576바이트. 96×64에서 구형 / New 추정(ms)은 CR3 23.05 / 7.68, ORA 40.38 / 13.46, KRA 41.26 / 13.75, XCF(RLE) 14.14 / 4.71. Pillow로 읽은 CR3 안의 JPEG와 채널 차이 최대 2, 나머지는 생성한 원본 RGB와 일치했다. 각 표본당 변형 1,000개를 돌렸다. 카메라 원본으로 확인하지 않았다.

#### 옛 그림과 스캐너

사진과 음악 표지는 같은 `ft_photo::still`에서 연다. 사진의 알파는 인화지 바탕색 위에 합친다. 앨범 표지도 같은 종이색을 쓴다. PCX·SGI·Sun raster·WBMP·CUR·PSD·DDS BC1~4의 기존 경로를 유지했다. 아래는 96×64 입력과 출력에서 센 시간이다. MacPaint는 576×720 → 51×64, Photo CD는 192×128 → 96×64이다. 3DS와 New 모두 같은 형식을 지원한다. 시간은 ARM11 명령과 명령 캐시 누락으로 **추정**했고 카드와 다른 스레드는 제외했다. 메모리는 PC에서 원본을 제외하고 센 동적 할당 최고치다.

| 형식과 지원 범위 | 구형 / New (ms) | 바이트 | 비교 |
|---|---:|---:|---|
| ILBM 무압축·ByteRun1, 1~8·24면, 투명 마스크 | 16.98 / 5.66 | 65,312 | FFmpeg |
| EHB / HAM6·8 | 17.30 / 5.77, 17.08 / 5.69 | 65,312 | 직접 만든 색상표와 HAM6 |
| MacPaint, MacBinary PNTG | 166.69 / 55.56 | 56,120 | 직접 만든 흑백 행 |
| PICT 2의 첫 32비트 DirectBitsRect | 10.24 / 3.41 | 64,744 | 생성한 RGB, 비압축 |
| XWD ZPixmap 16·24·32비트 | 30.27 / 10.09 | 64,648 | FFmpeg |
| ANI 첫 저장 아이콘 | 40.47 / 13.49 | 96,080 | 넣은 PNG의 원본 RGB |
| Radiance RGBE, Y 우선, 행 RLE·비압축 | 14.27 / 4.76 | 65,232 | FFmpeg 부동소수점에 같은 v/(1+v) 곡선 |
| PFM 부동소수점, 회색·RGB | 15.43 / 5.14 | 65,224 | FFmpeg와 최대 1 |
| FITS 기본 배열, 회색·RGB, 8·16·-32 | 13.81 / 4.60 | 80,856 | 직접 만든 세 평면, 천문 보정 없음 |
| DPX 한 요소, 무압축 8·16, RGB 10 방식 A | 14.80 / 4.93 | 64,360 | FFmpeg, 8비트 |
| Photo CD Base/16 | 26.76 / 8.92 | 65,512 | 중성 회색 합성 입력, 색 보정 미검증 |
| KTX 1 첫 밉, RGBA·BGRA·BC1~5 | 39.74 / 13.25 | 64,840 | 직접 만든 RGBA |
| DDS BC5U·ATI2, DX10 BC5 UNORM | 17.04 / 5.68 | 65,608 | FFmpeg ATI2 |
| JPEG-LS 무손실 기본값, 회색 8 / 16비트 | 27.54 / 9.18, 39.12 / 13.04 | 71,648 | FFmpeg 최대 0 / 1 |
| JPEG-LS 무손실 RGB 행 인터리브 | 55.44 / 18.48 | 75,104 | FFmpeg |

- 같은 ARM 예제 1,022,242 → 1,091,874바이트(+69,632, 동시 변경 포함). 전체 세 묶음은 처음보다 +290,832바이트다. 위 수치는 개별 디코더의 링크 크기와 다르다.
- 384×256을 같은 크기로 열 때 JP2 676.88 / 225.63 ms, JPEG-LS RGB 872.63 / 290.88 ms. 이 밀도의 그림을 점 수로만 환산하면 1초에 JP2 약 15만 / 44만, JPEG-LS 약 11만 / 34만 점이다. 압축률·타일·축소 배수에 따라 달라지며 거절 기준은 아니다.
- 세 묶음의 생성 입력 26개에 각각 변형 1,000개와 메모리 한도 64개를 적용했다. JP2 최고 241,627바이트, CR3 69,632, ORA 96,080, KRA 144,752, XCF 111,104~163,648. 실기, 애니메이션 재생, ICC·P3 변환, 임의의 원본 카메라 파일은 이 시험에 들어 있지 않다.

```sh
cargo build -q --release --example points -p ft-photo
python3 crates/photo/tests/points.py 1000 large
cargo test -q -p ft-photo --test heap long_points -- --ignored --test-threads=1 --nocapture
bash crates/photo/tests/points.sh 96 64 3000000 0 "$CARGO_TARGET_DIR"/points/card.{ilbm,ehb.iff,ham.lbm,mac,pict,xwd,ani,hdr,pfm,fits,dpx,pcd,ktx,dds,gray.jls,rgb24.jls,gray16le.jls}
```

#### PC에서 변환하는 형식

- OpenEXR은 FFmpeg 9.1의 exr.o만 ARM -Os 21,002바이트지만 2,400만 점 RGB float 한 장이 288 MB라 전체 프레임 방식은 제외했다.
- JPEG XR은 Debian armhf jxrlib 1.4.9의 libjpegxr와 libjxrglue 합계 245,853바이트로, 두 라이브러리 이식과 메모리 제한 구현을 보류했다.
- DjVu는 Debian armhf DjVuLibre 3.5.30.1의 공유 라이브러리 전체가 1,275,405바이트라 제외했다. 앞의 공유 라이브러리 크기는 3DS 링크 증가량이 아니다.

### AVIF·JPEG XL 시험

- JPEG XL의 기본 기능은 `jxl`이다. jxl-rs 0.8.0은 표준 라이브러리의 OnceLock·HashSet, Arc와 일반 Vec 할당을 쓴다. jxl-oxide도 rayon을 빼도 jxl-render에 Mutex·RwLock·HashMap이 남고, 프레임·코딩·VarDCT·렌더링의 일반 Vec은 AllocTracker의 한도 밖이다. 두 쪽 모두 모듈 이름을 바꾸는 정도로 할당 실패를 돌려줄 수 없어 크기 비교 이전에 제외했다.
- 대안인 J40 2270은 제작자가 실험판이라고 명시했다. 자체 C 호출 안에서만 쓰는 할당 목록으로 한도를 적용하고 할당 실패와 내부 단언 실패 때 목록을 해제한다. 단일 그룹의 판독 순서, 분할 jxlp의 마지막 표시, 직접 적은 양자화표, LZ77 창 크기를 고쳤다. 손실 VarDCT, 무손실 Modular, 4:4:4 JPEG 재압축, 8비트 알파와 방향을 시험 대상으로 삼는다. 정지 화면에서는 첫 캔버스를 읽는다. 큰 불투명 VarDCT는 저주파 그룹만 읽어 1/8로 보인다. 알파·Modular의 1/8, JPEG 색차 서브샘플링, 패치·잡음·스플라인, squeeze, 내장 미리보기는 지원하지 않는다. 복원 필터 차이로 djxl과 다를 수 있다.
- PC 시험은 Pillow와 avifenc·avifdec 1.3.0, cjxl·djxl 0.11.1을 PATH에 둔 뒤 release의 points 예제를 만들고 `python3 crates/photo/tests/modern.py 1000`으로 반복한다. 96×64 JPEG XL의 RGB 채널 차이(최대 / 평균)는 무손실 0 / 0, 손실 10 / 0.314, 알파 8 / 0.169, 4:4:4 JPEG 재압축 3 / 0.715였다. 네 종류 각각 1,000개씩 파일을 자르거나 비트를 바꿔 읽었다.
- 400×240에 맞출 때 640×480, 1000×1000, 2000×1500의 AVIF 명령 수는 152,098,853 / 485,867,038 / 1,449,853,165. 구형 추정 1.50 / 4.73 / 14.09초, New 추정 0.50 / 1.58 / 4.70초. 시험에서는 양쪽 모두 같은 큰 예산을 허용했다. 실제 구형은 1,048,576화소를 넘거나 3,200 KiB 안에 들지 않으면 거절한다. New 사진 뷰어는 44 MiB 한도다. 표지·작은 인화지는 각자 예산을 쓴다. 이 시간은 실기 측정치가 아니다.
- 같은 조건에서 JPEG XL은 284,492,619 / 902,918,935 / 176,763,655 명령이었다. New 추정 0.88 / 2.81 / 0.55초. 마지막 사진은 저주파만 읽었다. 640×480, 1000×1000의 djxl 대비 최대 / 평균 차이는 22 / 0.332, 27 / 0.333이었다.
- JPEG APP2, PNG iCCP·cICP, WebP ICCP, AVIF colr, JPEG XL의 색공간 또는 압축 ICC에서 행렬과 계조 곡선을 읽는다. Display P3·Adobe RGB·회색과 PQ·HLG를 다루며 사진마다 변환표를 만든다. 인쇄용 다차원 LUT나 장치별 색 보정은 하지 않는다.
- ANI는 RIFF의 anih, 프레임 아이콘, seq와 rate를 읽고 60분의 1초 단위를 밀리초로 환산한다. 사진 페이지의 재생기를 사용한다.
- 애니메이션의 추가 한도는 1,700 KiB다. AVIF는 단일 트랙과 단일 청크에 든 키 프레임만 재생한다. JPEG XL은 앞 프레임과 합성하지 않는 온전한 프레임을 처음부터 독립적으로 푼다. 회전이 필요하거나 참조가 필요하면 정지 화면을 쓴다. 두 형식 모두 96×64 빨강과 파랑 두 장의 재생 순서·120/180 ms 간격과 중간 취소 후 다시 열기를 확인했다. AVIF 반복은 무한으로 처리한다.
- 합성한 Display P3·Adobe RGB 단색 표본을 JPEG·PNG·무손실 WebP·AVIF·JPEG XL로 저장해 Pillow LittleCMS와 비교했다. 10개 모두 RGB 최대 차이가 0이었다. 8비트 AVIF의 격자·알파·무손실과 별도로 10·12비트 4:4:4를 QEMU에서 avifdec의 8비트 출력과 비교했다. 두 경우 최대 차이 3, 평균 1.002 / 1.008이었다.
- ARM app 프로필 points의 text+data+bss는 두 기능을 빼면 1,116,450 B, avif를 켜면 1,421,570 B(+305,120), jxl도 켜면 1,528,122 B(+106,552), avif-high까지 켜면 1,585,466 B(+57,344)다. 공용 처리 비용은 먼저 켠 기능에 포함했다. avif-high는 처음에 크기 때문에 뺐다가, 전화기의 HDR 사진이 10비트라 2026-12-26에 기본으로 켰다. 앱 전체의 링크 크기는 따로 확인한다.

| 400×240에 맞춘 표본 | 구형 최고 할당 B | 구형 예상 초 | New 최고 할당 B | New 예상 초 |
|---|---:|---:|---:|---:|
| AVIF 640×480 | 2,161,554 | 1.50 | 2,161,554 | 0.50 |
| AVIF 1000×1000 | 거절 | — | 4,910,204 | 1.58 |
| AVIF 2000×1500 | 거절 | — | 13,252,797 | 4.70 |
| JPEG XL 640×480 | 632,819 | 0.23 | 9,757,891 | 0.88 |
| JPEG XL 1000×1000 | 861,996 | 0.59 | 29,457,476 | 2.81 |
| JPEG XL 2000×1500 | 거절 | — | 1,730,696 | 0.55 |

최고 할당량은 PC에서 원본과 할당기 내부 관리 비용을 제외하고 쟀다. 구형 JPEG XL은 위 두 장 모두 저주파만 읽었다(24,995,444 / 62,717,079 명령). 실제 뷰어에서는 폴더와 이미 표시한 사진이 같은 예산을 나눠 쓴다. `modern.py` 실행 뒤 `cargo test -p ft-photo --test heap modern_heap -- --ignored --nocapture --test-threads=1`과 `cargo test -p ft-photo --test extra modern_frames -- --ignored --nocapture --test-threads=1`로 재현한다.

96×64 4:2:0 AVIF에서 색차를 가장 가까운 값으로 읽으면 avifdec와 채널별 최대 57, 평균 1.395가 달랐다. 가로·세로 인접 표본을 3대 1로 섞고 가장자리에서 끝 색을 연장하니 최대 1, 평균 0.190으로 줄었다. AVIF 무손실 파일에서 정수 자르기와 반시계 방향 90도, 좌우 반전을 순서대로 적용한 결과는 Pillow와 일치했다. 방향 6인 JPEG를 JPEG XL로 다시 압축한 64×96 결과는 djxl과 최대 3, 평균 0.712가 달랐다. 비교표는 `shots/photo/pictures2-ko.png`와 `shots/photo/pictures2-en.png`에 원래 해상도로 만든다.

ROL과 KSM은 멜로디·타악기 모드에서, D00은 1·4판의 두 곡에서 AdPlug 2.4와 레지스터가 일치했다. MKJ, RIX, MKF 두 곡과 XAD 세 종류도 일치했다. MKF 두 번째 곡은 단독 RIX로 대조했다. PSI의 반복 첫 행은 제외했다. 다른 D00 판은 대조하지 않았다.

A2M 1·4·5·8, AMD 압축·일반, MAD, DFM 각 한 곡도 같은 방식으로 AdPlug 2.4와 일치했다. A2M의 SixPack 시험은 리터럴만 부호화했으며 거리 복사는 대조하지 않았다.

직접 만든 RAD 1·2, HSC, IMF, WLF, LDS 여섯 곡을 AdPlug 2.4와 대조했다. 한 번 재생하는 동안 OPL 레지스터의 순서, 값, 시각이 일치했다. RAD 1에서 쓰지 않는 두 번째 뱅크 초기화와 HSC 반복 첫 행은 제외했다. 실제 기기의 출력은 대조하지 않았다.

AdPlug 2.4 matched the melodic and percussion tests for ROL and KSM, both songs of D00 versions 1 and 4, MKJ, RIX, both MKF songs and three XAD variants. The second MKF song used its standalone RIX as reference. PSI excludes the first repeated row. Other D00 versions remain unverified.

Generated A2M 1, 4, 5, 8, packed and plain AMD, MAD and DFM also matched AdPlug 2.4 for one pass. SixPack fixtures use literals only. Back-references remain unverified.

Six generated arrangements matched AdPlug 2.4 in OPL register order, value and timing for one pass of RAD 1, RAD 2, HSC, IMF, WLF and LDS. The comparison excludes the unused second bank reset in RAD 1 and the first repeated HSC row. Hardware output remains untested.
