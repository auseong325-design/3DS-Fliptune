// SPDX-License-Identifier: MIT
//! What fingers do. One touch gives one action: a press that moves away is a push of the list, not a tap; a pen that bounces
//! is one touch; what was pressed is what gets the action, even when something slides under the finger meanwhile.

/// Buttons as the console numbers them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys(pub u32);
impl Keys {
    pub const A: Keys = Keys(1);
    pub const B: Keys = Keys(1 << 1);
    pub const SELECT: Keys = Keys(1 << 2);
    pub const START: Keys = Keys(1 << 3);
    pub const RIGHT: Keys = Keys(1 << 4);
    pub const LEFT: Keys = Keys(1 << 5);
    pub const UP: Keys = Keys(1 << 6);
    pub const DOWN: Keys = Keys(1 << 7);
    pub const R: Keys = Keys(1 << 8);
    pub const L: Keys = Keys(1 << 9);
    pub const X: Keys = Keys(1 << 10);
    pub const Y: Keys = Keys(1 << 11);
    pub const ZL: Keys = Keys(1 << 14);
    pub const ZR: Keys = Keys(1 << 15);
    /// Any of them
    pub const fn has(self, k: Keys) -> bool {
        self.0 & k.0 != 0
    }
    pub const fn without(self, k: Keys) -> Keys {
        Keys(self.0 & !k.0)
    }
}
impl core::ops::BitOr for Keys {
    type Output = Keys;
    fn bitor(self, o: Keys) -> Keys {
        Keys(self.0 | o.0)
    }
}
/// The state of everything at the beginning of a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Input {
    /// Milliseconds since the app began, and since the last frame, which may be a minute ago
    pub now: u64,
    pub dt: u32,
    /// Held down at this moment
    pub keys: Keys,
    pub touch: Option<(f32, f32)>,
    /// Circle pad and C-stick, -1 to 1, right and up, 0 when nobody touches them
    pub pad: (f32, f32),
    pub stick: (f32, f32),
    /// How far the console leans from the way it is held at rest, -1 to 1 for about 30 degrees: to the right, and towards the
    /// hand. Above 0 the right side or the near edge is the lower one. 0 when the sensor is off.
    pub tilt: (f32, f32),
    /// Unit direction towards the ground in the upper screen's axes: right, up, towards the eye.
    pub ground: [f32; 3],
    /// How hard the console is shaken at this moment, whichever way: 0 for a hand that holds, carries or tilts it, to 1
    pub shake: f32,
    /// The slider for depth, 0 to 1
    pub depth: f32,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            now: 0,
            dt: 0,
            keys: Keys::default(),
            touch: None,
            pad: (0., 0.),
            stick: (0., 0.),
            tilt: (0., 0.),
            ground: ft_toys::UPRIGHT,
            shake: 0.,
            depth: 0.,
        }
    }
}

const GLASS: u32 = 1 << 29;
const PAD: u32 = 1 << 30;
const STICK: u32 = 1 << 31;

impl Input {
    pub const DOWN: [f32; 3] = ft_toys::UPRIGHT;
    pub fn direction(v: [f32; 3]) -> [f32; 3] {
        ft_toys::direction(v)
    }

    /// Somebody touches something. The stick and the pad count from a third of their way on: they do not rest exactly at 0.
    pub fn any(&self) -> bool {
        self.touched() != 0
    }
    /// The same, one by one: the buttons as they are numbered, and above them the glass, the pad and the stick
    pub fn touched(&self) -> u32 {
        let push = |p: (f32, f32)| p.0 * p.0 + p.1 * p.1 > 0.1;
        let others = [(GLASS, self.touch.is_some()), (PAD, push(self.pad)), (STICK, push(self.stick))];
        others.iter().filter(|o| o.1).fold(self.keys.0 & (GLASS - 1), |all, o| all | o.0)
    }
    /// As if nobody touched these.
    pub fn without(mut self, touched: u32) -> Input {
        self.keys = self.keys.without(Keys(touched));
        self.touch = self.touch.filter(|_| touched & GLASS == 0);
        for (bit, push) in [(PAD, &mut self.pad), (STICK, &mut self.stick)] {
            if touched & bit != 0 {
                *push = (0.0, 0.0);
            }
        }
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// No finger on the glass
    #[default]
    None,
    Down,
    Held,
    /// Let go in this frame. The place is the last one that can be trusted.
    Up,
}
/// Milliseconds without a reading until the finger is gone
const GONE: u64 = 20;
/// With only one empty reading, when the frames come slowly
const SURELY_GONE: u64 = 60;
/// The speed of the hand when it lets go comes from the last milliseconds
const LATELY: u64 = 60;
const KEEP: usize = 8;
/// A step in one frame that a hand does not make out of nothing: it has to be confirmed by the next reading
const JUMP: f32 = 22.0;
/// The same for a finger that has rested where it came down for this long: a push starts with less, and a quick stroke
/// does not rest first. Without it the false last reading turns every third tap into a push.
const LEAP: f32 = 4.0;
const RESTED: u32 = 30;

/// The one finger or pen, without what the glass makes up.
#[derive(Clone, Copy, Debug, Default)]
pub struct Finger {
    pub phase: Phase,
    pub at: (f32, f32),
    /// Where it came down
    pub from: (f32, f32),
    /// Milliseconds since it came down
    pub ms: u32,
    /// Furthest way from `from` so far
    pub far: f32,
    /// Last readings, newest last: time and place
    past: [(u64, f32, f32); KEEP],
    began: u64,
    seen: u64,
    empty: u8,
    odd: Option<(u64, f32, f32)>,
}
impl Finger {
    pub fn is_down(&self) -> bool {
        matches!(self.phase, Phase::Down | Phase::Held)
    }
    pub(crate) fn step(&mut self, now: u64, touch: Option<(f32, f32)>) {
        let on = self.is_down();
        let Some(p) = touch else {
            self.empty = self.empty.saturating_add(1);
            let gone = now.saturating_sub(self.seen);
            let up = on && (gone >= GONE && self.empty > 1 || gone >= SURELY_GONE);
            self.phase = match on {
                true if up => Phase::Up,
                true => Phase::Held,
                false => Phase::None,
            };
            if up {
                self.odd = None;
            }
            return;
        };
        self.seen = now;
        self.empty = 0;
        if !on {
            *self = Finger { phase: Phase::Down, at: p, from: p, began: now, seen: now, ..Finger::default() };
            self.past = [(now, p.0, p.1); KEEP];
            return;
        }
        self.phase = Phase::Held;
        self.ms = now.saturating_sub(self.began) as u32;
        // A jump waits for the next reading: if the finger is gone then, it was never there.
        let far = |a: (f32, f32), b: (f32, f32)| libm::hypotf(a.0 - b.0, a.1 - b.1);
        let (a, b) = (self.past[KEEP - 2], self.past[KEEP - 1]);
        let steps = now.saturating_sub(b.0) as f32 / b.0.saturating_sub(a.0).max(1) as f32;
        let expected = (b.1 + (b.1 - a.1) * steps, b.2 + (b.2 - a.2) * steps);
        // seen to rest, not only long ago: one slow frame is no rest
        let rested = self.ms >= RESTED && self.far <= LEAP && b.0 > self.began;
        let most = if rested { LEAP } else { JUMP };
        if far(p, self.at) > most && far(p, expected) > most {
            match self.odd.take() {
                Some(o) if far((o.1, o.2), p) <= 2.0 * JUMP => self.keep(o),
                _ => {
                    self.odd = Some((now, p.0, p.1));
                    return;
                }
            }
        }
        self.odd = None;
        self.at = p;
        self.far = self.far.max(far(p, self.from));
        self.keep((now, p.0, p.1));
    }
    fn keep(&mut self, p: (u64, f32, f32)) {
        self.past.rotate_left(1);
        self.past[KEEP - 1] = p;
    }
    /// Points a second, from the last 60 ms before the last reading; 0 when the finger rested
    pub fn speed(&self) -> (f32, f32) {
        let (t, x, y) = self.past[KEEP - 1];
        let old = self.past.iter().find(|p| p.0 + LATELY >= t).copied().unwrap_or((t, x, y));
        let dt = t.saturating_sub(old.0) as f32 / 1000.0;
        if dt < 0.012 {
            return (0.0, 0.0);
        }
        ((x - old.1) / dt, (y - old.2) / dt)
    }
}

/// Buttons that go on by themselves while they are held
const AGAIN: Keys = Keys(Keys::UP.0 | Keys::DOWN.0 | Keys::LEFT.0 | Keys::RIGHT.0);
const FIRST_AGAIN: u32 = 350;
pub const LONG: u32 = 500;

#[derive(Clone, Copy, Debug, Default)]
pub struct Buttons {
    pub held: Keys,
    /// Pressed in this frame
    pub down: Keys,
    pub up: Keys,
    /// Pressed, or held long enough to count once more
    pub again: Keys,
    /// How long each has been held; stays when it is let go
    ms: [u32; 16],
    next: [u32; 16],
}
impl Buttons {
    fn step(&mut self, dt: u32, keys: Keys) {
        self.down = keys.without(self.held);
        self.up = self.held.without(keys);
        self.held = keys;
        self.again = self.down;
        for i in 0..16 {
            let k = Keys(1 << i);
            if self.down.has(k) {
                (self.ms[i], self.next[i]) = (0, FIRST_AGAIN);
            } else if keys.has(k) {
                self.ms[i] = self.ms[i].saturating_add(dt);
                if AGAIN.has(k) && self.ms[i] >= self.next[i] {
                    self.again = self.again | k;
                    // 110 ms at first, 45 ms after two seconds
                    self.next[i] = self.ms[i] + 110u32.saturating_sub(self.ms[i] / 30).max(45);
                }
            }
        }
    }
    /// Milliseconds the longest of these buttons has been held, or was held when it went up in this frame
    pub fn ms(&self, k: Keys) -> u32 {
        (0..16)
            .filter(|i| k.has(Keys(1 << i)) && (self.held | self.up).has(Keys(1 << i)))
            .map(|i| self.ms[i])
            .max()
            .unwrap_or(0)
    }
}
/// Everything a hand does with the console, cleaned.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hand {
    pub finger: Finger,
    pub keys: Buttons,
    /// Nothing counts until everything has been let go: this touch only switched the screens on or ended the opening.
    deaf: bool,
}
impl Hand {
    pub fn step(&mut self, i: &Input) {
        if self.deaf {
            self.finger.phase = Phase::None;
            self.keys = Buttons::default();
            if i.any() {
                self.finger.seen = i.now;
                return;
            }
            // the pen may be back at once
            self.deaf = i.now.saturating_sub(self.finger.seen) < GONE;
            return;
        }
        self.finger.step(i.now, i.touch);
        self.keys.step(i.dt, i.keys);
    }
    /// False: it takes another look, soon, to know whether the finger is gone.
    pub fn is_settled(&self) -> bool {
        !self.deaf && !self.finger.is_down()
    }
    pub fn is_deaf(&self) -> bool {
        self.deaf
    }
    /// What is held now does nothing more.
    pub fn ignore(&mut self, now: u64) {
        self.deaf = true;
        self.finger.seen = now;
        self.finger.phase = Phase::None;
        self.keys = Buttons::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::Rng;

    /// Readings at 60 Hz as the glass gives them: `None` for nothing
    fn run(readings: impl IntoIterator<Item = Option<(f32, f32)>>) -> Vec<Finger> {
        let mut h = Hand::default();
        let mut out = Vec::new();
        for (n, touch) in readings.into_iter().enumerate() {
            h.step(&Input { now: 1000 + n as u64 * 50 / 3, dt: 17, touch, ..Input::default() });
            out.push(h.finger);
        }
        out
    }
    fn count(v: &[Finger], p: Phase) -> usize {
        v.iter().filter(|f| f.phase == p).count()
    }
    #[test]
    fn eleven_short_taps_are_eleven() {
        let mut r = Rng::new(1);
        for _ in 0..200 {
            let mut v = Vec::new();
            for _ in 0..11 {
                let (x, y) = (r.range(20.0, 300.0), r.range(20.0, 220.0));
                let n = 3 + r.below(4);
                for i in 0..n {
                    // single readings in the middle are missing, the last one may be somewhere else
                    v.push(match r.below(6) {
                        0 if i > 0 && v.last() != Some(&None) => None,
                        1 if i + 1 == n => Some((x + 90.0, y - 60.0)),
                        _ => Some((x + r.range(-1.0, 1.0), y + r.range(-1.0, 1.0))),
                    });
                }
                v.extend([None; 4]);
            }
            let f = run(v);
            assert_eq!((count(&f, Phase::Down), count(&f, Phase::Up)), (11, 11));
            assert!(f.iter().all(|f| f.far < 5.0));
        }
    }
    #[test]
    fn a_slow_drag_is_followed_exactly() {
        let f = run((0..120).map(|i| (i % 9 != 5).then_some((100.0, 200.0 - i as f32))).chain([None; 3]));
        assert_eq!((count(&f, Phase::Down), count(&f, Phase::Up)), (1, 1));
        for (i, f) in f[..120].iter().enumerate().filter(|(i, _)| i % 9 != 5) {
            assert_eq!(f.at, (100.0, 200.0 - i as f32));
        }
        let v = f.last().unwrap().speed();
        assert!((v.1 + 60.0).abs() < 3.0, "{v:?}");
    }
    #[test]
    fn a_flick_keeps_its_speed_and_a_rest_takes_it_away() {
        let flick = (0..9).map(|i| Some((100.0, 200.0 - (i * i) as f32 * 2.0)));
        let f = run(flick.clone().chain([None; 3]));
        let v = f.last().unwrap().speed().1;
        assert!((-1700.0..-1200.0).contains(&v), "{v}");
        let f = run(flick.chain([Some((100.0, 72.0)); 8]).chain([None; 3]));
        assert_eq!(f.last().unwrap().speed(), (0.0, 0.0));
        // fast from the first moment on
        let f = run((0..6).map(|i| Some((100.0, 220.0 - i as f32 * 35.0))).chain([None; 3]));
        assert!(f.last().unwrap().speed().1 < -1500.0);
        assert_eq!(f.last().unwrap().at, (100.0, 45.0));
    }
    #[test]
    fn a_jump_when_it_lets_go_is_not_a_move() {
        let f = run([Some((50.0, 50.0)); 6].into_iter().chain([Some((200.0, 90.0)), None, None, None]));
        assert!(f.iter().all(|f| f.phase == Phase::None || f.at == (50.0, 50.0)));
        assert_eq!(f[8].phase, Phase::Up);
    }
    #[test]
    fn a_small_jump_after_a_rest_is_not_a_push() {
        for to in [(56.0, 50.0), (50.0, 62.0), (38.0, 38.0), (71.0, 50.0)] {
            for held in 3..9 {
                let f = run([Some((50.0, 50.0)); 9].into_iter().take(held).chain([Some(to), None, None, None]));
                assert!(f.last().unwrap().far == 0.0 && f.last().unwrap().at == (50.0, 50.0), "{to:?} after {held}");
                assert_eq!(count(&f, Phase::Up), 1);
            }
        }
        // a push after the same rest is only seen one reading later, and nothing of it is lost
        let f = run([Some((50.0, 50.0)); 9].into_iter().chain((1..9).map(|i| Some((50.0, 50.0 + i as f32 * 9.0)))));
        assert_eq!((f[9].at.1, f[10].at.1, f[16].at.1), (50.0, 68.0, 122.0));
        assert!((f[16].speed().1 - 540.0).abs() < 30.0, "{:?}", f[16].speed());
        // a dash of the pen that does not rest is where the pen was
        let f = run([Some((50.0, 50.0)), Some((62.0, 50.0)), Some((74.0, 50.0)), None, None, None]);
        assert_eq!((f[1].at.0, f[2].at.0), (62.0, 74.0));
        let mut h = Hand::default();
        for (n, touch) in [Some((50.0, 50.0)), Some((66.0, 50.0)), None].into_iter().enumerate() {
            h.step(&Input { now: n as u64 * 90, dt: 90, touch, ..Input::default() });
        }
        assert_eq!((h.finger.phase, h.finger.at.0), (Phase::Up, 66.0));
    }
    #[test]
    fn a_tap_may_slide_a_little() {
        let f = run((0..6).map(|i| Some((80.0 + i as f32, 90.0))).chain([None; 3]));
        assert_eq!(f.last().unwrap().far, 5.0);
    }
    #[test]
    fn slow_frames_know_when_it_is_gone() {
        let mut h = Hand::default();
        for (n, touch) in [Some((9.0, 9.0)), Some((9.0, 9.0)), None].into_iter().enumerate() {
            h.step(&Input { now: n as u64 * 200, dt: 200, touch, ..Input::default() });
        }
        assert_eq!(h.finger.phase, Phase::Up);
    }
    #[test]
    fn held_buttons_count_again_and_faster() {
        let mut h = Hand::default();
        let mut at = Vec::new();
        for n in 0..240u32 {
            h.step(&Input { now: n as u64 * 16, dt: 16, keys: Keys::DOWN | Keys::A, ..Input::default() });
            assert_eq!(h.keys.again.has(Keys::A), n == 0);
            if h.keys.again.has(Keys::DOWN) {
                at.push(n * 16);
            }
        }
        assert!((336..=368).contains(&at[1]), "{at:?}");
        assert!(at.windows(3).skip(1).all(|w| w[2] - w[1] <= w[1] - w[0] + 16), "{at:?}");
        assert!(at[at.len() - 1] - at[at.len() - 2] <= 48);
        assert!(h.keys.ms(Keys::A) > LONG);
        h.step(&Input { now: 5000, dt: 16, ..Input::default() });
        assert!(h.keys.up.has(Keys::A) && h.keys.ms(Keys::A) > LONG);
        h.step(&Input { now: 5016, dt: 16, ..Input::default() });
        assert_eq!(h.keys.ms(Keys::A), 0);
    }
    #[test]
    fn what_wakes_does_nothing_else() {
        let mut h = Hand::default();
        h.ignore(0);
        for n in 1..60u64 {
            let on = n < 30 && n != 10;
            let i = Input {
                now: n * 16,
                dt: 16,
                keys: if on { Keys::A } else { Keys(0) },
                touch: on.then_some((9.0, 9.0)),
                ..Input::default()
            };
            h.step(&i);
            assert!(h.finger.phase == Phase::None && h.keys.down == Keys(0) && h.keys.up == Keys(0), "{n}");
        }
        h.step(&Input { now: 1000, dt: 16, keys: Keys::A, touch: Some((9.0, 9.0)), ..Input::default() });
        assert!(h.finger.phase == Phase::Down && h.keys.down.has(Keys::A));
    }
}
