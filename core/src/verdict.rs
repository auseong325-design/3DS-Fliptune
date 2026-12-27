// SPDX-License-Identifier: MIT
//! Everything the check measured, and what follows from it. No console calls: a result file can be judged again on a PC.
use crate::listen::Heard;
use alloc::{format, string::String, vec::Vec};
use core::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mark {
    Ok,
    Bad,
    #[default]
    Skip,
    Na,
}
impl Mark {
    pub fn of(b: bool) -> Mark {
        if b {
            Mark::Ok
        } else {
            Mark::Bad
        }
    }
    pub fn word(self) -> &'static str {
        match self {
            Mark::Ok => "통과",
            Mark::Bad => "실패",
            Mark::Skip => "재지 않음",
            Mark::Na => "해당 없음",
        }
    }
    fn c(self) -> char {
        match self {
            Mark::Ok => 'P',
            Mark::Bad => 'F',
            Mark::Skip => '-',
            Mark::Na => 'X',
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Out {
    Open,
    Csnd,
}
impl Out {
    pub fn word(self) -> &'static str {
        match self {
            Out::Open => "호환 출력",
            Out::Csnd => "넓은 출력",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Codec {
    Mp3,
    HeAac,
    Flac,
    Opus,
}
pub const CODECS: [Codec; 4] = [Codec::Mp3, Codec::HeAac, Codec::Flac, Codec::Opus];
impl Codec {
    pub fn word(self) -> &'static str {
        match self {
            Codec::Mp3 => "MP3 320k",
            Codec::HeAac => "HE-AAC 64k",
            Codec::Flac => "FLAC 24/96",
            Codec::Opus => "Opus 128k",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Scene {
    pub stereo: bool,
    pub wide: bool,
    pub copies: u8,
    pub layers: u8,
}
impl Scene {
    pub fn word(self) -> String {
        let mut s = String::from(if self.wide {
            "가로 800"
        } else if self.stereo {
            "입체"
        } else {
            "평면"
        });
        if self.copies > 1 {
            let _ = write!(s, " ×{}", self.copies);
        }
        if self.layers > 0 {
            s.push_str(" + 비침")
        }
        s
    }
}

#[derive(Clone, Default, Debug)]
pub struct Device {
    pub model: i32,
    pub is_new: i32,
    pub region: i32,
    pub kernel: u32,
    pub luma: u32,
    pub homebrew: bool,
    pub memtype: i32,
    pub app_total: u32,
    pub app_free: u32,
    pub heap: u32,
    pub linear: u32,
    pub vram: u32,
    pub battery: i32,
    pub charging: i32,
    /// work done in a fixed time, relative to the main core at the usual speed: main at high speed, core 1 (with the share it got), core 2
    pub fast: f32,
    pub core1: f32,
    pub core1_share: i32,
    pub core2: f32,
}
impl Device {
    pub fn name(&self) -> &'static str {
        match self.model {
            0 => "닌텐도 3DS",
            1 => "닌텐도 3DS XL",
            2 => "New 닌텐도 3DS",
            3 => "닌텐도 2DS",
            4 => "New 닌텐도 3DS XL",
            5 => "New 닌텐도 2DS XL",
            _ => "모르는 기종",
        }
    }
    /// 2DS models show one picture; the slab-shaped 2DS has no lid either, only a sleep switch.
    /// A model we do not know gets none of the three.
    pub fn deep(&self) -> bool {
        matches!(self.model, 0 | 1 | 2 | 4)
    }
    pub fn wide(&self) -> bool {
        self.deep() || self.model == 5
    }
    pub fn lid(&self) -> bool {
        self.wide()
    }
    pub fn new(&self) -> bool {
        self.is_new == 1
    }
}
#[derive(Clone, Default, Debug)]
pub struct Card {
    pub write: f32,
    pub read: f32,
    pub worst_write: f32,
    pub worst_read: f32,
    pub same: Mark,
    pub code: i32,
}
#[derive(Clone, Debug)]
pub struct Sound {
    pub out: Out,
    pub open: Mark,
    pub code: i32,
    pub open_ms: f32,
    pub left: Heard,
    pub right: Heard,
    pub start_ms: f32,
    pub stop_ms: f32,
    pub again: Mark,
    pub load: f32,
    pub dropped: u32,
    pub mic: bool,
    /// the tones began and ended when they were told to
    pub held: Mark,
    /// asked only when the microphone heard nothing: did the user hear it?
    pub ear: Mark,
}
impl Sound {
    pub fn new(out: Out) -> Sound {
        Sound {
            out,
            open: Mark::Skip,
            code: 0,
            open_ms: 0.0,
            left: Heard::default(),
            right: Heard::default(),
            start_ms: 0.0,
            stop_ms: 0.0,
            again: Mark::Skip,
            load: -1.0,
            dropped: 0,
            mic: false,
            held: Mark::Skip,
            ear: Mark::Skip,
        }
    }
    pub fn mark(&self) -> Mark {
        if self.open != Mark::Ok {
            return self.open;
        }
        if self.again == Mark::Bad {
            return Mark::Bad;
        }
        if !self.mic || self.again != Mark::Ok {
            return Mark::Skip;
        }
        let (l, r) = (&self.left, &self.right);
        if !l.found && !r.found {
            return if self.ear == Mark::Bad { Mark::Bad } else { Mark::Skip };
        }
        // one side alone was heard, and it was fine: a hand over the other speaker looks the same as a dead one
        if self.one_side() && self.held != Mark::Bad && (if l.found { l } else { r }).clear() {
            return Mark::Skip;
        }
        Mark::of(self.held != Mark::Bad && l.clear() && r.clear())
    }
    pub fn one_side(&self) -> bool {
        self.mic && self.left.found != self.right.found
    }
    /// The microphone was too far from sure to rule out a short break.
    pub fn unsure(&self) -> bool {
        self.mark() == Mark::Ok && (self.left.breaks.is_none() || self.right.breaks.is_none())
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Decode {
    pub codec: Codec,
    pub ok: Mark,
    pub code: i32,
    pub base: f32,
    pub fast: f32,
    pub worst: f32,
    pub convert: f32,
    /// the whole-number AAC decoder, times real time at the usual speed (0 for the others, -1 when it made wrong sound).
    /// A speed is only written down when the sound that came out was right.
    pub fixed: f32,
}
/// Pictures really drawn at one pace: 60 a second, or 30 with `half`.
#[derive(Clone, Copy, Debug)]
pub struct Picture {
    pub scene: Scene,
    pub half: bool,
    pub cpu: f32,
    pub gpu: f32,
    pub gap: f32,
    pub missed: u32,
    pub frames: u32,
}
impl Picture {
    /// Kept its own pace, with a quarter of the time to spare.
    pub fn kept(&self) -> bool {
        let room = if self.half { 24.0 } else { 12.0 };
        self.frames >= 30 && self.cpu <= room && self.gpu <= room && self.missed * 50 <= self.frames
    }
}
/// Card, decoder, converter, output and pictures at once. `code`: something else than speed went wrong, so the numbers say nothing about speed.
#[derive(Clone, Copy, Debug)]
pub struct Together {
    pub codec: Codec,
    pub fast: bool,
    pub scene: Scene,
    pub half: bool,
    pub card: bool,
    pub code: i32,
    pub under: u32,
    pub low_ms: f32,
    pub busy: f32,
    pub cpu: f32,
    pub gpu: f32,
    pub missed: u32,
    pub frames: u32,
    pub ok: Mark,
}
impl Together {
    fn drawn(&self) -> bool {
        self.missed * 20 <= self.frames
    }
}
/// The short listen after sleep and after HOME, with everything it was judged by.
#[derive(Clone, Copy, Default, Debug)]
pub struct Back {
    pub mark: Mark,
    pub code: i32,
    pub tries: u32,
    pub volume: i32,
    pub amp: f32,
    pub on: f32,
    pub off: f32,
    pub left: Heard,
    pub right: Heard,
    pub ear: Mark,
}
impl Back {
    pub fn good(&self) -> bool {
        let (l, r) = (&self.left, &self.right);
        l.lasted(self.on, self.off) && r.lasted(self.on, self.off) && l.clear() && r.clear()
    }
    /// What to call a listen that did not pass. Nothing heard, or one side only, is no proof against the output; a wrong or broken tone is.
    pub fn judge(&self) -> Mark {
        if self.code != 0 {
            return Mark::Bad;
        }
        if self.tries == 0 {
            return Mark::Skip;
        }
        if self.good() {
            return Mark::Ok;
        }
        let (l, r) = (&self.left, &self.right);
        let wrong = |h: &Heard| h.found && !(h.clear() && h.lasted(self.on, self.off));
        if self.ear == Mark::Bad || wrong(l) || wrong(r) {
            Mark::Bad
        } else {
            Mark::Skip
        }
    }
    fn text(&self, name: &str) -> String {
        let mut s = format!(
            "{name} {} · {}번 들음 · 음량 {} · 세기 {:.2} · 코드 {:08X}{}\r\n",
            self.mark.word(),
            self.tries,
            self.volume,
            self.amp,
            self.code,
            match self.ear {
                Mark::Ok => " · 귀로는 들림",
                Mark::Bad => " · 귀로도 안 들림",
                _ => "",
            }
        );
        if self.tries > 0 {
            for (n, h) in [("왼쪽 1,000 Hz", &self.left), ("오른쪽 1,500 Hz", &self.right)] {
                if h.found {
                    let _ = write!(s, "    {n} 들림 · 음높이 ×{:.4} {:+.0} ppm · 잡음 위 {:.0} dB · 크기 {:.0} dB · 끊김 {} · 소리까지 {:.0} ms · 멈춤까지 {:.0} ms\r\n", h.ratio, h.ppm, h.snr, h.level, h.breaks.map_or(String::from("모름"), |b| format!("{b}")), h.on_ms - self.on, h.off_ms - self.off);
                } else {
                    let _ = write!(s, "    {n} 안 들림 · 잡음 위 {:.0} dB · 크기 {:.0} dB\r\n", h.snr, h.level);
                }
            }
        }
        s
    }
    fn code(&self, name: char) -> String {
        let n = |v: f32| libm::roundf(v.clamp(-9999.0, 9999.0)) as i32;
        let mut s = format!(" {name}{}{}.{}.{}", self.mark.c(), self.tries, self.volume, self.code);
        if self.tries > 0 {
            for h in [&self.left, &self.right] {
                let _ = write!(
                    s,
                    "/{}.{}.{}.{}.{}.{}",
                    n(h.ratio * 100.0),
                    n(h.ppm),
                    n(h.snr),
                    h.breaks.map_or(-1, |b| b as i32),
                    n(h.on_ms - self.on),
                    n(h.off_ms - self.off)
                );
            }
        }
        s
    }
}
#[derive(Clone, Default, Debug)]
pub struct Moves {
    pub plug: Mark,
    pub shut: Mark,
    pub shut_under: u32,
    pub shut_low: f32,
    pub dark: Mark,
    pub pull: Mark,
    pub pull_ms: f32,
    pub slept: Mark,
    pub woke: Mark,
    pub after: Back,
    pub home: Mark,
    pub home_after: Back,
}
#[derive(Clone, Default, Debug)]
pub struct Report {
    pub version: &'static str,
    pub clock: String,
    pub device: Device,
    pub card: Card,
    pub sounds: Vec<Sound>,
    pub decodes: Vec<Decode>,
    pub pictures: Vec<Picture>,
    pub together: Vec<Together>,
    pub moves: Moves,
    pub stuck: Vec<String>,
    pub lost: Vec<String>,
    pub seconds: f32,
    pub sim: bool,
    /// what was not measured, and why, in words for the user
    pub why: Vec<String>,
    /// written before the check was over
    pub early: bool,
}

/// Files a machine should be careful with, worst first in weight.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Load {
    Fine,
    Fast,
    Heavy,
    Error,
    Unknown,
}

impl Report {
    pub fn output(&self) -> Option<Out> {
        [Out::Open, Out::Csnd].into_iter().find(|&o| self.sound(o) == Mark::Ok)
    }
    pub fn sound(&self, o: Out) -> Mark {
        let Some(s) = self.sounds.iter().find(|s| s.out == o) else { return Mark::Skip };
        // both speakers were heard through the other output, so the missing side is this output's fault
        match s.mark() {
            Mark::Skip
                if s.again == Mark::Ok
                    && s.one_side()
                    && self.sounds.iter().any(|x| x.out != o && x.mic && x.left.found && x.right.found) =>
            {
                Mark::Bad
            }
            m => m,
        }
    }
    /// The plain picture to use: (scene, 30 a second, was it also drawn while each kind of file played?)
    /// Only the single cassette counts, flat or deep: that is what is drawn together with music. The heavier scenes say how much room is left.
    pub fn picture(&self) -> Option<(Scene, bool, bool)> {
        let plain: Vec<&Picture> = self
            .pictures
            .iter()
            .filter(|p| !p.scene.wide && p.scene.copies == 1 && p.scene.layers == 0 && p.kept())
            .collect();
        // a file that no picture can save is the file's fault; one that plays under a lighter picture is this picture's fault
        let calm = |p: &Picture| -> Option<bool> {
            let (mut all, mut any) = (true, false);
            for c in CODECS {
                if matches!(self.load(c), Load::Heavy | Load::Error) {
                    continue;
                }
                let here: Vec<&Together> = self
                    .together
                    .iter()
                    .filter(|t| {
                        t.codec == c && t.scene == p.scene && t.half == p.half && t.code == 0 && t.ok != Mark::Skip
                    })
                    .collect();
                if here.is_empty() {
                    all = false
                } else if here.iter().any(|t| t.ok == Mark::Ok && t.drawn()) {
                    any = true
                } else {
                    return None;
                }
            }
            Some(all && any)
        };
        let mut best: Option<(&Picture, bool)> = None;
        let rank = |p: &Picture, sure: bool| (sure, !p.half, p.scene.stereo);
        for p in plain {
            if let Some(sure) = calm(p) {
                if best.map_or(true, |(b, s)| rank(p, sure) > rank(b, s)) {
                    best = Some((p, sure))
                }
            }
        }
        best.map(|(p, sure)| (p.scene, p.half, sure))
    }
    /// How many cassettes at once kept the pace of 60, with no music playing.
    pub fn room(&self) -> u8 {
        self.pictures
            .iter()
            .filter(|p| !p.scene.wide && !p.half && p.scene.layers == 0 && p.kept())
            .map(|p| p.scene.copies)
            .max()
            .unwrap_or(0)
    }
    pub fn wide(&self) -> Mark {
        if !self.device.wide() {
            return Mark::Na;
        }
        self.pictures
            .iter()
            .filter(|p| p.scene.wide && !p.half)
            .map(|p| Mark::of(p.kept()))
            .next()
            .unwrap_or(Mark::Skip)
    }
    pub fn load(&self, c: Codec) -> Load {
        if self.decodes.iter().any(|d| d.codec == c && d.ok == Mark::Bad) {
            return Load::Error;
        }
        let all: Vec<&Together> = self.together.iter().filter(|t| t.codec == c && t.ok != Mark::Skip).collect();
        if all.iter().any(|t| !t.fast && t.ok == Mark::Ok) {
            return Load::Fine;
        }
        if all.iter().any(|t| t.fast && t.ok == Mark::Ok) {
            return Load::Fast;
        }
        // too heavy only if the lightest way to play it was really tried and only speed was missing
        if all.iter().any(|t| t.code != 0) {
            return Load::Error;
        }
        if all.iter().any(|t| t.half && !t.scene.stereo) {
            return Load::Heavy;
        }
        if !all.is_empty() {
            return Load::Unknown;
        }
        match self.decodes.iter().find(|d| d.codec == c) {
            Some(d) if d.ok == Mark::Ok && d.base.max(d.fixed) < 1.0 && d.fast < 1.0 => Load::Heavy,
            _ => Load::Unknown,
        }
    }
    /// Shut and still playing, and silent when the plug is pulled. What sleep and HOME do to the sound is another question with a line of its own:
    /// version 0.2.0 mixed the two, and called a New 3DS XL that played on without a break "failed".
    pub fn lid(&self) -> Mark {
        let m = &self.moves;
        if m.shut == Mark::Bad || m.pull == Mark::Bad {
            Mark::Bad
        } else if m.shut == Mark::Ok && m.pull == Mark::Ok {
            Mark::Ok
        } else {
            Mark::Skip
        }
    }
    pub fn say_back(&self) -> String {
        let m = &self.moves;
        if m.slept == Mark::Skip && m.home == Mark::Skip {
            return String::from("재지 않음");
        }
        let one = |went: Mark, came: Mark, b: &Back| match (went, came, b.mark) {
            (Mark::Skip, ..) => "재지 않음",
            (_, Mark::Bad, _) => "못 돌아옴",
            (_, _, Mark::Ok) => "됨",
            (_, _, Mark::Bad) => "소리가 이상함",
            _ if b.ear == Mark::Ok => "됨 (귀로 확인)",
            _ => "돌아옴, 소리는 못 잼",
        };
        format!("잠들기 {} · HOME {}", one(m.slept, m.woke, &m.after), one(m.home, m.home, &m.home_after))
    }

    // ---- the four lines on top of the result
    pub fn say_output(&self) -> String {
        match self.output() {
            Some(o) => {
                let s = self.sounds.iter().find(|s| s.out == o).unwrap();
                let mut t = String::from(o.word());
                if s.unsure() {
                    t.push_str(" (작은 끊김은 확인 못 함)")
                } else if o == Out::Open && self.sound(Out::Csnd) == Mark::Ok {
                    t.push_str(" · 넓은 출력도 작동")
                }
                t
            }
            None => {
                if let Some(s) = self.sounds.iter().find(|s| s.ear == Mark::Ok && s.again == Mark::Ok) {
                    format!("{} (귀로만 확인, 마이크는 못 들음)", s.out.word())
                } else if let Some(s) = self.sounds.iter().find(|s| s.one_side() && self.sound(s.out) == Mark::Skip) {
                    format!("{} (마이크가 {}만 들음)", s.out.word(), if s.left.found { "왼쪽" } else { "오른쪽" })
                } else if let Some(s) =
                    self.sounds.iter().find(|s| s.mic && !s.left.found && !s.right.found && s.mark() == Mark::Skip)
                {
                    format!("모름 · {}은 열리지만 마이크가 못 들음", s.out.word())
                } else if self.sounds.iter().any(|s| self.sound(s.out) == Mark::Skip) {
                    String::from("재지 않음")
                } else {
                    String::from("되는 출력이 없음")
                }
            }
        }
    }
    pub fn say_picture(&self) -> String {
        match self.picture() {
            Some((s, half, sure)) => format!(
                "{} · 1초 {}장{}",
                if s.stereo { "입체" } else { "평면" },
                if half { 30 } else { 60 },
                if sure { "" } else { " (곡 없이 잼)" }
            ),
            None if self.pictures.is_empty() => String::from("재지 않음"),
            None => String::from("30장도 버거움"),
        }
    }
    pub fn say_lid(&self) -> String {
        match self.lid() {
            Mark::Ok => format!("됨 · 이어폰을 빼면 멈춤 (알아챈 뒤 {:.0} ms)", self.moves.pull_ms),
            m => String::from(m.word()),
        }
    }
    pub fn say_files(&self) -> String {
        let pick = |l: Load| -> Vec<&'static str> {
            CODECS.iter().filter(|&&c| self.load(c) == l).map(|c| c.word()).collect()
        };
        if pick(Load::Unknown).len() == CODECS.len() {
            return String::from("재지 않음");
        }
        let mut s = String::new();
        for (l, word) in
            [(Load::Heavy, "벅참"), (Load::Fast, "빠른 속도 필요"), (Load::Error, "오류"), (Load::Unknown, "재지 않음")]
        {
            let p = pick(l);
            if !p.is_empty() {
                let _ = write!(
                    s,
                    "{}{} {word}",
                    if s.is_empty() { "" } else { " · " },
                    if p.len() > 2 { format!("{}가지", p.len()) } else { p.join(", ") }
                );
            }
        }
        if s.is_empty() {
            s.push_str("시험한 네 가지 모두 여유 있음")
        }
        s
    }

    /// The file on the card: first for a person, then every number.
    pub fn text(&self) -> String {
        let mut o = String::with_capacity(6000);
        let d = &self.device;
        let w = &mut o;
        let _ = writeln!(
            w,
            "3DS Fliptune 진단 결과\r\n{} · 진단 앱 {}{}{}\r",
            self.clock,
            self.version,
            if self.sim { " · 에뮬레이터용 흉내 판, 실제 기록 아님" } else { "" },
            if self.early { " · 끝나기 전에 저장한 것. 뒤쪽은 아직 재지 않았음" } else { "" }
        );
        let _ = writeln!(
            w,
            "\r\n추천 출력   {}\r\n추천 화면   {}\r\n덮고 듣기   {}\r\n다녀온 뒤   {}\r\n주의할 파일 {}\r",
            self.say_output(),
            self.say_picture(),
            self.say_lid(),
            self.say_back(),
            self.say_files()
        );
        let _ = writeln!(
            w,
            "\r\n[기기]\r\n기종 {} (model {}, new {}) · 지역 {} · 커널 {:08X} · Luma {:08X} · {}\r",
            d.name(),
            d.model,
            d.is_new,
            d.region,
            d.kernel,
            d.luma,
            if d.homebrew { "3dsx" } else { "3dsx 실행기 아님" }
        );
        let _ = writeln!(w, "앱 메모리 {} KB (방식 {}, 시작할 때 나누지 않은 몫 {} KB) · 한 번에 잡히는 가장 큰 덩어리 힙 {} KB, 리니어 {} KB · VRAM {} KB\r", d.app_total >> 10, d.memtype, d.app_free >> 10, d.heap >> 10, d.linear >> 10, d.vram >> 10);
        let x = |v: f32| if v > 0.0 { format!("{v:.2}") } else { String::from("재지 못함") };
        let _ = writeln!(
            w,
            "일의 양(기본 속도의 본 코어 = 1) 빠른 속도 {} · 코어 1 {} (허용 {}%) · 코어 2 {} · 전지 {}/5 충전 {}\r",
            x(d.fast),
            x(d.core1),
            d.core1_share,
            if d.new() { x(d.core2) } else { String::from("없음") },
            d.battery,
            d.charging
        );
        let c = &self.card;
        let _ = writeln!(w, "\r\n[카드] {}\r\n쓰기 {:.0} KB/s (가장 느린 32 KB {:.0} ms) · 읽기 {:.0} KB/s (가장 느린 32 KB {:.0} ms) · 코드 {}\r", c.same.word(), c.write, c.worst_write, c.read, c.worst_read, c.code);
        let _ = writeln!(w, "\r\n[소리]  내장 마이크로 스피커 소리를 들어 판정\r");
        for s in &self.sounds {
            let _ = writeln!(w, "{} {} · 여는 데 {:.0} ms · 코드 {:08X} · 소리까지 {:.0} ms · 멈춤까지 {:.0} ms · 제때 나고 그침 {} · 다시 열기 {} · DSP {:.0}% · 놓친 틀 {}{}\r", s.out.word(), s.mark().word(), s.open_ms, s.code, s.start_ms, s.stop_ms, s.held.word(), s.again.word(), s.load, s.dropped, match s.ear { Mark::Ok => " · 귀로는 들림", Mark::Bad => " · 귀로도 안 들림", _ => "" });
            if s.open != Mark::Ok || !s.mic {
                continue;
            }
            for (n, h) in [("왼쪽 1,000 Hz", &s.left), ("오른쪽 1,500 Hz", &s.right)] {
                let _ = writeln!(
                    w,
                    "    {n} {} · 음높이 ×{:.4} {:+.0} ppm · 잡음 위 {:.0} dB · 크기 {:.0} dB · 끊김 {}\r",
                    if h.found { "들림" } else { "안 들림" },
                    h.ratio,
                    h.ppm,
                    h.snr,
                    h.level,
                    h.breaks.map_or(String::from("모름"), |b| format!("{b}"))
                );
            }
        }
        let _ = writeln!(w, "\r\n[디코더]  숫자는 실시간의 몇 배로 풀었는지\r");
        for x in &self.decodes {
            let _ = writeln!(w, "{} {} · 기본 {:.2}배 · 빠른 속도 {:.2}배 · 가장 느린 묶음 {:.1} ms · 속도 바꾸기 코어의 {:.1}%{} · 코드 {}\r", x.codec.word(), x.ok.word(), x.base, x.fast, x.worst, x.convert, if x.fixed > 0.0 { format!(" · 정수 디코더 {:.2}배", x.fixed) } else if x.fixed < 0.0 { String::from(" · 정수 디코더 실패") } else { String::new() }, x.code);
        }
        let _ =
            writeln!(w, "\r\n[화면]  소리 없이. 95%가 이 시간 안에 끝남, ms. 60장을 지킨 카세트 수 {}\r", self.room());
        for p in &self.pictures {
            let _ = writeln!(
                w,
                "{} {}장 {} · CPU {:.1} · GPU {:.1} · 놓친 화면 {}/{} · 가장 긴 사이 {:.0}\r",
                p.scene.word(),
                if p.half { 30 } else { 60 },
                if p.kept() { "여유" } else { "벅참" },
                p.cpu,
                p.gpu,
                p.missed,
                p.missed + p.frames,
                p.gap
            );
        }
        let _ = writeln!(w, "\r\n[함께]  읽고 풀고 소리 내면서 화면까지\r");
        for t in &self.together {
            let _ = writeln!(w, "{} {}{} · {} · {} {}장 · 끊김 {} · 가장 적게 남은 소리 {:.0} ms · 소리 일에 쓴 시간 {:.0}% · CPU {:.1} · GPU {:.1} · 놓친 화면 {}/{}{}\r", t.codec.word(), t.ok.word(), if t.fast { " (빠른 속도)" } else { "" }, if t.card { "카드" } else { "메모리" }, t.scene.word(), if t.half { 30 } else { 60 }, t.under, t.low_ms, t.busy, t.cpu, t.gpu, t.missed, t.missed + t.frames, if t.code != 0 { format!(" · 오류 {}", t.code) } else { String::new() });
        }
        let m = &self.moves;
        let _ = writeln!(w, "\r\n[전환]\r\n이어폰 꽂기 {} · 덮고 이어 재생 {} (끊김 {}, 가장 적게 남은 소리 {:.0} ms) · 화면 끄기 {}\r\n이어폰 빼기 {} ({:.0} ms) · 잠들기 {} · 깨어나기 {} · 다시 소리 {} · HOME 다녀오기 {} · 그 뒤 소리 {}\r", m.plug.word(), m.shut.word(), m.shut_under, m.shut_low, m.dark.word(), m.pull.word(), m.pull_ms, m.slept.word(), m.woke.word(), m.after.mark.word(), m.home.word(), m.home_after.mark.word());
        for (n, went, b) in [("잠든 뒤의 소리", m.slept, &m.after), ("HOME 뒤의 소리", m.home, &m.home_after)]
        {
            if went == Mark::Ok {
                w.push_str(&b.text(n))
            }
        }
        for (n, v) in [("지난번에 멈춰서 건너뛴 곳", &self.stuck), ("이번에 답이 없었던 곳", &self.lost)]
        {
            if !v.is_empty() {
                let _ = writeln!(w, "\r\n[{n}]\r\n{}\r", v.join(", "));
            }
        }
        if !self.why.is_empty() {
            let _ = writeln!(w, "\r\n[재지 않은 것과 까닭]\r\n{}\r", self.why.join("\r\n"));
        }
        let _ = writeln!(w, "\r\n[이 진단이 말해 주지 않는 것]\r\n좌우가 바뀌지 않았는지, 15 kHz 위의 소리, 한 시간 넘는 재생, 전지가 가는 시간은 재지 않았습니다.\r\n걸린 시간 {:.0}초\r\n\r\n{}\r", self.seconds, self.code());
        o
    }

    /// The same numbers for the square code: only the characters that pack tightest (0-9 A-Z space $%*+-./:).
    pub fn code(&self) -> String {
        let mut o = String::with_capacity(700);
        let d = &self.device;
        let n = |v: f32| -> i32 { libm::roundf(v.clamp(-9999.0, 99999.0)) as i32 };
        let w = &mut o;
        let _ = write!(
            w,
            "FT3D1{} M{}N{} K{:X} L{:X} R{}/{}/{}/{} S{}/{}.{}/{}",
            if self.sim { "SIM" } else { "" },
            d.model,
            d.is_new,
            d.kernel >> 16,
            d.luma >> 8,
            d.app_free >> 10,
            d.heap >> 10,
            d.linear >> 10,
            d.memtype,
            n(d.fast * 100.0),
            n(d.core1 * 100.0),
            d.core1_share,
            n(d.core2 * 100.0)
        );
        let c = &self.card;
        let _ = write!(w, " C{}{}/{}/{}/{}", c.same.c(), n(c.write), n(c.read), n(c.worst_write), n(c.worst_read));
        for s in &self.sounds {
            let _ = write!(
                w,
                " {}{}{}{}",
                match s.out {
                    Out::Open => "OA",
                    Out::Csnd => "OB",
                },
                s.mark().c(),
                s.held.c(),
                s.again.c()
            );
            if s.open == Mark::Bad {
                let _ = write!(w, "{:X}", s.code);
            }
            for h in [&s.left, &s.right] {
                let _ = write!(
                    w,
                    "/{}.{}.{}.{}",
                    n(h.ratio * 100.0),
                    n(h.ppm),
                    n(h.snr),
                    h.breaks.map_or(-1, |b| b as i32)
                );
            }
            let _ = write!(w, "/{}/{}/{}", n(s.start_ms), n(s.stop_ms), n(s.load));
            if s.ear != Mark::Skip {
                let _ = write!(w, "/E{}", s.ear.c());
            }
        }
        for x in &self.decodes {
            let _ = write!(
                w,
                " D{}{}{}/{}/{}/{}",
                x.codec as u8,
                x.ok.c(),
                n(x.base * 100.0),
                n(x.fast * 100.0),
                n(x.worst),
                n(x.convert * 10.0)
            );
            if x.fixed > 0.0 {
                let _ = write!(w, "/{}", n(x.fixed * 100.0));
            }
        }
        let sc = |s: &Scene, h: bool| -> String {
            format!(
                "{}{}{}{}",
                if s.wide {
                    'W'
                } else if s.stereo {
                    'S'
                } else {
                    'F'
                },
                s.copies,
                s.layers,
                if h { "H" } else { "" }
            )
        };
        for p in &self.pictures {
            let _ = write!(w, " G{}:{}/{}/{}", sc(&p.scene, p.half), n(p.cpu * 10.0), n(p.gpu * 10.0), p.missed);
        }
        for t in &self.together {
            let _ = write!(
                w,
                " T{}{}{}{}{}:{}/{}/{}/{}/{}/{}",
                t.codec as u8,
                t.ok.c(),
                sc(&t.scene, t.half),
                if t.fast { "+" } else { "" },
                if t.card { "" } else { "M" },
                if t.code != 0 { t.code } else { t.under as i32 },
                n(t.low_ms),
                n(t.busy),
                n(t.cpu * 10.0),
                n(t.gpu * 10.0),
                t.missed
            );
        }
        let m = &self.moves;
        let _ = write!(
            w,
            " V{}{}{}{}{}{}{}{}{}/{}/{}/{}",
            m.plug.c(),
            m.shut.c(),
            m.dark.c(),
            m.pull.c(),
            m.slept.c(),
            m.woke.c(),
            m.after.mark.c(),
            m.home.c(),
            m.home_after.mark.c(),
            m.shut_under,
            n(m.shut_low),
            n(m.pull_ms)
        );
        for (k, went, b) in [('Z', m.slept, &m.after), ('H', m.home, &m.home_after)] {
            if went == Mark::Ok {
                w.push_str(&b.code(k))
            }
        }
        if !self.stuck.is_empty() {
            let _ = write!(w, " X{}", self.stuck.len());
        }
        if !self.lost.is_empty() {
            let _ = write!(w, " Y{}", self.lost.len());
        }
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn good(out: Out) -> Sound {
        let h = Heard {
            found: true,
            ratio: 1.0,
            ppm: 3.0,
            snr: 40.0,
            level: -30.0,
            breaks: Some(0),
            on_ms: 1.0,
            off_ms: 9.0,
        };
        Sound { open: Mark::Ok, again: Mark::Ok, held: Mark::Ok, mic: true, left: h, right: h, ..Sound::new(out) }
    }
    const FLAT: Scene = Scene { stereo: false, wide: false, copies: 1, layers: 0 };
    const DEEP: Scene = Scene { stereo: true, wide: false, copies: 1, layers: 0 };
    fn pic(scene: Scene, cpu: f32, gpu: f32) -> Picture {
        Picture { scene, half: false, cpu, gpu, gap: 17.0, missed: 0, frames: 120 }
    }
    fn slow(scene: Scene, cpu: f32, gpu: f32) -> Picture {
        Picture { half: true, frames: 60, ..pic(scene, cpu, gpu) }
    }
    fn tog(codec: Codec, fast: bool, scene: Scene, under: u32) -> Together {
        Together {
            codec,
            fast,
            scene,
            half: false,
            card: true,
            code: 0,
            under,
            low_ms: 80.0,
            busy: 40.0,
            cpu: 3.0,
            gpu: 5.0,
            missed: 0,
            frames: 400,
            ok: Mark::of(under == 0),
        }
    }
    fn back() -> Back {
        let h = Heard { on_ms: 220.0, off_ms: 1410.0, ..good(Out::Open).left };
        Back {
            mark: Mark::Ok,
            tries: 1,
            volume: 40,
            amp: 0.35,
            on: 200.0,
            off: 1400.0,
            left: h,
            right: h,
            ..Back::default()
        }
    }
    fn sample() -> Report {
        let deep4 = Scene { copies: 4, ..DEEP };
        Report {
            version: "0.1.0",
            clock: "20261224-203000".into(),
            device: Device { model: 4, is_new: 1, homebrew: true, core1_share: 30, ..Device::default() },
            sounds: vec![good(Out::Open), good(Out::Csnd)],
            decodes: CODECS
                .iter()
                .map(|&codec| Decode {
                    codec,
                    ok: Mark::Ok,
                    code: 0,
                    base: 4.0,
                    fast: 14.0,
                    worst: 9.0,
                    convert: 7.1,
                    fixed: 0.0,
                })
                .collect(),
            pictures: vec![
                pic(FLAT, 2.0, 3.0),
                pic(DEEP, 3.0, 6.0),
                pic(deep4, 5.0, 14.0),
                pic(Scene { wide: true, ..FLAT }, 2.0, 5.0),
            ],
            together: vec![
                tog(Codec::Mp3, false, DEEP, 0),
                tog(Codec::HeAac, false, DEEP, 0),
                tog(Codec::Flac, false, DEEP, 2),
                tog(Codec::Flac, true, DEEP, 0),
                tog(Codec::Opus, false, DEEP, 0),
            ],
            moves: Moves {
                plug: Mark::Ok,
                shut: Mark::Ok,
                pull: Mark::Ok,
                pull_ms: 31.0,
                slept: Mark::Ok,
                woke: Mark::Ok,
                after: back(),
                home: Mark::Ok,
                home_after: back(),
                ..Moves::default()
            },
            seconds: 250.0,
            ..Report::default()
        }
    }
    #[test]
    fn a_good_machine() {
        let r = sample();
        println!("{}", r.text());
        assert_eq!(r.output(), Some(Out::Open));
        assert_eq!(r.lid(), Mark::Ok);
        assert_eq!(r.wide(), Mark::Ok);
        assert_eq!(r.load(Codec::Flac), Load::Fast);
        assert_eq!(r.load(Codec::Mp3), Load::Fine);
        // four cassettes were drawn, but never with music: they are room to spare, not the recommendation
        assert_eq!(r.picture(), Some((DEEP, false, true)));
        assert_eq!(r.room(), 1);
        assert!(!r.say_picture().contains("카세트"));
        // a song that only plays under the flat picture costs the deep one its place; a song that never plays does not
        let mut b = r.clone();
        b.together.retain(|t| t.codec != Codec::Flac);
        b.together.push(tog(Codec::Flac, true, DEEP, 3));
        assert_eq!(b.load(Codec::Flac), Load::Unknown); // the lightest way was not tried
        b.together.push(Together { half: true, ..tog(Codec::Flac, true, FLAT, 1) });
        assert_eq!(b.picture(), Some((DEEP, false, true)));
        assert_eq!(b.load(Codec::Flac), Load::Heavy);
        b.together.push(tog(Codec::Flac, true, FLAT, 0));
        assert_eq!(b.picture(), Some((FLAT, false, false)));
        assert!(b.say_picture().contains("곡 없이"));
        let c = r.code();
        println!("{} characters", c.len());
        assert!(c.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_uppercase() || b" $%*+-./:".contains(&b)), "{c}");
        assert!(c.len() < 600);
    }
    #[test]
    fn compatible_output_comes_first_and_silence_disqualifies() {
        let mut r = sample();
        r.sounds[0].left.found = false;
        assert_eq!(r.sound(Out::Open), Mark::Bad);
        assert_eq!(r.output(), Some(Out::Csnd));
        r.sounds[1].again = Mark::Bad;
        assert_eq!(r.output(), None);
        assert_eq!(r.say_output(), "되는 출력이 없음")
    }
    #[test]
    fn one_side_alone_proves_nothing_unless_the_other_output_had_both() {
        let mut r = sample();
        for s in &mut r.sounds {
            s.right.found = false
        }
        assert_eq!(r.output(), None);
        assert_eq!(r.sound(Out::Open), Mark::Skip);
        assert!(r.say_output().contains("왼쪽만"));
        r.sounds[1].right.found = true;
        assert_eq!(r.output(), Some(Out::Csnd));
        assert_eq!(r.sound(Out::Open), Mark::Bad);
        r.sounds[0].left.breaks = Some(2);
        r.sounds[1].right.found = false;
        assert_eq!(r.sound(Out::Open), Mark::Bad);
    }
    #[test]
    fn wrong_pitch_or_a_break_fails() {
        let mut s = good(Out::Csnd);
        s.left.ratio = 0.6875;
        assert_eq!(s.mark(), Mark::Bad);
        let mut s = good(Out::Csnd);
        s.right.breaks = Some(1);
        assert_eq!(s.mark(), Mark::Bad);
        let mut s = good(Out::Csnd);
        s.right.breaks = None;
        assert_eq!(s.mark(), Mark::Ok);
        assert!(s.unsure())
    }
    #[test]
    fn a_deaf_microphone_is_settled_by_ear() {
        let mut r = sample();
        for s in &mut r.sounds {
            s.left.found = false;
            s.right.found = false;
            s.ear = Mark::Ok
        }
        assert_eq!(r.output(), None);
        assert!(r.say_output().contains("귀로만"));
        r.sounds[0].ear = Mark::Bad;
        assert_eq!(r.sound(Out::Open), Mark::Bad);
        // nobody answered: that is not a broken output
        r.sounds[0].ear = Mark::Skip;
        assert_eq!(r.sound(Out::Open), Mark::Skip);
        r.sounds[1].ear = Mark::Skip;
        assert!(r.say_output().starts_with("모름"))
    }
    #[test]
    fn coming_back_must_have_been_seen() {
        let mut s = good(Out::Csnd);
        s.again = Mark::Skip;
        assert_eq!(s.mark(), Mark::Skip);
        let mut r = sample();
        for s in &mut r.sounds {
            s.again = Mark::Skip
        }
        assert_eq!(r.output(), None);
        assert_eq!(r.say_output(), "재지 않음")
    }
    #[test]
    fn no_song_no_promise() {
        let mut r = sample();
        for d in &mut r.decodes {
            d.ok = Mark::Bad
        }
        r.together.clear();
        assert_eq!(r.picture(), Some((DEEP, false, false)));
        assert!(r.say_picture().contains("곡 없이"))
    }
    #[test]
    fn a_tone_that_ended_early_fails() {
        let mut s = good(Out::Csnd);
        s.held = Mark::Bad;
        assert_eq!(s.mark(), Mark::Bad)
    }
    /// The New 3DS XL with 0.2.0: everything about the lid was right, only the listens after sleep and HOME were not.
    #[test]
    fn a_bad_listen_afterwards_does_not_spoil_the_lid() {
        let mut r = sample();
        assert_eq!(r.say_back(), "잠들기 됨 · HOME 됨");
        r.moves.after.right.breaks = Some(2);
        r.moves.after.mark = r.moves.after.judge();
        assert_eq!(r.moves.after.mark, Mark::Bad);
        assert_eq!(r.lid(), Mark::Ok);
        assert!(r.say_back().contains("잠들기 소리가 이상함"));
        assert!(r.text().contains("끊김 2 · 소리까지 20 ms"));
        r.moves.woke = Mark::Bad;
        assert!(r.say_back().contains("못 돌아옴"));
        assert_eq!(r.lid(), Mark::Ok);
        r.moves.shut = Mark::Bad;
        assert_eq!(r.lid(), Mark::Bad);
    }
    #[test]
    fn a_listen_that_heard_nothing_proves_nothing() {
        let mut b = back();
        assert_eq!(b.judge(), Mark::Ok);
        b.right.found = false;
        assert_eq!(b.judge(), Mark::Skip);
        b.left.found = false;
        assert_eq!(b.judge(), Mark::Skip);
        b.ear = Mark::Ok;
        assert_eq!(b.judge(), Mark::Skip);
        b.ear = Mark::Bad;
        assert_eq!(b.judge(), Mark::Bad);
        let mut b = back();
        b.left.off_ms = 700.0;
        assert_eq!(b.judge(), Mark::Bad);
        b.code = -5;
        b.tries = 0;
        assert_eq!(b.judge(), Mark::Bad);
        assert_eq!(Back::default().judge(), Mark::Skip);
    }
    #[test]
    fn an_error_is_not_a_slow_machine() {
        let mut r = sample();
        r.together.retain(|t| t.codec != Codec::Opus);
        r.together.push(Together { code: -21, ..tog(Codec::Opus, false, DEEP, 1) });
        assert_eq!(r.load(Codec::Opus), Load::Error);
        assert!(r.say_files().contains("Opus 128k 오류"));
        assert_eq!(r.picture(), Some((DEEP, false, true)));
        let mut r = sample();
        r.decodes[0].ok = Mark::Bad;
        assert_eq!(r.load(Codec::Mp3), Load::Error);
    }
    #[test]
    fn a_picture_that_skips_is_not_kept() {
        let mut r = sample();
        r.together.clear();
        r.pictures = vec![Picture { missed: 61, frames: 59, ..pic(DEEP, 10.0, 10.0) }, pic(FLAT, 3.0, 3.0)];
        assert_eq!(r.picture(), Some((FLAT, false, false)))
    }
    #[test]
    fn thirty_with_music_does_not_prove_sixty() {
        let mut r = sample();
        r.pictures = vec![pic(DEEP, 5.0, 5.0)];
        for t in &mut r.together {
            t.half = true
        }
        assert_eq!(r.picture(), Some((DEEP, false, false)))
    }
    #[test]
    fn an_unknown_model_is_promised_nothing() {
        let d = Device { model: -1, ..Device::default() };
        assert!(!d.deep() && !d.wide() && !d.lid())
    }
    #[test]
    fn no_microphone_is_not_a_failure() {
        let mut s = good(Out::Open);
        s.mic = false;
        assert_eq!(s.mark(), Mark::Skip)
    }
    #[test]
    fn nothing_measured_says_so() {
        let r = Report::default();
        assert_eq!(r.output(), None);
        assert_eq!(r.say_picture(), "재지 않음");
        assert_eq!(r.say_files(), "재지 않음");
        assert_eq!(r.lid(), Mark::Skip)
    }
    #[test]
    fn slow_pictures_fall_to_thirty() {
        let mut r = sample();
        r.together.clear();
        r.pictures = vec![pic(FLAT, 4.0, 13.0), slow(FLAT, 4.0, 13.0), pic(DEEP, 6.0, 22.0), slow(DEEP, 6.0, 22.0)];
        assert_eq!(r.picture(), Some((DEEP, true, false)))
    }
}
