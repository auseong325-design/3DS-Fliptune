// SPDX-License-Identifier: MIT
pub const MB_NOTES: i32 = 18;
pub const MB_STEPS: i32 = 144;
pub const MB_LEAST: i32 = 16;
pub const MB_NAME: i32 = 72;
pub const MB_TEXT: i32 = 12288;
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct MbTune {
    pub pin: [u32; 144],
    pub steps: i16,
    pub tempo: i16,
    pub beat: u8,
    pub bar: u8,
    pub title: [u8; 72],
    pub by: [u8; 72],
}
impl Default for MbTune {
    fn default() -> Self {
        Self { pin: [0; 144], steps: 0, tempo: 0, beat: 0, bar: 0, title: [0; 72], by: [0; 72] }
    }
}
pub const MB_TOUCH: i32 = 0;
pub const MB_PLUCK: i32 = 1;
pub const MB_CLACK: i32 = 2;
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct MbHit {
    pub what: u8,
    pub step: i16,
    pub hard: f32,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct MbMove {
    pub at: f32,
    pub speed: f32,
    pub crank: f32,
    pub crank_w: f32,
    pub lash: f32,
    pub spring: f32,
    pub fan: f32,
    pub runs: bool,
    pub drive: f32,
}
fn limit(v: i32, a: i32, b: i32) -> i32 {
    if v < a {
        a
    } else {
        if v > b {
            b
        } else {
            v
        }
    }
}
pub fn mb_clear(t: &mut MbTune, steps: i32) {
    *t = MbTune::default();
    t.steps = limit(steps, MB_LEAST, MB_STEPS) as i16;
    t.tempo = 180;
    t.beat = 2;
    t.bar = 4;
}
pub fn mb_ratio(t: &MbTune) -> f32 {
    (t.steps as f32) * (1.0 / (16.0 * 6.2831853))
}
fn bound(v: f32, a: f32, b: f32) -> f32 {
    if v < a {
        a
    } else {
        if v > b {
            b
        } else {
            v
        }
    }
}
pub fn mb_step(m: &mut MbMove, t: &MbTune, mut goal: f32, hit: &mut [MbHit], max: i32, dt: f32) -> i32 {
    if !(1..=144).contains(&t.steps) || !(0.0..=0.1).contains(&dt) || dt == 0.0 {
        return 0;
    }
    if !(0.0..t.steps as f32).contains(&m.at) {
        m.at = 0.;
    }
    if !m.speed.is_finite() || m.speed.abs() > 10000. {
        m.speed = 0.;
    }
    if !m.crank_w.is_finite() || m.crank_w.abs() > 10000. {
        m.crank_w = 0.;
    }
    let max = max.min(hit.len() as i32);
    let ratio: f32 = mb_ratio(t);
    let mut go: f32 = 0.0;
    if m.runs {
        let nominal: f32 = (t.tempo as f32) * (1.0 / 60.0);
        let s: f32 = m.spring;
        m.drive = if s > 18.0 { 1.0 } else { 0.22 + (s * (0.78 / 18.0)) };
        let want: f32 = nominal * m.drive;
        m.speed += (want - m.speed) * bound(dt * 5.0, 0.0, 1.0);
        m.spring -= dt * (if m.drive > 0.5 { 1.0 } else { 0.5 + m.drive });
        m.crank_w = 0.0;
        if m.spring <= 0.0 {
            m.spring = 0.0;
            m.runs = false;
        }
        go = m.speed * dt;
    } else {
        m.drive = 0.0;
        goal = bound(goal, -28.0, 28.0);
        let still: f32 = (if libm::fabsf(goal) < 0.05 { 9 } else { 26 }) as f32;
        m.crank_w += (goal - m.crank_w) * bound(dt * still, 0.0, 1.0);
        if (libm::fabsf(m.crank_w) < 0.02) && (libm::fabsf(goal) < 0.05) {
            m.crank_w = 0.0;
        }
        let turn: f32 = m.crank_w * dt;
        m.crank += turn;
        if m.crank > 6.2831853 {
            m.crank -= 6.2831853;
        } else if m.crank < 0.0 {
            m.crank += 6.2831853;
        }
        if !((m.crank >= 0.0) && (m.crank <= 6.2831853)) {
            m.crank = 0.0;
        }
        let mut lash: f32 = m.lash + turn;
        let mut over: f32 = 0.0;
        if lash > 0.20 {
            over = lash - 0.20;
            lash = 0.20;
        } else if lash < 0.0 {
            over = lash;
            lash = 0.0;
        }
        m.lash = lash;
        go = over * ratio;
        m.speed = go / dt;
    }
    m.fan += (m.speed * dt) * 9.0;
    if (m.fan > 6.2831853) || (m.fan < -6.2831853) {
        m.fan = libm::fmodf(m.fan, 6.2831853);
    }
    if !m.fan.is_finite() {
        m.fan = 0.0;
    }
    if go == 0.0 {
        return 0;
    }
    let mut n: i32 = 0;
    let a: f32 = m.at;
    let b: f32 = a + go;
    let hard: f32 = bound(libm::fabsf(m.speed) * 0.11, 0.0, 1.0);
    if go > 0.0 {
        {
            let mut s: i32 = libm::ceilf(a) as i32;
            while (s <= (libm::floorf(b + 0.42) as i32)) && (n < max) {
                {
                    let k: i32 = s % (t.steps as i32);
                    if ((t.pin[k as usize] != 0) && (((s as f32) - 0.42) > a)) && (((s as f32) - 0.42) <= b) {
                        hit[({
                            let prev = n;
                            n += 1;
                            prev
                        }) as usize] = MbHit { what: (MB_TOUCH as u8), step: (k as i16), hard };
                    }
                    if (((t.pin[k as usize] != 0) && ((s as f32) > a)) && ((s as f32) <= b)) && (n < max) {
                        hit[({
                            let prev = n;
                            n += 1;
                            prev
                        }) as usize] = MbHit { what: (MB_PLUCK as u8), step: (k as i16), hard };
                        if m.runs && (m.drive < 1.0) {
                            m.speed *= 1.0 - ((1.0 - m.drive) * 0.55);
                        }
                    }
                }
                s += 1;
            }
        }
    } else {
        {
            let mut s: i32 = libm::floorf(a) as i32;
            while (s >= (libm::ceilf(b) as i32)) && (n < max) {
                {
                    let k: i32 = ((s % (t.steps as i32)) + (t.steps as i32)) % (t.steps as i32);
                    if (((s as f32) < a) && ((s as f32) >= b)) && (t.pin[k as usize] != 0) {
                        hit[({
                            let prev = n;
                            n += 1;
                            prev
                        }) as usize] = MbHit { what: (MB_CLACK as u8), step: (k as i16), hard };
                    }
                }
                s -= 1;
            }
        }
    }
    m.at = b;
    while m.at >= (t.steps as f32) {
        m.at -= t.steps as f32;
    }
    while m.at < 0.0 {
        m.at += t.steps as f32;
    }
    if !((m.at >= 0.0) && (m.at < (t.steps as f32))) {
        m.at = 0.0;
    }
    n
}
pub use super::score::*;
