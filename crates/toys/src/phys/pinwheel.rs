// SPDX-License-Identifier: MIT
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Wheel {
    pub a: f32,
    pub w: f32,
    pub pull: f32,
    pub finger: f32,
    pub last: f32,
    pub past: [f32; 16],
    pub clock: u32,
    pub held: bool,
    pub caught: bool,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct WheelHit {
    pub slap: f32,
    pub stick: i32,
    pub turned: bool,
}
pub const BLOW_GAIN: i32 = 43;
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Blow {
    pub sum: i32,
    pub dc: i32,
    pub a: i32,
    pub b: i32,
    pub c: i32,
    pub past: [i16; 128],
    pub low: u32,
    pub all: u32,
    pub n: i32,
    pub count: i32,
    pub heard: i32,
    pub sure: i32,
    pub keen: i32,
    pub on: bool,
    pub lows: f32,
    pub alls: f32,
    pub tone: f32,
    pub usual: f32,
    pub loud: f32,
    pub wind: f32,
}
impl Default for Blow {
    fn default() -> Self {
        Self {
            sum: 0,
            dc: 0,
            a: 0,
            b: 0,
            c: 0,
            past: [0; 128],
            low: 0,
            all: 0,
            n: 0,
            count: 0,
            heard: 0,
            sure: 0,
            keen: 0,
            on: false,
            lows: 0.0,
            alls: 0.0,
            tone: 0.0,
            usual: 0.0,
            loud: 0.0,
            wind: 0.0,
        }
    }
}
fn clamp(v: f32, a: f32, b: f32) -> f32 {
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
fn clampi(v: i32, m: i32) -> i32 {
    if v > m {
        m
    } else {
        if v < -m {
            -m
        } else {
            v
        }
    }
}
fn around(d: f32) -> f32 {
    if d > 3.141_592_7 {
        d - (2.0 * 3.141_592_7)
    } else {
        if d < -3.141_592_7 {
            d + (2.0 * 3.141_592_7)
        } else {
            d
        }
    }
}
pub fn wheel_touch(s: &mut Wheel, angle: f32) {
    s.held = true;
    s.caught = false;
    s.last = angle;
    s.finger = s.last;
    for i in 0..16 {
        s.past[i as usize] = 0.0;
    }
}
pub fn wheel_drag(s: &mut Wheel, angle: f32) {
    if s.held {
        s.finger = angle;
    }
}
pub fn wheel_lift(s: &mut Wheel) {
    if s.held && s.caught {
        let mut w: f32 = 0.0;
        for i in 6..14 {
            w += s.past[(s.clock.wrapping_sub(i as u32) & 15) as usize] / 8.0;
        }
        s.w = clamp(w * 1.25, -75.0, 75.0);
    }
    s.caught = false;
    s.held = s.caught;
}
pub fn wheel_step(s: &mut Wheel, wind: f32, gx: f32, gy: f32, dt: f32) -> WheelHit {
    let mut hit: WheelHit = WheelHit { slap: 0.0, stick: 0, turned: false };
    s.clock = s.clock.wrapping_add(1);
    if s.held && s.caught {
        let d: f32 = clamp(around(s.finger - s.last), -0.5, 0.5);
        s.last = s.finger;
        s.past[(s.clock & 15) as usize] = d / dt;
        s.pull += d;
        let go: f32 = clamp(s.pull * 70.0, -90.0, 90.0);
        s.w += (go - s.w) * 0.4;
        s.pull -= s.w * dt;
    } else {
        if !((s.clock & 3) != 0) || s.held {
            let t: f32 = -1.05 - s.a;
            let c: f32 = libm::cosf(t);
            let n: f32 = libm::sinf(t);
            s.pull = -11.0 * ((c * gy) - (n * gx));
        }
        let v: f32 = s.w * 0.042;
        let u: f32 = libm::fabsf(wind);
        let mut acc: f32 = (110.0 * u) * ((if wind > 0.0 { 0.9 * wind } else { (0.9 * 0.4) * wind }) - v);
        acc += (s.pull - (s.w * 0.12)) - (((if s.w > 0.0 { 0.042 } else { 0.095 }) * s.w) * libm::fabsf(s.w));
        s.w += acc * dt;
        let rub: f32 = (2.0 + (u * 1.1)) * dt;
        s.w = if s.w > rub {
            s.w - rub
        } else {
            if s.w < -rub {
                s.w + rub
            } else {
                0.0
            }
        };
        s.w = clamp(s.w, -130.0, 130.0);
    }
    let was: f32 = s.a;
    let mut now: f32 = was + (s.w * dt);
    if s.held && !s.caught {
        let p: i32 = libm::floorf((was - s.finger) / (3.141_592_7 / 2.0)) as i32;
        let q: i32 = libm::floorf((now - s.finger) / (3.141_592_7 / 2.0)) as i32;
        if p != q {
            hit.slap = libm::fabsf(s.w);
            s.w *= 0.42;
        }
        if libm::fabsf(s.w) < 7.0 {
            s.caught = true;
            s.last = s.finger;
            s.pull = 0.0;
        }
    }
    let p: i32 = libm::floorf(was / (3.141_592_7 / 2.0)) as i32;
    let q: i32 = libm::floorf(now / (3.141_592_7 / 2.0)) as i32;
    hit.stick = if p > q { p - q } else { q - p };
    if now >= (2.0 * 3.141_592_7) {
        now -= 2.0 * 3.141_592_7;
        hit.turned = true;
    }
    if now < 0.0 {
        now += 2.0 * 3.141_592_7;
        hit.turned = true;
    }
    s.a = if (0.0..(2.0 * 3.141_592_7)).contains(&now) { now } else { 0.0 };
    hit
}
fn repeats(x: &[i16]) -> f32 {
    const NEAR: i32 = 9;
    const FAR: i32 = 42;
    let mut top: i32 = 1;
    let mut down: i32 = 0;
    let mut best: i32 = 0;
    let mut y: [i32; 128] = [0; 128];
    for i in 0..128 {
        let v: i32 = if (x[i as usize] as i32) < 0 { -(x[i as usize] as i32) } else { x[i as usize] as i32 };
        if v > top {
            top = v;
        }
    }
    while (top >> down) > 1023 {
        down += 1;
    }
    for i in 0..128 {
        y[i as usize] = (x[i as usize] as i32) >> down;
    }
    let mut own: i32 = 1;
    let mut other: i32 = 1;
    for i in FAR..128 {
        own += y[i as usize] * y[i as usize];
    }
    for i in (FAR - NEAR)..(128 - NEAR) {
        other += y[i as usize] * y[i as usize];
    }
    for lag in NEAR..=FAR {
        let mut sum: i32 = 0;
        for i in FAR..128 {
            sum += y[i as usize] * y[(i - lag) as usize];
        }
        let mean: i32 = ((own >> 1) + (other >> 1)) + 1;
        let fit: i32 = if sum <= 0 { 0 } else { (((sum as i64) * 1000) / (mean as i64)) as i32 };
        if fit > best {
            best = fit;
        }
        if lag < FAR {
            other += (y[((FAR - lag) - 1) as usize] * y[((FAR - lag) - 1) as usize])
                - (y[(127 - lag) as usize] * y[(127 - lag) as usize]);
        }
    }
    (best as f32) * 0.001
}
fn hear_window(s: &mut Blow) {
    if s.heard < 12 {
        s.heard += 1;
        return;
    }
    let more: f32 = if s.keen == 1 {
        2.0
    } else {
        if s.keen == 2 {
            0.5
        } else {
            1.0
        }
    };
    s.lows += (libm::sqrtf(s.low as f32) - s.lows) * 0.4;
    s.alls += (libm::sqrtf(s.all as f32) - s.alls) * 0.4;
    let e: f32 = libm::sqrtf(s.all as f32);
    s.loud = e;
    s.tone += (repeats(&s.past) - s.tone) * 0.4;
    let deep: f32 = clamp(((s.lows / (s.alls + 1.0)) - 0.2) / 0.3, 0.0, 1.0);
    let mut need: f32 = (1400.0 - ((1400.0 - 350.0) * deep)) / more;
    let sung: f32 = clamp((s.tone - 0.42) / (0.62 - 0.42), 0.0, 1.0);
    need *= 1.0 + ((6.0 * sung) * sung);
    let usual: f32 = s.usual * 3.0;
    if need < usual {
        need = if usual < (6000.0 / more) { usual } else { 6000.0 / more };
    }
    let blows: bool = e > (if s.on { need * 0.5 } else { need });
    s.sure = if blows {
        if s.sure < 6 {
            s.sure + 1
        } else {
            6
        }
    } else {
        if s.sure > 0 {
            s.sure - 1
        } else {
            0
        }
    };
    s.on = if s.on { s.sure > 0 } else { s.sure >= 3 };
    s.usual += (e - s.usual)
        * (if e < s.usual {
            0.15
        } else {
            if s.on {
                0.0015
            } else {
                0.008
            }
        });
    let want: f32 = if s.on { clamp(1.05 * libm::sqrtf((e * more) / 350.0), 0.6, 5.0) } else { 0.0 };
    s.wind += (want - s.wind)
        * (if want > s.wind {
            0.5
        } else {
            if s.on {
                0.12
            } else {
                0.22
            }
        });
    if s.wind < 0.02 {
        s.wind = 0.0;
    }
}
pub fn blow_feed(s: &mut Blow, pcm: &[i16], n: i32) {
    for i in 0..n.min(pcm.len() as i32) {
        s.sum += pcm[i as usize] as i32;
        if ({
            s.n += 1;
            s.n
        } < 16)
        {
            continue;
        }
        let x: i32 = s.sum;
        s.n = 0;
        s.sum = 0;
        if !(s.heard != 0) {
            s.heard = 1;
            s.dc = x;
        }
        s.dc += (x - s.dc) >> 7;
        let y: i32 = x - s.dc;
        s.a += (y - s.a) >> 2;
        s.b += (s.a - s.b) >> 2;
        s.c += (y - s.c) >> 1;
        let low: i32 = s.b >> 4;
        let all: i32 = y >> 4;
        s.past[(64 + s.count) as usize] = clampi((y - s.c) >> 4, 32767) as i16;
        s.low += (low.wrapping_mul(low) as u32) >> 6;
        s.all += (all.wrapping_mul(all) as u32) >> 6;
        if ({
            s.count += 1;
            s.count
        } < 64)
        {
            continue;
        }
        s.count = 0;
        hear_window(s);
        s.all = 0;
        s.low = s.all;
        for k in 0..64 {
            s.past[k as usize] = s.past[(64 + k) as usize];
        }
    }
}
