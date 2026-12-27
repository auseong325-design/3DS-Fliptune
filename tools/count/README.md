# 명령 수 세기

`tools/desk`(PC에서 도는 진짜 플레이어)를 ARM11용으로 빌드해 QEMU에서 돌리고, 한 장·한 걸음마다 ARM 명령을 몇 개 썼는지 센다. 최적화 설정은 앱(`[profile.app]`)과 같다.

```
rustup target add arm-unknown-linux-musleabihf        # 처음 한 번
bash tools/count/run.sh shots/a play script.txt --songs 400
python3 tools/count/look.py shots/a                   # 대본 한 줄마다: 장수, 조용한 장, 그린 장, 가장 무거운 장
python3 tools/count/look.py shots/a frame 860         # 그 장에서 명령이 어디로 갔나
```

- 밀리초는 **추정**이다. 명령 하나 2.5주기(실기에서 잰 디코더가 2.4~3.0), 캐시에 없던 코드 32바이트마다 45주기.
- 그림 칩을 부르는 일(`app/`), 진짜 디코더(`codec/profile.py`가 따로 센다), 카드와 시스템 호출은 들어 있지 않다. `voice`는 책상과 한 몸으로 번역되어 숫자가 작게 나온다.
- 큰 보관함은 PC용 책상으로 한 번 만들어 두고(`--songs 20000 --leave 폴더`, 대본에 `again`) `--over 폴더`로 다시 쓴다.
- 끝에 나오는 `Aborted`는 괜찮다. 책상은 스레드를 unwind로 끝내는데 앱의 설정에는 그것이 없다. 숫자는 그 전에 모두 적혀 있다.
