// SPDX-License-Identifier: MIT
//! The page of the equalizer: ten sliders for the finger, the buttons and the pad, a switch and the presets. What is moved is
//! heard at once; the first move away from a preset makes it the owner's own setting. Above it, and wherever the owner wants
//! it, stands the picture of the sound: `Meter`.
use super::*;
use crate::model::{BANDS, OWN, WAVE};

/// Half decibels up and down, and points on the glass for one of them
const MOST: i32 = 24;
const STEP: f32 = 2.0;
/// The knob at 0 lies so far below the top of its field
const ZERO: f32 = 58.0;
/// A finger so near to the knob holds it where it touched it; elsewhere the knob comes to the finger.
const KNOB: f32 = 13.0;
/// The value stands there for so long after it was changed
const TOLD: u32 = 1500;
/// Line above the sliders: the switch at its right end, the preset left of it
const HEAD: Rect = Rect::new(10.0, 32.0, 300.0, 24.0);

pub struct Tone {
    /// The band that the buttons move
    pub band: u8,
    /// Where B goes
    pub from: Page,
    /// The preset that comes back when it is switched on
    pub last: i32,
    /// From the knob to the finger, and whether the finger has moved it
    grip: (f32, bool),
    told: u32,
    /// The pad: not yet whole steps up or down, and that it lies to the side
    pad: (f32, bool),
}
impl Default for Tone {
    fn default() -> Tone {
        Tone { band: 0, from: Page::Settings, last: OWN, grip: (0.0, false), told: 0, pad: (0.0, false) }
    }
}
impl Tone {
    /// The value is said instead of the name of the page
    pub fn tells(&self) -> bool {
        self.told > 0
    }
    pub fn told(&self) -> u32 {
        self.told
    }
    pub fn step(&mut self, m: &dyn Model, ms: u32) -> bool {
        let eq = m.setting(Setting::Eq);
        if eq > 0 {
            self.last = eq;
        }
        let was = self.told;
        self.told = was.saturating_sub(ms);
        was > 0 && self.told == 0
    }
    /// What the sliders show: also while it is switched off, for that is what comes back
    pub fn gains(&self, m: &dyn Model) -> [i8; BANDS] {
        m.gains(self.preset(m))
    }
    pub fn preset(&self, m: &dyn Model) -> i32 {
        match m.setting(Setting::Eq) {
            0 => self.last,
            n => n,
        }
    }
}
/// Name and switch lie in one line of the settings, the preset in another one that ends before the switch.
pub fn head(t: &Type, large: bool, w: &Words, preset: &str) -> (Rect, [Rect; 2], Rect, Rect) {
    let switch = kit::cells(t, large, HEAD, &[w.off, w.on]);
    let line = Rect { w: switch[0].x - 4.0 - HEAD.x, ..HEAD };
    (HEAD, [switch[0], switch[1]], line, kit::cells(t, large, line, &[preset])[0])
}
impl Screens {
    pub(super) fn tone_things(&self, m: &dyn Model, t: &Type, f: &mut dyn FnMut(Thing, Rect)) {
        let w = Self::words(m);
        let (line, switch, _, preset) = head(t, Self::large(m), w, sheets::eq_name(self.tone.preset(m), w));
        let high = |r: Rect| Rect { y: line.y, h: line.h, ..r };
        f(Thing::Preset, high(preset));
        switch.into_iter().enumerate().for_each(|(i, r)| f(Thing::Switch(i as u8), high(r)));
        at::EQ.iter().enumerate().for_each(|(i, r)| f(Thing::Band(i as u8), *r));
    }
    /// The finger comes down on a slider.
    pub(super) fn grip(&mut self, m: &dyn Model, band: u8, y: f32) {
        let i = band as usize % BANDS;
        let off = y - (at::EQ[i].y + ZERO - STEP * self.tone.gains(m)[i] as f32);
        self.tone.band = i as u8;
        self.tone.grip = if off.abs() <= KNOB { (off, false) } else { (0.0, true) };
        self.tone.told = TOLD;
    }
    pub(super) fn slide(&mut self, m: &dyn Model, y: f32, out: &mut Vec<Intent>) {
        self.tone.told = TOLD;
        // a finger that only lies there changes nothing
        self.tone.grip.1 |= self.hand.finger.far >= STEP;
        let (off, moved) = self.tone.grip;
        if moved {
            let i = self.tone.band as usize;
            let v = libm::roundf((at::EQ[i].y + ZERO - (y - off)) / STEP) as i32;
            // 0 holds the finger a little; half a decibel is for the buttons
            self.tune(m, if v.abs() <= 1 { 0 } else { v }, out);
        }
    }
    /// Sets the chosen band. The rest stays as it was, and all of it becomes the owner's own setting.
    fn tune(&mut self, m: &dyn Model, to: i32, out: &mut Vec<Intent>) {
        let (i, to) = (self.tone.band as usize, to.clamp(-MOST, MOST) as i8);
        let mut all = self.tone.gains(m);
        self.tone.told = TOLD;
        if all[i] == to {
            return;
        }
        if to == 0 || to.unsigned_abs() as i32 == MOST {
            self.sound(Touch::Row);
        }
        all[i] = to;
        self.tone.last = OWN;
        out.push(Intent::Gains(all));
        if m.setting(Setting::Eq) != OWN {
            out.push(Intent::Set(Setting::Eq, OWN));
        }
    }
    pub(super) fn switch(&mut self, m: &dyn Model, on: bool, out: &mut Vec<Intent>) {
        if on != (m.setting(Setting::Eq) > 0) {
            self.sound(if on { Touch::On } else { Touch::Off });
            out.push(Intent::Set(Setting::Eq, if on { self.tone.last } else { 0 }));
        }
    }
    pub(super) fn presets(&mut self, m: &dyn Model, t: &Type) {
        self.sound(Touch::Open);
        let w = Self::words(m);
        let (.., from) = head(t, Self::large(m), w, sheets::eq_name(self.tone.preset(m), w));
        self.open_sheet(m, Sheets::Eq, from, None);
    }
    pub(super) fn keys_on_tone(&mut self, m: &dyn Model, t: &Type, i: &Input, out: &mut Vec<Intent>) {
        let (k, way) = (self.hand.keys, self.way());
        if k.down.has(Keys::A) {
            self.switch(m, m.setting(Setting::Eq) == 0, out);
        }
        if k.down.has(Keys::X) {
            return self.presets(m, t);
        }
        if k.down.has(Keys::SELECT) {
            self.star(m, out);
        }
        // the pad to the side goes on by one band, up and down it moves the slider like a finger
        let (x, y) = i.pad;
        let lies = x.abs() > 0.6 && x.abs() > y.abs();
        let push = lies && !self.tone.pad.1;
        self.tone.pad.1 = lies || self.tone.pad.1 && x.abs() > 0.4;
        let side =
            k.again.has(Keys::RIGHT) as i32 - k.again.has(Keys::LEFT) as i32 + if push { x.signum() as i32 } else { 0 };
        if side != 0 {
            self.tone.band = (self.tone.band as i32 + side).rem_euclid(BANDS as i32) as u8;
            (self.tone.told, self.buttons) = (TOLD, true);
            self.sound(Touch::Row);
        }
        let up = if lies { 0.0 } else { stick(y) } + stick(i.stick.1);
        if up == 0.0 {
            self.tone.pad.0 = 0.0;
        } else {
            // 24 steps a second at the most
            self.tone.pad.0 += up * 0.024 * i.dt as f32;
            self.buttons = true;
        }
        let whole = self.tone.pad.0 as i32;
        self.tone.pad.0 -= whole as f32;
        if whole != way {
            self.tune(m, self.tone.gains(m)[self.tone.band as usize] as i32 + whole - way, out);
        }
    }
}

/// The picture of the sound: what the engine hears, as the themes want it, with peaks that stay for a moment
pub struct Meter {
    pub history: crate::instrument::History,
    pub wave: [[u8; WAVE]; 2],
    pub bands: [u8; 24],
    pub peaks: [u8; 24],
    pub levels: [u8; 2],
    /// The peaks, and how long each has stood there
    held: [(f32, f32); 24],
}
/// Seconds a peak stands, and for its way down
const STAY: f32 = 0.6;
const FALL: f32 = 1.1;
impl Default for Meter {
    fn default() -> Meter {
        Meter {
            history: crate::instrument::History::default(),
            wave: [[128; WAVE]; 2],
            bands: [0; 24],
            peaks: [0; 24],
            levels: [0; 2],
            held: [(0.0, 0.0); 24],
        }
    }
}
impl Meter {
    /// True when it looks different from before
    pub fn step(&mut self, m: &dyn Model, dt: f32) -> bool {
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
        let heard = m.bands();
        for ((top, age), v) in self.held.iter_mut().zip(heard) {
            *age += dt;
            if v >= *top {
                (*top, *age) = (v, 0.0);
            } else if *age > STAY {
                *top = (*top - dt / FALL).max(v);
            }
        }
        let (bands, levels, peaks) = (heard.map(byte), m.needle().map(byte), self.held.map(|h| byte(h.0)));
        let wave = m.wave();
        let new = (bands, levels, peaks) != (self.bands, self.levels, self.peaks) || wave != self.wave;
        (self.bands, self.levels, self.peaks, self.wave) = (bands, levels, peaks, wave);
        let scroll = m.setting(Setting::Upper) == 3 && self.history.step(m.now(), bands);
        new || scroll
    }
}
