# 3DS Fliptune · 하드웨어와 시스템 경계

2026-12-24 기준. **소스**는 해당 버전의 코드 또는 헤더 계약, **관측**은 기존 진단판 0.2.0 두 기기 각 1회, **추정**은 정황이나 계산, **미확인**은 보장이 없는 부분이다. 조치와 예산은 플레이어 권고다. 새 플레이어의 첫 실기 실행(2026-12-25, 두 기기)은 첫 그림에서 멈춰 검은 화면이었다. 까닭은 [§8](#8-그림-칩)의 첫 줄에 있다. 고친 판은 기기에서 아직 켜 보지 않았다.

| 표기 | 행 번호 기준 |
|---|---|
| T, H | libctru 2.7.0 36fe1ad의 libctru/source, libctru/include/3ds. T의 서비스 파일은 services/ 아래 |
| L, PM | Luma3DS 13.5 a50bf16, 그 안의 sysmodules/pm/source/reslimit.c. HB는 sysmodules/loader/source/hbldr.c |
| D, N, Q | OpenDSP 7302b7a, 그 안의 library/source/ndsp_bounded.c **패치 전**, T/ndsp/ndsp-channel.c |
| C, U, F | citro3d 1.7.1 9f21cf7의 source, Universal-Updater 5ae9a32의 source, ftpd 8cd5e10의 source/3ds |
| P, G, S, W | 이 저장소 probe/csrc/plat.c, probe/csrc/gpu.c, probe/src/snd.rs, probe/csrc/ndsp-waits.patch (d0d56df) |
| V | 진단판을 두 기기에서 돌린 2026-12-24의 기록(이 저장소에는 없다). 0.2.1은 미실행(V5–7) |

## 1. 스레드와 VFP

| 확신 | 근거와 판단 |
|---|---|
| 소스 | HB193–194,265–282,294, PM30–39,88–97,281–287, H/thread.h:31–45. HBL 앱은 우선순위 0x18~0x3F(작을수록 높음), 주 스레드 0x30, 기본 코어 0. 앱 한도 스레드 32, 이벤트 32, 뮤텍스 32, 세마포어·타이머 각 8, 공유 메모리 16, 주소 중재자 2. 핸들 표 512칸과 별개다. 라이브러리 몫도 센다. |
| 소스 | T/apt.c:216, T/gspgpu.c:196, N9,566, W92–100. APT 0x31, GSP 0x1A, NDSP 0x18은 모두 -2(기본 코어). → Voice는 예컨대 0x20, 읽기 0x28, Cook 0x33↔0x2F, Worker 0x37. 긴 고우선순위 루프는 APT까지 굶긴다. |
| 소스 | H/thread.h:36–45, HB193,270–282, PM154–163,177–182. 구형 0·1, New는 권한 비트 0x2000으로 2도 가능. 3은 일반 앱 금지. 자동 분산을 기대하지 않는다. New의 1 요청은 설정에 따라 2로 옮겨질 수 있다(L/k11_extension/source/svc/CreateThread.c:29–35). 시작 직후 svcGetProcessorID로 기록한다. |
| 소스 | HB278–282, PM330–345,372–390, T/apt.c:1348–1367. 초기 0, PM 상한 89%. 코어 1을 명시하는 스레드를 만들기 전에 APT_SetAppCpuTimeLimit을 부르고 Get으로 확인해야 한다. 0·2·-2에는 필요 없다. **우리는 부르지 않는다**(아래). U/init.cpp:153,242, U/qr/qrcode.cpp:369는 30을 쓴다. |
| 소스·남의 실기 | **코어 1은 쓰지 않는다.** 2026-12-26까지 구형의 Worker는 코어 1에서 25%로 돌았다. 지금은 코어 0에서 모두의 뒤에 선다: 남는 시간이 25%보다 많고(§13 ‘뒷일의 자리’), 이 줄과 다음 두 줄의 위험이 없어진다. 다시 쓴다면 구형에서만, 25%까지. Rosalina 메뉴는 B로 닫을 때 쉬지 않고 기다린다(L/sysmodules/rosalina/source/menu.c:600). 앱의 몫이 50% 이상이면 그동안 hid의 스레드가 차례를 거의 못 받아 구형이 굳는다(50%를 쓰는 ZallaxDev/emerald-3ds issue 333도 Luma 13.5에서 닫을 때마다). 25에서는 굳지 않았다(Luma PR 2305, 아직 안 합쳐짐, ethancawse/undertale-3ds의 z_rosalow.c). 30은 아무도 재지 않았다. New에서는 부탁하면 안 된다. 코어 2의 스레드와 코어 1의 몫이 함께 있으면 메뉴를 열 때 굳었고, 하나만 있으면 괜찮았다(gl91306/ctr64 issue 7). 주 스레드보다 앞선 순위의 스레드가 New의 코어 1에 있으면 메뉴를 닫을 때 굳었다(zando95/CTR-3D n3ds_audio_thread.c). |
| 남의 실기 | **HOME 메뉴는 코어 1에서 돈다.** 구형에서 앱이 80%를 쥔 채 물러나면 HOME까지 30초가 걸렸다(maurizi/ff9-3ds async.c, a23dd10e). HOME에 있는 동안 몫을 5%로 줄인 그 앱은 닫힐 때 코어 1의 스레드가 제때 끝나지 못했고, 살아 있는 스레드의 스택을 풀거나 그대로 프로세스를 끝내다 시스템이 섰다(6e8c7445, platform.c). → 몫을 부탁하지 않고, 끝나지 않은 스레드의 메모리는 풀지 않는다(`Crew::dismiss`, `sys_abandon`). |
| 남의 실기 | 코어 1의 몫이 크면 같은 코어에 사는 서비스의 답이 늦다. gsp는 80%에서 약 1.5 ms, 30%에서 약 0.2 ms(SalvieMundi/sms-3ds issue 219, 263), DSP_FlushDataCache는 10%에서 0.1, 50%에서 1.2까지, 80%에서 1~5 ms(libctru issue 556). svcFlushProcessDataCache는 서비스를 거치지 않는다. |
| 추정 | HB280의 mode1 주석과 달리 BIT(7) 설정은 PM7,372에서 mode0(multi)으로 전달된다. H/thread.h:43은 한 개만 설명한다. PM188–215 자체도 시간 추정임을 명시한다. → 코어 1을 쓴다면 스레드 하나만 두고 시스템 선점·지연을 허용한다. 25%가 보장된 연속 시간이나 25 ms 주기라는 가정은 금물. |
| 소스 | H/svc.h:861–870, T/thread.c:77–81. 살아 있는 다른 스레드 핸들도 svcSetThreadPriority 인자로 쓸 수 있다. ~0 핸들·실패를 검사하고 종료·해제와 직렬화한다. 자기 변경은 CUR_THREAD_HANDLE. P154–155처럼 결과를 버리지 않는다. |
| 소스 | T/thread.c:12–68, T/system/syscalls.c:237–247. 스택은 최소 8 정렬, 일반 힙에 관리 구조·스택·링커 TLS(__tls_end−__tls_start)와 패딩 할당. TLS 기준 포인터는 스택 꼭대기−8. IPC용 커널 TLS와 구분(H/ipc.h:84). Azahar 254ac18 src/core/memory.h:245는 0x200 B로 모델링한다(실기 미확인). T/path_buf.c:3–4의 경로 버퍼도 링크되면 스레드별 비용이다. → 실제 ELF 크기와 여유를 본다. Cook은 최소 64 KiB, NDSP 콜백은 4 KiB 스택을 공유한다(N9). |
| 소스 | T/thread.c:12–17 → T/system/syscalls.c:249–254. 커널 초기값에 의존하지 않는다. threadCreate 진입 시 FPSCR=0x03000000(DN·FZ, 최근접, LEN·STRIDE 0). 직접 svcCreateThread를 쓰면 이 초기화를 건너뛴다. |
| 추정·미확인 | H/svc.h:474–479, L/k11_extension/include/kernel.h:807–824의 스레드 문맥에는 d0–d15와 FPSCR·FPEXC가 있고 T/svc.s:84–100,262–266 래퍼는 이를 건드리지 않는다. L/k11_extension/source/fatalExceptionHandlers.s:169–197은 비활성 VFP 명령에서 initFPU 후 재시도한다. 저장 정황은 있지만 Luma는 원 커널의 모든 전환·SVC 내부를 제공하지 않는다. LEN·STRIDE가 스레드를 바꿔도 남는다는 것은 Luma3DS의 화면 필터가 실기에서 LEN 8로 써서 안다(§9 표). → 벡터 구간에 호출·SVC 금지, 모든 출구에서 스칼라 복원.  |

## 2. 기다리기와 종료

- **소스** T/synchronization.c:37–116,225–259,287–355. LightLock 경합은 주소 중재자로 잠든다. 소유자 우선순위를 올리는 코드가 없다. 중간 우선순위가 계속 돌면 낮은 소유자가 못 풀 수 있다. Voice에서 타 스레드의 잠금을 기다리지 않는다.
- **소스** 같은 파일 287–355. LightEvent ONESHOT은 한 번 소비하고 여러 신호가 합쳐진다. STICKY 신호·해제에는 내부 잠금도 있다. WaitTimeout의 0은 깨어남, 1은 시간 초과다. 반복 대기에 같은 timeout을 다시 쓴다. → 신호는 힌트로만 쓰고 큐·세대·절대 기한을 다시 본다.
- **소스·미확인** T/svc.s:84–87,262–266, H/svc.h:855–859, PM147–159. svcWaitSynchronization은 핸들 대기다. 낮은 생산자가 신호를 못 내면 여기서도 늦어진다. svcSleepThread(0)은 낮은 순위에 CPU를 준다는 계약이 없다. Azahar 254ac18 src/core/hle/kernel/svc.cpp:1643–1656도 다른 실행 후보가 없으면 즉시 반환한다(참고). 실제 이벤트나 양의 시간으로 쉰다. 깨어나는 비용은 미측정. 신호 직전과 대기 반환 직후 tick 차이는 스케줄 지연을 포함한다.
- **소스·미확인** T/thread.c:25–48,89–100. threadFree 때 스택도 사라진다. 시작 순서는 코어마다 다를 수 있다. → 검사판의 trouble.log에서 시작 순위별 남은 최소 바이트를 보고, 영화(96 KiB)와 카메라(24 KiB)도 해제 전에 읽고 주소를 지운다. 시작 전은 -1이다. 실제 최저치는 실기에서 확인한다.
- **소스** T/system/ctru_exit.c:15–36. 일반 종료는 프로세스가 끝나기 전에 선형 힙과 스택이 있는 일반 힙을 해제한다. → 페이지가 제한 시간 뒤에 합류를 포기한 경우도 기억한다. 상주 스레드가 모두 끝났어도 이 경우에는 sys_abandon으로 끝낸다.
- **소스** T/thread.c:41–80, T/svc.s:68–77. 새 스레드의 핸들은 svc 0x08이 돌아온 뒤에야 메모리에 적힌다. 먼저 시작한 자식이 직접 읽으면 아직 값이 없을 수 있다. → sys_thread에서 부모가 보관한 뒤에만 일회용 LightEvent를 열고 begin이 진행한다.
- **소스** T/thread.c:77–100,123–135. finished=true 뒤에 rc 기록과 svcExitThread가 온다. threadJoin이 일찍 성공할 수 있다. P145–152와 W104–110의 2 ms는 증명이 아니다. → 작업 시작 게이트를 열기 전에 비분리 스레드의 유효 핸들을 보관하고 그 핸들에 svcWaitSynchronization 반환값이 정확히 0일 때만 threadFree(H/svc.h:848–851,1031–1036). timeout 0x09401BFE도 R_SUCCEEDED라서 부호만 보면 안 된다(H/result.h:9–11, T/synchronization.c:330–335). 시간 초과 시 메모리를 격리한다.

## 3. 출력과 정지

### OpenDSP

- **소스** build.sh:15–19, W1–113. 링크 순서상 N에 패치를 적용한 오브젝트를 먼저 쓴다. 첫 IRQ 2초 제한, 변수 표 길이·포인터 검사, 복원 실패 시 취소, 생성 전 run 설정과 비분리 스레드로 변경. **전체 종료가 유한하지는 않다.** N304–331,382–417,591–592에는 100회 종료 확인, 잠든 동안 무기한 이벤트 대기, 100 ms 단위 IRQ 재시도와 무기한 join이 있다. 잠든 상태에서 닫으려 하지 않는다.
- **소스** N437–464,587–594, T/thread.c:77–100,123–135. NDSP도 threadJoin 뒤 2 ms가 지났다고 스택을 벗어났다는 보장은 없다. → ndspThreadRun을 내리기 전에 핸들을 보관한다. 0.1초마다 중단을 확인하는 스레드를 핸들로 기다리고 정확히 0일 때만 threadFree한다.
- **소스** N43–57,419–462,677–681. IRQ → NDSP 스레드가 핸들 대기에서 복귀 → 상태 수신 → 사용자 콜백 → 채널 갱신 → DSP에 신호 → frameCount 증가. 콜백은 IRQ 문맥이 아니다. 취소 뒤에도 더미 대기 후 호출될 수 있다. 콜백과 인수는 별도 대입이다. → 수명 고정된 신호만 보내고 인수 교체나 해제는 스레드 종료와 동기화한다.
- **소스** H/ndsp/ndsp.h:9,50–53, H/os.h:9, Q138–143,366–379, D/firmware/voice.h:17, kernels.s:73–77,109–121. 16,756,991 / 512 = 32,728.498046875 Hz. P223–228처럼 STEREO_PCM16, INTERP_NONE, NDSP_SAMPLE_RATE, 좌우 mix 1. nsamples는 좌우 쌍 수, 바이트는 4배(D/firmware/voice.c:203–230, D/library/source/audio/output.c:106–118). 매번 DSP_FlushDataCache 성공 후 제출(P231–237). 음량·믹싱을 거치므로 비트 동일성은 별도다.
- **소스** Q197–222,400–467,494–535. FREE/DONE → QUEUED → PLAYING → DONE. 앞 1개와 대기 4개까지 DSP에 전달한다. 첫 PLAYING은 전송 준비 시점이다. 짧으면 상태 관측을 건너뛴다. → 한 생산자만 재사용하고 제출 뒤 데이터와 구조체를 유지한다.
- **추정** D/firmware/hw.h:19, N427–462. 160쌍마다 약 4.889 ms, 초당 약 205번의 내부 처리. 음악 전용이면 1,920쌍 × 3(각 58.7 ms, 총 176 ms, 23,040 B)부터 시험한다. DONE·명령 때만 Voice를 깨우면 보충은 약 17회/초다. P200처럼 매 콜백에 신호를 보내면 절약되지 않는다. S128–129의 4×512는 총 62.6 ms다. 큰 큐는 소프트웨어 음량·페이드 반영도 늦춘다.
- **소스** Q178–195,462–466,494–535, N273,458–462,615–625. Clear는 CPU 목록을 즉시 DONE으로 바꾸고 syncCount와 정지 플래그를 바꾼다. DSP 확인 전이다. P246–249의 두 프레임은 송신 횟수이며 재초기화 때 0으로 돌아간다. → 공급을 먼저 막고 즉시 master 0·Clear 요청. 확인 전 PCM 재사용 금지. 필요하면 채널의 같은 syncCount 정지 응답을 추적하거나 완전 종료 후 재사용한다.
- **소스·미확인** D/firmware/voice.c:245–251,342–351, output.c:11–34. 끝 이후 무음이며 출력은 이중 버퍼와 FIFO를 지난다. D/firmware/mixer.c:185–194,274–281의 채널 이득 변화에는 16×10샘플 램프가 있다. 0이 아닌 끝에서 클릭 가능. 정상 끝은 0까지 감쇠하고 연속 곡 사이에는 적용하지 않는다. **5 ms 안에 정지 요청**은 입력을 별도 감시해 즉시 깨우는 목표다. 단자 무음 5 ms는 보장할 수 없다. V15–18의 21~22 ms는 진단 코드 종료 관측이다.
- **소스** D/library/source/opendsp.c:19–29,60–92, N341–375, W69–79. 절전 문맥 보관과 복귀 경로가 있지만 실패·취소도 있다. 더 앞선 T/dsp.c:86–107의 DSP_LoadComponent 실패는 여전히 svcBreak다. 복귀 후 실제 DONE 진행을 보고 실패 시 안전하게 다시 연다. 12월 26일 강제 절전 시험에서 음성 스레드가 320ms를 넘긴 무응답을 고장으로 판단해 핸들을 닫고, 재개 시 aptDspWakeup에서 0xD8E007F7로 중단됐다. NDSP 절전 훅 진입부터 재초기화 또는 취소 완료까지 출력 열기·재생·닫기를 보류한다. 음성 스레드는 100ms마다 종료 요청도 확인한다. 복귀 통지가 끝내 오지 않아 종료해야 할 때 이미 잠든 DSP에는 페이드 음원을 더 주지 않는다. NDSP 초기화 도중과 닫기 직전에 강제 절전이 겹치는 경우는 미확인이다. 정상 덮개는 tools/emu/wake.txt, 재생 중 절전 강제는 tools/emu/forced-sleep.txt에서 분리한다. 다이얼은 §7에서 읽고 소프트웨어 배율에 중복 적용하지 않는다. 물리 출력 곡선은 미확인.
- **소스** T/srv.c srvGetServiceHandle, L/sysmodules/sm/source/services.c GetServiceHandle, srv.c. **자리가 다 찬** 서비스는 `srvSetBlockingPolicy(true)`면 바로 거절된다(0xD0401834). **등록되지 않은** 서비스는 이 설정과 상관없이 끝없이 기다린다(0xD0406401은 부른 쪽에 오지 않고 미뤄진다). 이 설정은 스레드마다 따로다. → 먼저 `srvIsServiceRegistered`로 묻고(`sys_offered`), 여는 동안만 설정을 켠다. dsp·csnd·mic·cam·y2r 모두 같다.
- **소스** D/firmware/voice.c dequeue, Q 버퍼 번호. 번호는 1~65535를 돌고 0을 건너뛴다. 160쌍 조각이면 약 5분 20초에 한 바퀴다. 펌웨어는 크기가 아니라 거리로 비교하므로 넘어가도 이어진다.
- **소스** D/firmware 전체. 늦은 프레임을 세는 칸(ndspGetDroppedFrames)은 아무도 쓰지 않아 늘 0이다. → 콜백 사이의 가장 긴 시간을 직접 잰다.
- **관측·추정** 진단판은 4×512쌍(62 ms)을 앞서 실어 두 기기에서 끊기지 않았다. 화면이 켜진 때의 짧은 조각은 6개(29 ms), 마를 때마다 하나씩 12개까지 늘린다. DSP의 프레임마다 깨어 하나를 채우므로 Voice가 20 ms까지, 다 늘린 뒤에는 44 ms까지 늦어도 된다. 꺼진 화면에서는 19.5 ms 조각 7개를 싣고 34 ms까지 늦어도 되는 때에 깬다(둘 다 --dsp에서 Voice를 일부러 붙들어 잰 값). 6개와 20 ms는 실기에서 확인한 적이 없다.
- **소스·시험** D/firmware/voice.c pull·voice_render, T/ndsp/ndsp-channel.c. ARM이 어떤 조각을 PLAYING으로 볼 때 DSP는 그 조각의 끝과 다음 160쌍까지 이미 읽었을 수 있다. 줄에 남은 양으로 마름을 세면 4.9 ms짜리 구멍이 빠진다(시험에서 8개 중 3개). DSP는 줄이 비면 채널을 끄고, NDSP는 그 답을 읽은 뒤에야 다시 켠다. → 콜백에서 `ndspChnIsPlaying`이 꺼지는 순간을 보고, 마지막 조각(`dsp_send`의 end) 뒤가 아니면 마른 것으로 센다(`on_dsp`, `dsp_dry`). 녹음에서 찾은 구멍과 수가 같아야 한다: `emu.py --dsp`와 `sound late N`.
- **소스·시험** 같은 곳, voice_render의 head_valid. DSP는 보간을 위해 두 표본을 앞서 읽는다. 160쌍 조각 하나만으로 시작하면 다음 조각이 바로 뒤따라와도 둘째 박자가 무음이 된다. 구형의 첫 소리(버튼 소리)에서 실제로 그랬다. → 비어 있던 줄의 첫 조각은 480쌍으로 싣는다.
- **소스** D/library/source/opendsp.c, DSP 메모리 표. 절전 때 옮겨 두는 자리는 물리 0x20000000–0x28000000에 있어야 한다. 선형 힙 앞쪽이면 두 기기 모두 그렇다.

### CSND

- **소스** H/services/csnd.h:13,102–115, T/csnd.c:258–310,320–326,411–421,507–510,538–554, P270–321, core/src/lib.rs:15–16. 사용 가능한 두 채널을 골라 좌우 각각 PCM16 반복, 선형 메모리 물리 주소, 바이트 길이, 좌우 독립 볼륨을 한 목록에 넣는다. 타이머 1408이면 67,027,964 / 1408 ≈ 47,605 Hz. NDSP의 큐·보간·콜백·절전 복구를 기대하지 않는다. active는 위치가 아니다.
- **추정** S128–134,183–275, H/os.h:9–25. 8,192쌍 링(172 ms), 3,840쌍 선행, 256쌍씩 쓰면 약 186회/초다. 먼저 전부 초기화·플러시한다. 시작 명령 전후 t0,t1이 실제 시작을 감싼다고 가정하면 위치 하한 lo=(now−t1)/5632, 상한 hi=(now−t0)/5632. 회전 전 64비트 좌표로 hi+여유 ≤ 쓰기 시작, 쓰기 끝+여유 ≤ lo+8192를 모두 검사한다. 여유에 선취·선점·두 채널 갱신·플러시 시간을 포함한다.
- **미확인** 동시 시작 오차·시간 드리프트·선취량·다이얼 곡선·클릭·정지 지연은 실기 항목이다. S233–273은 t0만 믿고 64쌍(1.34 ms) 여유로 뒤처지면 건너뛴다. 오래된 소리가 다시 날 수 있다. → 지연·절전·위치 불명 시 멈추고 다시 채운다. 비상 정지는 양쪽 재생 해제를 즉시 한 목록으로 보내고 별도 갱신으로 둘 다 inactive 확인 후 해제. 5 ms 폴링만으로 5 ms 무음 보장 불가.
- **소스** P280–321의 완료 바이트는 T/csnd.c:271–307의 사설 배치에 의존한다. 명령 추가부터 무기한 mutex 대기(T/csnd.c:258)가 있고 IPC 시간도 별도다. timeout 후 같은 목록을 돌려 쓰거나 stop 실패를 무시하고 닫지 않는다. 명령 작성자는 한 명으로 둔다.
- **시험(app/src/ring.rs)** 링은 멈추지 않고 돈다. 쉬러 가기 전에 마지막 소리까지 지워졌는지 확인하고(아니면 172 ms마다 다시 들린다), 쉬고 난 뒤 지울 때는 방금 쓴 자리를 건드리지 않는다. Azahar 2127.1은 CSND 소리도 만들지만(같은 곡의 크기가 DSP와 같다) 앱이 멎는 동안과 캐시는 흉내 내지 않는다.
- **소스** T/csnd.c:200–249는 닫을 때마다 뮤텍스 하나를 남기고(표 512칸), 열다 실패하면 공유 메모리나 매핑도 남긴다. → `build-app.sh`가 `csnd-handles.patch`를 적용한 드라이버를 먼저 링크한다. 정상과 실패 다섯 곳을 각각 500회 여닫아 핸들과 매핑을 센다(`tools/align/services.sh`, PC 모의 서비스).
- **관측** 진단판은 시작 명령에 걸린 시간이 40 ms를 넘으면 위치를 믿지 않고 닫았다. 그 안에서는 **늦게 시작했다고 보고** 앞을 채운다. 이르게 시작했다고 보면 21 ms 늦은 시작부터 영영 무음이고 로그에도 남지 않는다(app/src/ring.rs의 시험).
- **소스·관측** 시작 명령이 받아들여져도 채널이 돈다는 뜻은 아니다. 진단판은 30 ms마다 active를 물었다. 우리는 33 ms마다 여섯 번까지, 돌기 시작한 뒤에는 2초마다 묻는다.
- **미확인** 캐시 줄(32 B) 중간에서 시작하거나 끝나는 flush를 시스템이 어떻게 다루는지 적힌 곳을 찾지 못했다. → 늘 온전한 줄만 내린다(좌우 각 16표본, DSP_FlushDataCache의 길이는 32의 배수). RetroArch는 조각 그대로 내린다.
- **관측·추정** 진단판은 3,840쌍(80 ms)을 앞서 쓰고 5 ms마다 보았다. 앱은 1,536쌍(32 ms), 마를 때마다 512쌍씩 더. 채널이 도는지 묻는 답은 100 ms까지 걸릴 수 있어 채운 직후에 묻는다. 32 ms는 실기에서 확인한 적이 없다.
- **추정·미해결** Rosalina 메뉴는 앱의 모든 스레드를 세우지만 CSND는 계속 돈다. 메뉴가 열린 동안 링의 마지막 10~16 ms가 172 ms마다 되풀이될 수 있다. DSP 출력은 실은 조각이 떨어지면 조용해질 것이다.

### trouble.log의 소리 줄

- `sound: dry N, reopened N, ndsp says X, csnd X, longest wait for the dsp N ms`: 조각이 마른 횟수, 다시 연 횟수, 두 출력이 마지막으로 남긴 답. `sound: no answer from the console: opening ndsp`처럼 적히면 여닫는 호출이 5초 넘게 돌아오지 않은 것이다.
- 답은 16진수다. 0 정상, ffffffff(-1) 메모리 없음, fffffffe(-2) CSND 채널 둘이 없음, fffffffd(-3) CSND 시작 명령에 답 없음, fffffffc(-4) 시작이 40 ms를 넘김, fffffffb(-5) 열렸지만 소리를 가져가지 않음. 나머지는 시스템의 결과 코드다.

### 덮개를 닫았다 바로 열 때

- **소스** T/apt.c:571–598, T/dsp.c:86–107. 잠을 허락한 뒤에는 SLEEP_ENTER가 언제든 와서 다른 스레드에서 DSP를 내린다. 그때 출력을 여는 중이면 여는 일이 실패하고, 깨어날 때 DSP_LoadComponent도 실패해 svcBreak로 끝난다. → 허락을 거둔 뒤 메인 루프가 신호를 처리할 시간(100 ms)을 두고 출력을 연다(app/src/life.rs).

## 4. HOME·전원·덮개

| 상황 | 소스에서 확인한 순서와 조치 |
|---|---|
| 평상시 | T/apt.c:216–222,258–298,546–558,604–625,851–856. aptMainLoop는 절전 처리 → HOME 처리 → 종료 판단. HOME 금지는 일반 HOME 신호를 거절한다. POWER는 별도 플래그로 HOME 경로에 진입할 수 있다. SHUTDOWN·ORDERTOCLOSE면 종료한다. 화면이 그대로여도 루프를 돈다. |
| HOME | T/apt.c:813–832. 절전 일시 금지 → ONSUSPEND → VRAM 저장·화면 전달 → DSP sleep → GPU 권리 반납 → HOME → 대기. 훅 전에 큐를 비울 시간이 보장되지 않는다. 훅에서 새 작업 차단·출력 정지 요청·조명 복원. GPU를 건드리는 스레드는 하나만 둔다. |
| 돌아옴·닫기 | T/apt.c:647–699,371–391. 속도 설정 재적용 → 보통 GPU 권리·VRAM 복구와 ONRESTORE → DSP wake. CANCEL은 복구를 건너뛰고 DSP 취소·종료 표시. CANCELALL은 분기가 다르다. ONEXIT는 시스템 종료 지시를 받은 aptExit 쪽이다. → 훅만 믿지 말고 루프 반환·권리·출력 진행을 확인한 뒤 재개한다. |
| 실제 절전 | T/apt.c:559–603,835–849. 질의 → 수락 → 이벤트 스레드에서 DSP sleep → 활성 앱 주 루프 ONSLEEP → 완료 회신·대기 → DSP wake → ONWAKEUP. 취소나 빠른 복귀로 훅이 생략될 수 있다. ONSLEEP에서 DSP 프레임을 기다리면 이미 멎었을 수 있다. **화면을 끈 채 자지 않는다.** 덮인 동안 끈 조명은 ONSLEEP에서 먼저 켠다: 두 기기에서 자고 깬 진단판, ftpd(F/platform.cpp handleAPTHook), ankushKun/3dsDL(awake.cpp), haritos90/kgb-3ds(power.rs)가 모두 그렇게 한다. 끈 채 자고 깨는 길은 누구에게서도 본 적이 없다. |
| 덮고 듣기 | T/apt.c:268–280,559–575. 재생 중 미리 aptSetSleepAllowed(false). 비활성 앱은 설정과 무관하게 절전을 수락한다(종료 중 제외). true 복원 시 이미 닫혔으면 즉시 절전을 요청한다. 덮은 상태에서 이어폰 해제·정지 시 먼저 출력을 멈추고 정책을 되돌린다. 덮은 채 유선 리모컨으로 직접 일시 정지한 경우만 60초 안에 리모컨으로 이어 들을 수 있다. 뚜껑을 열거나 이어폰을 빼면 그 유예를 취소한다. |

- **미확인** T/apt.c:813–855는 호출 스레드의 대기만 보인다. HOME에서 코어 0·1·2 작업이 계속되거나 동시에 멎는다는 보장이 없다. 모든 작업에 중지 세대를 전달하고 재개 때 시계·입력·버퍼를 다시 맞춘다. 훅 제한 시간 수치는 소스에 없다. 카드·join·반복 대기를 넣지 않는다.
- **남의 실기** HOME에서 콘솔이 멎거나 HOME 메뉴가 죽은 까닭과 우리 쪽의 답.
  - gsp::Lcd를 쥐고 있었다(chrispelletier-gif/Diddy-Kong-Racing-3DS 9fc1d6e9, vllni/3DSync PR 81). 시스템은 HOME으로 갈 때와 한동안 단추가 없어 화면을 어둡게 할 때 스스로 연다. → 한 번 부를 때만 연다(§5).
  - DSP를 재우는 ndspFinalize가 코어 1에서 굶는 소리 스레드를 끝없이 기다렸다(같은 저장소 23a0fbd6). → 출력은 ONSUSPEND에서 먼저 닫고, 소리는 코어 1에 두지 않는다.
  - 훅은 나중에 건 것부터 불린다. citro3d의 훅보다 먼저 불린 훅에서 다시 그리면 HOME 메뉴의 프로그램으로 그린다(7d29f4f2). → 훅에서는 그리지 않고 aptMainLoop가 돌아온 뒤에 그린다.
  - HOME에서 닫으면 화면을 그릴 권리도 DSP도 돌아오지 않은 채 끝내야 한다. 칩이나 소리 스레드를 끝없이 기다린 프로그램은 HOME 메뉴를 죽였다(gibletto/mvc2-naomi-dc PR 60, RossMeikleham/DXX-3DS PR 3). HOME 메뉴가 몇 초를 참는지는 **미확인**이다. → 모든 기다림에 끝이 있다(§14). 흉내에서는 노래 도중 닫은 뒤 구형 0.31초, New 0.38초 만에 끝났다(`tools/emu/away.txt`의 closed_after, 카드가 늦으면 더 길다).
- **남의 실기, 우리 탓이 아닌 것** New에서 Luma의 “Redirect app. threads”가 켜져 있고 앞서 켠 게임이 코어 1의 몫을 남기면, 다음 .3dsx를 켤 때 pm이 0xC8A01414로 멎는다(Luma issue 2312, 13.5에 있음). 덤프에 이 번호가 있으면 설정을 끄거나 콘솔을 다시 켠다. 우리는 몫을 남기지 않는다.
- **관측·미확인** V13–18,30–31. 절전을 막고 덮은 채 양쪽 기기에서 재생·소등·이어폰 감지는 됐다. 자동 소등 여부, GPU 지속과 VBlank 보장은 미확인이다. H/services/gspgpu.h:173–180, T/gspgpu.c:291–300은 무기한 대기다. → 0.1초에서 끝낸다(§14). 닫히면 그리기와 VBlank 대기를 건너뛰고 짧은 유한 대기로 APT·덮개·이어폰을 계속 확인한다.
- **소스** P21–38,66,90–103은 훅과 GPU 권리 확인을 쓴 점이 맞다. 그러나 조명 재시도 최대 약 1초에 probe/src/sys.rs:145–155의 최대 1초 hush, probe/src/journal.rs:72–75,127–129의 카드 쓰기가 더해진다. 이 순서를 옮기지 않는다. 복귀 확인음은 New에서 판정 실패 원인이 남았다(V18,31).

## 5. 화면·조명

- **소스·관측** H/services/gsplcd.h:9–21,29–45, H/services/gspgpu.h:7–8, T/srv.c:22–25,57–60,148, F/platform.cpp:149–178, V81. GSPLCD_PowerOnBacklight / PowerOffBacklight 인자는 TOP=1, BOTTOM=2, BOTH=3 비트 마스크다. GFX_TOP=0을 넣지 않는다. 한 스레드가 srvSetBlockingPolicy(true)로 서비스 취득만 비차단으로 바꾸고 gspLcdInit 직후 정책 복구, 명령 뒤 즉시 gspLcdExit. 오래 쥔 진단판은 HOME에서 멎었다.
- **실기 관측** 초기 시험판은 구형·New에서 모두 시작했다. New에서 자동 소등 뒤 터치음과 HOME 소리는 들리는데 두 화면이 검었고 덮개를 닫고 열자 돌아왔다. New의 `trouble.log`에 10:04:21과 10:11:47 두 차례 절전 전 점등 확인 실패가 있다. 이 버전이 기록한 것은 서비스 호출의 실패다. 당시 패널 상태나 특정 명령의 고장까지 확정할 수 없다.
- **새 동작** [libctru 2.7.0](https://github.com/devkitPro/libctru/blob/v2.7.0/libctru/source/services/gsplcd.c#L32-L78)의 화면별 명령(0x11·0x12)으로 백라이트만 제어한다. 둘을 끌 때에도 마스크 3을 쓴다. 기존의 전체 끄기(0x10)를 쓰지 않는다. 한쪽만 있는 것으로 확인된 구형 2DS는 하단 비트만 본다. New 2DS XL과 나머지는 처음부터 등이 하나만 켜져 있어도 양쪽을 확인한다. 패널이 꺼졌거나 양쪽을 켜 달라는 요청을 세 번 접수한 뒤에도 그대로일 때만 전체 켜기(0x0F)를 쓴다.
- **상태 확인** [서비스 표](https://www.3dbrew.org/wiki/GSP_Services)와 [GetPowerState 설명](https://www.3dbrew.org/wiki/GSPLCD%3AGetPowerState)의 요청 머리말이 다르다. 인자가 없는 0x000E0000을 먼저 쓰고 오류와 함께 상태가 빠졌을 때만 다음부터 0x000E0040에 0을 보낸다. 응답 머리말 0x000E0080과 결과·상태 두 단어를 검사한다. 처리 중(비트 3), 실패(비트 7), 음수 결과는 점등 확인에서 제외한다. 켤 때는 패널(비트 2)과 필요한 등(비트 0·1)이 모두 켜져야 한다. 상태를 받지 못하면 켜기를 한 번 더 요청하고 미확인으로 남긴다. `measured.log`의 `lights:`는 확인된 변경과 지연, `LCD:`는 요청·응답 머리말, 결과, 응답 누락과 미확인, 오류, 전체 켜기 횟수다. 숫자는 서비스 보고이며 실제 빛은 기기에서 확인한다.
- **복귀** 평소에는 화면과 소리를 계속 처리하며 다시 확인한다. HOME·종료 전 조명 확인은 500 ms 또는 대기 100번까지다. 개별 시스템 호출의 응답 시간은 앱이 제어하지 못한다(§14). 절전 직전에는 두 등을 켜도록 한 번 요청하고 기다리지 않는다. HOME과 절전에서 돌아오면 이전 응답을 버린다. 종료 때는 마지막 보고와 카드 쓰기보다 먼저 켠다. `tools/emu/wake.txt`는 검사용 빌드에만 있는 모의 LCD에 켜기 누락을 주입한다. 실제 HOME 메뉴, 시스템의 절전, 실물 백라이트의 시험과 구분한다.
- **소스·미확인** T/gsplcd.c:111–152, L/sysmodules/rosalina/source/menus/sysconfig.c:890–915. GetBrightness, SetBrightness, SetBrightnessRaw는 다른 명령이다. Rosalina는 Raw를 쓴다. 모델별 범위·HOME 자동 복원·구형 2DS의 독립 광원 동작은 미확인. → 플레이어는 조명만 바꾸고 시스템 밝기는 유지한다. HOME·종료 전에 직접 켜고 복귀 시 P98–102의 캐시를 무효화한다.
- **소스** T/gfx.c:25–43,86–111,192–222, H/gfx.h:91–101, H/services/cfgu.h:40–47,76–84. wide와 3D는 같은 모드 변수다. 상단은 400×240 한 장, 400×240 두 장 또는 800×240 한 장. CFGU_GetSystemModel 3(2DS)은 둘 다 금지, 5(New 2DS XL)는 wide만 가능. 모델 불명은 평면으로 시작한다.
- **소스** C/renderqueue.c:75–100,372–391, T/gfx.c:245–248, G84–108. 프레임 밖, GPU 권리가 있을 때 기존 좌우 출력에 SetOutput(NULL)을 호출한다. 연결이 있어야 큐를 기다린다. 마지막 교체가 남았는지 gspIsPresentPending으로 확인한 뒤(T/gspgpu.c:251–280) 모드 설정 → 맞는 타깃 연결 → 새 화면 제출. FrameSync 단독은 GPU 완료 확인이 아니다.
- **소스** H/os.h:309–316, H/services/qtm.h:5–22,52–55,75–86, devkitPro examples/3ds/graphics/gpu/stereoscopic_2d/source/main.cpp:57–85. 슬라이더 0~1을 시차에 반영한다. 0이면 왼쪽만 제출 가능. New의 얼굴 추적과 시차 장벽은 시스템 QTM이 담당한다. 두 눈을 그리기 위해 앱이 카메라나 QTM을 열 필요는 없다. 사용자 설정·기종에 따라 추적은 꺼질 수 있다.

### 사진과 쪽의 가로 800점

- 12월 24일 두 기기의 진단 결과 37행은 800점 60 Hz에서 120장 중 누락 0, CPU 1.0~1.1 ms, GPU 6.5~6.7 ms였다. 플레이어의 전환 시험은 아니다. 기본은 400점이고 구형 2DS와 식별 실패, 복구 단계, 카메라 명령, 입체 사진은 800점을 쓰지 않는다.
- 위 화면의 색과 깊이에 각각 240×800×4 B를 한 번 잡고 뒷절반(+384,000 B)을 오른눈이 빌린다. 한꺼번에 못 잡으면 400점 두 장만 잡는다. 아래 화면까지 VRAM 2,150,400 B, libctru의 BGR8 표시 버퍼 1,612,800 B는 전과 같다. 소유 목록에 빌린 쪽을 추가하지 않는다. C/renderqueue.c:92–100,163–241,278–306,372–391 참조.
- `gfx_begin`은 FrameBegin에서 지난 큐를 비우고, GPU 권리·시간 초과·화면 교체 대기를 확인한다. 새 명령을 내기 전에 위의 양쪽 출력을 끊고 VBlank를 거쳐 gfxSet3D 또는 gfxSetWide 하나로 정한 뒤 맞는 높이로 다시 잇는다. 완성한 화면만 FrameEnd가 옮기고 큐 완료 콜백이 그 모드로 교체한다. HOME·절전 통지에서 기다리거나 교체하지 않는다. 큐가 끝나 권리가 있으면 libctru를 평면으로 돌리고, 남은 큐가 있으면 그 콜백이 끝난 뒤 복귀 첫 그림에서 맞춘다. 이미 요청한 교체의 형식은 건드리지 않는다.
- 투영은 400단위, 뷰포트·자르기·지우기·전송은 800점이다. A8 점글씨는 최근접으로 찍는다. `tools/chip/tests/queue.rs`에서 실제 라이브러리와 앱을 연결해 입체 → 800 → 평면을 60회 반복하고, 교체 지연·권리 회수·복귀·복구 모드를 검사한다. 두 눈과 달리 위의 명령은 한 벌이다. §8의 혼합 단가로 위를 가득 칠한 한 겹은 0.47 → 0.94 ms 추정이며 지우기·전송과 전환의 수직 귀선 대기는 별도다.

## 6. SD와 파일

목록 이름 변경의 마지막 정리 직전에 새 파일이 없어지거나 길이가 달라졌으면 옛 이름을 지우지 않는다. 옛 이름의 길이도 시작 때와 같아야 한다(`library/src/lists.rs`의 `Stage::Old`, `a_rename_rechecks_both_files_before_removing_the_old_name`). 같은 길이의 외부 교체나 확인과 삭제 사이의 카드 교환을 식별하는 장치는 아니다.

T/fs.c:186–204,231–254 및 H/ipc.h:78–89의 정적 버퍼 크기는 18비트다. `app/src/card.rs`의 `Wide`가 끝의 0까지 262143바이트를 넘는 UTF-16 경로를 거절한다(`a_utf16_descriptor_cannot_wrap_at_the_final_zero`). 파일 시스템이 실제로 받는 더 짧은 한계는 실기 미확인이다.

목록 만들기·개명 직후 휴지통에 넣으면 아직 확인하지 않은 이름을 남의 파일에 쓸 수 있었다. `shell/src/changes.rs`의 `add`가 대기 중인 변경의 원래 경로를 쓰며, 실패 뒤에는 다시 읽기 전까지 그 키를 쓰지 않는다. 재시도에도 실제 이름을 보존한다(`discarding_an_unwritten_list_leaves_a_neighbour_with_its_name`).

종료 시에도 앞 걸음에서 실패한 변경을 먼저 취소한다. `shell/src/changes.rs`의 `finish_changes`가 `change`를 거치지 않아 취소 대상까지 다시 시도했다(`closing_between_failure_and_cleanup_does_not_retry_the_edit`).

표지·표시의 마지막 쓰기도 한 걸음이다. `library/src/{covers,marks}.rs`의 `step`은 쓴 뒤에도 완료를 돌려주므로 `shell/src/{covers,books}.rs`에서 쓰기 전에 할 일이 있는지 본다. 같은 걸음에서 이름 변경까지 하던 경우를 `ten_thousand_changes`로 확인했다.

이전 목록을 먼저 지우면 두 이름 변경 사이에 남이 차지한 이름을 재시도 때 또 지운다. `base/src/moves.rs`의 `swap`은 `moves.old`에 원본을 옮겨 두고, 새 파일의 이동이 끝난 뒤에만 원본을 치운다. 새 파일과 원본과 목적지가 모두 있으면 셋을 그대로 둔다. 일지는 교체 전후에 읽어 확인하며 다른 작업의 일지는 취소하지 않는다(`a_late_collision_or_another_writer_cannot_erase_a_stranded_swap`, `a_cut_at_any_moment_is_put_right`).

목록을 고칠 때 남의 폴더에 `.new`를 만들면 거기 있던 파일이 잘린다(`app/src/card.rs` 241–246행). 목록을 읽으면서 그 이름을 정리하면 쓰던 조각까지 완성된 것으로 보인다. `library/src/lists.rs`의 `Writing`만 전용 자리 `lists/pending`을 쓰고, 빈 이름으로 옮길 때는 교체하지 않는다. 시험은 `scans_and_writes_leave_neighbours_alone`, `a_power_cut_leaves_the_old_or_the_new_list`다.

| 확신 | 근거와 판단 |
|---|---|
| 소스·관측 | T/fs.c:163–185,1654–1691. FSUSER_OpenFile은 별도 핸들을 돌려준다. FSFILE_Read/Write는 핸들에 u64 위치, u32 길이, 포인터를 보낸다. 결과와 실제 길이를 모두 확인한다. 0바이트 진행은 종료·오류로 처리한다. P161–165, probe/src/steps.rs:167–216, V21–22의 32 KiB 약 5 MB/s는 비버퍼 stdio 경로다. 직접 IPC 최적값은 미측정. → 32바이트 정렬 32 KiB부터, 가능하면 512 B 배수, 끝은 정확한 길이로 읽는다. |
| 소스 | T/fs.c:14–74,163–185,381–399,1654–1691. fsInit 재호출은 참조 수만 늘린다. 기본 fs:USER는 공유, fsUseSession은 TLS 재지정이며 예외 아카이브는 기본 세션을 쓴다. 별도 세션을 쓴다면 초기화하고 그 세션에서 아카이브를 열고 닫은 뒤 fsEndUseSession. → 기본 세션에서 여러 파일을 열고 핸들마다 소유자를 한 명 둔다. 노래·다음 곡·표지 수를 제한한다. |
| 미확인 | T/fs.c:1665,1685는 각 파일로 동기 IPC를 보낸다. 같은 FSUSER 또는 다른 세션에서 서버의 스레드 수·잠금·SD 처리 병렬성은 이 코드로 알 수 없다. 양쪽 모두 긴 쓰기가 읽기를 막는다고 예산을 잡는다. V21–25 최대 4.819초도 상한은 아니다. → ARCHITECTURE.md:83대로 정지 중 또는 safe_ms > 8000에서 16 KiB씩. 조각 사이 재확인, 열기·확장·닫기·flush도 같은 취급. |
| 소스 | T/fs.c:1835–1851, H/services/fs.h:27–30,160–170, T/archive_dev.c:1101–1144. FSDIR_Read는 개수와 배열을 받는다. 한 항목 0x228 B, UTF-16 이름 0x106칸, attributes와 u64 fileSize 포함. 디렉터리는 bit 0, 숨김은 bit 8. → 16~32개씩 힙에서 읽고 반환 개수만 소비, 0에서 종료. 이름 끝과 서로게이트 확인. 파일별 stat 생략. |
| 소스·미확인 | T/archive_dev.c:224–253, T/romfs_dev.c:261–271, devkitARM/arm-none-eabi/include/limits.h:145–146. SD 아카이브 내부는 /로 시작하는 PATH_UTF16, size=(UTF-16 단위 수+1)×2 B. 내장 NUL과 잘못된 변환 거부. newlib 기본 PATH_MAX 4096과 이름 배열 길이는 FS 서비스의 전체 경로 한도가 아니다. 순정 최대 길이는 미확인. → 잘라서 다른 파일을 열지 말고 거절된 항목을 건너뛴다. |
| 소스·미확인 | T/fs.c:439–453,1707–1719. GetFreeBytes와 SetSize 모두 동기 IPC다. 즉시 반환이나 물리적 선할당 보장 없음. → Worker가 공간을 가끔 조회하고 캐시한다. 새 캐시 파일 크기를 알면 여유 있을 때 한 번 설정하고, 검증 전에는 완성으로 보지 않는다. |
| 소스 | H/services/fs.h:20–21, T/archive_dev.c:348–371,415–424,644–646,1287, T/fs.c:1748–1773. SDMC 일반 파일은 save-data commit을 쓰지 않는다. 중간 청크는 매번 FLUSH하지 않고 완성 경계에 FSFILE_Flush 또는 마지막 쓰기에 FS_WRITE_FLUSH. UPDATE_TIME은 별도다. Close 결과도 확인한다. 성공한 FSFILE_Close가 핸들까지 닫는다. |
| 추정 | [FatFs appnote.html 원문 271–290행](https://elm-chan.org/fsw/ff/doc/appnote.html#critical)은 일반 FAT 중단 시 데이터·디렉터리·클러스터 손상 사례다. 3DS FS 자체의 구현 증거는 없다. ARCHITECTURE.md:91의 두 벌도 공통 메타데이터나 카드 고장까지 보증하지 못한다. → 기존 정상 슬롯을 유지하고 반대쪽만 갱신·flush·닫기·CRC 재확인. 이름 바꾸기도 전원 차단 원자성에 기대지 않는다. |
| 소스 | T/romfs_dev.c:45–57,237–293,602. HBL에서는 argv[0] 등으로 SD의 .3dsx를 다시 열고 헤더 fsOffset을 더해 FSFILE_Read한다. 경로가 없으면 실패할 수 있다. → 설치된 앱의 RomFS와 구분한다. 읽기 속도는 미측정이며 SD와 경쟁하므로 자주 쓸 묶음은 미리 읽는다. |
| 소스 | T/fs.c의 FSFILE_Close·FSDIR_Close는 파일 서비스가 실패를 답하면 svcCloseHandle을 부르지 않는다. 카드가 빠진 뒤의 닫기가 그 경우다. → app/csrc/card.c의 let_go가 실패한 핸들도 놓는다. |
| 소스 | T/romfs_dev.c:166–174,182,281–289,329–354는 FSFILE_Close 실패를 무시한다. T/fs.c:1748–1760은 음수일 때 핸들을 남긴다. → 빠진 카드를 다시 꽂아 .3dsx를 다시 열 때도 닫히도록 링크 시 FSFILE_Close를 감싼다. |
| 소스 | T/archive_dev.c:1370–1379와 Luma3DS tio.c:129–134에는 0x082044BE(이름이 이미 있음)와 0x086044D2(자리 없음)처럼 부호 비트가 없는 번호가 있다. R_FAILED와 `rc < 0`은 이것을 성공으로 본다. → app/src/card.rs의 `ok`는 파일 모듈(17)의 이유 100 이상을 모두 실패로 본다. |
| 소스 | T/fs.c:204–210,394–399,1685–1705,1844–1849는 서비스 실패 때도 핸들·크기·개수를 복사한다. → card.c에서도 위 규칙으로 먼저 거른다. 사고 기록도 열기·크기 확인·자르기가 실패하면 쓰지 않는다. |
| 소스·추정 | T/romfs_dev.c:234–293,45–54. .3dsx의 RomFS는 시작할 때 연 파일 핸들 하나로 계속 읽는다. 카드를 뺐다 꽂으면 그 핸들은 다시 살아나지 않는다고 본다. → 읽기가 한 번 실패하면 아무도 읽지 않을 때 떼었다 다시 붙인다(card.c의 rom_lost). 노래도 다섯 번 실패할 때마다 파일을 새로 열어 끊긴 자리에서 잇는다(engine의 reopen). |

## 7. 입력·상태

여기서 R은 대체 HID 구현 rehid 4f1c15e의 source다. 순정 드라이버 수치로 해석하지 않는다.

- **소스·미확인** T/hid.c:172–205, H/services/hid.h:76–79, R/Pad.cpp:27,76. hidScanInput은 최신 공유 표본을 읽고 지난 호출과 비교한다. 자체 고정 주기는 없다. rehid는 4 ms 후 재예약한다. 순정 실효 Hz는 미측정이다. → UI 한 곳에서 초당 60회까지 스캔하고 렌더 생략과 분리한다. 다른 스레드에서 재스캔하면 Down/Up을 소비한다.
- **추정** H/services/hid.h:49–55, R/CirclePad.cpp:5–26,82–119, [SDL_sysjoystick.c:39–55,169–184](https://github.com/libsdl-org/SDL/blob/main/src/joystick/n3ds/SDL_sysjoystick.c#L39). 두 축은 부호가 있고 위가 +Y다. rehid 방향키 변환은 반경 40~145, SDL 축은 ±160에서 잘라 쓴다. 구형 실물의 중립·끝값은 미확인. → 초기 진입 40·해제 30의 히스테리시스와 포화를 시험한다.
- **소스·미확인** T/hid.c:179–205,259–263, P78. KEY_TOUCH가 있을 때만 좌표가 유효하다. Down 한 번으로 드래그를 처리할 수 없다. → Held 중 마지막 유효점 저장, Up에서는 그 점으로 확정. 펜을 떼는 순간의 흔들림은 실측 전이다.
- **소스** T/hid.c:35–39,65–69,177,202, T/irrst.c:26–49,110–135. 기본 hidInit은 New 판정 후 ir:rst를 연다. hidScanInput이 ZL/ZR·C스틱 키를 합치고 irrstCstickRead로 축을 읽는다. 중복 초기화하지 않는다. 구형과 초기화 실패를 위한 기본 키 동작을 둔다.
- **소스·추정** H/services/hid.h:145–154,195–211, T/hid.c:342–353, R/Accelerometer.cpp:61–97, R/Gyroscope.cpp:47, R/ipc.cpp:155–159. 필요한 장면에서만 EnableAccelerometer/Gyroscope 후 읽고 떠날 때 Disable. 가속도는 정지 중 중력 벡터 길이로 정규화한다. 자이로는 반환 계수(대체 구현 14.375)를 확인하고 raw/계수 °/s를 시험한다. 0·비유한 값은 거부한다. 순정 축별 배율·잡음·소비 전력은 미확인이다.
- **소스·관측** H/services/hid.h:213–217, T/hid.c:355–366, H/os.h:318–325, T/dsp.c:118–126, P79–82, V85. 다이얼 0~63은 IPC로 가끔 읽는다. 이어폰은 진단판과 같이 osIsHeadsetConnected 공유 값을 쓴다. DSP_GetHeadphoneStatus는 dsp 서비스 IPC다. OpenDSP와의 값 일치는 미확인이다. → 꽂힘은 1초 연속 확인, 빠짐은 즉시 처리한다. 출력 큐 보충 주기와 분리한다.
- **소스·미확인** H/services/ptmu.h:19–60, P80,140–141. ShellState 0 닫힘·1 열림, BatteryLevel 0~5, ChargeState 0/1, AdapterState는 전원 연결이다. 실패를 0으로 표시하지 않는다. PedometerState와 TotalStepCount가 있다. 덮고 절전을 막은 상태에서 실제 집계되는지는 전후 차이로만 본다.
- **소스** H/os.h:256–260, T/os.c:50–89, P112. osGetTime은 1900-01-01부터 ms, PTM 시각과 tick 보정이다. 시간대 정보는 없다. → 본체 표시 시계로 취급하고 UTC·한국 시간 오프셋을 덧붙이지 않는다. 재생 시간과 기한은 svcGetSystemTick 기준으로 둔다.

## 8. 그림 칩

- **소스·실기 미확인** `app/src/crash.rs`의 `Stops`는 같은 빌드의 0~2단계만 받고, 멎은 횟수가 0이면 0단계만 받는다. 쓴 뒤 다시 읽어서 다르면 `cannot write down how to draw the next time`을 남긴다. 파일이 없거나 깨졌거나 읽히지 않으면 기본 그림으로 시작한다. 카드가 응답하지 않으면 기록도 이어질 화면 안내도 보장할 수 없다.
- **관측(실기)·소스** 진짜 칩은 정점 프로그램이 선언한 **모든 출력의 모든 성분**이 쓰여야 정점 하나를 내보낸다. 하나라도 빠지면 그 자리에서 영원히 기다리고 명령 목록 전체가 선다. Azahar는 보지 않는다. 첫 후보(rc2)는 `flat`의 그림 좌표 z·w처럼 일곱 곳이 비어 있어 두 기기 모두 첫 그림에서 섰다. 출처: [CTR-3D의 셰이더 주석](https://github.com/zando95/CTR-3D/blob/HEAD/platform/n3ds/shaders/ctr.v.pica), [3dbrew GPU/Pitfalls](https://www.3dbrew.org/wiki/GPU/Pitfalls)(성분마다 정확히 한 번, `mova` 둘을 잇달아 두면 정지). → `app/shaders/check.py`가 완성된 `.shbin`을 풀어 모든 길에서 성분마다 한 번씩 쓰는지, `mova`가 잇따르지 않는지, 쓴 적 없는 작업 레지스터를 읽지 않는지 보고 아니면 빌드를 멈춘다. 두 기기에서 돈 진단판의 셰이더는 통과하고 rc2의 것은 일곱 줄로 걸린다.
- **소스** C/renderqueue.c:92–100,125–149,163–176, T/gpu/gxqueue.c:15–50,93–119. `--wrap=gxCmdQueueWait`는 0.1 ms씩 만 번만 본다. 거짓 완료를 보내면 남은 명령을 제출하고 교체까지 예약하므로 시간 초과는 실패로 돌려준다. 두 번 넘으면 그리기를 멈추고, 칩이 스스로 돌아오거나(`gfx_back`) HOME에서 돌아오면 다시 시작한다. 종료할 때도 큐가 살아 있으면 제출을 멈추고 메모리를 해제하지 않는다.
- **소스·추정** 정말 멎은 칩은 큐를 영영 비우지 않는다. rc2가 두 기기에서 그랬듯 첫 그림이면 화면은 계속 검다. 그래도 큐에 남은 명령은 앱이 끝까지 놓지 않는 메모리에서 글자를 읽고 그림을 쓸 뿐이다. 그래서 두 번째 초과 뒤에는 큐도 화면 교체도 기다리지 않고 프로세서가 각 화면의 그림 둘에 모두 안내를 칠한다(`gfx_by_hand`). 늦게 돌아온 칩이 그 위에 그리면 재생기가 곧 전체를 다시 그린다. 칩이 멎으면 gsp도 멎는다는 [기록](https://www.3dbrew.org/wiki/GSP_Shared_Memory)이 있으므로 순서를 지킨다. ① `trouble.log`의 `the picture chip has stopped`와 `chip.bin`, ② 안내(캐시는 커널로 비우고 gsp에는 아무것도 묻지 않는다), ③ 마지막에 바쁜 자리(0x1EF00034, 읽기 실패는 FFFFFFFF)를 물어 `the picture chip is busy with …`. 로그에 ①만 있고 ③이 없으면 gsp도 답하지 않은 것이다. `tools/chip/tests/queue.rs`가 완료도 화면 교체도 오지 않는 경우에 네 그림에 글자가 있고 캐시까지 비워졌는지 보고, `tools/emu/chip.txt`가 안내·HOME·복귀를 앱 전체로 돌린다. 실기에서 멎은 칩의 안내와 복구는 아직 보지 못했다.
- **조치** 멎은 칩은 전원을 꺼야 풀린다. 다음 실행이 같은 그림에서 또 멎지 않게, 두 번째 초과 때 안내보다 먼저 `/3ds/Fliptune/plain.txt`에 `빌드 단계 횟수`를 적는다. 같은 빌드가 다시 켜지면 그 단계만큼 덜 그린다. **1**은 입체 물건과 두 번째 눈이 없고(정점 프로그램 하나, 조명과 깊이 없음), **2**는 글자와 단색뿐이다. 처음 보는 것에서 멎으면 바로 한 단계, 300장 넘게 무사히 돌아온 것에서 멎으면 우연으로 보고 두 번째부터 줄인다(`Gfx::plainer`). 칩이 스스로 돌아오면 적은 것을 되돌리고, 빌드가 바뀌면 처음부터 다 그린다. `trouble.log`의 `pictures: plain, 1, after the picture chip has stopped 1 times`이 그런 실행이다. 빌드 이름은 완성된 프로그램의 SHA-256 앞 여덟 자리다. `tools/stamp.py`가 `FT_BUILD`에 적고, `trouble.log`의 모든 줄과 `measured.log`의 머리에 나온다. `tools/chip/tests/lists.rs`가 1에서 조명과 깊이가, 2에서 글자 아닌 그림이 칩에 가지 않는지 본다.
- **관측(다른 프로그램)** 깊이만 지우는 채우기는 실기에서 끝나지 않는다는 [보고](https://github.com/chrispelletier-gif/Diddy-Kong-Racing-3DS/pull/2)가 있다. → 언제나 색과 깊이를 함께 지운다(`C3D_CLEAR_ALL`). 앞선 프로그램이 켜 둔 기하 단계는 목록의 첫 낱말들이 끈다.
- **소스** citro3d/include/c3d/base.h:5, C/base.c:76–94,326–333, T/gpu/gpu.c:17–44,61–72. 기본 명령 버퍼 0x40000 B(256 KiB), 16 B 반올림. GX 큐 32칸은 draw 수와 다르다. 초과 시 svcBreak 또는 검사 없는 복사가 있다. FrameSplit은 남은 공간을 줄인다. → 제출 전 목록·상태 전환 상한을 두고 완료한 목록의 GetCmdBufUsage를 기록한다.
- **소스** C/renderqueue.c:21–42,75–100,151–177. FrameRate는 0 초과 60 이하를 받아 VBlank 카운터 증가를 조절한다. FrameBegin(0)은 이전 큐를 기다린다. SYNCDRAW는 먼저 양쪽 카운터 변화를 기다린다. NONBLOCK은 큐 검사만 비차단으로 한다. → 실패한 프레임에서는 텍스처·정점 갱신과 FrameEnd 모두 생략한다.
- **소스·추정** C/renderqueue.c:44–73,179–186,218–241, C/base.c:36–74. DrawOn으로 쓴 연결 타깃만 전송하고 해당 화면만 교체한다. 한 화면만 변경 가능하다. 양쪽 모두 정적이면 프레임을 생략한다. 권리·모드가 유지되는 동안 기존 버퍼가 남을 것으로 본다. HOME 복귀 후에는 양쪽을 다시 그린다. citro3d 자체 훅은 중단 시 큐를 기다리고 VBlank 콜백을 끈다.
- **소스** C/renderqueue.c:189–216,430–441. FrameEnd(0)은 **선형 힙 전체 범위**에 flush를 요청한다. GX_CMDLIST_FLUSH는 이 동작을 생략하므로 정점·인덱스·텍스처와 앞선 split의 명령도 따로 책임져야 한다. → 우선 0을 쓰고 범위별 flush 전환은 별도 비교한다.
- **소스** C/texture.c:19–39,63–78,112–123,236–240, citro3d/include/c3d/texture.h:100–116,152–155. 각 변은 8~1024의 2의 거듭제곱. 동적 표지는 선형에 타일 순서로 쓰고 TexFlush. 고정 그림은 C3D_TexInitVRAM 후 플러시한 선형 원본으로 TexUpload. 복사는 프레임 안이면 큐에 들어가므로 완료까지 원본을 유지한다. VRAM 부족 시 선형으로 돌아간다. 어느 쪽이 빠른지는 장면마다 실측한다.
- **소스** tex3ds 6d5e868 source/encode.cpp:40–92. 8×8 타일 안의 4×4 블록은 좌상·우상·좌하·우하 순. ETC1은 블록당 8 B를 little-endian으로, ETC1A4는 앞에 알파 8 B를 붙인다. 알파 바이트는 2x+⌊y/2⌋ 위치, 짝수 y가 아래 4비트다. 각각 4·8 bpp다.
- **소스** citro3d/include/c3d/texture.h:63–78, C/texture.c:155–168,190–218. 짧은 변 8까지 단계마다 크기 1/4. 런타임 생성은 선형 RGB8·RGBA8만 구현됐다. 필터 설정은 밉 생성이 아니다. → ETC·VRAM은 미리 만든 각 단계를 올린다.
- **소스·계산** C/maths/mtx_orthotilt.c:3–15, C/base.c:136–156, G142. 좌상 원점의 OrthoTilt(0,W,H,0,…)에서 [x0,x1)×[y0,y1)는 SetScissor(NORMAL,H−y1,W−x1,H−y0,W−x0). 화면에 자른 뒤 빈 사각형은 버린다. 우·하한의 −1은 라이브러리가 한다. DrawOn이 뷰포트를 바꾸므로 매번 다시 적용한다. wide는 실제 800 좌표로 먼저 환산한다.
- **소스** C/uniforms.c:40–62, C/effect.c:42–49,102–105, C/base.c:107, G145–185. 바뀐 연속 유니폼을 묶어 올린다. 양안은 같은 VBO로 좌우 타깃에 각각 그리며 시차 값만 바꾼다. 불투명 먼저, 투명은 순서 유지·깊이 쓰기 끔. early depth는 기본 꺼짐이며 별도 기준값이 필요하다. 무조건 켜지 않는다.
- **관측·추정** ARCHITECTURE.md:58, G147–186. 카세트 한 개·두 눈·추가 반사층 0이면 2×(책상+그림자+본체+유리)+아래 2 = 10 draw. 기존 호출 1.0~1.3 ms 기준 **같은 구성에서만** 약 8~10 draw/ms에 해당한다. GPU 7.3 ms는 전송 포함이다. 양안과 아래 화면 한 겹은 268,800픽셀, 위 전체 반투명층 하나마다 192,000픽셀 추가다. 비치는 겹의 값은 진단 결과에 있다: 구형에서 입체 7.2 ms, 두 겹을 더 얹으면 9.1 ms. 두 눈에 두 겹씩이므로 위 화면 한 겹(96,000점, 그림과 섞기)이 약 0.47 ms, New도 같다(칩의 클록은 같다). 세 테마의 모든 화면(예제 `tour`)은 위에서 많아야 61번 부르고 화면 3.2장 넓이를 칠한다. 두 눈이면 약 3.0 ms, 아래 화면·지우기·옮기기까지 추정 7 ms로 16.7 ms의 절반이 안 된다.
- **소스** C/renderqueue.c:44–73, T/gfx.c:192–228,244–248, T/gspgpu.c:240–280. 버퍼 번호는 완료 즉시, 화면은 다음 VBlank에 바뀐다. `gfx_begin`은 이전 큐가 끝난 뒤 필요한 화면만 `gspIsPresentPending`으로 확인한다. 한 번 기다려도 교체 전이면 업로드와 그리기를 다음 장으로 미룬다. 이 확인은 입체 전환보다도 먼저다.

- **소스** C/renderqueue.c:210–216, T/system/allocateHeaps.c:12–17, T/allocator/linear.cpp:71–86. 카메라·영화의 RGB565 주소가 128바이트 경계에 있고 그림 끝까지 flush할 선형 힙 안에 있는지 검사한다. 할당 크기는 생산자가 보장한다. `tools/chip/tests/lists.rs`에서 화면 조각을 맨 오른쪽 아래까지 쓴 뒤 실제 명령의 주소로 읽어 비교한다.
- **소스** `crates/draw/src/lib.rs`의 Tex, `app/src/gfx.rs`의 frame·is_new_in. 서랍은 124–127, 카메라 두 눈은 252·253, 영화는 254를 쓴다. 카메라를 닫을 때 서랍 2·3번까지 지울 수 있었지만 현재 서랍은 0·1번만 쓴다(`crates/table/src/drawer.rs`). `tools/chip/tests/lists.rs`에서 네 칸을 함께 그린 뒤 카메라와 영화만 닫아 본다.

### 실기만 지키는 규칙

- **소스** T/gpu/shaderProgram.c:40–74,137–148. 셰이더 상수를 둘 메모리가 없어도 개수와 성공을 돌려준다. `gfx.c`가 포인터까지 확인하고 시작을 취소한다. 빛에 NaN이 섞이면 같은 빛을 다시 찾을 수 없으므로 그 모형만 건너뛴다(`app/src/gfx.rs`의 `translate`, `tools/chip/tests/{start,lists}.rs`).

에뮬레이터는 아래를 모두 통과시키고, 실기는 칩이 멈춘 채 돌아오지 않는다. 그러면 다음 `C3D_FrameBegin`이 끝나지 않아 화면이 검게 남는다. `tools/chip`이 PC에서 `gfx.c`, citro3d, libctru를 그대로 돌려 칩에 가는 모든 단어를 이 규칙으로 읽는다(`cargo test -p ft-chip`, 앱 전체는 `tools/chip/tour.sh`, 멎은 기기가 카드에 남긴 목록은 `ft-chip chip.bin`). 두 기기에서 끝까지 그린 진단판의 장면도 같은 문을 지나며, 진단판이 보인 적 없는 레지스터 값은 `tools/chip/src/proven.rs`에 증인이 없으면 오류다. **실기에서 돌아간다고 알려진 것과 다른 값을 쓰려면 증인부터 찾는다.**

| 규칙 | 어긴 결과, 근거 |
|---|---|
| 프로그램이 이름을 댄 출력은 네 성분을 모든 길에서 정확히 한 번씩 쓴다. | 두 기기에서 첫 화면이 멎었다(2026-12-25). isle-portable PR 1035도 같고, NSMBWii-3DS-Recomp 이슈 5는 New 3DS 두 대에서 우리와 같은 모습(첫 `C3D_FrameBegin`에서 멎음, Azahar는 정상)이었다. `app/shaders/check.py`가 빌드에서 막는다. |
| 출력 하나는 명령 하나로 통째로 쓰거나 성분 하나씩 네 번에 쓴다. 명령 하나는 입력을 하나만 읽는다. | xy와 zw로 나누어 쓴 출력이 New 3DS를 세웠다는 보고(sms-3ds, CONTRIBUTING.md). 진단판이 쓴 것은 이 두 방식뿐이다. 입력으로 가는 길은 하나뿐이다(picasso 이슈 6). `app/shaders/check.py`가 막는다. |
| 그리기 명령 바로 뒤의 설정은 못 들을 수 있다. 섞기 낱말은 옛 값을 먼저 한 번 더 쓰고, 그다음 모든 설정과 유니폼을 **두 번** 쓴다. 프로그램 전환은 한 번만 쓰고, 두 프로그램의 상수는 같은 값이다. `ft-chip`이 새 값이 두 번 쓰였는지 그리기마다 센다. | 구형: 앞 그림의 마지막 점이 다음 섞기 값으로 섞인다(undertale-3ds, ctr_renderer.c, setBlendFunc). New: 섞기·깊이·그림·유니폼이 가끔 빠져 검은 네모와 사라진 벽이 보였고, 두 번 쓰자 없어졌다(Diddy-Kong-Racing-3DS, port/3ds/gfx_c3d.c, drain_before_draw, unif_write_twice_now). |
| 프로그램을 바꾸면 꼭짓점 형식을 그 뒤에 다시 쓴다. | 프로그램 설정은 네 번째 단위에 값이 하나라고 알리며 끝난다. 그대로 그리면 구형이 선다(같은 곳, port/README.md, DKR_PROG_SWITCH). |
| 텍스처 단위는 언제나 같은 둘을 켜 둔다. | 껐다가 처음 그린 것이 실기에서 잘못 나왔다(undertale-3ds, drawMultiBatch). 읽을 것이 없는 단위에는 앞 그림이나 작은 흰 그림이 남는다. |
| 번호 목록으로 그린 뒤 `PRIMITIVE_CONFIG`의 끝 표시를 두 번 쓴다. | 한 번이면 목록 없는 다음 그리기에서 가끔 선다(ctr64, pica_state.c). citro3d도 두 번 쓴다. |
| 화면마다 무엇이든 하나는 그린다. | 진단판이 늘 그랬기 때문이다. 빈 목록이 칩을 세운다는 증거는 아니다: citro3d 이슈 35의 멈춤은 Citra에서도 똑같이 났으므로 칩의 규칙이 아니고, CTR-3D는 실기에서 지우기와 옮기기만으로 시작했다. `gfx.c`는 바탕색 삼각형 하나를 그린다. |
| 유니폼과 꼭짓점에 NaN, 무한대, 2^60 이상을 넣지 않는다. | 24비트 실수는 지수가 7비트다. 칩과 gsp가 함께 멎는다(3dbrew GPU/Internal Registers). `gfx.c`의 `sound()`가 그 물체만 뺀다. |
| 꼭짓점의 간격(stride)은 값들의 합과 같고, 값은 자기 크기에 맞춰 놓는다. | 멎는다(3dbrew GPU/Pitfalls, citro3d 이슈 57). |
| 개수 0으로 그리지 않는다. 삼각형이면 3의 배수. | 칩이 끝을 기다린다. |
| 목록의 시작과 길이는 16바이트 단위, 끝은 `FINALIZE`(0x12345678) 한 번 또는 두 번. | T/gpu/gpu.c:61–72의 GPUCMD_Split이 한 번 쓰고 정렬이 필요할 때만 한 번 더 쓴다. 카드에 남긴 목록에는 아직 붙지 않았다. |
| 그리기 전에 START_DRAW_FUNC0를 0으로, 뒤에 1로 하고 꼭짓점 캐시를 비운다. 화면 버퍼는 고른 뒤 무효화, 다 그린 뒤 flush. | C/drawArrays.c, C/drawElements.c, C/base.c:170,321의 순서 그대로다. |
| 네 번째 꼭짓점 단위를 앞선 프로그램이 기하 단계에 두었을 수 있다. 유니폼보다 `shaderProgramConfigure`가 먼저다. | 유니폼이 네 단위 중 셋에만 간다. 기하 프로그램과 번갈아 쓰면 멎는다(citro3d 이슈 53, 56). |
| 두 번째 텍스처 단위에 4비트 형식을 VRAM에서 물리지 않는다. | 얼마 뒤 멎는다(3dbrew GPU/Pitfalls). 플레이어의 그림은 모두 선형 메모리에 있다. |
| 텍스처 레지스터를 바꾸면 TEXUNIT_CONFIG의 비트 16으로 캐시를 비운다. 각 변 8~1024의 2의 거듭제곱, 128바이트 정렬. | 앞 그림이 비친다(C/base.c의 순서). |
| 목록 하나가 필요한 레지스터를 모두 스스로 쓴다. | HOME 메뉴, 앞선 앱, 잠자기 뒤의 상태는 정해져 있지 않다. 두 번째 목록부터 빠진 값은 에뮬레이터에서 늘 맞아 보인다. |
| GX와 citro3d는 메인 스레드만 부른다. | 두 스레드가 부르면 큐가 잠긴다(citro3d 이슈 48). |

지우기(`GX_MemoryFill`)는 부른 자리와 관계없이 목록보다 먼저 실행된다. 화면 셋을 이어 지우는 것은 Craftus Reloaded와 sm64 포트가 하던 일이다. 코드는 한 프레임에 한 번만 보낸다. 앞 화면의 꼭짓점이 아직 지나가는 동안 덮어쓰지 않기 위해서다.

- **소스** T/gpu/gx.c:47–102, C/framebuffer.c:71–100, C/renderqueue.c:197–240. `ft-chip`이 색·깊이 한 쌍의 지우기부터 그리기, 화면마다 옮긴 주소와 각 눈에 내보인 주소까지 대조한다. 선형 힙 전체 flush를 확인하고 진단판의 VRAM 복사는 C/tex3ds.c:134–163, C/texture.c:112–123대로 따로 본다. 실제 캐시와 비동기 완료 시점은 PC에서 알 수 없다.
- **소스** T/gpu/shaderProgram.c:176–182,243–256,314–319,344–374, T/gpu/shbin.c:25–43. libctru는 정점 명령을 최대 512개만 보낸다. `ft-chip`은 앱의 레지스터와 바이트 마스크, 네 단위 설정 순서, 실제로 보낸 코드·피연산자 표·시작점을 검사한다. 카드의 코드가 다르면 그 카드를 만든 버전에서 다시 확인한다.
- **소스** H/os.h의 OS_VRAM_PADDR·OS_FCRAM_PADDR, C/drawArrays.c, C/drawElements.c, `app/csrc/gfx.c`의 sound·draw. 저장한 목록에서도 주소 범위, 2^60 경계, 그리기 신호와 끝 순서를 본다. 실제 할당 크기와 꼭짓점·번호의 내용은 카드에 없어 PC에서 직접 그린 목록에서만 확인한다.

## 9. 메모리와 실행 환경

- **소스** PM30–39,88–97,251–277, T/system/allocateHeaps.c:7–78. 64/124 MiB는 앱 전체 예산이다. R = (commit 한도 − 현재 사용량)을 4 KiB 단위로 내린 값이다. __ctru_heap_size와 __ctru_linear_heap_size의 약한 기본값은 모두 0이다. 둘 다 0이면 다음처럼 정한다.

| 남은 R | 일반 힙 | 선형 힙 |
|---|---|---|
| 48 MiB 이하 | 나머지 | R/2를 4 KiB 단위로 내림 |
| 48 초과~56 MiB | 24 MiB | 나머지 |
| 56 MiB 초과 | 나머지 | 32 MiB |

- **소스·관측** 같은 파일 38–71, H/os.h:41–45, V23. 한쪽만 정하면 다른 쪽이 나머지를 가져간다. 합이 넘거나 매핑 실패 시 main 전에 svcBreak다. 일반 힙 가상 구간은 96 MiB이므로 New에서 선형을 너무 줄이지 않는다. → 선형은 `sys.c`가 22 MiB(New는 일반 힙 90 MiB를 뺀 나머지)로 정하고 나머지를 일반 힙에 준다. 까닭은 ARCHITECTURE 2장. 기본 분할 때는 구형 24,960 / New 86,400 KiB, 선형 각각 31,168 KiB가 최대 단일 할당으로 관측됐다. P114–139는 64 KiB 간격까지 이분 탐색한다.
- **소스** HB229–231,342–364, L/sysmodules/loader/source/3dsx.c:230–267. 로더는 코드·읽기 전용·쓰기 영역과 인자용 추가 한 페이지를 새 프로세스에 넣고 임시 매핑을 해제한다. _prm에는 구형 24/32, New 48/64 MiB를 쓰지만 위 libctru 할당식은 그 값을 사용하지 않는다. HBL 크기를 고정으로 한 번 더 빼지 않는다.
- **소스** T/system/ctru_init.c:16–32, initArgv.c:37–46, stack_adjust.s:3–25,36–40. 초기 스택 4096 B에서 libctru 초기화 후 인자 다음 일반 힙 앞부분을 주 스택으로 쓴다. __stacksize__ 기본 32 KiB, 끝은 8 정렬. P13은 256 KiB로 덮어썼다. → 앱은 128 KiB로 정한다. 0x08000000부터 놓이고 그 아래는 비어 있어서, 넘치면 남의 자료를 덮지 않고 바로 예외가 난다.
- **소스** T/allocator/linear.cpp:14–63,71–86, mem_pool.cpp:33–87,97–137,148–154. linearAlloc 기본 128 B 정렬, 첫 적합 블록을 분할하고 인접 공간을 합친다. linearRealloc은 NULL이다. 남은 합과 연속 공간은 다르다. 전역 풀과 주소 트리에 호출자 간 잠금이 보이지 않는다. → 화면·음성용 고정 블록은 시작할 때 한 소유자가 잡고 실행 중에는 재사용한다.
- **소스** T/allocator/mappable.c:14–59, H/os.h:44–45, T/hid.c:53–67. mappableAlloc은 0x10000000~0x14000000에서 페이지 단위 빈 가상 주소만 찾는다. 실제 매핑은 svcMapMemoryBlock이 한다. mappableFree는 아무 일도 하지 않는다. → 매핑까지 직렬화하고 해제 시 unmap 후 핸들을 닫는다. 추가 PCM 힙으로 세지 않는다.

### 캐시·정렬·계산: 실기만 지키는 규칙

Azahar에는 데이터 캐시도 정렬 예외도 VFP 보조 코드도 없고, 새 메모리는 늘 0으로 차 있다. 아래는 에뮬레이터에서 된다고 해서 믿을 수 없는 줄이다. SF는 L/sysmodules/rosalina/source/menus/screen_filters.c, Y2H는 H/services/y2r.h다.

| 규칙 | 우리 | 근거 |
|---|---|---|
| LDRD·STRD·LDM·STM·VLDR·VSTR·VLDM·VSTM·LDREX·SWP의 주소가 4의 배수가 아니면(LDREXD는 8) 멈춘다. LDR·LDRH는 보통 메모리의 아무 자리나 된다. | 크레이트 시험과 앱에 들어가는 디코더를 `tools/align`이 ARM11 명령으로 돌린다. QEMU는 같은 자리에서 멈춘다. LDREXD·SWP·ARMv6K에 없는 명령은 완성된 elf에 하나도 없다. C에서 바이트 포인터를 더 큰 형의 포인터로 바꾸면 빌드가 멎는다(`-Wcast-align=strict`). 컴파일러가 이웃한 쓰기를 STRD·STM 하나로 합치는 것은 이런 형 변환을 믿을 때뿐이다. | **시험** QEMU 10.2.1 `arm11mpcore`에 명령 열한 가지로 확인. **남의 실기** 구형에서 홀수 주소의 STRD가 DFSR 0x801로 멎었다(reG2-3DS 45a9fde1c). VLDR·LDM·LDRD는 멎고 같은 자리의 LDR은 된다(colbyshores/turok 2d9de14c8, 8ba9de59d). New에서 멎은 자리를 정렬만 검사하게 고친 Azahar가 똑같이 찾았다(jrbarkin/ff7-3ds f62e0c685) |
| 커널은 새 스레드의 FPSCR을 정하지 않는다. FZ·DN이 꺼진 채 비정규 수나 NaN이 오면 VFP11은 있지도 않은 보조 코드를 찾다가 ‘정의되지 않은 명령’으로 멈춘다. | libctru가 주 스레드와 threadCreate의 모든 스레드(APT·GSP·NDSP 콜백 포함)에 0x03000000을 넣고 우리 스레드는 한 번 더 넣는다. svcCreateThread를 바로 부르지 않는다. | **소스** T/system/syscalls.c initThreadVars, SF 154–157 |
| 짧은 벡터(LEN 4·8)는 VFP11 하드웨어가 하고, 스레드가 바뀌어도 FPSCR과 함께 남는다. | `kernels.S`, `qmf.S`. 부르기·SVC 없이 쓰고 나올 때 LEN을 0으로 돌린다. | **실기에서 도는 코드** Luma3DS의 화면 필터가 LEN 8로 쓴다(SF 147–158 “Context switches save FPSCR”). 다만 s0–s7은 둘째 인수로만, 곧 스칼라로만 쓴다. 우리처럼 첫 인수로 쓰면 벡터로 나아간다는 것은 ARM DDI 0274H 2장과 **같은 연산기의 다른 기계**에서 안다: FFmpeg libavutil/arm/float_dsp_vfp.S의 `vmul.f32 s8, s0, s8`(LEN 4)은 ARM1176의 VFP11을 위한 것이고, 이 본체의 FPSID 0x410120B4도 VFP11이다(lioncash ARMBook). 이 본체에서 돈 기록은 아직 없다. 그래서 켤 때 한 번 작은 필터를 짧은 벡터와 보통 계산으로 풀어 견주고(`kernel::short_vectors`), 다르면 보통 계산으로 바꾸어 느려도 바른 소리를 낸다. 로그 `short vectors calculate wrongly`. `qmf.S`(HE-AAC)에는 이 길이 없다 |
| 그림 칩·DSP·CSND·카메라·Y2R은 캐시를 보지 않는다. 읽힐 것은 쓴 뒤 flush, 쓰일 자리는 먼저 flush, 읽기 전에 invalidate. 블록은 128 B 경계, 길이도 128의 배수면 줄을 나눠 쓰지 않는다. 치우는 일은 커널이 모든 코어에서 한다(L/k11_extension/include/kernel.h의 KCacheMaintenanceInterruptEvent). | 정점·텍스처·명령은 C3D_FrameEnd(0)의 선형 힙 전체 flush, 소리는 조각마다 DSP/CSND flush(둘 다 진단판에서 실기 확인). 카메라 세 종류의 크기는 모두 128의 배수. | **소스·관측** §8, P231–237, S. **남의 실기** 빠뜨리면 조각이 비어 보이고(maurizi/ff9-3ds 16364d359), 프레임 가운데서 나눈 명령 목록이면 칩이 멎는다(같은 곳 a025c2746). 우리는 목록을 나누지 않는다 |
| 카메라의 렌즈 간격은 float로 넘어온다. 망가진 값이면 창을 계산할 때 정수 범위를 넘을 수 있다. | 보정값으로 400열을 확보할 수 없으면 기본 간격과 화각의 이동량을 쓴다. | H/services/cam.h:182–199, T/cam.c:532–539. 불량값은 모의 시험 |
| 카메라가 잘라 낼 창(CAMU_SetDetailSize)의 시작과 이동량이 홀수면 YUV 두 점의 색이 어긋날 수 있다. 본체가 스스로 쓰는 창은 모두 짝수에서 시작한다. 받아 주는 범위는 에뮬레이터가 확인하지 않는다. | 짝수만 쓴다(app/src/eye.rs의 시험). 거절되면 그 카메라만 본체의 SIZE_CTR_TOP_LCD로 연다. | **추정**, 실기 미확인 |
| CAMU_StopCapture 뒤에도 가던 그림은 끝까지 쓰인다. 그동안 메모리를 돌려주거나 카메라를 끄면 남의 메모리가 덮이거나 멎는다. 에뮬레이터는 그 자리에서 끊는다. **받는 이 없이 넘친 포트는 끝이 없다.** 큰 그림을 받은 뒤 다음 그림을 받을 자리를 걸지 않으면 FIFO가 넘치고, 그 포트는 ClearBuffer와 StopCapture를 다시 해도 1.5초 내내 ‘바쁘다’고 답한다. | 포트마다 CAMU_IsBusy가 아니라고 할 때까지 1 ms씩, 닫을 때와 사진 앞에는 1.5초까지 묻는다. 0.15초가 지나도 바쁘면 ClearBuffer 뒤에 마지막으로 쓰던 자리로 한 장을 더 받게 하고 멈춘다(`comes_to_rest`, 로그의 `one more picture for that`). 받을 이가 없는 때를 만들지 않는 것이 먼저다: 한 장을 받으면 그 포트는 바로 다음 자리를 건다(`eye_look`은 다른 쪽을 기다리기 전에, `whole`은 버릴 자리에). 그래도 쉬지 않으면 그 버퍼는 따로 두고, 다음에 열 때 카메라를 켠 채 0.75초 더 묻고(`camera fffffffb`), 세 번째에는 새 메모리로 연다. T/cam.c:56–64,88–112는 실패한 답의 값도 복사하므로 성공한 답만 믿는다. 이 규칙대로 움직이는 포트의 모형으로 `tools/align/eyes.c`가 시험한다. **실기**(1.0.0 시험판): 구형 12번 가운데 4번, New 9번 가운데 3번이 1.5초 동안 쉬지 않았다. 모두 사진 뒤였다. 한 장을 더 받게 한 뒤의 결과는 아직 실기에서 보지 못했다. | **소스(실기에서 도는 코드)** Universal-Updater source/qr/qrcode.cpp(멈추기 전에 받기를 다시 건다), FBI capturecam.c, Anemone3DS source/camera.c. 끄다가 data abort가 났다는 기록은 elisalien/3DS2Spout 3ds-cam-stream/source/camera.c. 까닭은 **추정**이고 두 기기의 기록과 맞는다 |
| 구형에서는 두 눈의 640×480을 한꺼번에 받지 못한다(재생하고 그리는 동안). 크기를 바꾼 뒤의 첫 그림 두 장은 온전하지 않을 수 있다. | 두 장을 흘려보낸 뒤(`pass`) 두 눈을 한꺼번에, 잃으면 한 눈씩 0.05초 간격으로, 그것도 안 되면 파인더의 마지막 그림(400×240)으로 사진을 남긴다. 한 번 잃은 기기는 다음 사진부터 한꺼번에는 한 번만 해 본다. 어느 길이었는지는 measured.log의 `photographs:`. | **실기**(1.0.0 시험판): 구형 `pictures lost 3`에 사진 세 번이 모두 실패, New는 같은 코드로 모두 성공. 한 눈씩이면 되는지는 **실기 미확인** |
| 카메라 설정 가운데 어느 것을 본체가 거절할지 에뮬레이터는 알려 주지 않는다. | 크기·형식·전송 단위·켜기만 꼭 되어야 한다. VGA에서 돌아올 때 문맥 A나 전송 크기가 거절되면 작은 버퍼를 주지 않고 서비스를 닫는다(T/cam.c:151–162,261–270). 프레임 수·잡음·노출·흰색·두 카메라 맞추기는 거절되어도 그림을 보인다. 수신을 먼저 걸고 캡처를 시작한다. | **소스** 위 세 프로그램의 차례. 맞추기의 순서(OUT1, OUT2)는 devkitPro examples/3ds/camera/video |
| 안쪽 카메라는 아무 말 하지 않으면 거울처럼 뒤집혀 온다. | FlipImage를 늘 적는다. 보는 동안 가로 뒤집기, 사진은 그대로. | **실기 기록** mgba-emu/mgba #844 |
| gsp·dsp·csnd의 flush와 invalidate는 칩의 메모리(선형 힙, invalidate는 VRAM도)만 받는다. 보통 힙이면 0xE0E02BF5로 거절하고 아무 일도 하지 않는다. libctru는 그 답을 돌려줄 뿐이다. | 보통 힙은 `sys_clean`, 곧 svcFlushProcessDataCache로 한다. careful 빌드는 네 함수의 주소를 확인하고 틀리면 멎는다. | **소스** 3dbrew GSPGPU:FlushDataCache·InvalidateDataCache, 분해한 gsp를 따른 Azahar PR 2273·csnd_snd.cpp CacheOperation. dsp도 같다고 3dbrew가 적었으나 Azahar는 확인하지 않는다. svc를 보통 힙에 쓰는 프로그램은 Universal-Updater download.cpp 151 |
| 마이크 서비스가 캐시를 거쳐 쓰는지는 알 수 없다. 거치지 않으면 처음에 지운 0이 녹음 위로 나오거나, New의 L2(2 MB)에 남은 한 바퀴 전 소리가 읽히거나, 어디까지 썼는지가 멈춰 보인다. | 고리는 memalign한 보통 힙이다. 시작할 때 지운 뒤, 읽을 조각마다, 마지막 자리를 물을 때마다 `sys_clean`. 조각의 양 끝은 32 B 줄 바깥으로 맞춘다. 마지막 줄의 끝 4 B는 서비스가 적는 위치다(T/mic.c:63–71, `tools/align/services.sh`에서 모든 시작점 검사). | **미확인**, 싸서 그냥 막았다. 캐시를 거친다고 볼 만한 것은 있다: 실기는 15표본(30바이트)마다 쓴다(Azahar mic_u.cpp), 3ds-examples audio/mic도 진단판의 4초 녹음도 아무것도 하지 않고 두 기기에서 끊기지 않았다 |
| 새로 받은 메모리가 비어 있다는 말은 어디에도 없다. | careful 빌드는 두 힙을 0x7FA57FA5(NaN, 없는 주소, 큰 소리)로 채우고 시작한다(`sys.c`). 디코더는 `tools/align/decoders.sh`가 빈 메모리와 찬 메모리로 두 번 돌려 소리를 견준다. | **시험** 채운 것과 0인 것이 구형·New의 `tour.txt`에서 시각과 움직이는 것 말고는 같고 멎지 않는다 |
| Y2R이 받는 전송 단위가 한 줄이면 변환을 시작하자마자 ‘끝’이 올 수 있다. 단위+간격은 0x8000 미만, 크기의 약수. | 8줄씩 받고, 끝 신호 뒤에 IsDoneReceiving으로 다시 묻는다(50 ms까지). T/y2r.c:191–206,333–341,488–507에서 실패한 답의 핸들과 완료 표시는 버린다. 취소 뒤에도 정지가 확인되지 않으면 입력과 출력을 격리한다(다음 열기에서 `camera fffffffa`, 실기 미확인). | **소스(실기 기록)** Y2H 404–411. 8줄+간격은 ankushKun/sh23ds port/source/movie.c, YUYV 한 줄씩 보내기와 IsDoneReceiving은 Strrationalism/CPyMO cpymo-backends/3ds |

## 10. New 3DS 가속

- **소스** HB267–272, T/os.c:17,130–143, H/services/ptmsysm.h:131–134, H/os.h:16–26. HBL 기본 고속·L2 비트는 꺼져 있다. osSetSpeedupEnable(true)는 PTM에 3(고속+L2), false는 0을 요청한다. void 함수가 결과를 버린다. 최고 클록은 약 804 MHz이고 tick 환산은 그대로 268,111,856/s다.
- **소스·추정** L/k11_extension/source/svc/GetSystemInfo.c:180–200, L/sysmodules/rosalina/source/menus/n3ds.c:63–70, L/sysmodules/loader/source/patcher.c:1056–1069. 제어 대상은 MPCore 클록과 L2이며 코어별 인자는 없다. 코어 2 실행 허가는 §1과 별개다. Luma 설정도 개입한다. → New에서 svcGetSystemInfo(0x10001, 0/1/2) 성공 시 현재·상한 MHz와 L2 상태를 기록한다. 코어 2에서의 실제 이득은 따로 측정한다.
- **소스·미확인** T/apt.c:662–671,835–849. HOME에서 돌아올 때 설정을 다시 요청한다. 단순 절전 복귀 경로에는 같은 호출이 보이지 않는다. 계속 유지된다고 단정할 수 없다. → 복귀 후 재확인한다. 전력·발열 차이는 미측정이다. 급한 디코드 등에만 사용하고 긴 유휴 구간에 해제한다.

**영상 칩(mvd:STD).** 에뮬레이터에 없다. [VIDEO.md](VIDEO.md#new의-영상-칩-mvdc)에 약속이 모두 있다. 새 코드가 알아야 할 것: 그림은 묶음을 받는 동안에도 쓰인다, 대답 번호(0x1700x)는 실패가 아니어서 `R_FAILED`에 걸리지 않는다, 번호의 뜻은 G1 디코더의 것이고 0x17003은 반쪽 그림일 수도 있다, 세션은 시스템에 하나뿐이라 닫자마자 열면 0xD0401834가 올 수 있다, 작업 메모리와 출력은 새 선형 구역(0x30000000)에 있어야 한다.

영상·카메라·마이크를 읽어서 찾은 것(2026-12-26, 실기 미확인):

- **소스·시험** 재생기 Core-2-Extreme/Video_player_for_3DS의 decoder.c:2017–2022는 첫 묶음을 대답과 상관없이 두 번 준다. 칩이 0x17004(준비만 했다)라고 하면서 남은 양을 0으로 적으면 우리는 첫 그림을 버렸고, 다음 키 그림까지 깨진 채로 보일 수 있었다. → `mvd.c`의 feed가 그때도 한 번 더 준다. `mvd-test.c`의 “the same, says no size”가 고치기 전 코드에서 틀린다.
- **소스·추정** T/mvd.c:265–267은 작업 메모리를 프로세서로 0을 쓴 뒤 flush 없이 칩에 빌려준다. §9의 규칙대로면 캐시(New의 L2는 2 MB)에 남은 0이 나중에, 늦어도 다음 그림의 C3D_FrameEnd(0)가 힙을 flush할 때, 칩이 쓴 것 위로 나온다. libctru와 위의 재생기는 그대로도 영상을 내므로 고장의 증거가 아니라 예방이다. → `mvdstd.patch`가 먼저 flush한다. 대역은 빌려주는 순간 캐시에 남은 것이 있으면 멈춘다.

## 11. 충돌과 종료

- **소스** L/arm9/source/exceptions.c:86–161,162–201. Luma의 치명적 예외 화면에는 Arm11 코어 번호, 예외 종류, 레지스터와 스택이 보인다. A는 덤프 저장, 다른 키는 종료다. 성공하면 SD 또는 CTRNAND의 /luma/dumps/arm11 아래 경로가 표시된다. 자동 저장을 전제하지 않는다.
- **소스·미확인** H/thread.h:99–123, L/k11_extension/source/fatalExceptionHandlersMain.c:39–95. threadOnException은 현재 스레드 TLS에 ARM 비복귀 핸들러·스택·데이터를 기록한다. 주 스레드는 기본 핸들러다. Luma는 실행 권한과 쓰기 가능한 주소를 검사한다. 디버거·설정·예외 종류에 따라 전달이 달라진다. → 사용한다면 전용 스택의 실제 매핑 안쪽에 정렬된 꼭대기를 둔다. 손상 상태에서 할당·잠금·SD 쓰기를 시도하지 않는다.
- **소스·권고** Cargo.toml:26–31, probe/src/sys.rs:119–132,158–183. panic=abort에서는 스택 풀기와 Drop 정리를 기대할 수 없다. 정상 실행 중 시작·단계·정상 종료 표식을 두 벌로 남기고 비정상 종료 다음에는 자동 재생을 막는다. panic 때는 미리 확보한 고정 슬롯에 단계와 번호만 기록한다. 경로·곡명은 남기지 않는다. 멈춘 스레드가 소유한 자원을 재사용하지 않는다.
- **소스** T/system/appExit.c:11–22, stack_adjust.s:28–34, ctru_exit.c:15–36, T/apt.c:371–435. 정상 종료는 소리 정지 확인·스레드 종료 확인·조명 복원·GPU 해제 후 주 스레드에서 반환한다. libctru가 서비스와 힙을 반납한다. P58–63의 비상 종료도 aptExit에서 기다릴 수 있다. 임의 panic에서 깨끗한 종료와 기록을 모두 보장할 방법은 확인되지 않았다.

## 12. 설치판과 .3dsx

설치판의 조건은 [app/app.rsf](../app/app.rsf)가 정한다. **소스**는 HB, PM, L/sysmodules/pm/source/launch.c, T다. 실기에서는 아직 설치해 보지 않았다. **에뮬레이터**(2026-12-25, careful 빌드, tour.txt): 설치판이 구형·New에서 끝까지 돌았고, 그림은 .3dsx와 같으며, 힙은 구형 35,948 + 선형 22,528 KB, New 92,160 + 27,756 KB다. New의 .3dsx는 92,160 + 27,744 KB다. Azahar는 구형의 .3dsx에 64 MB가 아니라 96 MB를 준다. **구형의 메모리 한도는 설치판으로만 시험된다**(`emu.py … --old --installed`).

| 무엇 | .3dsx (Luma의 HB가 줌) | 설치판 (app.rsf) |
|---|---|---|
| 서비스 | 목록 34개 | 프로그램이 여는 것만. ELF에서 읽어 채운다. APT:S, APT:A, hid:SPVR는 양쪽 다 거절되고 libctru가 APT:U, hid:USER로 넘어간다 |
| 커널 호출 | 0x00~0x7F 모두 | 프로그램에 있는 svc 명령만. ELF에서 읽는다 |
| 모듈 | 31개쯤 | 서비스마다 필요한 것. 없으면 PM이 띄우지 않아 `srvGetServiceHandle`이 끝없이 기다린다 |
| 메모리 | 구형 64, New 124 MB | 같음. 구형 80 MB는 본체를 다시 시작시키므로 쓰지 않는다 |
| 첫 스택 | 4 KB, 그 뒤 힙 앞의 `__stacksize__` | 같음(`StackSize: 0x1000`). 흔한 견본의 256 KB는 앱 메모리에서 그만큼을 버린다 |
| 선형 힙의 주소 | 커널 판을 지금 것으로 적어 0x30000000 | 커널 2.44로 적어 같음. 견본의 2.33이면 0x14000000이 된다 |
| 주 스레드, 코어 | 0x30, 코어 0, 코어 1은 부탁하지 않음, 코어 2 허용 | 같음(`MaxCpu: 0xD9`) |
| 빠른 클록과 L2 | 꺼짐, 앱이 부탁 | 같음 |
| DSP | dsp::DSP에 우리가 가진 OpenDSP를 올림. 서명 확인은 Luma가 끈다 | 같음. 카드의 dspfirm.cdc는 어느 쪽도 찾지 않는다(`hb:ndsp`도 없다) |
| romfs | SD의 .3dsx를 다시 연다 | 자기 타이틀을 ARCHIVE_ROMFS로 연다. SD에 설치하므로 카드를 뽑으면 똑같이 끊기고, 같은 길로 다시 연다 |
| 카드 | sdmc 전부 | `DirectSdmc`. 같은 `/3ds/Fliptune` |
| 끝 | aptExit가 HBL로 돌아가기를 예약 | `__system_retAddr`가 없다. aptExit가 APT_CloseApplication을 남기고 `sys_abandon`도 그것을 부른다 → HOME |
| 잠자는 동안 실행 | 아님 | 아님(`RunnableOnSleep: false`). 덮고 듣기는 양쪽 다 절전을 거절해서 된다 |

## 13. 플레이어 앱이 시스템과 하는 약속

`app/csrc/sys.c`, `app/src/{sys,life,crew,os,crash}.rs`. T·H·L·PM·HB는 맨 위의 표와 같다.

| 상황 | 하는 일과 까닭 |
|---|---|
| 끝나는 문 | 메뉴의 끝내기, HOME에서 닫기, POWER는 모두 `Life::turn`이 false → 스레드 넷 종료 확인 → 저장 → `System::close` → `main` 반환. HB의 .3dsx는 RUNFLAG_APTCHAINLOAD로 시작하므로(L/sysmodules/loader/source/3dsx.c) aptExit가 Homebrew Launcher로 돌아가게 해 둔다. |
| 스레드가 안 끝남 | `sys_abandon`: 아무것도 반납하지 않고 aptExit 뒤 `__system_retAddr`가 남아 있을 때만 부른다. 건너뛰기를 예약한 뒤(T/apt.c:413) APT_CloseApplication을 또 부르면 안 된다. 시작이 반쯤 실패했을 때도 이 길이다. |
| Cook이 화면 앞(0x2F)에 있을 때 | 디코드가 겨우 실시간이면 주 스레드(0x30)와 APT 스레드(0x31)가 한 번도 못 돈다. 0.25초마다 0x33으로 한 번 내려갔다 온다. 앞의 스레드들이 무언가를 기다릴 때까지만 비켜 준다. |
| 그림이 늦을 때 | `sys_vblank`가 기다리지 않고 돌아오면 0.3 ms 쉰다. 그러지 않으면 늦은 그림이 이어지는 동안 APT 스레드가 HOME·POWER·잠자기를 듣지 못한다. |
| 뒷일의 자리 (Worker) | 구형은 코어 0의 맨 뒤(0x37), New는 코어 2에서 Cook의 뒤. 코어 2가 거절되면 코어 0. 앞의 스레드가 깨면 바로 비킨다. 에뮬레이터(코어 1에 25%만 주는 것을 도는 횟수로 확인: 3,075 대 12,078)에서 MP3를 들으며 800만 화소 JPEG 아홉 장이 든 봉투를 열었다: 코어 1의 25%로는 35초 뒤 작은 사진 둘, 코어 0에서는 아홉 모두와 큰 것 둘. Worker가 일한 시간의 62%를 제 것으로 얻었다(카드를 기다린 때를 빼면 80%). 주 스레드의 한 장은 평균 1.2에서 1.3 ms, 늦은 그림과 끊김은 없었다. |
| 굶는 Worker | 풀기 어려운 노래나 비디오가 남기는 것이 없으면 45 ms마다 5 ms는 Cook과 Film 앞(0x32)에 선다. 그 5 ms에는 주 스레드가 쓴 시간을 넣지 않는다(그림이 10~14 ms일 때 1~3%밖에 얻지 못했다)(`ft_shell::share`, 같은 걸음에 머물러 있을 때만). 주 스레드는 그림 사이마다 자기가 쓴 시간을 센다. 50 ms 가운데 남긴 것이 5 ms보다 적으면 Worker를 0x32에 세우고 5 ms 쉰다. 그래서 그림이 17 ms를 넘어도 Worker는 6~10%를 얻는다(`share.rs`의 모의 시험). Worker를 주 스레드 앞에 세우지는 않는다: 주 스레드가 쥔 것을 돌며 기다리면 둘 다 선다. 급한 Cook(0x2F)은 언제나 먼저다. |
| 캐시 | 주 스레드와 Worker가 데이터 캐시 16 KB를 나눠 쓴다. Worker가 다 밀어냈어도 되읽을 것은 512줄, 줄마다 약 45사이클이라 0.09 ms, 명령 캐시까지 0.17 ms가 한 번 깰 때의 끝이다(추정). 한 장에 두세 번 깨므로 0.5 ms 아래. Cook이 벌써 그렇게 살고 있다. |
| 잠자기 | 앱의 시계(`os::Time`)는 ONSLEEP에서 멈추고 ONWAKEUP에서 이어진다. 뒷일 스레드가 주 스레드보다 먼저 깨어 자고 난 시각을 보면 그만큼 뒤로 미뤄진 일이 생긴다. tick이 자는 동안 도는지는 미확인이고, 어느 쪽이든 맞다. |
| HOME·잠자기·종료 직전 | 조명을 켜고, 감지기와 빠른 클록을 끈다. 소리 출력은 ONSUSPEND 안에서 길어도 1초 기다려 닫는다. |
| 다이얼과 입체 슬라이더 | 두 칸 사이에서 떨리는 값은 무시한다(한 칸은 세 번 이어질 때, 입체는 1/64 넘게 움직일 때). 실제 떨림은 미확인. |
| 멈춤 기록 | 어느 스레드든 같은 걸음에 오래 머물면 `trouble.log`에 `a thread stands still: 스레드 자리, …`를 한 번 적는다. 주 스레드의 자리는 rules 규칙과 화면 목록, console 조명·클록·절전 부탁, pictures 그림 칩, screen 화면의 박자, told HOME·잠자기 훅, system aptMainLoop다. [§14](#멈춤-기록). |
| 조명 명령이 거절되거나 반영되지 않을 때 | §5의 읽기와 재시도. 응답을 기다리는 사이에도 입력과 화면 처리가 계속된다. 1초가 지나도 맞지 않으면 `trouble.log`에 요청한 비트와 본체의 답을 적는다. |
| 시작하지 못할 때 | 화면을 안 주면 `cannot start: the console gives no screens`, 그 밖에는 `no memory for the screens`, `the files inside the app cannot be read`, `no memory for the player`, `no threads`를 `trouble.log`에 적고 끝난다. 처음 켠 카드에는 폴더가 없으므로 적는 쪽이 `/3ds/Fliptune`을 만든다. |
| 처음 2초 | 카드에 쓰지 않는다(없는 폴더와, 곡이 울리면 `playing`만 예외). 진단판에서 쓰기 하나가 4.8초까지 걸렸고, 그동안은 첫 그림도 못 읽는다. |
| 스택 | careful 빌드는 스택마다 안 쓴 바이트를 `trouble.log`에 적는다(시작, 30초마다 달라졌을 때, 끝). 에뮬레이터에서 tour.txt와 시험 음원 97곡(MP3·AAC·ALAC·FLAC·Opus·Vorbis·PCM)을 넘긴 뒤 가장 깊이 쓴 양: 주 57/128 KB, Voice 6.6/16 KB, Feeder 9.6/48 KB, Cook 17/128 KB, Worker 19/128 KB. 서랍의 도구와 큰 표지, 영상은 재지 않았다. |
| Cook이 쉬지 못할 때 | Cook이 한 번도 쉬지 않게 고친 빌드에서도 종료 요청은 구형 1.1초, New 0.4초 만에 끝났다(에뮬레이터). New에서는 Worker가 같은 코어의 뒤 순위라 그동안 목록·표지·저장이 멎는다. 곡이 실시간보다 느리게 풀릴 때만 생기는 일이다. |

### 호출마다

`app/csrc`와 `app/src`가 부르는 시스템 호출 전부다. “왜 안 나는가”는 **소스**와 에뮬레이터에서 본 것이고, 실기에서 본 것이 아니다. 그림 칩은 §8과 `app/csrc/gfx.c` 머리말에 있다. 스레드 이름·순위·스택은 `app/src/crew.rs` 표를 따른다. “주”는 주 스레드다.

| 호출 (파일의 함수) | 스레드 | 탈이 날 수 있는 것 | 여기서 왜 안 나는가 |
|---|---|---|---|
| gspInit, ptmuInit, CFGU_\* (`sys_open`, `sys_console`) | 주, 다른 스레드보다 먼저 | 실패를 모르고 없는 화면에 그린다. 기종을 몰라 평면 기기에서 3D를 켠다. | gspInit 실패면 곧바로 끝난다. 나머지는 실패하면 가장 적게 할 수 있는 기종(2DS, 영어, 배터리 모름)으로 본다. cfg:u는 읽고 바로 닫는다. |
| aptMainLoop, aptHook (`sys_loop`) | 주 | 훅 안에서 오래 기다리면 HOME이 늦다. 훅은 `System`을 빌린 채 불린다. false가 된 뒤 다시 부르면 끝난 앱이 계속 돈다. | HOME 훅은 출력 닫힘에 최대 1초, 양쪽 점등 확인에 별도로 500ms 또는 5ms 대기 100회를 준다. 절전 훅은 점등을 한 번 요청하고 바로 반환한다. 카드와 다른 스레드는 기다리지 않는다. 훅이 쓰는 포인터는 `sys_loop` 안에서만 살아 있다. 한 번 false면 계속 false다. |
| aptSetSleepAllowed (`sys_sleep_allowed`) | 주 | NDSP가 열린 채 잠들면 DSP가 먼저 멎어 닫기가 끝나지 않는다. | 시작 때 금지하고, 덮였고 음악이 없고 출력이 **닫힌 것이 확인된 뒤에만** 허용한다. 다시 열 때는 허용을 거둔 지 0.1초 뒤에 연다. 이미 잠들러 가던 본체가 여는 중에 DSP를 가져가지 않게. |
| aptExit, svcExitProcess (`sys_abandon`) | 주 | 멈춘 스레드가 쓰는 메모리를 돌려주면 끝에서 충돌한다. | 스레드가 하나라도 안 돌아오면 아무것도 해제하지 않고 이 길로 나간다. 돌아온 것은 핸들 대기 0으로만 믿는다. |
| gspWaitForEvent (`sys_vblank`) | 주 | 화면이 박자를 주지 않으면 영원히 기다린다. 늦은 화면이 이어지면 APT 스레드(0x31)가 굶는다. | 0.1초면 돌아온다(§14). 부르기 직전 gspHasGpuRight를 본다. 권리는 같은 스레드의 aptMainLoop에서만 바뀐다. 기다림이 20 µs보다 짧았으면 0.3 ms 쉰다. |
| gspLcdInit, GSPLCD, `sys_lit` | 주 | gsp::Lcd를 쥐고 있으면 HOME과 전원이 멎는다(두 기기에서 관측). | 요청별로 세션을 잠깐 열고 닫는다. 서비스가 바쁘면 다음에 다시 묻는다. HOME·종료 전 확인은 §5와 같다. |
| osSetSpeedupEnable (`sys_fast`) | 주 | 구형에서 의미 없는 호출, HOME에 빠른 클록이 남는다. | New에서만, 바뀔 때만 부르고 HOME·종료 전에 끈다. |
| PTMU_\*, HIDUSER_GetSoundVolume (`sys_lid`, `sys_battery`, `sys_loud`) | 주 | 실패를 0(닫힘, 빈 배터리)으로 읽는다. IPC를 너무 자주 보낸다. | 실패는 −1이고 앞의 값을 지킨다. 덮개는 100 ms, 음량은 켜졌을 때 100 ms·꺼졌을 때 1초, 배터리는 10초마다 묻는다. |
| hidScanInput과 읽기, 센서 (`sys_input`, `sys_sensors`) | 주 | 두 곳에서 스캔하면 눌림이 사라진다. 손을 뗀 순간의 좌표는 0이다. 센서가 켜진 채 남는다. | 주 스레드만 스캔하고 눌림·뗌은 `view`가 held의 차이로 스스로 센다. 좌표는 KEY_TOUCH일 때만 쓴다. 센서는 바뀔 때만 부르고 HOME·종료 전에 끈다. |
| osIsHeadsetConnected (`sys_headset`) | 주, Voice, NDSP | IPC라면 NDSP 스레드를 막는다. 접촉이 튄다. | 공유 메모리 한 칸을 읽을 뿐이다. 1초 이어진 뒤에만 “뽑히면 바로 끊기”를 건다. 끊긴 뒤에는 주 스레드가 규칙에 묻고 풀어 준다. |
| LightEvent (`sys_wake`, `sys_wait`) | 모두 | 시간 초과와 신호가 겹치면 신호를 잃는다. | 시간 초과 뒤 TryWait로 한 번 더 본다. 받는 쪽은 신호를 힌트로만 쓰고 상태를 다시 읽는다. 스레드마다 이벤트가 따로 있다. |
| threadCreate (`sys_thread`) | 주 | 코어 거절, 메모리 부족, 첫 줄에서 끝난 스레드의 핸들이 없다. | 코어를 안 주면 코어 0에 만들고, 그것도 안 되면 알리고 나간다. 핸들은 만든 쪽과 스레드 자신이 함께 적는다. |
| svcWaitSynchronization, threadFree (`sys_thread_over`) | 주 | threadJoin은 스택을 떠나기 전에 끝났다고 한다. 시간 초과 코드는 R_SUCCEEDED다. | 핸들을 기다리고 정확히 0일 때만 해제한다. |
| svcSetThreadPriority (`sys_priority`, 힙 잠금) | Cook, Voice, 메모리를 청하는 스레드 | 끝난 스레드의 핸들, 엇갈린 두 변경. Cook이 앞에 눌러앉으면 HOME이 멎는다. | 끝낼 때 Cook 핸들을 먼저 비운다. 바꾼 뒤 바람을 다시 읽는다. Cook은 0.25초마다 한 번 물러난다. |
| malloc, linearAlloc (`__malloc_lock`, `--wrap`) | Voice와 NDSP를 뺀 모두 | 낮은 스레드가 쥔 잠금 뒤에서 높은 스레드가 기다린다. libctru의 선형 힙에는 잠금이 없다. | 기다리는 쪽이 자기 순위를 빌려주고 50 µs마다 다시 본다. 선형 힙도 같은 잠금을 거친다. Voice는 연주 중 메모리를 청하지 않는다(careful 빌드는 청하면 멈춘다). |
| opendspInit/Exit, ndsp\* (`dsp_*`) | Voice만, `on_dsp`는 NDSP | 다른 스레드가 큐를 건드리면 목록이 깨진다. Clear 직후 메모리를 다시 쓰면 옛 소리가 섞인다. DSP가 멎으면 아무도 깨우지 않는다. | 주인이 하나다. Clear 뒤 DSP 프레임 셋을 본 다음에만 다시 쓰고, 60 ms 안에 없으면 새로 연다. 160 ms씩 두 번 보아 가져간 조각이 하나도 없으면 새로 연다(프레임 수만 보면 채널이 선 것을 모르고, 한 번만 보면 Rosalina 메뉴를 닫은 순간을 멎은 것으로 안다). 2초도 못 간 출력은 다른 쪽(NDSP↔CSND)으로 바꾼다. 처음 쪽이 한 번이라도 제대로 돌았으면 HOME이나 잠에서 돌아올 때 그쪽을 다시 먼저 연다. |
| `on_dsp` 안의 호출 | NDSP (0x18, 스택 4 KB) | 콜백에서 잠그거나 기다리면 소리 전체가 멎는다. | 공유 칸 읽기, 음량 0, LightEvent 신호뿐이다. 콜백과 인수는 연 뒤 바뀌지 않고 닫기 전에 비운다. |
| csndInit, csndExecCmds, CSND_\* (`csnd_*`) | Voice만 | csndExecCmds(true)는 끝 표시를 영원히 기다린다. 멎지 않은 채널이 해제된 메모리를 읽는다. | 끝 표시를 100 ms까지만 직접 본다. 멎음이 확인되지 않으면 링 32 KB를 돌려주지 않는다. 명령 목록을 쓰는 스레드는 하나다. |
| FSUSER_OpenFileDirectly, FSFILE_\* (`card_*`) | 파일마다 주인 하나: Feeder, Worker, 시작 때 주 | 카드가 몇 초 멎는다. 빠진 카드의 핸들은 닫아도 남는다. 짧은 쓰기가 성공으로 보인다. | Voice와 화면은 카드를 기다리지 않는다. 닫기가 실패하면 핸들을 직접 버린다. 쓴 길이가 모자라면 “가득 참”으로 돌려준다. 아카이브는 호출마다 새로 연다. |
| FSDIR_Read (`card_dir_*`) | Worker | 빠진 카드의 개수 값이 쓰레기다. | 32개로 자르고 그만큼만 읽는다. 폴더가 열려 있는 동안 아카이브도 연다. |
| romfsMountSelf, open, read (`rom_*`) | 시작 때 주, 그 뒤 Worker | .3dsx는 카드 위에 있어, 카드를 뺐다 꽂으면 열린 파일이 죽는다. | 읽기가 실패하면 표시해 두고, 읽는 사람이 없을 때 다시 연다. 한 번에 한 스레드만 쓴다. |
| threadOnException, svcBreak (`sys_on_crash`, `sys_break`) | 탈이 난 스레드 | 처리기 안에서 또 탈이 나면 돌고 돈다. 기록이 잠금을 기다린다. | 처리기는 첫 줄에서 자신을 떼어 낸다. 다음 탈은 Luma3DS의 것이다. 기록은 고정된 512 B와 파일 호출만 쓰고, 메모리를 청하지 않으며, 곡 이름을 적지 않는다. 멎은 스레드도 같은 길로 적는다(§14). |
| errorDisp (`sys_say`) | 주 | 화면이 우리 것이 아닐 때 부른다. | 시작하지 못했을 때만 쓴다. 이때 다른 화면은 없다. |

**에뮬레이터에서 본 것** (`tools/emu/tour.txt`, 구형과 New): 시작, 모든 화면, 재생, 덮고 이어폰으로 계속 듣기, 뽑으면 멈춤, 소등과 켜짐, 시스템의 종료 요청 뒤 1초 안의 끝. 덮개와 이어폰은 careful 빌드에 값을 써 넣은 것이다.

**흉내 낸 것** (`tools/emu/away.txt`, careful 빌드): HOME·POWER와 잠자기에 다녀오기, HOME에서 닫기. libctru의 순서대로 훅, 화면을 그릴 권리, DSP를 내놓고 되찾는다. 시스템이 그동안 하는 일은 없다.

**에뮬레이터가 못 하는 것**: HOME 화면과 실제 절전, 코어별 속도와 캐시, 조명이 실제로 꺼지는지, gsp::Lcd의 자리 다툼, 구형 기기의 메모리 크기, 이어폰 접촉의 튐, 카드를 뺐다 꽂기. 이 줄들의 “왜 안 나는가”는 코드를 읽고 한 말이다.

## 14. 모든 기다림

에뮬레이터에서는 누구에게 물어도 곧바로 대답이 온다. 실기에서는 안 올 수 있고, 그때 기다리던 스레드가 HOME과 POWER까지 데리고 멎는다(2026-12-25, 두 기기의 검은 화면). 그래서 모든 기다림에는 **한계**가 있거나 한계가 없는 **까닭**이 있다. `tools/waits/check.py`가 빌드마다 두 번 본다. 완성된 프로그램에서는 끝없이 기다릴 수 있는 함수를 부르는 곳, 서비스에 묻는 곳(`svcSendSyncRequest`), 자고 다시 보는 곳(`svcSleepThread`)을 libctru·citro3d·OpenDSP 안까지 찾고, 우리 소스에서는 자거나 돌면서 같은 것을 다시 보는 함수를 찾는다. 모르는 곳이 하나라도 있으면 빌드를 멈춘다. 라이브러리 안에서 **자지 않고 도는** 바퀴는 못 본다. 새로 넣는 사람은 거기와 이 표에 누가 끝내는지를 적는다. 표의 “한계”는 **소스**에서 읽거나 PC에서 시험한 것이고, 실기에서 한계에 닿아 본 적은 없다.

| 기다림 | 누가 끝내나 | 한계 | 넘으면 듣는 사람이 보는 것 |
|---|---|---|---|
| 화면의 박자: `sys_vblank`, `gfx_end`, 입체 전환, gfxInit·gfxExit (주) | LCD → gsp 이벤트 스레드 | 0.1초(`__wrap_gspWaitForEvent`) | 그림이 1초에 열 장 아래로 느려진다. 음악·HOME·POWER는 그대로. 로그 `screens: N pictures did not begin` |
| 그림 칩: 프레임 시작, 타깃 바꾸기, HOME 훅, 끝내기 (주) | 칩 → gsp 이벤트 스레드 | [§8](#8-그림-칩) | [§8](#8-그림-칩) |
| DSP의 다음 박자 (NDSP 스레드) | DSP | 0.1초마다 깨어 끝과 잠자기를 본다 | Voice가 0.32초 동안 줄지 않는 큐를 보고 새로 연다. 그래도 안 되면 CSND |
| DSP의 첫 대답 (Voice) | DSP | 2초 | CSND로 연다 |
| 출력 닫기: HOME·잠자기 훅 (주) | Voice | 1초 | HOME이 그만큼 늦다. 로그 `the sound did not close in time for HOME` |
| 카메라 닫기: HOME·잠자기 훅 (주) | 카메라 스레드 | 2.5초 | HOME이 그만큼 늦다 |
| `ndspMutex` (HOME·잠자기에서 주, 닫을 때 Voice) | NDSP 스레드 | 0.1초 | 없음. 아래 “잠금” |
| CSND의 명령 목록 (Voice) | csnd 모듈 | 0.1초 | 멎은 것을 확인 못 한 링은 돌려주지 않는다 |
| 다 찬 서비스: dsp·csnd·ptm·cfg·gsp::Lcd·mic·cam·y2r | 자리를 쥔 다른 프로그램 | 기다리지 않는다(`srvSetBlockingPolicy`) | 그 기능만 없다. 소리는 다른 출력으로 |
| 앞의 영상이 막 닫은 서비스: y2r·mvd (영상 스레드) | sm | 0.2초 동안 1 ms마다 다시 연다 | 칩 없이 디코더로. y2r이면 “못 읽는 파일” |
| 영상 칩의 그림과 출력 설정, BUSY (영상 스레드, New) | mvd 모듈 | 50 ms, 1초 동안 그림이 없으면 디코더로 | 영상이 한 번 멈칫한다. 로그 `film: video chip` |
| 영상 칩 닫기 (영상 스레드, New) | mvd 모듈 | 0.2초(`codec/video/mvdstd.patch`) | 메모리를 돌려받지 않고 칩도 다시 쓰지 않는다 |
| 영상 한 장의 색 바꾸기 (영상 스레드) | y2r 모듈 | 0.2초 | 영상이 멎었다고 말한다 |
| 등록되지 않은 서비스: dsp·csnd·mic·cdc:CHK·cam·y2r·mvd | 아무도 | 부르기 전에 묻는다(`sys_offered`) | 그 기능만 없다. 소리는 다른 출력으로 |
| 이어폰 리모컨 (주, 처음에는 끔) | cdc:CHK·mic:u | 사용자가 켜고 플러그가 1초간 안정된 뒤 재생 목록의 현재 곡이 있을 때만 연다. 서비스 자리를 기다리지 않는다. 코덱의 한 바이트를 한 번씩 읽고 12 ms 안에는 다시 묻지 않는다. 입력을 기다리는 반복 호출은 없다. | 오류 응답 시 정리하고 다음 시도까지 15초를 둔다. 서비스 자체가 응답하지 않으면 다른 주 스레드 IPC와 마찬가지로 중단할 수 없다. 실기 응답 시간은 미확인이다. |
| 카메라가 쓰던 그림의 끝 (카메라 스레드) | cam 모듈 | 포트마다 0.2초 | 정지를 확인 못 한 버퍼는 돌려주지 않는다(미리 보기 768, 큰 사진 1,228.8 KB까지) |
| gsp::Gpu, APT (시작과 상태 바뀜, 주) | 시스템 | 없다. 모든 홈브루가 같은 길이고 진단판이 두 기기에서 지났다. APT 명령을 버리면 HOME 메뉴와 어긋난다 | |
| 단추·배터리·설정·조명에 묻기: hid·ptm·cfg·gsp::Lcd (주) | 그 서비스 | 없다. 끊을 방법이 없다. 진단판이 두 기기에서 같은 서비스에 물었고 다 대답했다 | 화면·HOME·POWER가 함께 멎는다. 음악은 지금 곡과 이미 열어 둔 다음 곡까지. 9초 뒤 로그. POWER를 길게 누르는 것만 남는다 |
| 카드 읽기·쓰기 (Feeder, Worker, 시작 때 주) | fs 모듈 | 없다. 끊을 방법이 없다. 관측된 최대 4.8초 | 큐가 비면 곡이 멎는다. 화면·HOME·POWER는 그대로. 시작 때라면 첫 그림이 늦다 |
| HOME, 다른 앱, 실제 절전 (주) | 사람 | 없다. 정상 | HOME 메뉴, 꺼진 화면 |
| 메모리 잠금 (Voice·NDSP 밖) | 쥔 스레드 | 50 µs마다 다시 보며 제 순위를 빌려준다 | 없음 |
| 할 일을 기다림 (넷 모두) | `sys_wake` | Feeder·Worker 3초, 쉬는 Voice 2초. Cook은 부를 때까지 | 정상 |
| 끝내기: 스레드 넷 (주) | 각자 | Voice 출력 2초, Feeder 8초와 Cook 2초는 50 ms씩 교대, Voice 1초, 마지막 저장을 포함한 Worker 8초. 합산 대기 예산 약 19초 | `life.rs`가 직접 하던 마지막 쓰기도 T/fs.c:1685의 동기 IPC라 멎을 수 있었다. `crew.rs`에서 Feeder 종료 확인 뒤 Worker만 저장하며, 끝을 확인하지 못하면 메모리를 풀지 않는다. Cook·Voice 실패는 `did not come home at the end`. 카드가 멎으면 로그도 남지 않을 수 있다. |
| errorDisp (주) | A 단추 | 없다 | 시작하지 못했을 때의 안내 |

낮은 배터리는 아무도 기다리지 않는다. POWER를 길게 누르면 본체가 그 자리에서 끊는다. 그때 카드에 남는 것은 [§6](#6-sd와-파일)이다.

누가 멎었든 듣는 사람은 안다: 재생 중인데 12초 동안 한 걸음도 나아가지 않으면 “소리가 안 나옴 · 앱을 껐다 켜 주세요”가 한 줄로 뜨고 30초마다 다시 뜬다(`Ui::silent`). 꺼진 화면에서는 한 줄만 기다리고, 그 사이 소리가 돌아오면 지운다. 로그에는 `no sound for 12 s: Loading, 0 ms ready`. `Loading`에 뒤의 수가 0 가까이면 카드나 읽기가, 몇 초면 디코더가 멎은 것이고(에뮬레이터에서 본 값 11,916 ms), `Playing`이면 출력이 멎은 것이다.

### 누가 누구를 굶기나

한 코어에서는 숫자가 작은 쪽이 쉴 때까지 큰 쪽은 한 번도 못 돈다: NDSP 0x18 → gsp 이벤트 0x1A → Voice 0x20 → Feeder 0x28 → 급한 Cook 0x2F → 주 0x30 → APT 0x31 → (굶던 Worker 0x32) → Cook 0x33 → Film 0x34 → 카메라 0x35 → 묶음을 푸는 동안의 Feeder 0x36 → Worker 0x37.

- **쉬지 않는 Cook.** 0.25초마다 한 번 0x33으로 물러난다. 그것은 한 걸음이 끝날 때만 된다. 손상된 파일에서 **한 걸음이 끝나지 않으면** Voice가 2초마다 보고 같은 걸음에 있는 Cook과 Feeder를 맨 뒤(0x3F)로 보낸다(`crew::let_by`). 걸음이 끝나면 제자리로 온다. 같은 순위끼리도 서로 비켜 주지 않으므로 Worker보다도 뒤여야 저장이 된다. 음악은 멎지만 HOME·POWER·화면은 산다. 에뮬레이터에서 보았다(`tools/emu/hang.txt`, `hang-reader.txt`, 카드가 통째로 대답하지 않는 `hang-card.txt`, 구형과 New).
- **쉬지 않는 Voice.** 모두의 앞이라 돌면서 멎으면 그 코어 전체가 멎는다. 그보다 앞인 gsp 이벤트 스레드가 그림마다 보고, 같은 걸음에서 540장(9초)이 지나면 맨 뒤로 보낸다(`crash::beat`). 기록은 그 뒤에 Worker가 한다. 에뮬레이터에서는 11.9초 뒤 화면이 다시 움직이고 HOME·잠자기·닫기가 되었다(`hang-sound.txt`). 답을 기다리며 멎은 Voice는 아무도 막지 않는다.
- **잠금.** libctru의 LightLock은 순서를 지키지 않는다. NDSP 스레드(0x18)는 `ndspMutex`를 쥔 채 0.1초씩 DSP를 기다리고, 놓자마자 다시 쥔다. DSP가 답하지 않으면 낮은 스레드의 `ndspFinalize`는 차례를 못 얻고 HOME·잠자기가 끝없이 멎는다. → 패치는 `bEnteringSleep`에서도 안쪽 바퀴를 나온다. 순위를 빌려주는 잠금은 메모리 잠금뿐이다. 빌린 순위는 놓는 쪽이 바로 돌려준다. 같은 순위끼리는 번갈아 돌지 않으므로, 기다리던 쪽이 거두게 두면 놓은 뒤에도 주 스레드와 같은 순위로 제 계산을 이어 가 화면이 섰다(에뮬레이터에서 63~121 ms의 `slow frame`, Cook도 그랬다). 잠그는 일과 누가 쥐었는지 적는 일은 저장 한 번이다: 둘 사이에 Worker가 멎으면 아무도 순위를 빌려줄 수 없어 Cook이 쉴 때까지 그림이 선다. newlib의 잠금은 romfs만 쓰고, 그것은 시작한 뒤로 Worker만 부른다.
- **도는 기다림.** 낮은 스레드를 돌며 기다리는 곳은 없다. `table/work.rs`와 `table/reader`에서 도는 쪽은 Worker이고 상대는 더 높은 주 스레드다. 거꾸로는 안 된다: 책의 쪽이 Worker를 돌며 기다리던 곳은 다음에 다시 보도록 고쳤다(`Reading::desk`). `Heard`의 쓰는 쪽은 가장 높은 스레드다.
- **gsp 이벤트 스레드**(0x1A)는 우리 넷보다 앞이라 굶지 않는다. NDSP만 그 앞이고, 한 박자마다 짧게 돈다(시간은 미측정).

### Rosalina 메뉴

**소스** L/sysmodules/rosalina, `svcKernelSetState(0x10000, …)`. 메뉴가 열려 있는 동안 앱의 모든 스레드와 dsp·csnd·gsp의 스레드가 멎고 **시계는 간다**. → 멈춤은 시간이 아니라 본 횟수로 센다. 전에는 메뉴를 9초 열어 두기만 해도 `the main thread stands still`이 적혔다. 메뉴는 그리기 전에 칩이 한가해지기를 끝없이 기다린다. 칩이 이미 섰을 때 메뉴를 열면 **본체 전체가** 멎고 POWER를 길게 누르는 것만 남는다. 검은 화면에서 메뉴로 살피지 않는다.

### 멈춤 기록

모든 스레드는 한 걸음의 시작과 끝을 센다. 재생 중인 Voice도 그렇다. Feeder와 Worker가 3초마다 보고, 같은 걸음에 Voice·주 9초, Feeder·Cook 12초, Worker 30초 머무르면 한 번 적는다.

    a thread stands still: main pictures, order and places [0016…, 0012…, …]

첫 수는 그 스레드가 시스템에 마지막으로 보낸 명령의 머리(이 값의 위 16비트가 명령 번호), 나머지는 스택에서 찾은 되돌아갈 자리다. `arm-none-eabi-addr2line -fipe fliptune.elf <수>…`로 읽는다. 지나간 자리가 섞일 수 있다. 카드가 멎은 경우에는 이 줄도 적지 못한다.

## 진단판에서 그대로 옮기면 안 되는 부분

행은 위 표의 P·G·S·W 기준이다. **소스**는 실제 코드 동작을, **위험**은 진단판의 고정 입력·짧은 실행·정상 응답을 벗어날 때의 추정을 가리킨다. 실기 고장 재현 목록과 구분한다.

| 위치 | 판단과 플레이어 조치 |
|---|---|
| P21–38,47,90–103, G53 | **소스** T/apt.c:99–104,858–866, C/base.c:36–46,130–132. 나중에 등록한 citro3d 훅이 먼저 기다릴 수 있다. 조명 재시도·마이크·저널이 정지 신호보다 앞서거나 훅을 지연시킨다(§4). 출력 차단을 먼저 알리고 조명은 한 번만 시도한다. |
| P41–66 | **소스** T/gfx.c:45–73,125–157,165–190, T/gspgpu.c:156–197,208–227. 이중 gspInit/Exit는 참조 수로 맞지만 매핑·이벤트 스레드·프레임버퍼 실패를 전부 잡지 못한다. 첫 VBlank부터 멎을 수 있다. gone은 volatile일 뿐이다. 주 스레드만 쓰거나 원자 상태로 전달한다. |
| P78–85,105–142 | **위험** Down은 최초 한 점이다. 시간 변환 NULL·서비스 실패·가속 요청 실패를 구분한다. 최대 블록 탐색은 힙을 바꾸며 실제 동시 할당 가능량을 주지 않는다. 모델 미상은 core/src/verdict.rs:131–140의 보수적 처리를 유지한다. |
| P145–165 | **소스** §2의 조기 join 외에 우선순위·flush·setvbuf 실패가 사라진다. fseek의 signed long과 u32 위치는 큰 파일에 부족하다. fread 0만으로 EOF와 오류를 구분하지 못한다. §6의 직접 IPC를 쓴다. |
| P171–189, G84–108, probe/src/steps.rs:933–950 | **위험** 24비트, 평면, 화면과 같은 크기를 가정한다. 회전식은 맞지만 모드 전환 때 큐 완료 뒤에야 마지막 교체가 예약될 수도 있다. pending 확인 없이 바로 CPU로 덮으면 표시 중인 버퍼를 건드릴 수 있다(T/gfx.c:192–228,244–248, T/gspgpu.c:251–280). |
| P193–258 | **위험** 양의 frames/count, 곱셈 범위, 인덱스, 정지 완료를 호출자가 보장한다. 재할당 전 기존 메모리를 먼저 해제하고 Reset 전에 wave를 0으로 덮는다. 상태를 FREE로 강제하면 중복 등록 방어를 무력화한다(Q197–210). 한 소유자와 별도 완료 통지로 관리한다. |
| P231–249, S145–180 | **소스** H/ndsp/ndsp.h:66–71의 status는 일반 u8이다. 두 번 읽는 waiting은 일관된 스냅샷이 아니다. Q494–537은 syncCount 비교 뒤 잠그며 DONE 목록을 갱신한다. P의 무잠금 폴링과 Clear·재제출을 겹치지 않는다. 콜백에서 완료 번호를 원자적으로 전달한다. |
| W1–79, N250–269,304–320 | **소스** N257,306은 u16 주소를 4 B 길이로 전달한다. T/dsp.c:238–289는 요청한 길이를 그대로 보낸다. 4 B 저장 공간을 준비해야 한다. 패치도 pipe 결과·실제 읽은 길이·주소 변환 Result를 모두 검사하지 않는다. 포인터가 0이 아닌 것만으로 성공을 판정하지 않는다. |
| P270–321, S183–275 | **위험** §3의 위치·기한 오차 외에 명령 목록 시작 오프셋과 완료 바이트가 일치해야 한다. stop 실패를 버리는 close, 동작 중 버퍼 전체를 0으로 쓰는 quiet는 안전한 인계가 아니다. T/csnd.c:29–43,184–250에서 받은 mutex의 명시적 close가 보이지 않는다. 반복 개폐 때 핸들 누수를 점검한다. |
| P325–345 | **위험** 페이지 배수 크기와 4 B보다 큰 영역, 비순환 단기 녹음을 전제한다. T/mic.c:17–32,63–70의 끝 4 B는 위치다. 정지 전 읽은 위치는 최종 길이가 아니다. V14,31의 마이크 측정을 실제 양쪽 단자 출력으로 확대하지 않는다. |
| G27–65, G139–144 | **소스** 내장 자산은 probe/src/ui.rs:6–13에서 정렬된다. 외부 mesh는 헤더 정렬, solid+glass의 u32 넘침, 인덱스 상한, 삼각형 배수, 유한 좌표를 확인해야 한다. uniform 위치와 BufInfo_Add 실패를 검사한다(T/gpu/shaderProgram.c:110–115, citro3d/include/c3d/uniforms.h:15–20, C/buffers.c:11–23). |
| G37–42,55–72,110–119 | **위험** 초과 quad는 마지막 번호로 뭉개진다. 네 타깃 색·깊이는 약 3,686,400 B이고 VRAM 텍스처는 별도다(C/renderqueue.c:278–306). 모드별로 필요한 것만 할당한다. low_px는 빌린 포인터라 다음 프레임까지 유지해야 한다. 첫 업로드와 512×256 가장자리 패딩도 초기화한다. |
| G87–98,173, C/base.c:99–133,335–382 | **위험** Fini가 flags만 지우고 program 참조는 남길 수 있다. 같은 정적 주소로 재생성하면 프로그램 변경을 건너뛰거나 다른 주소면 이전 프로그램을 참조할 수 있다. 한 번 초기화해 길게 쓰고 수명을 맞춘다. |
| G145–188, probe/src/steps.rs:954–990 | **소스** views≤2, 모드와 타깃 일치가 전제다. 잘못된 views는 eye 밖을 읽는다. CPU 시간은 Begin 대기와 아래 업로드를 제외하며 GPU 시간은 직전 큐다. Begin 실패 0도 표본이 되고 첫 준비 화면이 섞이며 마지막 완료는 빠진다. g_tris도 눈 수·평면 도형을 제외한다. 제출·완료·표시를 따로 센다. |
| S48–98,278–354 | **위험** 호출을 별도 스레드에 넣어도 timeout이 IPC를 취소하지 않는다. 생성 후 live 대기 중 오류가 나면 Drop에서 다시 join한다. live는 채워 넣었다는 뜻이다. sure는 NDSP에서 즉시 true, CSND에서는 과거 active 한 번으로 유지된다. 실제 진행과 최근 오류를 별도로 둔다. |
| S145–180,233–273,330–334 | **소스** fed−waiting은 대략적인 완료 버퍼 수이고 CSND played는 시계 추정이다. u32 프레임 수는 약 36.5/25.1시간 후 돌아간다. 빈 큐 반복 관측을 여러 끊김으로 셀 수도 있다. → 64비트 누적과 상태 전이로 센다. |
| S358–428,618–667 | **위험** push 자체에 용량 검사가 없다. 남은 9,000쌍이 한 패킷의 변환 결과를 담는다는 전제다. 넘치면 UnsafeCell의 미소비 위치를 덮는다. 제삼자가 읽는 held도 서로 다른 시점의 값이다. → 단일 생산자·소비자, 매 쓰기 공간 제한과 잔여 보류, 관측값 범위 검사를 둔다. |
| S438–506,530–565,592–605,633–669 | **위험** 내장 패킷 헤더와 길이·샘플 수·디코더 반환값을 신뢰한다. 파일 경로의 일부 검사만으로는 부족하다. 위치 덧셈·슬라이스·최대 할당과 진행 여부를 확인한다. 읽기와 디코드를 한 스레드에 두면 카드 지연이 그대로 전파된다. |
| S600–620,670–685,693–725,761–784 | **소스** 우선순위 변경 실패 시 high만 바뀐다. 시작 대기와 Drop은 수초를 쓸 수 있다. 초기 미리 채운 무음·큐 잔량 때문에 애플리케이션 시계와 단자 시각이 다르다. 블록별 이어폰 이득은 이미 제출한 소리를 막지 못한다. busy는 IO와 선점까지 든 경과 시간 비율이다. |

## 처음 몇 초에 보이는 것

모두 **추정**이다(카드 읽기 5 MB/s로 계산하고, 앱 안쪽은 desk로 셌다). 실기에서 재면 이 표를 고친다.

| 어디서 | 얼마나 | 보이는 것 |
|---|---|---|
| Homebrew Launcher가 앱을 넘김 | 모름 | 시스템의 전환 화면 |
| Luma가 .3dsx의 코드와 자료 5.1 MB를 읽음 | 1.0초 | 검정 |
| libctru와 우리의 시작 | 0.1~0.2초 | 검정 |
| 여는 장면의 그림 묶음 623 KB를 읽음 | 0.15~0.25초 | 우리가 그린 검정 |
| 여는 장면과 소리 | main이 시작하고 0.3~0.6초 뒤부터 | 여는 장면 |
| 첫 쪽의 그림이 다 옴 | main이 시작하고 약 1.4초 뒤 | 여는 장면이 끝나면 플레이어 |

검정이 3초를 넘으면 잘못된 것이다. 묶음이 없거나 깨졌어도 빈 그림으로 넘어가고, 키를 누르면 기다리지 않는다. 9초를 서 있으면 자리가 `trouble.log`에 남는다.

## 실기에서만 알 수 있는 것

<a id="measured"></a>플레이어가 쓰이는 동안 스스로 재서 `/3ds/Fliptune/measured.log`에 켤 때마다 한 쪽씩 남긴다(`app/src/gauge.rs`). 곡 이름과 경로는 적지 않는다. 20초 뒤에 처음 쓰고, 10분까지는 1분마다, 그 뒤로는 5분마다, 끝날 때 한 번 더 같은 자리에 새로 쓴다. 32 KB가 차면 `measured.old`로 넘긴다.

| 줄 | 뜻 |
|---|---|
| `start, ms` | main이 시작하고 첫 그림, 첫 곡 목록, 첫 소리까지. 카드를 훑은 횟수와 걸린 시간(ms) |
| `a chosen song is heard after` | 곡을 고르고 소리가 날 때까지, 평균과 최대 |
| `buttons and pen` | 버튼이나 펜이 닿고 그것이 담긴 그림이 화면에 나오기 시작할 때까지. 닿기 직전에 본 때부터 세므로 실제보다 길면 길지 짧지 않다. 카드를 훑는 동안은 따로 센다. |
| `theme 0 play 3D` | 테마 번호, 쪽(서랍이면 물건 번호까지), 입체. 그림 수, 그림 하나에 주 스레드가 일한 시간(평균/최대), 칩이 그린 시간(평균/최대), 쉬지 않고 그려야 할 때 늦은 그림 수. `longest, picture 2: files 5.9, …`는 그 쪽이 열린 뒤 몇 번째 그림이 가장 오래 걸렸고 무엇에 썼는지다(`base/src/spent.rs`). `of it the sound`는 그 사이 소리 스레드가 가져간 몫 |
| `sound` | 끊김, 디코더가 그림보다 먼저 간 횟수, 놓친 조각, 출력을 다시 연 횟수, DSP의 가장 긴 답 |
| `FLAC 24/96` | 그 형식을 들은 시간과 디코더가 쓴 몫. 구형에서는 주 스레드가 끼어든 시간을 뺀다. |
| `card, read` 들 | 횟수, 평균, 최대, 읽은 양과 빠르기. `own files`는 앱 안의 파일(`.3dsx`면 역시 카드) |
| `film: chip, 854x480, …` | 영상 칩이 풀었다. 뒤의 `p4 p3 r2* r0`가 첫 대답들이다([VIDEO.md](VIDEO.md#new의-영상-칩-mvdc)). `p`가 1·3·4, `r`이 0·2 밖의 수이거나 `*`가 하나도 없으면 그 표가 틀린 것이다. New인데 `decoder`이면 칩을 못 썼다: 까닭은 `trouble.log`의 `film: video chip: 단계 번호`. 색(BT.709)과 854×480의 오른쪽 끝은 눈으로 본다 |
| `camera and film: Y2R busy` | 카메라와 영상이 변환기를 함께 청해 뒤의 것을 거절한 횟수(실기 미확인). T/y2r.c:11–35는 둘째 호출에 같은 세션을 바로 준다. `eye.c`가 양쪽의 초기화부터 종료까지 한 쪽에만 맡긴다. 둘 다 등록부터 확인한다(L/sysmodules/sm/source/services.c:152–193). |
| `microphone` | 마이크를 썼을 때만. 가장 조용했던 0.1초와 가장 컸던 0.1초의 크기(실효값, 32767이 끝), 가장 컸던 때 가운데 130 Hz 아래의 크기. 입김은 낮은 쪽이 대부분이고 본체의 스피커는 거기를 내지 못한다 |
| `memory` | 가장 적게 남았던 메모리 |
| `worker on core 0` | Worker가 실제로 얻은 코어, 걸음 수, 일이 있던 시간(ms). 그 가운데 앞의 스레드(소리·풀기·주)가 먼저 간 시간, 카드를 기다린 시간, 스스로 계산한 시간. 가장 긴 걸음과 그중 스스로 계산한 가장 긴 시간. 비디오가 도는 동안은 세지 않는다. `itself`가 `others`보다 훨씬 작으면 뒷일이 굶는 것이다 |
| `minutes` | 켜 둔, 꺼 둔, 덮어 둔 시간, HOME 때 소리를 닫는 데 걸린 시간, 배터리 칸이 바뀐 분 |
| `PC link` | PC 연결 요청과 인증을 마친 횟수, 종료 이유별 횟수. 연결 중에 HOME·덮개를 거친 뒤 다시 열리는지와 무선이 꺼진 경우는 실기 미확인이다. 열기·닫기 IPC에서 Worker가 멎어도 `a thread stands still: worker`로 남긴다. |

칩의 시간과 카드의 시간은 에뮬레이터에서 실제와 다르다. 다음은 아직 재지 않는다.

- 변경한 우선순위, 클록·L2 전후값, 콜백→Voice 지연, 최소 잔량을 기록한다. 계산 스레드의 FPSCR 복원과 짧은 벡터 결과를 가끔 스칼라 결과와 비교한다. 일치해도 모든 선점 상황의 증명은 아니다.
- HOME·전원·덮개 앞뒤에 훅 순서, 작업별 진행 번호, VBlank 카운터 차이, 조명 Result, 첫 DONE 시간을 기록한다. 관측을 위해 VBlank를 기다리지 않는다. LCD 실제 소등·깨짐은 사람이 확인한다.
- 이어폰 변화→정지 요청→마지막 응답 시간을 나눠 잰다. CSND 시작 오차와 재동기화 횟수도 남긴다. 단자 무음 5 ms·클릭·좌우 동기·볼륨 곡선은 외부 녹음으로 확인한다.
- 자연 발생한 읽기·쓰기·확장·flush의 겹침, 디렉터리 반환 수, 실패한 경로 길이만 집계한다. 충돌 없이 읽힌 사례가 독립 실행을 보장하지 않는다.
- 장면별 draw 수·명령량, 패드 중립·끝값, 센서 갱신, 덮기 전후 걸음 수를 집계한다. 실제 전력 차이는 동일 밝기·출력·부하로 장시간 비교한다.

### 14장 보충 · PC 잇기

L/sysmodules/sm/source/services.c:152–193, main.c:213–226에서 비차단은 자리가 꽉 찼을 때만 통한다. 등록되지 않았으면 같은 세션의 다음 요청까지 기다린다. T/ac.c:14–32, T/soc/soc_init.c:76–138, T/sslc.c:14–40에 따라 `link/ctr.c`가 ac:i·ac:u·soc:U·ssl:C 등록을 먼저 확인하고, SSLC 초기화가 실패해 참조 수만 돌아간 경우 남은 핸들도 닫는다. 등록 확인과 열기 사이의 서비스 종료, IPC 자체의 정지는 막지 못한다.

PC 쪽을 켠 동안에만 Worker가 AC 상태를 한 번씩 묻고 SOC에 4 KiB 정렬 1 MiB를 맡긴다. 서비스 자리가 없으면 기다리지 않는다. SSLC 난수 요청도 이 실에서만 한다. 연결을 닫을 때 TLS, 소켓, SOC, AC 순으로 돌려준다. SOC가 해제를 확인하지 못하면 메모리를 격리하고 재시도하지 않는다. 시스템 서비스 IPC 자체에는 커널이 제공하는 시간 제한이 없다. 다른 카드 작업과 같은 Worker 종료 한계 8초를 적용한다.

폴더 준비 20초, 검색 60초, TCP 10초, 인증 18초, 요청 25초, 1.1 무응답 45초. 소켓은 비차단이고 poll의 대기는 0이다. Worker는 최대 여덟 걸음 사이에 기존 일 한 걸음을 한다. HOME과 덮개는 번호만 올리고 다음 걸음에서 닫는다. 실기 동작은 미확인이다.

### 파일·연결·종료 재검토 기록

- SDMC 열기·폴더 읽기·이름 변경·삭제·남은 공간은 `app/csrc/card.c:22–106`과 T/fs.c:186–254,316–334,361–440,469–485,1835–1866을 대조했다. 한 아카이브 안에서만 이동하고 디렉터리보다 아카이브를 나중에 닫는다. 제거 뒤 서버 쪽 상태는 실기 미확인.
- `app/src/card.rs`의 `Handle::write`는 마지막 비어 있지 않은 조각에만 FLUSH와 UPDATE_TIME을 준다(H/services/fs.h:20–21, T/fs.c:1673–1692). 빈 파일은 크기 변경과 닫기만 한다. SDMC에 저장 데이터용 COMMIT을 추가하지 않았다(T/archive_dev.c:348–371,415–424,644–646,1287). FAT 자체의 내전원성은 보장하지 않는다.
- `shell/src/edits.rs:16–44,145–189`, `changes.rs`의 `rename`·`held`는 255 UTF-16 단위, 금지 문자, 점·공백 끝, 사용 중인 곡, 가사, 대소문자만 바뀐 이름과 재시도를 처리한다. 디렉터리·재생·다음 곡 핸들의 실제 공유 제한과 다른 카드에 같은 경로가 있는 경우는 미확인.
- `shell/src/drawn.rs:79–185`는 표지 목록과 한 달분을 읽는다. 쓰기는 `drawer/src/store.rs:547–571`, `transaction.rs:43–75,91–157`의 CRC와 준비 파일을 쓴다. 한 달 전체의 읽기와 일지 적용 중 이름 변경은 한 번에 여러 건이 될 수 있다.
- `shell/src/worker.rs:180–246,274–347`, `trade.rs:188–235`에서 우선순위와 남은 곡 길이를 확인했다. 읽기 3초·쓰기 8초 기준은 고음질 곡에서 더 짧아진다. `table/src/photos/{find,prints,film}.rs` 296·307·137행, `reader/{find,open,save}.rs` 268·531·63행과 `voice/write.rs:130–250`의 중단·마무리를 읽었다. 녹음의 16 KiB와 헤더 표시는 별도 단계다. 실제 지연 상한은 모른다.
- `app/src/pc.rs:91–199`와 `table/src/pc/{port,disk}.rs` 124–153·76–95행은 HOME·잠자기·덮개 번호와 쓰기 직전 허가를 확인한다. `link/src/files.rs:439–504`의 두 이동 사이에 끊으면 원본은 `.link-trash`, 새 파일은 `.link-parts`에 남는다. 자동 복귀 대신 전송을 다시 시도해야 한다. 같은 경로를 외부에서 동시 변경하는 상황까지 식별하지는 못한다.
- `app/src/crew.rs`의 `hire`·`dismiss`, `app/csrc/sys.c:361–393`과 T/thread.c:12–100을 대조했다. Worker는 128 KiB, 구형 코어 0, New 코어 2 거절 시 0이다. 실제 최소 잔량은 careful의 `stacks: main, voice, feeder, cook, worker, film, camera never used`로 본다. 호출 전체의 상한과 500회 실기 반복 후의 메모리·핸들 수는 확인하지 못했다.
- `tools/stamp.py:13–40`의 적재 영역 식별자를 `app/src/os.rs:63–76,142`에서 다시 읽는다. `life.rs`의 `draw`·`last_words`는 첫 실패에 명령을 적고 최종 실패에 다음 실행 단계를 쓴 뒤 화면에 안내한다. 다시 그려지면 시작 때의 단계를 복원한다. 잠든 카드·제거된 카드·꽉 찬 카드에서는 로그 자체도 없을 수 있다.
- HB:46,74–75,117–118,167–168과 `tools/cia/rsf.py:12–31`에 ac:u·soc:U·ssl:C가 있다. T/soc/soc_init.c:76–138, H/services/soc.h:98–111, F/platform.cpp:289–295,790에 맞춰 정렬과 반환 순서를 확인했다. T/sslc.c:216–229가 난수 공급원이다. `tools/align/net.c`는 대역으로 500회 확인한다. 두 기종·두 실행 방식의 허가와 재접속은 실기 미확인.
- careful `1ae4c969`의 ARM 역어셈블에서 앞 15개 명령의 push·vpush·즉시값 SP 감소와 직접 bl·blx 경로만 합산한 추정치는 Main 94,288/131,072 B, Voice 13,800/16,384 B, Worker 21,072/131,072 B였다. 사진 인화 작업에서 따로 10,872 B, mbedTLS의 GCC .su 한 함수 최대 416 B였다. 간접 호출·재귀·동적 할당·예외를 포함한 상한이 아니며 특히 Voice의 남은 양은 실기 확인이 필요하다.
- 같은 ELF에서 `tools/cia/rsf.py`가 ac:u·soc:U·ssl:C와 AC·NWM·socket·SSL·PS를 넣었고, `tools/stamp.py` 재계산 뒤 ELF 바이트가 같았다. CIA 설치·실기 시험은 하지 않았다. PC를 제외한 모든 페이지의 500회 반복과 표지 파일을 외부에서 바꾸는 모든 순서도 시험하지 못했다.

### 800점의 그림 비용 추정

위 화면 한 장을 예제에서 센 수다. 같은 구도에서 가로 표본만 두 배가 될 때 §8의 96,000점당 0.47 ms로 혼합 비용만 계산했다. 칠하는 겹은 모두 세고, 지우기·값 읽기·전송·글자 풀기·명령 제출은 넣지 않았다. 전후 두 실행의 실측 시간이 아니며, 실기에서 한 장에 걸린 시간은 measured.log에서 확인한다.

| 예제·장면 | 800점에서 센 논리 화소 | 위 화면 400점 → 800점 |
|---|---:|---:|
| photos c-large | 269,040 | 1.32 → 2.63 ms |
| photos c-close | 288,240 | 1.41 → 2.82 ms |
| reader comic | 324,960 | 1.59 → 3.18 ms |
| reader comic-large | 335,520 | 1.64 → 3.29 ms |
| reader page (한국어, 바탕) | 275,967 | 1.35 → 2.70 ms |
| reader page (영어, 바탕) | 282,562 | 1.38 → 2.77 ms |

사진의 확대 조각은 전후 모두 256×256 RGB565 열 장이다. 원본의 세로가 256점을 넘는 조각은 512점까지 받아 출력점 중심에서 두 줄을 섞는다. 돌아간 사진은 축을 바꾼다. 만화·쪽 파일의 그림 한 장은 확대 전 512×1024 또는 1024×512 이내로 잡아 확대판 2 MiB를 더해도 기존 3 MiB 안에 든다. 책의 글자 머리와 캐시는 FONTS.md 참조.

### 옆 본체와 UDS (검사용만)

- 설치판 서비스 목록은 app/app.rsf의 빈칸에 tools/cia/rsf.py가 채운다. nwm::UDS → nwm, ndm:u → ndm은 이미 표에 있다. Luma3DS a50bf16의 sysmodules/loader/source/hbldr.c도 둘 다 허용한다. Luma의 k11_extension/source/svc/SendSyncRequest.c는 Rosalina 네트워크를 쓴 뒤 NDM 들어가기와 나가기에 성공만 답할 수 있다. 그래서 모드를 다시 확인한다. 앱에서 무선 설정을 바꾸지 않는다.
- libctru 2.7.0 services/uds.c의 udsInit은 ndm:u에서 근거리 통신을 전용으로 잡고 nwm::UDS를 연다. 이름은 매번 두 단어(10자 이내)를 명시한다. 본체 설정 이름을 쓰지 않는다. 서비스 자체가 쓰는 기기 식별자(UDS 친구 코드 시드와 MAC)는 익명화되지 않는다. [예제](https://raw.githubusercontent.com/devkitPro/3ds-examples/master/network/uds/source/uds.c)와 같이 4 KiB 경계의 보통 메모리 12 KiB를 공유하고 0x2e30바이트를 수신에 준다. 검색은 16 KiB, 송수신은 32바이트 경계에서 끝을 4바이트로 맞춘다. 닫기는 호스트 해체 또는 참가 해제 → 바인드 해제 → UDS 종료 → NDM 반납이다. 종료 실패 때는 그 메모리를 다시 쓰지 않고 다음 열기도 거부한다(app/csrc/uds.patch).
- §14의 동기 IPC와 같다. 작업 스레드 하나가 열고 닫는다. 이벤트를 기다리지 않는다. 한 번에 검색 한 번 또는 최대 네 조각을 읽고 두 조각을 보낸다. 가만히 있을 때는 50 ms마다, 조각은 4 ms 뒤에 다시 보고 상태와 생존 확인은 1초마다다. 손을 대지 않은 30분과 상대의 응답이 없는 25초를 구별한다. 구형에서 1 KiB의 SHA-256은 LINK.md 추정으로 0.13~0.22 ms다. 한 방향에 초당 250조각이면 약 3~6%다. 송신 앞에서 한 번에 계산하는 합, PNG 읽고 쓰기, IPC, 전파 지연, 실제 부하는 별도다. 음악의 여유를 쓰기마다 확인하고 중단 신호도 다시 본다.
- **보류 근거**. HOME·잠자기·덮개 훅은 세대만 바꾼다. 카드가 4.8초 막히거나 검색·참가 IPC 중이거나 서랍 일지를 복구 중이면 작업 스레드가 다음 걸음에서 닫기 전에 APT가 멈춰 세울 수 있다. 훅에서 기다리거나 다른 스레드가 그 핸들을 빼앗아 닫으면 안전하지 않다. [Azahar의 NDM](https://github.com/azahar-emu/azahar/blob/master/src/core/hle/service/ndm/ndm_u.cpp)은 전용 모드 전환을 흉내만 낸다. [UDS 종료](https://github.com/azahar-emu/azahar/blob/master/src/core/hle/service/nwm/nwm_uds.cpp)도 에뮬레이터 내부의 큐와 매핑만 버린다. HOME과 절전이 그 사이에 무사한지는 구형과 New의 실물로 확인해야 한다. 일반 빌드에는 드라이버를 링크하지 않고 서랍의 MADE에도 넣지 않는다.

### 한 버튼 이어폰의 입력 확인

[PowerA의 3DS용 사용 설명](https://www.powera.com/en-gb/support-articles/nintendo-product-support/nintendo-ds-support/how-do-i-setup-and-use-the-stereo-chat-headset-for-nintendo-3ds/)에 맞춰 한 번은 재생·일시 정지, 두 번은 다음 곡, 세 번은 이전 곡으로 처리한다. 별도 볼륨 키와 제조사 전용 디지털 리모컨은 대상에서 제외했다.

[Sound3DS가 확인한 코덱 동작](https://github.com/PeppiDev/sound3ds/blob/4496caddbf7f1ee842830101be6e5568ea779d3f/source/headset.c)을 참고했다. 연결이 1초 유지된 뒤 0쪽 0x43의 감지 기능을 필요할 때만 켠다. 100쪽 0x2C의 비트 1로 눌림을 읽는다. 종료할 때 직접 바꾼 설정만 복원한다. 110 ms 이상 뗀 상태에서 시작하며 22 ms 미만 접촉과 1초 이상 누름, 4회 이상의 연타는 동작으로 보내지 않는다. 마지막으로 뗀 뒤 405 ms가 지나면 묶음을 확정한다. 입력 확인 간격이 180 ms를 넘거나 곡과 재생 상태가 다른 조작으로 바뀌면 진행 중인 묶음을 취소한다.

마이크 선에 전압을 공급하기 위해 [libctru의 mic 서비스](https://github.com/devkitPro/libctru/blob/master/libctru/source/services/mic.c)로 4 KiB 임시 버퍼에 순환 입력을 받는다. 리모컨은 이 버퍼를 읽거나 파일·네트워크로 내보내지 않는다. 종료할 때 메모리를 지우고 반납한다. 녹음기의 별도 버퍼와 섞이지 않게 한쪽을 닫고 다른 쪽을 연다. HOME·절전·분리·설정 해제 때도 닫는다.

CIA는 서비스 목록에 `cdc:CHK`를 포함한다. [Luma3DS의 홈브루 실행 환경](https://github.com/LumaTeam/Luma3DS/blob/master/sysmodules/loader/source/hbldr.c)에 따라 3DSX에서 이 서비스를 사용할 수 없을 수 있다. 서비스 호출이 실패하면 음악 재생과 분리 감지는 그대로 두고 리모컨만 쓸 수 없다고 알린다. 실물 3DS에서 단자의 전기적 특성, 배터리 영향, 닫은 상태의 마이크 동작과 서비스 지연을 따로 확인할 필요가 있다.

## PC connection on Old and New 3DS

Run the current Windows companion on the same LAN. Keep its invitation open
while connecting. If possible try a saved pairing too. A network failure or
timeout adds a numbered stage and signed status to the execution log. No
address, invitation or pairing key is included. The number identifies the
last stage reached, not necessarily the cause.

| Stage | Last operation |
| --- | --- |
| 1–4 | service lookup, wireless status, SOC startup, local address |
| 5–6 | LAN ready (discovery), or LAN changed |
| 7–9 | socket creation, connect, poll |
| 10–12 | SO_ERROR, peer confirmation, established TCP |

After a writable poll, some systems still return a raw -26 for SO_ERROR
([libctru issue 412](https://github.com/devkitPro/libctru/issues/412)).
Confirm the selected endpoint on the same nonblocking socket. Pending
results are subject to the original deadline and cancellation. TLS and
the pairing approval flow are unchanged.
