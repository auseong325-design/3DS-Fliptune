// SPDX-License-Identifier: GPL-3.0-only
//! The check itself. Each step fills in its part of the report; none of them waits for ever.
use crate::{
    cut, journal,
    snd::{self, clip, close, open, raw, Clip, Dec, Player, Voice},
    sys::*,
    ui::*,
};
use alloc::{
    boxed::Box,
    format,
    string::{String, ToString},
    sync::Arc,
    vec,
    vec::Vec,
};
use core::{
    ffi::c_void,
    sync::atomic::{AtomicBool, AtomicU32, Ordering::*},
};
use fliptune_core::{
    listen::{hear_two, Heard},
    resample::Resampler,
    stats::{Crc, Times},
    tone::Tone,
    verdict::*,
    MIC_RATE,
};

pub const NAMES: [&str; 8] = ["기기", "카드", "소리", "디코더", "화면", "함께", "이어폰 · 덮개 · HOME", "결과 저장"];
pub const TMP: &str = "sdmc:/3ds/fliptune-check/test.tmp";
pub struct Job {
    pub ui: Ui,
    pub r: Report,
    pub stuck: Vec<String>,
    pub card: bool,
    pub fixed: bool,
    pub path: String,
    pub saved: u64,
}

/// How long to wait for hands. The stand-in build has none to wait for.
const PATIENCE: f32 = if cfg!(feature = "sim") { 6000.0 } else { 90_000.0 };
const FLAT: Scene = Scene { stereo: false, wide: false, copies: 1, layers: 0 };
fn job(s: Scene) -> GpuJob {
    GpuJob { views: 1 + s.stereo as i32, copies: s.copies as i32, layers: s.layers as i32, wide: s.wide as i32 }
}

impl Job {
    /// Runs one part unless it is the one that never came back last time. What is known by then goes to the card every few seconds:
    /// if the console has to be switched off by force, only the last part is missing.
    fn part(&mut self, name: &str, f: impl FnOnce(&mut Job)) -> bool {
        if self.halted() {
            return false;
        }
        if self.left_out(name) {
            self.why(&format!("{}: 지난번에 여기서 멈춰서 건너뜀", title(name)));
            return false;
        }
        if since(self.saved) > 3000.0 {
            self.save_now(false);
        } // by now the part before this one has put its numbers in
        journal::begin(name);
        f(self);
        if !snd::all_back() {
            journal::stuck(name);
            self.r.lost.push(name.into())
        } // left out next time as well
        journal::end(name);
        true
    }
    fn why(&mut self, s: &str) {
        if !self.r.why.iter().any(|x| x == s) {
            self.r.why.push(s.into())
        }
    }
    /// Something is left out: say so on the screen, long enough to be read. The result has it from `why`.
    fn tell(&mut self, head: &str, why: &str) {
        self.ui.pic = Pic::Reel;
        self.ui.say(&format!("{head} 건너뛰어요"), why);
        self.ui.wait(if cfg!(feature = "sim") { 1500.0 } else { 4500.0 }, || false);
    }
    fn left_out(&self, name: &str) -> bool {
        self.stuck.iter().any(|s| s == name)
    }
    /// Nothing new is begun: the user wants to see the result, the system wants us to go, or something never answered.
    /// In the last case the rest waits for the next start, when the console is fresh again and that step is left out.
    fn halted(&self) -> bool {
        cut() || self.ui.quit || !snd::all_back()
    }
    /// The high speed, where it exists and was seen to work.
    fn quick(&self) -> bool {
        self.r.device.new() && (cfg!(feature = "sim") || self.r.device.fast > 1.3)
    }

    // ------------------------------------------------------------ 1. the machine
    pub fn device(&mut self) {
        self.ui.begin(0);
        self.ui
            .say("기기를 살펴봐요", "그냥 두면 돼요. 3~5분 걸려요.\n음악 파일은 필요 없고, 아무 데로도 보내지 않아요.");
        self.ui.tick();
        let mut s = SysInfo::default();
        unsafe { p_sysinfo(&mut s) }
        #[cfg(feature = "sim")]
        sim::script(&mut s);
        let d = &mut self.r.device;
        *d = Device {
            model: s.model,
            is_new: s.is_new,
            region: s.region,
            kernel: s.kernel,
            luma: s.luma,
            homebrew: s.homebrew != 0,
            memtype: s.memtype,
            app_total: s.app_total,
            app_free: s.app_free,
            heap: s.heap_block,
            linear: s.linear_block,
            vram: s.vram_free,
            battery: s.battery,
            charging: s.charging,
            ..Device::default()
        };
        let name = d.name();
        let new = d.new();
        self.ui.note(0, name);
        self.part("speed", |j| {
            unsafe { p_speedup(false) }
            let base = churn(300);
            if new {
                unsafe { p_speedup(true) }
                sleep(30);
                j.r.device.fast = churn(300) / base;
                unsafe { p_speedup(false) }
            } else {
                j.r.device.fast = 1.0
            }
            j.ui.tick();
            j.r.device.core1_share = unsafe { p_core1(30) };
            if j.r.device.core1_share > 0 {
                j.r.device.core1 = elsewhere(1) / base
            }
            j.ui.tick();
            if new {
                j.r.device.core2 = elsewhere(2) / base
            }
        });
        self.ui.end(0, Tick::Ok, name);
    }

    // ------------------------------------------------------------ 2. the card, with a file of our own that is removed at the end
    pub fn card(&mut self) {
        self.ui.begin(1);
        self.ui
            .say("카드를 재요", "시험용 파일을 쓰고 다시 읽어요.\n끝나면 지워요. 카드에 있던 파일은 건드리지 않아요.");
        self.ui.tick();
        if !self.card {
            self.r.card.same = Mark::Bad;
            self.r.card.code = -1;
            self.ui.end(1, Tick::Bad, "폴더를 만들지 못함");
            return;
        }
        let ran = self.part("card", |j| {
            let (mut w, mut r) = (Times::with(400), Times::with(400));
            let (mut a, mut b) = (Crc::default(), Crc::default());
            let mut total = 0u32;
            let mut block = vec![0u8; 32768];
            let all: u32 = CODECS.iter().map(|&k| raw(k).len() as u32).sum();
            let c = &mut j.r.card;
            let f = unsafe { p_open(journal::c(TMP).as_ptr(), journal::c("wb").as_ptr()) };
            if f.is_null() {
                c.same = Mark::Bad;
                c.code = -2;
                return;
            }
            for k in CODECS {
                for part in raw(k).chunks(32768) {
                    block[..part.len()].copy_from_slice(part);
                    a.add(part);
                    let t = now();
                    let n = unsafe { p_write(f, block.as_ptr(), part.len() as u32) };
                    w.add(since(t));
                    total += part.len() as u32;
                    if n != part.len() as i32 {
                        c.code = -3;
                        break;
                    }
                    if total / 32768 % 6 == 0 {
                        j.ui.note(1, &format!("쓰기 {}%", total as u64 * 100 / all as u64))
                    }
                    if !j.ui.tick() {
                        break;
                    }
                }
            }
            let t = now();
            if !unsafe { p_close(f) } && c.code == 0 {
                c.code = -4
            }
            let shut = since(t);
            c.write = total as f32 / 1.024 / (w.0.iter().sum::<f32>() + shut).max(1.0);
            c.worst_write = w.max().max(shut);
            if c.code != 0 || cut() {
                c.same = if c.code != 0 { Mark::Bad } else { Mark::Skip };
                return;
            }
            let f = unsafe { p_open(journal::c(TMP).as_ptr(), journal::c("rb").as_ptr()) };
            if f.is_null() {
                c.same = Mark::Bad;
                c.code = -5;
                return;
            }
            let mut got = 0u32;
            loop {
                let t = now();
                let n = unsafe { p_read(f, block.as_mut_ptr(), 32768) };
                if n <= 0 {
                    break;
                }
                r.add(since(t));
                b.add(&block[..n as usize]);
                got += n as u32;
                if !j.ui.tick() {
                    break;
                }
            }
            unsafe {
                p_close(f);
            }
            c.read = got as f32 / 1.024 / r.0.iter().sum::<f32>().max(1.0);
            c.worst_read = r.max();
            c.same = if cut() { Mark::Skip } else { Mark::of(got == total && a.done() == b.done()) };
            if c.same == Mark::Bad {
                c.code = -6
            }
        });
        let c = &self.r.card;
        let (t, n) = match c.same {
            Mark::Ok => (Tick::Ok, format!("쓰기 {:.1} · 읽기 {:.1} MB/s", c.write / 1024.0, c.read / 1024.0)),
            Mark::Bad => (Tick::Bad, String::from("쓰거나 읽지 못함")),
            _ => (Tick::Skip, String::from(if ran { "" } else { "건너뜀" })),
        };
        self.ui.end(1, t, &n);
    }

    // ------------------------------------------------------------ 3. each way out, heard by the microphone
    pub fn sound(&mut self) {
        self.ui.begin(2);
        let mut mic = true;
        EARS.store(false, Relaxed);
        if headset() == 1 {
            self.ui.pic = Pic::Pull;
            self.ui.say("이어폰을 빼 주세요", "스피커 소리를 이 기기의 마이크로 들어 볼 거예요. 빼면 저절로 이어져요.");
            self.ui.hint = "B 이어폰 꽂은 채로 넘어가기".into();
            expect(Want::Pull);
            mic = self.ui.wait(40_000.0, || headset() != 1 || skip());
            if headset() == 1 {
                mic = false;
                self.why("스피커 소리: 이어폰이 꽂혀 있었음")
            }
        }
        if mic && volume() == 0 && !cut() {
            self.ui.pic = Pic::Reel;
            self.ui.say("음량을 조금 올려 주세요", "옆의 음량 조절을 반쯤 올리면 저절로 이어져요.");
            self.ui.hint = "B 그냥 넘어가기".into();
            mic = self.ui.wait(40_000.0, || volume() > 8 || skip()) && volume() > 0;
            if !mic {
                self.why("스피커 소리: 음량이 0이었음")
            }
        }
        self.ui.pic = Pic::Reel;
        self.ui.hint.clear();
        for (i, o) in [Out::Open, Out::Csnd].into_iter().enumerate() {
            let mut s = Sound::new(o);
            mic &= !ears();
            if self.halted() {
                self.r.sounds.push(s);
                continue;
            }
            self.ui.say(
                &format!("소리 · {}", o.word()),
                if mic {
                    "낮고 짧은 삐 소리가 나요. 이 기기가 마이크로 스스로 들어요. 잠깐 조용히 해 주세요."
                } else {
                    "이어폰이 꽂혀 있거나 음량이 없어서, 소리 없이 열리고 닫히는지만 봐요."
                },
            );
            self.ui.note(2, o.word());
            let ran = self.part(["out-open", "out-csnd"][i], |j| one_output(j, &mut s, mic));
            if !ran && !self.halted() {
                s.open = Mark::Bad;
                s.code = snd::HUNG
            }
            self.r.sounds.push(s);
        }
        let (n, m) = match self.r.output() {
            Some(o) => (Tick::Ok, format!("{} 통과", o.word())),
            None if self.r.sounds.iter().any(|s| self.r.sound(s.out) == Mark::Skip) => (
                Tick::Skip,
                if self.r.sounds.iter().any(|s| s.one_side()) { "한쪽만 들림" } else { "재지 않음" }.into(),
            ),
            None => (Tick::Bad, "통과한 출력 없음".into()),
        };
        self.ui.end(2, n, &m);
    }

    /// The output later steps play through: the recommended one, or whichever opened, ran, stopped and opened again.
    /// What the microphone thought of it is no reason to leave the rest of the check out: it may be wrong, and the numbers to come do not need it.
    fn voice(&self) -> Option<Out> {
        self.r.output().or_else(|| {
            let good = |bad: bool| {
                self.r
                    .sounds
                    .iter()
                    .find(|s| s.open == Mark::Ok && s.again == Mark::Ok && (bad || s.mark() != Mark::Bad))
                    .map(|s| s.out)
            };
            good(false).or_else(|| good(true))
        })
    }

    // ------------------------------------------------------------ 4. decoders, from memory, nothing else going on
    pub fn decoders(&mut self) {
        self.ui.begin(3);
        let (new, quick) = (self.r.device.new(), self.quick());
        for &c in world::songs() {
            self.ui
                .say(&format!("{} 풀어 보기", c.word()), "6초짜리 곡을 얼마나 빨리 푸는지 재요. 소리는 나지 않아요.");
            self.ui.note(3, c.word());
            let mut d = Decode {
                codec: c,
                ok: Mark::Skip,
                code: 0,
                base: 0.0,
                fast: 0.0,
                worst: 0.0,
                convert: 0.0,
                fixed: 0.0,
            };
            let ran = self.part(&format!("decode-{}", c as u8), |j| {
                // a speed counts only when the sound that came out was the right one
                let a = bench(j, c, false);
                d.ok = a.ok;
                d.code = a.code;
                if a.ok == Mark::Ok {
                    d.base = a.times;
                    d.worst = a.worst
                }
                if c == Codec::HeAac && !cut() {
                    let f = bench(j, c, true);
                    match f.ok {
                        Mark::Ok => {
                            d.fixed = f.times;
                            if f.times > d.base * 1.03 {
                                j.fixed = true;
                                d.worst = f.worst;
                                d.ok = Mark::Ok
                            }
                        }
                        Mark::Bad => d.fixed = -1.0,
                        _ => {}
                    }
                }
                if quick && !cut() && d.ok == Mark::Ok {
                    unsafe { p_speedup(true) }
                    sleep(30);
                    let f = bench(j, c, c == Codec::HeAac && j.fixed);
                    unsafe { p_speedup(false) }
                    match f.ok {
                        Mark::Ok => d.fast = f.times,
                        Mark::Bad => {
                            d.ok = Mark::Bad;
                            d.code = f.code
                        }
                        _ => {}
                    }
                } else if !new {
                    d.fast = d.base.max(d.fixed)
                }
                if !cut() {
                    d.convert = convert(clip(c).rate as f64)
                }
            });
            if !ran && !self.halted() {
                d.ok = Mark::Bad;
                d.code = -99
            }
            if ran || self.left_out(&format!("decode-{}", c as u8)) {
                self.r.decodes.push(d)
            }
            if self.halted() {
                break;
            }
        }
        let bad = self.r.decodes.iter().filter(|d| d.ok == Mark::Bad).count();
        let (t, n) = if self.r.decodes.len() < world::songs().len() {
            (Tick::Skip, String::new())
        } else if bad > 0 {
            (Tick::Bad, format!("{bad}가지 실패"))
        } else {
            let m = self.r.decodes.iter().map(|d| d.base.max(d.fixed)).fold(99.0, f32::min);
            (if m >= 1.0 { Tick::Ok } else { Tick::Bad }, format!("가장 느린 것이 실시간의 {m:.1}배"))
        };
        self.ui.end(3, t, &n);
    }

    // ------------------------------------------------------------ 5. pictures of growing weight
    pub fn pictures(&mut self) {
        self.ui.begin(4);
        let d = &self.r.device;
        let (deep, wide) = (d.deep(), d.wide());
        let s = |copies, layers| Scene { stereo: deep, wide: false, copies, layers };
        let mut list = vec![FLAT];
        if deep {
            list.push(s(1, 0))
        }
        list.extend([s(1, 2), s(2, 0), s(4, 0)]);
        if wide {
            list.push(Scene { wide: true, ..FLAT })
        }
        if world::songs().len() < 4 {
            list.truncate(2)
        }
        self.ui.say("화면을 그려 봐요", "카세트를 여러 방법으로 그리면서 걸린 시간을 재요.");
        self.ui.draw_low();
        let ran = self.part("pictures", |j| {
            if !stage(j, true) {
                return;
            }
            for (i, &sc) in list.iter().enumerate() {
                j.ui.note(4, &format!("{} ({}/{})", sc.word(), i + 1, list.len()));
                if !j.ui.tick() {
                    break;
                }
                // what cannot keep 60 is drawn again at 30, not assumed
                for half in [false, true] {
                    let Some(p) = watch(j, sc, half, 2000.0) else { break };
                    j.r.pictures.push(p);
                    if p.kept() {
                        break;
                    }
                }
            }
            stage(j, false);
        });
        let (t, n) = match self.r.picture() {
            Some((s, half, _)) => (Tick::Ok, format!("{} · {}장", s.word(), if half { 30 } else { 60 })),
            None if self.r.pictures.is_empty() => (
                if self.halted() || !ran { Tick::Skip } else { Tick::Bad },
                if ran && !self.halted() { "열지 못함" } else { "건너뜀" }.into(),
            ),
            None => (Tick::Bad, "30장도 버거움".into()),
        };
        self.ui.end(4, t, &n);
    }

    // ------------------------------------------------------------ 6. everything at once, as the player would
    pub fn together(&mut self) {
        self.ui.begin(5);
        if self.halted() {
            self.ui.end(5, Tick::Skip, "건너뜀");
            return;
        }
        let Some(out) = self.voice() else {
            self.ui.end(5, Tick::Skip, "쓸 수 있는 출력이 없음");
            return;
        };
        // pictures that could not be drawn alone are not tried with music
        let Some((first, half, _)) = self.r.picture() else {
            self.ui.end(5, Tick::Skip, "그릴 화면이 없음");
            return;
        };
        let quick = self.quick();
        self.ui.say("모두 함께", "곡을 들려주면서 화면도 그려요.");
        self.ui.draw_low();
        let mut at = 0u32;
        for (i, c) in CODECS.into_iter().enumerate() {
            let file = (self.r.card.same == Mark::Ok).then_some((TMP, at));
            at += raw(c).len() as u32;
            if self.halted()
                || !world::songs().contains(&c)
                || self.r.decodes.iter().any(|d| d.codec == c && d.ok == Mark::Bad)
            {
                continue;
            }
            self.part(&format!("together-{i}"), |j| {
                if !stage(j, true) {
                    return;
                }
                // as it would be used; the same at the high speed; and the lightest there is, before calling a file too heavy
                let mut tries = vec![(false, first, half)];
                if quick {
                    tries.push((true, first, half))
                }
                if first.stereo || !half {
                    tries.push((quick, FLAT, true))
                }
                for (fast, sc, half) in tries {
                    j.ui.note(5, &format!("{}{}", c.word(), if fast { " · 빠른 속도" } else { "" }));
                    if !j.ui.tick() {
                        break;
                    }
                    unsafe { p_speedup(fast) }
                    let t = play_and_draw(j, out, c, file, fast, sc, half);
                    unsafe { p_speedup(false) }
                    j.r.together.push(t);
                    if t.ok != Mark::Bad || t.code != 0 || cut() {
                        break;
                    }
                }
                stage(j, false);
            });
        }
        let pick = |l: Load| -> Vec<&'static str> {
            CODECS.iter().filter(|&&c| self.r.load(c) == l).map(|c| c.word()).collect()
        };
        let (heavy, error, unknown) = (pick(Load::Heavy), pick(Load::Error), pick(Load::Unknown).len());
        let (t, n) = if self.r.together.is_empty() {
            (Tick::Skip, String::from("재지 않음"))
        } else if !error.is_empty() {
            (Tick::Bad, format!("{} 오류", error.join(", ")))
        } else if !heavy.is_empty() {
            (Tick::Bad, format!("{} 끊김", heavy.join(", ")))
        } else if unknown > 0 {
            (Tick::Skip, format!("{unknown}가지는 재지 않음"))
        } else {
            (Tick::Ok, String::from("끊김 없음"))
        };
        self.ui.end(5, t, &n);
    }

    // ------------------------------------------------------------ 7. the hands-on part: headphones, lid, HOME
    pub fn moves(&mut self) {
        self.ui.begin(6);
        let lid = self.r.device.lid();
        let shut_word = if lid { "덮어" } else { "잠자기 스위치를 밀어" };
        let out = self.voice();
        unsafe { p_allow_sleep(false) }
        if self.halted() {
            self.ui.end(6, Tick::Skip, if cut() { "그만둠" } else { "건너뜀" });
            return;
        }
        // whatever comes in these three, the numbers so far are on the card. The song that never came back in the step before is not tried in the dark
        self.save_now(false);
        let song =
            self.r.decodes.iter().any(|d| d.codec == Codec::Mp3 && d.ok == Mark::Ok) && !self.left_out("together-0");
        match out {
            Some(o) if song => {
                if !self.part("lid", |j| lid_part(j, o, shut_word)) && !self.halted() {
                    self.tell("이어폰 시험을", "지난번에 여기서 멈췄어요. 그 부분만 빼고 이어서 해요.")
                }
            }
            Some(_) => {
                self.why("이어폰과 덮개: 들려줄 곡이 없음");
                self.tell("이어폰 시험을", "들려줄 곡을 풀지 못했어요.")
            }
            None => {
                self.why("이어폰과 덮개: 소리를 낼 수 있는 출력이 없음");
                self.tell("이어폰 시험을", "소리를 낼 수 있는 출력이 없었어요.")
            }
        }
        unsafe {
            p_light(true);
            p_allow_sleep(false)
        }
        if cut() || self.ui.quit {
            self.ui.end(6, Tick::Skip, "그만둠");
            return;
        }
        self.save_now(false);
        if !self.part("sleep", |j| sleep_part(j, out, shut_word)) && !self.halted() {
            self.tell("잠들기 시험을", "지난번에 여기서 멈췄어요. 그 부분만 빼고 이어서 해요.")
        }
        unsafe {
            p_light(true);
            p_allow_sleep(false)
        }
        if !self.halted() {
            self.save_now(false);
        }
        if !self.part("home", |j| home_part(j, out)) && !self.halted() {
            self.tell("HOME 시험을", "지난번에 여기서 멈췄어요. 그 부분만 빼고 이어서 해요.")
        }
        unsafe { p_allow_home(false) }
        let m = &self.r.moves;
        let all = [m.plug, m.shut, m.dark, m.pull, m.slept, m.woke, m.after.mark, m.home, m.home_after.mark];
        let bad = all.iter().filter(|&&x| x == Mark::Bad).count();
        let skipped = all.iter().filter(|&&x| x == Mark::Skip).count();
        let (t, n) = if bad > 0 {
            (Tick::Bad, format!("{bad}가지 실패"))
        } else if skipped == all.len() {
            (Tick::Skip, "재지 않음".into())
        } else if skipped > 0 {
            (Tick::Ok, format!("통과 · {skipped}가지는 재지 않음"))
        } else {
            (Tick::Ok, "모두 통과".to_string())
        };
        self.ui.end(6, t, &n);
    }

    // ------------------------------------------------------------ 8. the result
    pub fn save_now(&mut self, over: bool) -> bool {
        self.saved = now();
        self.r.early = !over;
        self.r.seconds = self.ui.seconds();
        self.r.stuck = self.stuck.clone();
        self.card && journal::replace(&self.path, ("\u{feff}".to_string() + &self.r.text()).as_bytes())
    }
    /// Writes everything down first; the screens come after, if there still are any.
    pub fn finish(&mut self) {
        if !self.ui.quit {
            self.ui.begin(7);
            self.ui.say("거의 다 됐어요", "결과를 저장해요.")
        }
        let clean = settle(1500.0);
        let ok = self.save_now(true);
        if self.card && clean {
            unsafe {
                p_remove(journal::c(TMP).as_ptr());
            }
        }
        journal::finish(&self.stuck, &self.r.lost);
        if self.ui.quit {
            return;
        }
        // with something still hanging, the only way out is the power button: the HOME menu and sleep would wait for it as well
        self.ui.end(7, if ok { Tick::Ok } else { Tick::Bad }, if ok { "카드에 저장함" } else { "저장하지 못함" });
        unsafe {
            p_allow_home(clean);
            p_allow_sleep(clean)
        }
        let c = &mut self.ui.top;
        c.paper(asset!("top.565"));
        c.text(&F14, 34, 34, "이 3DS의 결과", INK);
        c.right(&F11, 370, 37, self.r.device.name(), GRAY);
        let mut y = 62;
        for (n, v) in [
            ("추천 출력", self.r.say_output()),
            ("추천 화면", self.r.say_picture()),
            ("덮고 듣기", self.r.say_lid()),
            ("다녀온 뒤", self.r.say_back()),
            ("주의할 파일", self.r.say_files()),
        ] {
            c.text(&F11B, 34, y, n, BLUE);
            let e = c.lines(&F11, 112, y, 256, 16, &v, INK);
            y = (y + 22).max(e + 6)
        }
        let mut extra = String::new();
        if !clean {
            extra.push_str("답이 없는 부분이 있어서 나머지는 재지 않았어요. 전원을 길게 눌러 끈 뒤 다시 열면, 그 부분을 건너뛰고 모두 재요. ")
        }
        if self.r.sim {
            extra.push_str("흉내 판이라 실제 기록이 아니에요. ")
        }
        if !self.r.why.is_empty() && clean {
            extra.push_str(&format!("재지 않은 것이 있어요. {}", self.r.why[..self.r.why.len().min(2)].join(" / ")));
            if self.r.why.len() > 2 {
                extra.push_str(&format!(" / 그 밖에 {}가지", self.r.why.len() - 2))
            }
        } else if extra.is_empty() || self.r.sim && self.stuck.is_empty() && clean {
            extra.push_str("좌우가 맞는지, 15 kHz 위, 한 시간 재생, 전지는 재지 않았어요.")
        }
        let y = y.clamp(168, 186) + 2;
        c.rect(34, y, 332, 1, rgb(212, 200, 176));
        c.lines(&F11, 34, y + 6, 336, 15, &extra, GRAY);
        let c = &mut self.ui.low;
        c.paper(asset!("bottom.565"));
        c.rect(14, 12, 292, 218, PAPER);
        let drawn = qr(c, &self.r.code());
        let e = c.lines(&F11B, 18, 22, 84, 17, "두 화면을 사진으로 찍어 주세요", INK);
        let e = c.lines(
            &F11,
            18,
            e + 8,
            84,
            16,
            if drawn {
                "네모 안에 주요 숫자가 들어 있어요."
            } else {
                "네모를 그리지 못했어요. 카드의 파일을 봐 주세요."
            },
            INK,
        );
        let e = c.lines(
            &F11,
            18,
            e + 8,
            84,
            15,
            if ok { "카드의 3ds 폴더에도 저장했어요." } else { "카드에는 저장하지 못했어요." },
            if ok { GRAY } else { RED },
        );
        if clean {
            c.text(&F11B, 18, 208, "START 끝", RED);
        } else {
            c.lines(&F11B, 18, (e + 6).max(190), 84, 15, "전원을 길게 눌러 끄기", RED);
        }
        self.show(clean);
    }
    fn show(&mut self, clean: bool) {
        let mut again = true;
        let mut was = (0, 0);
        crate::CUT.store(false, Relaxed);
        let t = now();
        while alive() {
            if world::leave(since(t)) {
                break;
            }
            let mut a = AptLog::default();
            unsafe { p_aptlog(&mut a) }
            let n = (a.restore, a.wakeup);
            if n != was {
                was = n;
                again = true
            }
            if again {
                again = false;
                for _ in 0..2 {
                    unsafe {
                        p_blit(0, self.ui.top.px.as_ptr(), 400, 240);
                        p_blit(1, self.ui.low.px.as_ptr(), 320, 240)
                    }
                    sleep(20)
                }
            }
            if clean && unsafe { p_keys() } & 8 != 0 {
                break;
            }
            sleep(16)
        }
    }
}
fn skip() -> bool {
    unsafe { p_keys() & 2 != 0 }
}
fn title(part: &str) -> &'static str {
    match part {
        "speed" => "속도",
        "card" => "카드",
        "out-open" => "호환 출력",
        "out-csnd" => "넓은 출력",
        "pictures" => "화면",
        "lid" => "이어폰과 덮개",
        "sleep" => "잠들기",
        "home" => "HOME",
        p if p.starts_with("decode") => "디코더",
        _ => "함께",
    }
}
fn qr(c: &mut Canvas, s: &str) -> bool {
    use qrcodegen_no_heap::*;
    let (mut a, mut b) = (vec![0u8; Version::new(22).buffer_len()], vec![0u8; Version::new(22).buffer_len()]);
    let Ok(q) = QrCode::encode_text(s, &mut a, &mut b, QrCodeEcc::Low, Version::MIN, Version::new(22), None, true)
    else {
        return false;
    };
    let n = q.size();
    let k = 214 / (n + 8);
    let side = k * (n + 8);
    let (x0, y0) = (306 - side, 14 + (214 - side) / 2);
    c.rect(x0, y0, side, side, 0xFFFF);
    for y in 0..n {
        for x in 0..n {
            if q.get_module(x, y) {
                c.rect(x0 + (x + 4) * k, y0 + (y + 4) * k, k, k, 0)
            }
        }
    }
    true
}

// ---------------------------------------------------------------- pieces
/// Whole-number and floating work that stays in the cache, for a fixed time. Returns rounds a millisecond.
#[inline(never)]
fn churn(ms: u32) -> f32 {
    let t = now();
    let end = ms as f32;
    let mut n = 0u32;
    let (mut a, mut x) = (1u32, 1.0f32);
    let mut m = [0u32; 256];
    while since(t) < end {
        for i in 0..2048u32 {
            a = a.wrapping_mul(1_664_525).wrapping_add(m[(a >> 24) as usize]);
            x = x * 0.999 + (i & 7) as f32;
            m[(i & 255) as usize] ^= a
        }
        n += 1
    }
    core::hint::black_box((a, x, m));
    n as f32 / since(t)
}
fn elsewhere(core: i32) -> f32 {
    let r = Arc::new(AtomicU32::new(0));
    let q = r.clone();
    let Some(t) = Thread::new(
        16 * 1024,
        -1,
        core,
        Box::new(move || {
            if unsafe { p_core_id() } == core {
                q.store(churn(400).to_bits(), Release)
            }
        }),
    ) else {
        return 0.0;
    };
    if t.join(6000) {
        f32::from_bits(r.load(Acquire))
    } else {
        0.0
    }
}
struct Bench {
    ok: Mark,
    code: i32,
    times: f32,
    worst: f32,
}
/// Decodes a clip in its own thread ahead of everything else, pausing now and then so that the screen lives.
fn bench(j: &mut Job, c: Codec, fixed: bool) -> Bench {
    struct Got {
        ms: f32,
        worst: f32,
        frames: u32,
        crc: u32,
        code: i32,
        all: bool,
    }
    let before = away();
    let k: Clip = clip(c);
    let rate = k.rate;
    let want = k.frames;
    let res = Arc::new(spin::Slot::new());
    let put = res.clone();
    let done = Arc::new(AtomicBool::new(false));
    let fin = done.clone();
    let t = Thread::new(
        96 * 1024,
        -1,
        -2,
        Box::new(move || {
            let mut g = Got { ms: 0.0, worst: 0.0, frames: 0, crc: 0, code: 0, all: false };
            match Dec::new(&k, fixed) {
                Err(e) => g.code = e,
                Ok(mut d) => {
                    let mut pcm = vec![0i32; 8192 * 2];
                    let mut pkt = vec![0u8; k.max + 64];
                    let mut crc = Crc::default();
                    let mut at = 0;
                    let mut run = 0.0;
                    let t0 = now();
                    for i in 0..k.packets {
                        let n =
                            u32::from_le_bytes([k.data[at], k.data[at + 1], k.data[at + 2], k.data[at + 3]]) as usize;
                        pkt[..n].copy_from_slice(&k.data[at + 4..at + 4 + n]);
                        at += 4 + n;
                        let t = now();
                        let m = d.go(&pkt[..n], &mut pcm, rate);
                        let e = since(t);
                        g.ms += e;
                        g.worst = g.worst.max(e);
                        run += e;
                        if m < 0 {
                            g.code = m;
                            break;
                        }
                        g.frames += m as u32;
                        crc.add(unsafe { core::slice::from_raw_parts(pcm.as_ptr() as *const u8, m as usize * 8) });
                        if run > 70.0 {
                            run = 0.0;
                            sleep(12)
                        }
                        g.all = i + 1 == k.packets;
                        if since(t0) > 25_000.0 || cut() || ending() {
                            break;
                        }
                    }
                    g.crc = crc.done();
                }
            }
            put.set(g);
            fin.store(true, Release);
        }),
    );
    let Some(t) = t else { return Bench { ok: Mark::Bad, code: -1, times: 0.0, worst: 0.0 } };
    j.ui.wait(40_000.0, || done.load(Acquire));
    if !t.join(8000) {
        snd::lose(snd::DECODER);
        return Bench { ok: Mark::Bad, code: -2, times: 0.0, worst: 0.0 };
    }
    let Some(g) = res.take() else { return Bench { ok: Mark::Bad, code: -3, times: 0.0, worst: 0.0 } };
    let mut b = Bench {
        ok: Mark::Bad,
        code: g.code,
        times: if g.ms > 0.0 { g.frames as f32 * 1000.0 / rate as f32 / g.ms } else { 0.0 },
        worst: g.worst,
    };
    if away() != before {
        b.ok = Mark::Skip;
        b.code = snd::AWAY
    } else if g.code == 0 {
        if !g.all {
            b.ok = if cut() { Mark::Skip } else { Mark::Bad };
            b.code = -4
        } else if g.frames != want {
            b.code = -5
        } else if g.crc != snd::expect(c, fixed) {
            b.code = -6
        } else {
            b.ok = Mark::Ok
        }
    }
    b
}
/// Share of the main core that changing the rate for the compatible output takes, in percent.
fn convert(rate: f64) -> f32 {
    let mut r = Resampler::new(rate, fliptune_core::NDSP_RATE);
    let n = rate as usize / 4;
    let src: Vec<i32> = (0..n * 2).map(|i| (i as i32).wrapping_mul(0x01F1_2345)).collect();
    let mut out = vec![0i16; 4096];
    let t = now();
    let mut at = 0;
    loop {
        let (u, m) = r.run(&src[at..], &mut out, 0.5);
        at += u * 2;
        if at == src.len() && m < 2048 {
            break;
        }
    }
    since(t) / 250.0 * 100.0
}
/// Opens or closes the drawing chip for the measured scenes.
fn stage(j: &mut Job, on: bool) -> bool {
    if on {
        let m = asset!("cassette.msh");
        if !unsafe { g_open(m.as_ptr() as *const c_void, m.len() as u32) } {
            return false;
        }
        j.ui.gpu = true;
        unsafe { g_mode(0, 0, 0) }
        j.ui.draw_low();
        true
    } else {
        unsafe { g_close() }
        j.ui.gpu = false;
        if !j.ui.quit {
            j.ui.draw_top();
            j.ui.draw_low()
        }
        true
    }
}
/// Draws one scene for a while, at its own pace, and measures it. None: stopped, or the console was away in between.
fn watch(j: &mut Job, sc: Scene, half: bool, ms: f32) -> Option<Picture> {
    let g = job(sc);
    let (mut c, mut p) = (Times::with(1200), Times::with(1200));
    let (mut cpu, mut gpu) = (0.0, 0.0);
    unsafe { g_mode(sc.stereo as i32, sc.wide as i32, half as i32) }
    let mut turn = 0.0f32;
    for _ in 0..4 {
        turn += 0.03;
        unsafe { g_frame(&g, turn, &mut cpu, &mut gpu) }
    }
    if !j.ui.tick() {
        return None;
    }
    let before = away();
    let step = if half { 33.43f32 } else { 16.715 };
    let (mut n, mut gap) = (0u32, 0.0f32);
    let t = now();
    let mut last = t;
    while since(t) < ms {
        turn += if half { 0.06 } else { 0.03 };
        unsafe { g_frame(&g, turn, &mut cpu, &mut gpu) }
        c.add(cpu);
        p.add(gpu);
        let e = since(last);
        last = now();
        gap = gap.max(e);
        n += 1;
        if n % 4 == 0 && !j.ui.tick() {
            return None;
        }
    }
    if away() != before {
        return None;
    }
    // counted over the whole time: how many should there have been?
    let due = (ms_of(t, last) / step + 0.5) as u32;
    Some(Picture { scene: sc, half, cpu: c.p95(), gpu: p.p95(), gap, missed: due.saturating_sub(n), frames: n })
}
fn ms_of(a: u64, b: u64) -> f32 {
    crate::sys::ms(b - a)
}
/// How often the console was taken away from us so far (HOME menu, power button, sleep). What was measured across such a moment says nothing.
fn away() -> u32 {
    let mut a = AptLog::default();
    unsafe { p_aptlog(&mut a) }
    a.suspend + a.sleep
}
fn play_and_draw(
    j: &mut Job,
    out: Out,
    c: Codec,
    file: Option<(&str, u32)>,
    fast: bool,
    sc: Scene,
    half: bool,
) -> Together {
    let mut t = Together {
        codec: c,
        fast,
        scene: sc,
        half,
        card: file.is_some(),
        code: 0,
        under: 0,
        low_ms: 0.0,
        busy: 0.0,
        cpu: 0.0,
        gpu: 0.0,
        missed: 0,
        frames: 0,
        ok: Mark::Bad,
    };
    let code = open(out).0;
    if code != 0 {
        t.code = code;
        return t;
    }
    // softly when it goes into somebody's ears
    match Player::start(out, c, c == Codec::HeAac && j.fixed, file, 0.5, 0.2) {
        Ok(p) => match watch(j, sc, half, 7000.0) {
            Some(q) => {
                t = Together {
                    code: p.code(),
                    under: p.breaks(),
                    low_ms: p.low_ms(),
                    busy: p.busy(),
                    cpu: q.cpu,
                    gpu: q.gpu,
                    missed: q.missed,
                    frames: q.frames,
                    ..t
                };
                t.ok = Mark::of(t.under == 0 && t.code == 0)
            }
            None => t.ok = Mark::Skip,
        },
        Err(e) => t.code = e,
    }
    // graded only now: the decoder and the output have both come back, or they have not
    if !close(out) || !snd::all_back() {
        t.code = snd::HUNG;
        t.ok = Mark::Bad
    }
    t
}

/// Opens, plays two tones, listens, stops, and does the short version once more to see that it can come back.
fn one_output(j: &mut Job, s: &mut Sound, mic: bool) {
    let o = s.out;
    let (code, ms) = open(o);
    s.code = code;
    s.open_ms = ms;
    s.open = Mark::of(code == 0);
    if code != 0 {
        return;
    }
    j.ui.tick();
    if mic {
        // louder only if it was not heard: a quiet room needs little
        let mut whole = true;
        for (amp, gain) in [(0.16f32, 50), (0.35, 75), (0.5, 100)] {
            let was = away();
            let Some((x, on, off)) = record(j, o, amp, gain, 1900.0) else {
                whole = false;
                if !j.halted() {
                    j.why(&format!(
                        "{}의 소리: {}",
                        o.word(),
                        if ears() {
                            "재는 중에 이어폰이 꽂힘"
                        } else if away() != was {
                            "재는 중에 앱 밖으로 나감"
                        } else {
                            "마이크로 녹음하지 못함"
                        }
                    ))
                }
                break;
            };
            s.mic = true;
            let (l, r) = listen(&x);
            s.left = l;
            s.right = r;
            if l.found {
                s.start_ms = l.on_ms - on;
                s.stop_ms = l.off_ms - off
            }
            s.held = if l.found && r.found { Mark::of(l.lasted(on, off) && r.lasted(on, off)) } else { Mark::Skip };
            if l.found && r.found && l.breaks.is_some() && r.breaks.is_some() || !j.ui.tick() {
                break;
            }
        }
        // a try that was broken off says nothing, and what the softer one before it did not hear proves nothing
        if !whole && !(s.left.found && s.right.found) {
            s.mic = false;
            s.left = Heard::default();
            s.right = Heard::default();
            s.held = Mark::Skip
        }
        if s.mic && !s.left.found && !s.right.found && !j.halted() {
            s.ear = ask(j, o)
        }
    } else if let Ok(v) = Voice::start(o, tones(o, 0.0)) {
        j.ui.wait(600.0, || false);
        v.stop();
    }
    let (mut a, mut b) = (0.0, 0.0);
    if o == Out::Open && !snd::lost(1) {
        if unsafe { p_ndsp_load(&mut a, &mut b) } == 0 {
            s.load = b * 100.0
        }
        s.dropped = unsafe { p_ndsp_dropped() }
    }
    let before = away();
    let shut = close(o);
    j.ui.tick();
    let back = shut && open(o).0 == 0;
    let mut sure = true;
    let ok = back
        && match Voice::start(o, tones(o, if mic && !ears() { 0.08 } else { 0.0 })) {
            Ok(v) => {
                j.ui.wait(400.0, || false);
                let good = v.late() == 0 && v.flowed();
                sure = v.sure();
                v.stop() && good
            }
            Err(e) => {
                s.code = e;
                false
            }
        };
    let ok = (!back || close(o)) && ok;
    // judged only when it was allowed to run its full time and the output can tell that it ran
    s.again = if ok && !sure || snd::all_back() && (cut() || j.ui.quit || away() != before) {
        Mark::Skip
    } else {
        Mark::of(ok)
    };
}
fn listen(x: &[i16]) -> (Heard, Heard) {
    hear_two(x, MIC_RATE, [1000.0, 1500.0], 60.0)
}
/// The microphone heard nothing. A working speaker and a covered microphone look the same from here, so ask, once, with the sound on.
fn ask(j: &mut Job, o: Out) -> Mark {
    let (head, body) = (core::mem::take(&mut j.ui.head), core::mem::take(&mut j.ui.body));
    j.ui.say("삐 소리가 들리나요?", "마이크가 소리를 못 들었어요.\nA 들려요\nB 안 들려요");
    // half a second of sound, a second of rest
    let (r, mut f, mut i) = (snd::rate(o) as u32, tones(o, 0.3), 0u32);
    let v = Voice::start(
        o,
        Box::new(move |x| {
            f(x);
            for p in x.chunks_exact_mut(2) {
                i += 1;
                if i % (r * 3 / 2) > r / 2 {
                    p[0] = 0;
                    p[1] = 0
                }
            }
        }),
    );
    let mut m = Mark::Skip;
    let mut plugged = false;
    let had = v.is_ok();
    j.ui.wait(if cfg!(feature = "sim") { 3000.0 } else { 25_000.0 }, || {
        plugged = ears() || v.as_ref().is_ok_and(|v| v.away());
        let k = unsafe { p_keys() };
        if k & 1 != 0 {
            m = Mark::Ok
        } else if k & 2 != 0 {
            m = Mark::Bad
        }
        m != Mark::Skip || plugged
    });
    if let Ok(v) = v {
        v.stop();
    }
    j.ui.say(&head, &body);
    if plugged || !had {
        Mark::Skip
    } else {
        m
    }
}
/// Test tones are for the room. Once a plug was seen, every one of them is silent until the user was asked for the speaker again.
static EARS: AtomicBool = AtomicBool::new(false);
fn ears() -> bool {
    if headset() == 1 {
        EARS.store(true, Relaxed)
    }
    EARS.load(Relaxed)
}
fn tones(o: Out, amp: f32) -> Box<dyn FnMut(&mut [i16]) + Send> {
    let r = snd::rate(o);
    let (mut a, mut b) = (Tone::new(1000.0, r), Tone::new(1500.0, r));
    Box::new(move |x| {
        let k = if amp > 0.0 && !ears() { amp * 32767.0 } else { 0.0 };
        for f in x.chunks_exact_mut(2) {
            f[0] = (a.next() * k) as i16;
            f[1] = (b.next() * k) as i16
        }
    })
}
/// Microphone on, tones on, tones off, microphone off. Gives the recording and when the tones were started and stopped in it.
/// Stops at once, and gives nothing, when a plug goes in: these tones are for a room, not for ears.
fn record(j: &mut Job, o: Out, amp: f32, gain: i32, ms: f32) -> Option<(Vec<i16>, f32, f32)> {
    #[cfg(feature = "sim")]
    return sim::record(o, amp, gain, ms, j);
    #[cfg(not(feature = "sim"))]
    unsafe {
        if ears() {
            return None;
        }
        let before = away();
        if p_mic_open(0x40000, gain) != 0 {
            return None;
        }
        j.ui.wait(120.0, || false);
        if p_mic_start() != 0 {
            p_mic_close();
            return None;
        }
        let t = now();
        j.ui.wait(200.0, || false);
        let on = since(t);
        let mut plugged = ears();
        let v = if plugged { Err(0) } else { Voice::start(o, tones(o, amp)) };
        if v.is_ok() {
            j.ui.wait(ms, || {
                plugged = ears();
                plugged
            });
        }
        let off = since(t);
        let good = v.is_ok_and(|v| v.stop());
        if good {
            j.ui.wait(400.0, || false);
        }
        let ran = since(t);
        let mut d = core::ptr::null();
        let n = p_mic_stop(&mut d);
        let x = if n > 0 && !d.is_null() { core::slice::from_raw_parts(d, n as usize).to_vec() } else { vec![] };
        p_mic_close();
        // as much as the time that went by, or it is no recording
        let due = ran as f64 * MIC_RATE / 1000.0;
        if !good || plugged || cut() || away() != before || (x.len() as f64) < due * 0.9 || x.len() as f64 > due * 1.1 {
            None
        } else {
            Some((x, on, off))
        }
    }
}
/// A short listen after something happened to the sound: does it still come out, both sides, for as long as asked?
/// A knock on the case or a volume turned down for the headphones is no fault of the output, so it gets three tries, the last one louder, and then the user is asked.
fn still_sounds(j: &mut Job, o: Out, name: &str) -> Back {
    let mut b = Back { volume: volume(), ..Back::default() };
    EARS.store(false, Relaxed);
    let no = if ears() {
        "이어폰이 꽂혀 있음"
    } else if b.volume == 0 {
        "음량이 0임"
    } else if j.r.sound(o) != Mark::Ok {
        "처음부터 마이크로 판정하지 못함"
    } else {
        ""
    };
    if !no.is_empty() {
        j.why(&format!("{name}: {no}"));
        return b;
    }
    // the hands are still on the case: let them come to rest
    j.ui.wait(500.0, || false);
    b.code = open(o).0;
    if b.code != 0 {
        b.mark = Mark::Bad;
        j.why(&format!("{name}: 출력이 다시 열리지 않음"));
        return b;
    }
    for (amp, gain) in [(0.35f32, 75), (0.35, 75), (0.5, 100)] {
        let Some((x, on, off)) = record(j, o, amp, gain, 1200.0) else {
            if !j.halted() {
                j.why(&format!("{name}: 도중에 그만둠"))
            }
            break;
        };
        let (left, right) = listen(&x);
        b = Back { tries: b.tries + 1, amp, on, off, left, right, ..b };
        if b.good() || j.halted() {
            break;
        }
    }
    if b.tries > 0 && !b.good() && !b.left.found && !b.right.found && !j.halted() {
        b.ear = ask(j, o)
    }
    b.mark = b.judge();
    if b.mark == Mark::Skip && b.tries > 0 {
        j.why(&format!(
            "{name}: {}",
            if b.left.found != b.right.found {
                "마이크가 한쪽만 들음"
            } else if b.ear == Mark::Ok {
                "귀로는 들리지만 마이크가 못 들음"
            } else {
                "마이크가 못 들음"
            }
        ))
    }
    if !close(o) {
        b.code = snd::HUNG;
        b.mark = Mark::Bad
    }
    b
}

/// Headphones in, lid shut, the song goes on; plug out, the song stops.
/// A plug on its way in touches, lets go and touches again (a New 3DS XL took that for "in" and, 39 ms later, for "pulled out"),
/// so it counts as in after a whole second, and one that slips out before it was asked to is asked for again.
fn lid_part(j: &mut Job, o: Out, shut_word: &str) {
    let has = j.r.device.lid();
    for turn in 0..3 {
        if j.halted() {
            return;
        }
        if turn > 0 || headset() != 1 {
            j.ui.pic = Pic::Plug;
            if turn == 0 {
                j.ui.say(
                    "이어폰을 꽂아 주세요",
                    "끝까지 꽂으면 곡이 나와요. 처음에는 귀에서 조금 떼고 들어 보세요. 아직 덮지 마세요.",
                )
            } else {
                j.ui.say(
                    "다시 끝까지 꽂아 주세요",
                    "이어폰이 빠진 것으로 나왔어요. 딸깍할 때까지 밀어 주세요. 아직 덮지 마세요.",
                )
            }
            j.ui.hint = if turn == 0 { "B 이어폰이 없어요" } else { "B 넘어가기" }.into();
            expect(Want::Plug);
            let mut stop = false;
            let mut out = now();
            j.ui.wait(PATIENCE, || {
                stop |= skip();
                if headset() != 1 {
                    out = now()
                }
                stop || since(out) > 1000.0
            });
            if j.halted() {
                return;
            }
            if stop || since(out) <= 1000.0 {
                j.why(if stop {
                    "이어폰과 덮개: B를 눌러 건너뜀"
                } else {
                    "이어폰과 덮개: 기다려도 이어폰이 꽂히지 않음"
                });
                return;
            }
            j.r.moves.plug = Mark::Ok;
        } else {
            // it stayed in all the time: say what is coming before it comes
            j.ui.pic = Pic::Plug;
            j.ui.say("이어폰으로 곡이 나와요", "처음에는 귀에서 조금 떼고 들어 보세요. 아직 덮지 마세요.");
            if j.ui.wait(3000.0, || headset() != 1) {
                continue;
            }
            if j.halted() {
                return;
            }
            j.r.moves.plug = Mark::Ok;
        }
        if !lid_song(j, o, shut_word, has) {
            return;
        }
    }
    j.why("이어폰과 덮개: 이어폰이 자꾸 빠진 것으로 나와서 그만둠");
}
/// True: the plug came loose when nobody had asked for it, so it is worth another turn.
fn lid_song(j: &mut Job, o: Out, shut_word: &str, has: bool) -> bool {
    if open(o).0 != 0 {
        j.r.moves.shut = Mark::Bad;
        return false;
    }
    let p = |j: &mut Job, x: Pic| j.ui.pic = if has { x } else { Pic::Reel };
    let file = (j.r.card.same == Mark::Ok).then_some((TMP, 0));
    let Ok(mut pl) = Player::start(o, Codec::Mp3, false, file, 0.35, 1.0) else {
        close(o);
        j.r.moves.shut = Mark::Bad;
        return false;
    };
    // everything that is to be done in the dark is said before
    let (open_it, as_is) =
        if has { ("다시 여세요", "덮은 채로") } else { ("스위치를 되돌리세요", "그대로") };
    p(j, Pic::Shut);
    j.ui.say(
        &format!("이제 {shut_word} 주세요"),
        &format!(
            "곡이 이어지는지 들어 보세요. 조금 뒤 딩동 소리가 나면 {as_is} 이어폰을 빼고, 셋을 센 다음 {open_it}."
        ),
    );
    expect(Want::Shut);
    let last = core::cell::Cell::new(now());
    let plugged = || {
        let on = headset() == 1;
        if on {
            last.set(now())
        }
        on
    };
    if lid() < 0 {
        j.why("덮고 듣기: 기기가 덮개 상태를 알려 주지 않음")
    }
    j.ui.wait(60_000.0, || !plugged() || lid() <= 0 || pl.code() == snd::AWAY);
    let mut asked = false;
    if lid() == 0 && plugged() && pl.code() != snd::AWAY {
        j.r.moves.dark = Mark::of(unsafe { p_light(false) });
        let from = pl.breaks();
        let t = now();
        while since(t) < 8000.0 && lid() == 0 && plugged() && pump() {
            sleep(4)
        }
        let long = since(t) > 6000.0;
        if !long {
            j.why("덮고 듣기: 덮은 시간이 6초보다 짧았음")
        }
        let m = &mut j.r.moves;
        if long || m.shut == Mark::Skip {
            m.shut_under = pl.breaks() - from;
            m.shut_low = pl.low_ms();
            m.shut =
                if !long || pl.code() == snd::AWAY { Mark::Skip } else { Mark::of(m.shut_under == 0 && pl.code() == 0) }
        }
        if lid() == 0 && plugged() && pl.code() == 0 {
            pl.bell();
            asked = true;
            expect(Want::Pull);
            let t = now();
            while since(t) < 45_000.0 && lid() == 0 && plugged() && pump() {
                sleep(4)
            }
        }
    }
    if plugged() && pump() && pl.code() != snd::AWAY {
        // it was opened first, or never shut
        unsafe {
            p_light(true);
        }
        p(j, Pic::Pull);
        j.ui.say("이어폰을 빼 주세요", "빼는 순간 곡이 멈추는지 봐요.");
        asked = true;
        expect(Want::Pull);
        j.ui.wait(40_000.0, || !plugged());
    }
    // Silent at once, whatever the reason. Counted from the last look that still saw the plug: the longest it can have taken.
    let live = pl.code() == 0;
    let quiet = if headset() != 1 { pl.mute() } else { None };
    let took = since(last.get());
    drop(pl);
    close(o);
    unsafe {
        p_light(true);
    }
    let Some(ok) = quiet else { return false };
    if !live {
        return false;
    }
    // out for good, or only a bad contact? The song is over either way; the measure counts only for a plug that was really pulled
    let back = j.ui.wait(700.0, || headset() == 1);
    if j.halted() {
        return false;
    }
    if asked && !back {
        j.r.moves.pull_ms = took;
        j.r.moves.pull = Mark::of(ok);
        return false;
    }
    !ok_enough(&j.r.moves)
}
/// Heard with the lid shut and stopped by the plug: nothing is left to try again.
fn ok_enough(m: &Moves) -> bool {
    m.shut == Mark::Ok && m.pull == Mark::Ok
}
/// The console's own sleep, and whether sound comes back after it. Needs no headphones.
fn sleep_part(j: &mut Job, out: Option<Out>, shut_word: &str) {
    let has = j.r.device.lid();
    let mut skipped = false;
    if lid() < 0 {
        j.why("잠들기: 기기가 덮개 상태를 알려 주지 않음");
        return;
    }
    if lid() != 0 {
        j.ui.pic = if has { Pic::Shut } else { Pic::Reel };
        j.ui.say(
            &format!("잠깐 {shut_word} 주세요"),
            if has {
                "이번에는 정말로 잠들어요. 셋을 센 다음 다시 여세요."
            } else {
                "이번에는 정말로 잠들어요. 셋을 센 다음 스위치를 되돌리세요."
            },
        );
        j.ui.hint = "B 넘어가기".into();
        expect(Want::Shut);
        if j.ui.wait(PATIENCE, || {
            skipped |= skip();
            skipped || lid() == 0
        }) && !skipped
        {
            sleep(300)
        } else if !j.halted() {
            j.why(if skipped { "잠들기: B를 눌러 건너뜀" } else { "잠들기: 기다려도 덮이지 않음" })
        }
    }
    if lid() == 0 && !cut() {
        if has {
            j.ui.pic = Pic::Open
        }
        j.ui.say(if has { "다시 열어 주세요" } else { "스위치를 되돌려 주세요" }, "잠들었다가 제대로 깨어나는지 봐요.");
        let (mut a, mut b) = (AptLog::default(), AptLog::default());
        unsafe {
            p_aptlog(&mut a);
            p_light(true);
            p_allow_sleep(true)
        }
        expect(Want::Open);
        let t = now();
        while lid() == 0 && since(t) < 120_000.0 && pump() {
            sleep(16)
        }
        let t = now();
        while since(t) < 700.0 && pump() {
            sleep(16)
        }
        unsafe {
            p_aptlog(&mut b);
            p_allow_sleep(false)
        }
        if b.sleep > a.sleep {
            j.r.moves.slept = Mark::Ok;
            j.r.moves.woke = Mark::of(b.wakeup > a.wakeup)
        } else if !j.halted() {
            j.why("잠들기: 덮었지만 잠들지 않음")
        }
    }
    // the sound after waking, not just any sound: without sleep there is nothing to listen for
    if j.halted() || j.r.moves.slept != Mark::Ok {
        return;
    }
    let Some(o) = out else { return };
    j.ui.pic = Pic::Reel;
    j.ui.say("소리가 돌아왔는지 들어 봐요", "삐 소리가 잠깐 나요.");
    j.r.moves.after = still_sounds(j, o, "잠든 뒤의 소리");
}
/// The user presses HOME, as always. The app never jumps there by itself: that call does not come back if something is wrong.
fn home_part(j: &mut Job, out: Option<Out>) {
    let (mut a, mut b) = (AptLog::default(), AptLog::default());
    unsafe {
        p_aptlog(&mut a);
        p_allow_home(true)
    }
    j.ui.pic = if j.r.device.lid() { Pic::Home } else { Pic::Reel };
    j.ui.say(
        "HOME 단추를 눌러 보세요",
        "HOME 메뉴가 나오면 한 번 더 눌러 돌아오세요. \n20초 넘게 그대로면 전원을 길게 눌러 끄세요.",
    );
    j.ui.hint = "B 넘어가기".into();
    let mut no = false;
    expect(Want::Home);
    j.ui.wait(PATIENCE, || {
        no |= skip();
        unsafe { p_aptlog(&mut b) }
        no || b.restore > a.restore
    });
    unsafe { p_allow_home(false) }
    if b.restore == a.restore || j.ui.quit {
        if !j.halted() {
            j.why(if no { "HOME: B를 눌러 건너뜀" } else { "HOME: 기다려도 누르지 않음" })
        }
        return;
    }
    j.r.moves.home = Mark::Ok;
    j.ui.pic = Pic::Reel;
    j.ui.say("잘 돌아왔어요", "소리도 돌아왔는지 들어 봐요.");
    j.ui.draw_low();
    if let Some(o) = out {
        j.r.moves.home_after = still_sounds(j, o, "HOME 뒤의 소리")
    }
}

// ---------------------------------------------------------------- the outside world, or a stand-in for it
#[derive(Clone, Copy, PartialEq)]
pub enum Want {
    Plug,
    Pull,
    Shut,
    Open,
    Home,
}
#[cfg(not(feature = "sim"))]
mod world {
    use super::*;
    pub fn headset() -> i32 {
        unsafe { p_headset() }
    }
    pub fn lid() -> i32 {
        unsafe { p_lid() }
    }
    pub fn volume() -> i32 {
        unsafe { p_volume() }
    }
    pub fn expect(_: Want) {}
    pub fn leave(_: f32) -> bool {
        false
    }
    pub fn songs() -> &'static [Codec] {
        &CODECS
    }
}
#[cfg(feature = "sim")]
pub mod sim;
#[cfg(feature = "sim")]
use sim as world;
pub use world::headset;
use world::{expect, lid, volume};

/// Hands one value from a thread to the one that waits for it.
mod spin {
    use core::{
        cell::UnsafeCell,
        sync::atomic::{AtomicBool, Ordering::*},
    };
    pub struct Slot<T>(UnsafeCell<Option<T>>, AtomicBool);
    unsafe impl<T: Send> Sync for Slot<T> {}
    impl<T> Slot<T> {
        pub fn new() -> Self {
            Slot(UnsafeCell::new(None), AtomicBool::new(false))
        }
        pub fn set(&self, v: T) {
            unsafe { *self.0.get() = Some(v) }
            self.1.store(true, Release)
        }
        pub fn take(&self) -> Option<T> {
            if self.1.swap(false, AcqRel) {
                unsafe { (*self.0.get()).take() }
            } else {
                None
            }
        }
    }
}
