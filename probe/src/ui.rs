// SPDX-License-Identifier: GPL-3.0-only
//! A check list on paper: everything the user sees is drawn here, point by point, into two RGB565 pictures.
use crate::sys::*;
use alloc::{string::String, vec, vec::Vec};

macro_rules! asset {
    ($f:literal) => {{
        #[repr(C, align(16))]
        struct A<T: ?Sized>(T);
        static D: &A<[u8]> = &A(*include_bytes!(concat!("../assets/out/", $f)));
        &D.0
    }};
}
pub(crate) use asset;

pub const INK: u16 = rgb(58, 46, 42);
pub const GRAY: u16 = rgb(128, 114, 100);
pub const RED: u16 = rgb(198, 48, 40);
pub const BLUE: u16 = rgb(38, 92, 168);
pub const PAPER: u16 = rgb(249, 242, 224);
pub const fn rgb(r: u16, g: u16, b: u16) -> u16 {
    (r >> 3) << 11 | (g >> 2) << 5 | b >> 3
}

pub struct Font(&'static [u8]);
pub static F11: Font = Font(asset!("f11.fnt"));
pub static F11B: Font = Font(asset!("f11b.fnt"));
pub static F14: Font = Font(asset!("f14.fnt"));
fn u16le(d: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([d[i], d[i + 1]])
}
impl Font {
    fn glyph(&self, c: char) -> Option<(&'static [u8], usize)> {
        let n = u16le(self.0, 4) as usize;
        let (mut a, mut b) = (0, n);
        while a < b {
            let m = (a + b) / 2;
            let r = 8 + m * 12;
            match (u16le(self.0, r) as u32).cmp(&(c as u32)) {
                core::cmp::Ordering::Equal => return Some((&self.0[r..r + 12], 8 + n * 12)),
                core::cmp::Ordering::Less => a = m + 1,
                _ => b = m,
            }
        }
        None
    }
    pub fn width(&self, s: &str) -> i32 {
        s.chars().map(|c| self.glyph(c).map_or(6, |(r, _)| r[2] as i32)).sum()
    }
    /// Breaks at spaces, as Korean is read best.
    pub fn wrap(&self, s: &str, w: i32) -> Vec<String> {
        let mut out = vec![];
        for part in s.split('\n') {
            let mut line = String::new();
            for word in part.split(' ') {
                let mut t = line.clone();
                if !t.is_empty() {
                    t.push(' ')
                }
                t.push_str(word);
                if self.width(&t) > w && !line.is_empty() {
                    out.push(core::mem::take(&mut line));
                    line.push_str(word)
                } else {
                    line = t
                }
            }
            out.push(line)
        }
        out
    }
}
pub struct Canvas {
    pub px: Vec<u16>,
    pub w: i32,
    pub h: i32,
}
impl Canvas {
    pub fn new(w: i32, h: i32) -> Canvas {
        Canvas { px: vec![0; (w * h) as usize], w, h }
    }
    pub fn paper(&mut self, img: &[u8]) {
        for (d, s) in self.px.iter_mut().zip(img.chunks_exact(2)) {
            *d = u16::from_le_bytes([s[0], s[1]])
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u16) {
        for yy in y.max(0)..(y + h).min(self.h) {
            for xx in x.max(0)..(x + w).min(self.w) {
                self.px[(yy * self.w + xx) as usize] = c
            }
        }
    }
    /// `y` is the top of the line. Returns where the next letter would go.
    pub fn text(&mut self, f: &Font, mut x: i32, y: i32, s: &str, c: u16) -> i32 {
        for ch in s.chars() {
            let Some((r, base)) = f.glyph(ch) else {
                self.rect(x + 1, y + 3, 4, 7, c);
                x += 6;
                continue;
            };
            let (w, h) = (r[3] as i32, r[4] as i32);
            let at = base + u32::from_le_bytes([r[8], r[9], r[10], r[11]]) as usize;
            let row = (w as usize + 7) / 8;
            let (ox, oy) = (x + r[5] as i8 as i32, y + r[6] as i8 as i32);
            for j in 0..h {
                for i in 0..w {
                    if f.0[at + j as usize * row + i as usize / 8] >> (7 - i % 8) & 1 != 0 {
                        let (px, py) = (ox + i, oy + j);
                        if px >= 0 && py >= 0 && px < self.w && py < self.h {
                            self.px[(py * self.w + px) as usize] = c
                        }
                    }
                }
            }
            x += r[2] as i32;
        }
        x
    }
    pub fn right(&mut self, f: &Font, x: i32, y: i32, s: &str, c: u16) {
        let w = f.width(s);
        self.text(f, x - w, y, s, c);
    }
    pub fn lines(&mut self, f: &Font, x: i32, mut y: i32, w: i32, step: i32, s: &str, c: u16) -> i32 {
        for l in f.wrap(s, w) {
            self.text(f, x, y, &l, c);
            y += step
        }
        y
    }
    /// One frame of a sprite file (several frames may be stacked).
    pub fn sprite(&mut self, d: &[u8], x: i32, y: i32, frame: i32, frames: i32) {
        let (w, full) = (u16le(d, 0) as i32, u16le(d, 2) as i32);
        let h = full / frames;
        let n = (w * full) as usize;
        let (col, cov) = (&d[4..4 + n * 2], &d[4 + n * 2..]);
        for j in 0..h {
            for i in 0..w {
                let (px, py) = (x + i, y + j);
                if px < 0 || py < 0 || px >= self.w || py >= self.h {
                    continue;
                }
                let k = ((frame * h + j) * w + i) as usize;
                let a = cov[k] as u32;
                if a == 0 {
                    continue;
                }
                let s = u16le(col, k * 2) as u32;
                let q = &mut self.px[(py * self.w + px) as usize];
                let b = *q as u32;
                let m = |sh: u32, mask: u32| ((s >> sh & mask) * a + (b >> sh & mask) * (255 - a) + 127) / 255 << sh;
                *q = (m(11, 31) | m(5, 63) | m(0, 31)) as u16;
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tick {
    Wait,
    Now,
    Ok,
    Bad,
    Skip,
}
pub struct Row {
    pub name: &'static str,
    pub tick: Tick,
    pub note: String,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Pic {
    Reel,
    Plug,
    Shut,
    Pull,
    Open,
    Home,
}

pub struct Ui {
    pub top: Canvas,
    pub low: Canvas,
    pub rows: Vec<Row>,
    pub head: String,
    pub body: String,
    pub hint: String,
    pub pic: Pic,
    step: usize,
    t0: u64,
    last: u64,
    frame: i32,
    stale: bool,
    pub gpu: bool,
    pub quit: bool,
}
impl Ui {
    pub fn new(names: &[&'static str]) -> Ui {
        Ui {
            top: Canvas::new(400, 240),
            low: Canvas::new(320, 240),
            rows: names.iter().map(|&name| Row { name, tick: Tick::Wait, note: String::new() }).collect(),
            head: String::new(),
            body: String::new(),
            hint: String::new(),
            pic: Pic::Reel,
            step: 0,
            t0: now(),
            last: 0,
            frame: 0,
            stale: true,
            gpu: false,
            quit: false,
        }
    }
    pub fn say(&mut self, head: &str, body: &str) {
        self.head = head.into();
        self.body = body.into();
        self.hint.clear();
        self.draw_top();
    }
    pub fn begin(&mut self, step: usize) {
        self.step = step;
        self.rows[step].tick = Tick::Now;
        self.pic = Pic::Reel;
        self.stale = true;
    }
    pub fn note(&mut self, step: usize, s: &str) {
        self.rows[step].note = s.into();
        self.stale = true;
    }
    pub fn end(&mut self, step: usize, t: Tick, note: &str) {
        self.rows[step].tick = t;
        self.note(step, note);
        self.draw_low();
    }
    pub fn seconds(&self) -> f32 {
        since(self.t0) / 1000.0
    }

    pub fn draw_top(&mut self) {
        let c = &mut self.top;
        c.paper(asset!("top.565"));
        c.text(&F11, 30, 32, "3DS Fliptune 진단", GRAY);
        let n = alloc::format!("{} / {}", (self.step + 1).min(self.rows.len()), self.rows.len());
        c.right(&F11, 370, 32, &n, GRAY);
        let blink = self.frame / 3 % 2 == 0;
        let (d, x, y): (&[u8], i32, i32) = match self.pic {
            Pic::Reel => {
                c.sprite(asset!("reel.spr"), 32, 76, self.frame % 6, 6);
                (&[], 0, 0)
            }
            Pic::Plug => (if blink { asset!("plug0.spr") } else { asset!("plug1.spr") }, 22, 62),
            Pic::Shut => (if blink { asset!("shut0.spr") } else { asset!("shut1.spr") }, 22, 62),
            Pic::Pull => (if blink { asset!("pull0.spr") } else { asset!("pull1.spr") }, 22, 62),
            Pic::Open => (if blink { asset!("open0.spr") } else { asset!("open1.spr") }, 22, 62),
            Pic::Home => (asset!("home.spr"), 22, 62),
        };
        if !d.is_empty() {
            c.sprite(d, x, y, 0, 1)
        }
        let x = match self.pic {
            Pic::Reel => 184,
            _ => 214,
        };
        let w = 372 - x;
        let y = c.lines(&F14, x, 70, w, 20, &self.head, INK);
        c.lines(&F11, x, y + 6, w, 17, &self.body, INK);
        if !self.hint.is_empty() {
            c.text(&F11, x, 200, &self.hint, GRAY);
        }
        // how far along: a pencil line under the words
        let done = self.rows.iter().filter(|r| !matches!(r.tick, Tick::Wait | Tick::Now)).count() as i32;
        let all = self.rows.len() as i32;
        c.rect(30, 218, 340, 1, rgb(212, 200, 176));
        c.rect(30, 217, 340 * done / all, 2, RED);
        if !self.gpu {
            unsafe { p_blit(0, self.top.px.as_ptr(), 400, 240) }
        }
    }
    pub fn draw_low(&mut self) {
        self.stale = false;
        let c = &mut self.low;
        c.paper(asset!("bottom.565"));
        c.text(&F14, 24, 28, "확인할 것", INK);
        c.right(&F11, 298, 32, "START 그만하고 결과 보기", GRAY);
        for (i, r) in self.rows.iter().enumerate() {
            let y = 58 + i as i32 * 22;
            let col = if r.tick == Tick::Wait { GRAY } else { INK };
            match r.tick {
                Tick::Wait => {}
                Tick::Now => c.sprite(asset!("now.spr"), 20, y + 1, 0, 1),
                Tick::Ok => c.sprite([asset!("ok0.spr"), asset!("ok1.spr"), asset!("ok2.spr")][i % 3], 20, y, 0, 1),
                Tick::Bad => c.sprite(asset!("no.spr"), 20, y + 1, 0, 1),
                Tick::Skip => c.sprite(asset!("skip.spr"), 20, y + 1, 0, 1),
            }
            c.text(&F11B, 48, y + 5, r.name, col);
            c.right(
                &F11,
                300,
                y + 5,
                &r.note,
                if r.tick == Tick::Bad {
                    RED
                } else if r.tick == Tick::Now {
                    BLUE
                } else {
                    GRAY
                },
            );
        }
        if self.gpu {
            unsafe { g_bottom(self.low.px.as_ptr()) }
        } else {
            unsafe { p_blit(1, self.low.px.as_ptr(), 320, 240) }
        }
    }
    /// Called again and again while something is going on. Keeps the system served, the reels turning and START working.
    pub fn tick(&mut self) -> bool {
        if !alive() {
            self.quit = true;
            return false;
        } // nothing may be drawn any more
        #[cfg(feature = "sim")]
        crate::steps::sim::press(self.seconds());
        if unsafe { p_keys() } & (1 << 3) != 0 {
            crate::CUT.store(true, core::sync::atomic::Ordering::Relaxed)
        }
        if since(self.last) > 140.0 {
            self.last = now();
            self.frame += 1;
            if !self.gpu {
                self.draw_top()
            }
        }
        if self.stale {
            self.draw_low()
        }
        !self.quit && !crate::cut()
    }
    /// Waits while `busy` says so, at most `ms`. False when time ran out or the user stopped.
    /// A button counts only if it goes down after the wait began.
    /// When it is the user who is waited for, the list says how many seconds are left.
    pub fn wait(&mut self, ms: f32, mut done: impl FnMut() -> bool) -> bool {
        let t = now();
        if !self.tick() {
            return false;
        }
        let hands = !self.hint.is_empty();
        let mut told = u32::MAX;
        loop {
            sleep(8);
            if hands {
                let left = ((ms - since(t)).max(0.0) / 1000.0) as u32 + 1;
                if left != told {
                    told = left;
                    self.note(self.step, &alloc::format!("{left}초 기다려요"))
                }
            }
            let on = self.tick();
            let yes = on && done();
            if !on || yes || since(t) > ms {
                if hands {
                    self.hint.clear();
                    self.note(self.step, "")
                }
                return yes;
            }
        }
    }
}
