// SPDX-License-Identifier: MIT
//! The small sounds of buttons and toys, mixed over the music.
use crate::shared::Shared;
use crate::{Bank, Cue};
use alloc::{boxed::Box, sync::Arc};
use ft_base::sync::{Rx, Tx};
use ft_dsp::{Frame, Rate};

/// A bank and its number, to know which cue was meant for which bank
pub type Numbered = Box<(u32, Arc<Bank>)>;
/// Bank, cue, and (for a stereo recording) its right channel in the same bank.
pub(crate) type Request = (u32, Cue, Option<u16>);
const VOICES: usize = 8;
/// Seconds in which the sounds of a bank go when the next one takes over
const GO: f32 = 0.25;
/// The same for the oldest sound when a new one takes its place: without it that is a click
const YIELDS: f32 = 0.002;
/// In place of a cue: what sounds now goes within so many seconds, what comes after this does not.
pub fn hush(seconds: f32) -> Cue {
    Cue { sound: HUSH, gain: seconds, pan: 0.0, speed: 0.0 }
}
const HUSH: u16 = u16::MAX;

#[derive(Clone, Copy, Default)]
struct Playing {
    on: bool,
    sound: u16,
    /// Place in the sound, whole values and 1/2^32 of one, and how far it goes with every frame
    at: u32,
    part: u32,
    step: u32,
    step_part: u32,
    left: f32,
    right: f32,
    /// What is left of it, 1 to 0, and how much of that goes with every frame
    level: f32,
    go: f32,
}
pub struct Mixer {
    cues: Rx<Request>,
    /// Banks that are not used any more go back, because this thread never frees memory
    old: Tx<Numbered>,
    bank: Option<Numbered>,
    /// It takes over as soon as nothing sounds any more
    next: Option<Numbered>,
    /// What is left of the sounds while `next` waits, 1 to 0
    left: f32,
    voices: [Playing; VOICES],
    /// Where the sounds stood that had to give way, on its way to nothing
    rest: Frame,
    /// The voice for the next cue; when all sound, that is the oldest
    turn: usize,
    /// Seconds from one frame of the output to the next
    tick: f32,
}
impl Mixer {
    pub fn new(cues: Rx<Request>, old: Tx<Numbered>, out: Rate) -> Self {
        Mixer {
            cues,
            old,
            bank: None,
            next: None,
            left: 1.0,
            voices: Default::default(),
            rest: [0.0; 2],
            turn: 0,
            tick: (1.0 / out.f64()) as f32,
        }
    }
    /// Takes the newest bank and begins what was asked for.
    pub fn orders(&mut self, sh: &Shared) {
        self.look(sh);
        if self.left <= 0.0 || !self.sounds() {
            self.change();
        }
        while let Some((bank, c, right)) = self.cues.take() {
            if c.sound == HUSH {
                let go = self.tick / c.gain.max(0.001);
                self.voices.iter_mut().for_each(|v| v.go = v.go.max(go));
                continue;
            }
            // a sound of the next bank does not wait for those of the old one
            while self.bank.as_ref().is_none_or(|b| b.0 < bank) {
                self.look(sh);
                if !self.change() {
                    break;
                }
            }
            if let Some(sound) = right {
                self.begin(bank, Cue { pan: -1.0, ..c });
                self.begin(bank, Cue { sound, pan: 1.0, ..c });
            } else {
                self.begin(bank, c);
            }
        }
    }
    fn look(&mut self, sh: &Shared) {
        if self.next.is_none() {
            self.next = sh.bank.take();
        }
    }
    /// The next bank takes over. False if there is none; with the queue full the old one stays until Control has emptied it.
    fn change(&mut self) -> bool {
        if self.next.is_none() || self.old.is_full() {
            return false;
        }
        self.quiet();
        if let Some(old) = core::mem::replace(&mut self.bank, self.next.take()) {
            let _ = self.old.put(old); // there is room
        }
        true
    }
    fn quiet(&mut self) {
        (self.voices, self.rest, self.left) = (Default::default(), [0.0; 2], 1.0);
    }
    fn begin(&mut self, bank: u32, c: Cue) {
        let Some(b) = self.bank.as_ref().filter(|b| b.0 == bank) else { return };
        let Some(s) = b.1.sounds.get(c.sound as usize).filter(|s| !s.data.is_empty()) else { return };
        let step = s.rate as f32 * c.speed * self.tick;
        if !(step > 0.001 && step < 64.0 && c.gain > 0.0) {
            return;
        }
        let free = (0..VOICES).map(|i| (self.turn + i) % VOICES).find(|i| !self.voices[*i].on);
        let i = free.unwrap_or(self.turn);
        let old = &self.voices[i];
        if let (true, Some(&y)) = (old.on, b.1.sounds[old.sound as usize].data.get(old.at as usize)) {
            let y = y as f32 * self.left * old.level;
            self.rest = [self.rest[0] + y * old.left, self.rest[1] + y * old.right];
        }
        self.turn = (i + 1) % VOICES;
        let k = c.gain * (1.0 / 32768.0);
        self.voices[i] = Playing {
            on: true,
            sound: c.sound,
            at: 0,
            part: 0,
            step: step as u32,
            step_part: ((step - step as u32 as f32) * 4_294_967_296.0) as u32,
            left: k * (1.0 - c.pan).clamp(0.0, 1.0),
            right: k * (1.0 + c.pan).clamp(0.0, 1.0),
            level: 1.0,
            go: 0.0,
        };
    }
    pub fn sounds(&self) -> bool {
        self.voices.iter().any(|v| v.on)
    }
    pub fn mix(&mut self, x: &mut [Frame]) {
        let Some(bank) = &self.bank else { return };
        let go = if self.next.is_some() { self.tick / GO } else { 0.0 };
        let left = self.left;
        self.left = (left - go * x.len() as f32).max(0.0);
        if self.rest != [0.0; 2] {
            let less = 1.0 - self.tick / YIELDS;
            for f in x.iter_mut() {
                *f = [f[0] + self.rest[0], f[1] + self.rest[1]];
                self.rest = self.rest.map(|r| if r.abs() > 1.0e-5 { r * less } else { 0.0 });
            }
        }
        for v in self.voices.iter_mut().filter(|v| v.on) {
            let data = &bank.1.sounds[v.sound as usize].data;
            let (mut k, go) = (left * v.level, go * v.level + v.go * left);
            v.level -= v.go * x.len() as f32;
            for f in x.iter_mut() {
                let Some(&a) = data.get(v.at as usize).filter(|_| k > 0.0 || v.go == 0.0) else {
                    v.on = false;
                    break;
                };
                let b = data.get(v.at as usize + 1).copied().unwrap_or(0);
                let y = a as f32 + (b as i32 - a as i32) as f32 * (v.part as f32 * (1.0 / 4_294_967_296.0));
                *f = [f[0] + y * v.left * k, f[1] + y * v.right * k];
                k = (k - go).max(0.0);
                let (part, carry) = v.part.overflowing_add(v.step_part);
                v.part = part;
                v.at += v.step + carry as u32;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Sound;
    use ft_base::sync::fifo;

    fn bank(n: u32, value: i16) -> Numbered {
        Box::new((n, Arc::new(Bank { sounds: vec![Sound { rate: 32_000, data: vec![value; 32_000] }] })))
    }
    #[test]
    fn stereo_is_one_order_and_both_sides_start_on_the_same_sample() {
        let (sh, (mut say, cues), (put, _old)) = (Shared::new(), fifo(4), fifo(4));
        let mut m = Mixer::new(cues, put, Rate { num: 32_000, den: 1 });
        let sound = |v| Sound { rate: 32_000, data: vec![0, v, 0] };
        sh.bank.post(Box::new((1, Arc::new(Bank { sounds: vec![sound(16_384), sound(-8_192)] }))));
        let cue = Cue { sound: 0, gain: 1.0, pan: 0.0, speed: 1.0 };
        assert!(say.put((1, cue, Some(1))).is_ok());
        m.orders(&sh);
        let mut out = [[0.; 2]; 4];
        m.mix(&mut out[..1]);
        m.mix(&mut out[1..]);
        assert_eq!(out, [[0., 0.], [0.5, -0.25], [0., 0.], [0., 0.]]);
    }
    #[test]
    fn hushed_softly_and_heard_again() {
        let (sh, (mut say, cues), (put, _old)) = (Shared::new(), fifo(4), fifo(4));
        let mut m = Mixer::new(cues, put, Rate { num: 32_000, den: 1 });
        let cue = Cue { sound: 0, gain: 1.0, pan: 0.0, speed: 1.0 };
        let heard = |m: &mut Mixer| {
            let mut x = [[0.0f32; 2]; 160];
            m.orders(&sh);
            m.mix(&mut x);
            x.map(|f| f[0])
        };
        sh.bank.post(bank(1, 16_384));
        for _ in 0..2 {
            assert!(say.put((1, cue, None)).is_ok());
            assert_eq!(heard(&mut m), [0.5; 160]);
            assert!(say.put((1, hush(0.02), None)).is_ok());
            let mut before = 0.5;
            for v in [(); 5].iter().flat_map(|_| heard(&mut m)) {
                assert!(v <= before && before - v < 0.001, "{before} {v}");
                before = v;
            }
            assert!(before == 0.0 && !m.sounds());
        }
        assert!(say.put((1, hush(0.02), None)).is_ok() && say.put((1, cue, None)).is_ok());
        assert_eq!(heard(&mut m), [0.5; 160]);
        // one that begins while another one goes is as loud as ever, and does not end that one
        assert!(say.put((1, hush(0.1), None)).is_ok() && say.put((1, cue, None)).is_ok());
        let mut before = 1.0;
        for v in [(); 25].iter().flat_map(|_| heard(&mut m)) {
            assert!(v <= before && before - v < 0.0002, "{before} {v}");
            before = v;
        }
        assert_eq!(before, 0.5);
    }
    #[test]
    fn the_oldest_of_eight_gives_way_without_a_click() {
        let (sh, (mut say, cues), (put, _old)) = (Shared::new(), fifo(16), fifo(4));
        let mut m = Mixer::new(cues, put, Rate { num: 32_000, den: 1 });
        sh.bank.post(bank(1, 16_384));
        let (mut before, mut last) = (0.0, 0.0f32);
        for (n, gain) in [(1, 0.5), (7, 0.01), (1, 0.01)] {
            for _ in 0..n {
                assert!(say.put((1, Cue { sound: 0, gain, pan: 0.0, speed: 1.0 }, None)).is_ok());
            }
            let mut x = [[0.0f32; 2]; 800];
            m.orders(&sh);
            m.mix(&mut x);
            if last > 0.0 {
                for f in x {
                    assert!((f[0] - before).abs() < 0.04, "{before} {}", f[0]);
                    before = f[0];
                }
            }
            (before, last) = (x[799][0], gain);
        }
        assert!((before - 0.04).abs() < 0.0001, "eight of 0.01 are left: {before}");
    }
    #[test]
    fn a_new_bank_lets_the_sounds_of_the_old_one_go_softly() {
        let (sh, (mut say, cues), (put, mut old)) = (Shared::new(), fifo(4), fifo(4));
        let mut m = Mixer::new(cues, put, Rate { num: 32_000, den: 1 });
        let cue = Cue { sound: 0, gain: 1.0, pan: 0.0, speed: 1.0 };
        let heard = |m: &mut Mixer| {
            let mut x = [[0.0f32; 2]; 160];
            m.orders(&sh);
            m.mix(&mut x);
            x.map(|f| f[0])
        };
        sh.bank.post(bank(1, 16_384));
        assert!(say.put((1, cue, None)).is_ok());
        assert_eq!(heard(&mut m), [0.5; 160]);
        sh.bank.post(bank(2, 8_192));
        let mut before = 0.5;
        for i in 0..=50 {
            for v in heard(&mut m) {
                assert!(v <= before && before - v < 0.001, "{i}: {before} {v}");
                before = v;
            }
        }
        assert!(before == 0.0 && old.take().is_none());
        assert!(heard(&mut m) == [0.0; 160] && old.take().is_some_and(|b| b.0 == 1));
        // a sound of the next bank does not wait
        assert!(say.put((2, cue, None)).is_ok());
        assert_eq!(heard(&mut m), [0.25; 160]);
        sh.bank.post(bank(3, 16_384));
        assert!(say.put((3, cue, None)).is_ok());
        assert_eq!(heard(&mut m), [0.5; 160]);
        // one for a bank that is gone is not heard
        assert!(say.put((1, cue, None)).is_ok());
        assert_eq!(heard(&mut m), [0.5; 160]);
    }
}
