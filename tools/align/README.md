# 정렬 시험

ARM11은 LDRD·STRD·LDM·STM·VLDR·VLDM·VSTM·LDREX·SWP의 주소가 4의 배수가 아니면(LDREXD는 8) 멈춘다. PC도 Azahar도 넘어간다. QEMU의 `arm11mpcore`는 같은 규칙으로 멈춘다(Bus error).

```
bash tools/align/run.sh                 # 크레이트의 시험 전부를 ARM 명령으로. -p ft-media, -- 시험이름
bash tools/align/decoders.sh 3000       # 앱에 들어가는 바로 그 디코더: 성한 묶음과 깨진 묶음 3000개씩. 빈 메모리와 찬 메모리로 두 번, 소리의 합이 같아야 한다
bash tools/align/player.sh              # 콘솔과 같은 최적화의 플레이어 전체(tools/desk). play, monkey … 도 받는다
env FT_FILMS=../../crates/video/tests/old FIRST=0 ROUNDS=8 CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true bash tools/align/run.sh -p ft-hostile -- --ignored --nocapture
```

- `FT_FILMS`에 리눅스 경로(상대 경로는 `tools/hostile` 기준) 여러 개를 `:`로 나눠 적을 수 있다. 폴더마다 20 MB 이하의 필름과 자막을 모두 시험한다. 첫 회는 앞 699,999바이트까지 그대로, 둘째는 그 절반, 그 뒤는 `tools/hostile`이 망가뜨린 파일이다. `FIRST`는 0부터 센 시작 회차, `ROUNDS`는 반복 횟수다. ARM 프로세스 하나에서 필름을 열고 네 곳으로 건너뛰어 끝까지 읽는다. 화면과 소리를 푸는 디코더는 제외한다.
- 데이터 읽기 명령(LDR·LDRH)은 콘솔 빌드와 같이 아무 자리에서나 쓰게 두고 번역한다(`-strict-align` 끔).
- `app`의 그림 시험(gfx)은 카메라 시험과 정적 변수 `PICTURES`를 나눠 써서, 느린 QEMU에서는 “forget 126”으로 떨어질 수 있다. 정렬 문제가 아니다. 떨어진 시험만 이름으로 다시 돌린다: `-p fliptune-app -- gfx::`
- 못 보는 것: 캐시, 그림 칩, 비정규 수(FZ가 꺼져 있으면 실기는 멈추고 QEMU는 계산한다).
