// SPDX-License-Identifier: MIT
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Slide {
    pub x: f32,
    pub v: f32,
    pub held: bool,
    pub hand: f32,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct SlideHit {
    pub shut: f32,
    pub open: f32,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Film {
    pub a: f32,
    pub w: f32,
}
pub const HEAD_STAYS: i32 = 0;
pub const HEAD_STEP: i32 = 1;
pub const HEAD_SEEK: i32 = 2;
pub const HEAD_DONE: i32 = 3;
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Head {
    pub track: i32,
    pub left: i32,
    pub wait: f32,
    pub seed: u32,
    pub far: i32,
}
pub fn slide_step(s: &mut Slide, pull: f32, mut dt: f32) -> SlideHit {
    let mut hit: SlideHit = SlideHit { shut: 0.0, open: 0.0 };
    if s.held {
        let to: f32 = if s.hand < 0.0 {
            0.0
        } else {
            if s.hand > 1.30 {
                1.30
            } else {
                s.hand
            }
        };
        let mut v: f32 = ((to - s.x) / dt) * 0.5;
        v = if v > 110.0 {
            110.0
        } else {
            if v < -110.0 {
                -110.0
            } else {
                v
            }
        };
        s.x += v * dt;
        if ((s.x > (1.30 - 0.012)) && (s.v > 6.0)) && (v > 0.0) {
            hit.open = if v > s.v { v } else { s.v };
        }
        if ((s.x < 0.012) && (s.v < -6.0)) && (v < 0.0) {
            hit.shut = if v < s.v { -v } else { -s.v };
        }
        s.v = if (hit.open > 0.0) || (hit.shut > 0.0) { 0.0 } else { v };
        return hit;
    }
    if ((s.x <= 0.0) && (s.v == 0.0)) && (pull < 4170.0) {
        return hit;
    }
    dt *= 0.25;
    for _i in 0..4 {
        let rub: f32 = if s.v > 0.0 {
            420.0
        } else {
            if s.v < 0.0 {
                -420.0
            } else {
                0.0
            }
        };
        s.v += (((pull - 4170.0) - (15900.0 * s.x)) - rub) * dt;
        s.x += s.v * dt;
        if s.x < 0.0 {
            if -s.v > hit.shut {
                hit.shut = -s.v;
            }
            s.x = 0.0;
            s.v = if s.v > -14.0 { 0.0 } else { s.v * -0.24 };
        } else if s.x > 1.30 {
            if s.v > hit.open {
                hit.open = s.v;
            }
            s.x = 1.30;
            s.v *= -0.2;
        }
    }
    hit
}
pub fn film_step(f: &mut Film, held: bool, by: f32, dt: f32) {
    if held {
        f.a += by;
        f.w += ((by / dt) - f.w) * 0.2;
    } else if f.w != 0.0 {
        let k: f32 = (16.0 * dt) + ((libm::fabsf(f.w) * 1.1) * dt);
        f.w = if f.w > k {
            f.w - k
        } else {
            if f.w < -k {
                f.w + k
            } else {
                0.0
            }
        };
        f.a += f.w * dt;
    }
    if f.w > 60.0 {
        f.w = 60.0;
    }
    if f.w < -60.0 {
        f.w = -60.0;
    }
    if libm::fabsf(f.a) > 6.2831853 {
        f.a = libm::fmodf(f.a, 6.2831853);
    }
}
fn dice(h: &mut Head, n: u32) -> u32 {
    h.seed = h.seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (h.seed >> 16) % n
}
pub fn head_start(h: &mut Head, seed: u32) {
    (*h) = Head { track: 0, left: 24, wait: 0.42, seed, ..Default::default() };
    h.track = 12 + (dice(h, 30) as i32);
}
pub fn head_step(h: &mut Head, dt: f32) -> i32 {
    if !(h.left != 0) {
        return HEAD_DONE;
    }
    h.wait -= dt;
    if h.wait > 0.0 {
        return HEAD_STAYS;
    }
    let was: i32 = h.track;
    h.left -= 1;
    if h.left == 23 {
        h.track = 0;
    } else if h.left == 22 {
        h.track = 18;
    } else if dice(h, 5) == 0 {
        h.track = dice(h, 80) as i32;
    } else {
        h.track += if h.track < 79 { 1 } else { -1 };
    }
    h.far = if h.track > was { h.track - was } else { was - h.track };
    if !(h.left != 0) {
        h.wait = 0.0;
        return HEAD_DONE;
    }
    h.wait += ((0.003 * (h.far as f32)) + (if dice(h, 3) != 0 { 0.2 } else { 0.4 })) - (0.05 * (dice(h, 2) as f32));
    if h.far > 1 {
        HEAD_SEEK
    } else {
        if h.far == 1 {
            HEAD_STEP
        } else {
            HEAD_STAYS
        }
    }
}
