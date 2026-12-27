// SPDX-License-Identifier: MIT
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Loose {
    pub p: [f32; 3],
    pub v: [f32; 3],
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Reel {
    pub on: [f32; 2],
    pub turn: [f32; 2],
    pub slack: f32,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Lid {
    pub a: f32,
    pub w: f32,
    pub held: bool,
    pub hand: f32,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct LidHit {
    pub shut: f32,
    pub open: f32,
    pub over: bool,
}
pub const SW_LINEAR: i32 = 0;
pub const SW_TACTILE: i32 = 1;
pub const SW_CLICKY: i32 = 2;
pub const SW_BAR: i32 = 3;
pub const SW_KINDS: i32 = 4;
pub const SW_TOUCHED: i32 = 1;
pub const SW_SNAPPED: i32 = 2;
pub const SW_BOTTOM: i32 = 4;
pub const SW_RETURNED: i32 = 8;
pub const SW_TOP: i32 = 16;
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Sw {
    pub x: f32,
    pub v: f32,
    pub snapped: bool,
    pub touched: bool,
    pub low: bool,
}
pub const STRAP_N: i32 = 11;
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Strap {
    pub p: [[f32; 3]; 11],
    pub q: [[f32; 3]; 11],
}
pub const FLAKES: i32 = 64;
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Snow {
    pub p: [[f32; 3]; 64],
    pub eddy: [[f32; 3]; 64],
    pub water: [f32; 3],
    pub swirl: f32,
    pub bubble: [f32; 3],
    pub bv: [f32; 3],
    pub seed: u32,
}
impl Default for Snow {
    fn default() -> Self {
        Self {
            p: [[0.0; 3]; 64],
            eddy: [[0.0; 3]; 64],
            water: [0.0; 3],
            swirl: 0.0,
            bubble: [0.0; 3],
            bv: [0.0; 3],
            seed: 0,
        }
    }
}
pub const HEAP_MAX: i32 = 14;
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct HeapThing {
    pub x: f32,
    pub y: f32,
    pub a: f32,
    pub vx: f32,
    pub vy: f32,
    pub w: f32,
    pub r: f32,
    pub half: f32,
    pub heavy: f32,
    pub held: bool,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct HeapHit {
    pub a: i32,
    pub b: i32,
    pub hard: f32,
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
pub fn loose_step(s: &mut Loose, pull: &[f32; 3], room: &[f32; 3], bounce: f32, dt: f32) -> f32 {
    let mut hit: f32 = 0.0;
    for k in 0..3 {
        let mut v: f32 = s.v[k as usize] + (pull[k as usize] * dt);
        let mut p: f32 = s.p[k as usize] + (v * dt);
        let r: f32 = room[k as usize];
        if (p > r) || (p < -r) {
            let n: f32 = libm::fabsf(v);
            if n > hit {
                hit = n;
            }
            p = if p > r { r } else { -r };
            v = if n < 6.0 { 0.0 } else { -v * bounce };
            for j in 0..3 {
                if j != k {
                    s.v[j as usize] *= 0.96;
                }
            }
        }
        s.p[k as usize] = p;
        s.v[k as usize] = v;
    }
    hit
}
pub fn reel_radius(cm: f32) -> f32 {
    libm::sqrtf((1.085 * 1.085) + ((if cm > 0.0 { cm } else { 0.0 }) * (0.0016 / 3.141_592_7)))
}
pub fn reel_wind(r: &mut Reel, h: i32, a: f32) -> f32 {
    let o: i32 = !(h != 0) as i32;
    let mine: f32 = reel_radius(r.on[h as usize]);
    let other: f32 = reel_radius(r.on[o as usize]);
    if a >= 0.0 {
        let mut cm: f32 = a * mine;
        let loose: f32 = if cm < r.slack { cm } else { r.slack };
        let mut pull: f32 = cm - loose;
        if pull > r.on[o as usize] {
            pull = r.on[o as usize];
        }
        cm = loose + pull;
        r.slack -= loose;
        r.on[h as usize] += cm;
        r.on[o as usize] -= pull;
        r.turn[h as usize] += cm / mine;
        r.turn[o as usize] -= pull / other;
        return cm;
    }
    let mut cm: f32 = -a * mine;
    if cm > (9.0 - r.slack) {
        cm = 9.0 - r.slack;
    }
    if cm > r.on[h as usize] {
        cm = r.on[h as usize];
    }
    r.slack += cm;
    r.on[h as usize] -= cm;
    r.turn[h as usize] -= cm / mine;
    -cm
}
pub fn lid_step(s: &mut Lid, dt: f32) -> LidHit {
    let mut hit: LidHit = LidHit { shut: 0.0, open: 0.0, over: false };
    let was: f32 = s.a;
    if s.held {
        let mut ahead: f32 = if s.a > 45.0 { 16.0 } else { -9.0 };
        let room: f32 = if s.a > 45.0 { 155.0 - s.a } else { s.a };
        if room < 20.0 {
            ahead *= room / 20.0;
        }
        let want: f32 = clamp(s.hand + ahead, 0.0, 155.0);
        let v: f32 = clamp((want - s.a) * 34.0, -1500.0, 1500.0);
        s.w += (v - s.w) * clamp(dt * 60.0, 0.0, 1.0);
    } else {
        s.w += ((if s.a > 45.0 { 9800.0 } else { -14000.0 }) - (s.w * 2.2)) * dt;
    }
    s.a += s.w * dt;
    if s.a <= 0.0 {
        if s.w < -30.0 {
            hit.shut = -s.w;
        }
        s.a = 0.0;
        s.w = if (s.w < -260.0) && !s.held { -s.w * 0.16 } else { 0.0 };
    } else if s.a >= 155.0 {
        if s.w > 30.0 {
            hit.open = s.w;
        }
        s.a = 155.0;
        s.w = if (s.w > 260.0) && !s.held { -s.w * 0.12 } else { 0.0 };
    }
    hit.over = (was <= 45.0) != (s.a <= 45.0);
    hit
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub f: f32,
}
pub const DOWN_CURVE: [[Point; 6]; 4] = [
    [
        Point { x: 0.0, f: 30.0 },
        Point { x: 1.0, f: 38.0 },
        Point { x: 2.0, f: 45.0 },
        Point { x: 3.0, f: 52.0 },
        Point { x: 3.9, f: 60.0 },
        Point { x: 4.0, f: 130.0 },
    ],
    [
        Point { x: 0.0, f: 30.0 },
        Point { x: 0.6, f: 42.0 },
        Point { x: 1.1, f: 54.0 },
        Point { x: 1.8, f: 42.0 },
        Point { x: 3.9, f: 64.0 },
        Point { x: 4.0, f: 130.0 },
    ],
    [
        Point { x: 0.0, f: 38.0 },
        Point { x: 1.2, f: 56.0 },
        Point { x: 1.65, f: 68.0 },
        Point { x: 2.1, f: 52.0 },
        Point { x: 3.9, f: 70.0 },
        Point { x: 4.0, f: 130.0 },
    ],
    [
        Point { x: 0.0, f: 36.0 },
        Point { x: 0.7, f: 56.0 },
        Point { x: 1.4, f: 79.0 },
        Point { x: 1.85, f: 32.0 },
        Point { x: 3.9, f: 60.0 },
        Point { x: 4.0, f: 130.0 },
    ],
];
pub const UP_CURVE: [[Point; 6]; 4] = [
    [
        Point { x: 0.0, f: 26.0 },
        Point { x: 1.0, f: 33.0 },
        Point { x: 2.0, f: 40.0 },
        Point { x: 3.0, f: 47.0 },
        Point { x: 3.9, f: 55.0 },
        Point { x: 4.0, f: 130.0 },
    ],
    [
        Point { x: 0.0, f: 24.0 },
        Point { x: 0.5, f: 38.0 },
        Point { x: 1.2, f: 32.0 },
        Point { x: 2.0, f: 36.0 },
        Point { x: 3.9, f: 56.0 },
        Point { x: 4.0, f: 130.0 },
    ],
    [
        Point { x: 0.0, f: 28.0 },
        Point { x: 0.6, f: 41.0 },
        Point { x: 1.1, f: 33.0 },
        Point { x: 2.1, f: 44.0 },
        Point { x: 3.9, f: 61.0 },
        Point { x: 4.0, f: 130.0 },
    ],
    [
        Point { x: 0.0, f: 28.0 },
        Point { x: 0.9, f: 20.0 },
        Point { x: 1.25, f: 58.0 },
        Point { x: 1.9, f: 40.0 },
        Point { x: 3.9, f: 54.0 },
        Point { x: 4.0, f: 130.0 },
    ],
];
pub fn sw_force(kind: i32, mut x: f32, down: bool) -> f32 {
    let c = if down { DOWN_CURVE[kind as usize] } else { UP_CURVE[kind as usize] };
    x = clamp(x, 0.0, 4.0);
    for i in 1..6 {
        if x <= c[i as usize].x {
            return c[(i - 1) as usize].f
                + (((c[i as usize].f - c[(i - 1) as usize].f) * (x - c[(i - 1) as usize].x))
                    / (c[i as usize].x - c[(i - 1) as usize].x));
        }
    }
    c[5].f
}
pub fn sw_step(s: &mut Sw, kind: i32, finger: f32, mut dt: f32) -> u32 {
    let mut e: u32 = 0;
    let sub: i32 = 4;
    dt /= sub as f32;
    for _i in 0..sub {
        let press: f32 = sw_force(kind, s.x, true);
        let lift: f32 = sw_force(kind, s.x, false);
        let mut want: f32 = 0.0;
        if finger > press {
            want = if s.x >= 3.999 { 0.0 } else { (finger - press) * 1.75 };
        } else if finger < lift {
            want = (finger - lift) * 1.75;
        } else {
            want = 0.0;
        }
        s.v += (want - s.v) * clamp(dt * 420.0, 0.0, 1.0);
        s.v = clamp(s.v, -190.0, 240.0);
        let was: f32 = s.x;
        s.x += s.v * dt;
        if !s.touched && (s.x > 0.06) {
            s.touched = true;
            e |= SW_TOUCHED as u32;
        }
        let snap: f32 = if kind == SW_BAR { 1.55 } else { 1.95 };
        let back: f32 = if kind == SW_BAR { 1.05 } else { 0.75 };
        if (!s.snapped && (was < snap)) && (s.x >= snap) {
            s.snapped = true;
            e |= SW_SNAPPED as u32;
        }
        if s.snapped && (s.x < back) {
            s.snapped = false;
            e |= SW_RETURNED as u32;
        }
        if s.x >= 4.0 {
            s.x = 4.0;
            if !s.low {
                s.low = true;
                e |= SW_BOTTOM as u32;
            }
            return e;
        }
        if s.x < 3.6 {
            s.low = false;
        }
        if s.x <= 0.0 {
            s.x = 0.0;
            if s.touched {
                s.touched = false;
                e |= SW_TOP as u32;
            }
            return e;
        }
    }
    e
}
pub fn strap_reset(s: &mut Strap, at: &[f32; 3], link: f32) {
    for i in 0..STRAP_N {
        s.p[i as usize][0] = at[0] + (0.1 * (i as f32));
        s.p[i as usize][1] = at[1] - (link * (i as f32));
        s.p[i as usize][2] = at[2];
        s.q[i as usize] = s.p[i as usize];
    }
}
pub fn strap_step(s: &mut Strap, at: &[f32; 3], link: f32, dt: f32) -> f32 {
    let mut fast: f32 = 0.0;
    let g: f32 = (700.0 * dt) * dt;
    for i in 1..STRAP_N {
        let mut d: [f32; 3] = [0.0; 3];
        for k in 0..3 {
            d[k as usize] = clamp((s.p[i as usize][k as usize] - s.q[i as usize][k as usize]) * 0.985, -0.8, 0.8);
            s.q[i as usize][k as usize] = s.p[i as usize][k as usize];
            s.p[i as usize][k as usize] += d[k as usize];
        }
        s.p[i as usize][1] -= g;
    }
    s.p[0] = *at;
    for _t in 0..3 {
        for i in 1..STRAP_N {
            let mut d: [f32; 3] = [0.0; 3];
            let mut n: f32 = 1e-6;
            for k in 0..3 {
                d[k as usize] = s.p[i as usize][k as usize] - s.p[(i - 1) as usize][k as usize];
                n += d[k as usize] * d[k as usize];
            }
            n = libm::sqrtf(n);
            let e: f32 = (n - link) / n;
            let near_: f32 = if i == 1 { 0.0 } else { 0.5 };
            for k in 0..3 {
                s.p[(i - 1) as usize][k as usize] += (d[k as usize] * e) * near_;
                s.p[i as usize][k as usize] -= (d[k as usize] * e) * (1.0 - near_);
            }
        }
    }
    s.p[0] = *at;
    for i in 2..STRAP_N {
        let mut n: f32 = 0.0;
        for k in 0..3 {
            let d: f32 = (s.p[i as usize][k as usize] - s.q[i as usize][k as usize])
                - (s.p[(i - 1) as usize][k as usize] - s.q[(i - 1) as usize][k as usize]);
            n += d * d;
        }
        if n > fast {
            fast = n;
        }
    }
    libm::sqrtf(fast) / dt
}
fn rnd(s: &mut Snow) -> f32 {
    s.seed = s.seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (((((s.seed >> 8) & 0xFFFF_u32) as i32) as f32) / 32768.0) - 1.0
}
pub fn snow_ground(r2: f32) -> f32 {
    -1.68 - (r2 * 0.075)
}
pub fn snow_reset(s: &mut Snow) {
    *s = Snow::default();
    s.seed = 70;
    for i in 0..FLAKES {
        let mut x: f32 = 0.0;
        let mut z: f32 = 0.0;
        loop {
            {
                x = rnd(s) * 1.9;
                z = rnd(s) * 1.9;
            }
            if !(((x * x) + (z * z)) > 3.4) {
                break;
            }
        }
        s.p[i as usize][0] = x;
        s.p[i as usize][2] = z;
        s.p[i as usize][1] = snow_ground((x * x) + (z * z)) + 0.03;
    }
    s.bubble[1] = 2.5;
}
pub fn snow_step(s: &mut Snow, down: &[f32; 3], spin: &[f32; 3], jolt: f32, dt: f32) {
    let mut rel: [f32; 3] = [0.0; 3];
    let mut k: f32 = clamp(dt * 0.9, 0.0, 1.0);
    let mut n: f32 = 0.0;
    for i in 0..3 {
        s.water[i as usize] += (spin[i as usize] - s.water[i as usize]) * k;
        rel[i as usize] = clamp(s.water[i as usize] - spin[i as usize], -9.0, 9.0);
        n += rel[i as usize] * rel[i as usize];
    }
    s.swirl += ((((jolt * 1.6) + (libm::sqrtf(n) * 0.8)) - (s.swirl * 0.55)) * dt) * 2.0;
    s.swirl = clamp(s.swirl, 0.0, 9.0);
    let mix: f32 = s.swirl * 1.5;
    let lift: bool = s.swirl > 0.5;
    k = clamp(dt * 4.0, 0.0, 1.0);
    for i in 0..FLAKES {
        let mut v: [f32; 3] = [0.0; 3];
        let r2: f32 = (s.p[i as usize][0] * s.p[i as usize][0]) + (s.p[i as usize][2] * s.p[i as usize][2]);
        let mut g: f32 = snow_ground(r2);
        let lying: bool = (s.p[i as usize][1] < (g + 0.06)) && (down[1] < -0.5);
        if lying && !lift {
            continue;
        }
        let sink: f32 = 0.34 + (((i & 7) as f32) * 0.03);
        for j in 0..3 {
            s.eddy[i as usize][j as usize] += (((rnd(s) * mix) * 3.2) - s.eddy[i as usize][j as usize]) * k;
        }
        v[0] = (((rel[1] * s.p[i as usize][2]) - (rel[2] * s.p[i as usize][1])) + (down[0] * sink))
            + s.eddy[i as usize][0];
        v[1] = ((((rel[2] * s.p[i as usize][0]) - (rel[0] * s.p[i as usize][2])) + (down[1] * sink))
            + s.eddy[i as usize][1])
            + (if lying { mix * 0.9 } else { 0.0 });
        v[2] = (((rel[0] * s.p[i as usize][1]) - (rel[1] * s.p[i as usize][0])) + (down[2] * sink))
            + s.eddy[i as usize][2];
        for j in 0..3 {
            s.p[i as usize][j as usize] += v[j as usize] * dt;
        }
        let mut r: f32 = ((s.p[i as usize][0] * s.p[i as usize][0]) + (s.p[i as usize][1] * s.p[i as usize][1]))
            + (s.p[i as usize][2] * s.p[i as usize][2]);
        if r > (2.62 * 2.62) {
            r = 2.62 / libm::sqrtf(r);
            s.p[i as usize][0] *= r;
            s.p[i as usize][1] *= r;
            s.p[i as usize][2] *= r;
        }
        g = snow_ground((s.p[i as usize][0] * s.p[i as usize][0]) + (s.p[i as usize][2] * s.p[i as usize][2]));
        if s.p[i as usize][1] < (g + 0.03) {
            s.p[i as usize][1] = g + 0.03;
        }
    }
    let mut out: f32 = 0.0;
    for j in 0..3 {
        s.bv[j as usize] += (((-down[j as usize] * 26.0) - (s.bv[j as usize] * 3.2))
            + (((rel[((j + 1) % 3) as usize] * s.bubble[((j + 2) % 3) as usize])
                - (rel[((j + 2) % 3) as usize] * s.bubble[((j + 1) % 3) as usize]))
                * 1.2))
            * dt;
        s.bubble[j as usize] += s.bv[j as usize] * dt;
        out += s.bubble[j as usize] * s.bubble[j as usize];
    }
    out = libm::sqrtf(out) + 1e-6;
    let mut along: f32 = 0.0;
    for j in 0..3 {
        s.bubble[j as usize] *= 2.66 / out;
        along += (s.bv[j as usize] * s.bubble[j as usize]) / 2.66;
    }
    for j in 0..3 {
        s.bv[j as usize] -= (along * s.bubble[j as usize]) / 2.66;
    }
    if s.bubble[1] < -1.2 {
        s.bubble[1] = -1.2;
        if s.bv[1] < 0.0 {
            s.bv[1] = 0.0;
        }
    }
}
pub fn snow_lying(s: &Snow) -> i32 {
    let mut n: i32 = 0;
    for i in 0..FLAKES {
        n += (s.p[i as usize][1]
            < (snow_ground((s.p[i as usize][0] * s.p[i as usize][0]) + (s.p[i as usize][2] * s.p[i as usize][2]))
                + 0.06)) as i32;
    }
    n
}
fn circles(t: &HeapThing, at: &mut [[f32; 2]; 3]) -> i32 {
    if t.half <= 0.0 {
        at[0][0] = t.x;
        at[0][1] = t.y;
        return 1;
    }
    let c: f32 = libm::cosf(t.a) * t.half;
    let s: f32 = libm::sinf(t.a) * t.half;
    at[0][0] = t.x - c;
    at[0][1] = t.y - s;
    at[1][0] = t.x + c;
    at[1][1] = t.y + s;
    if t.half < (t.r * 1.2) {
        return 2;
    }
    at[2][0] = t.x;
    at[2][1] = t.y;
    3
}
fn shove(t: &mut HeapThing, px: f32, py: f32, ix: f32, iy: f32) {
    if t.held {
        return;
    }
    let k: f32 = t.r + t.half;
    let turn: f32 = 2.0 / ((k * k) * t.heavy);
    t.vx += ix / t.heavy;
    t.vy += iy / t.heavy;
    t.w += (((px - t.x) * iy) - ((py - t.y) * ix)) * turn;
}
fn knock(hit: &mut [HeapHit], n: &mut i32, max: i32, a: i32, b: i32, hard: f32) {
    for i in 0..(*n) {
        if (hit[i as usize].a == a) && (hit[i as usize].b == b) {
            if hard > hit[i as usize].hard {
                hit[i as usize].hard = hard;
            }
            return;
        }
    }
    if (*n) < max {
        hit[({
            let prev = *n;
            (*n) += 1;
            prev
        }) as usize] = HeapHit { a, b, hard };
    }
}
pub fn heap_step(
    t: &mut [HeapThing],
    n: i32,
    wide: f32,
    high: f32,
    pull: &[f32; 2],
    hit: &mut [HeapHit],
    max: i32,
    dt: f32,
) -> i32 {
    let n = n.min(t.len() as i32);
    let max = max.min(hit.len() as i32);
    let mut hits: i32 = 0;
    for i in 0..n {
        if !t[i as usize].held {
            let slip: f32 = 290.0 * dt;
            let push: f32 = libm::sqrtf((pull[0] * pull[0]) + (pull[1] * pull[1]));
            t[i as usize].vx += pull[0] * dt;
            t[i as usize].vy += pull[1] * dt;
            let v: f32 = libm::sqrtf((t[i as usize].vx * t[i as usize].vx) + (t[i as usize].vy * t[i as usize].vy));
            if v <= slip {
                if push < 290.0 {
                    t[i as usize].vy = 0.0;
                    t[i as usize].vx = t[i as usize].vy;
                }
            } else {
                t[i as usize].vx -= (t[i as usize].vx / v) * slip;
                t[i as usize].vy -= (t[i as usize].vy / v) * slip;
            }
            let turn: f32 = (slip * 1.5) / (t[i as usize].r + t[i as usize].half);
            t[i as usize].w = if t[i as usize].w > turn {
                t[i as usize].w - turn
            } else {
                if t[i as usize].w < -turn {
                    t[i as usize].w + turn
                } else {
                    0.0
                }
            };
            t[i as usize].vx = clamp(t[i as usize].vx, -120.0, 120.0);
            t[i as usize].vy = clamp(t[i as usize].vy, -120.0, 120.0);
            t[i as usize].w = clamp(t[i as usize].w, -20.0, 20.0);
        }
        t[i as usize].x += t[i as usize].vx * dt;
        t[i as usize].y += t[i as usize].vy * dt;
        t[i as usize].a += t[i as usize].w * dt;
        if t[i as usize].a > 3.141_592_7 {
            t[i as usize].a -= 6.2831853;
        }
        if t[i as usize].a < -3.141_592_7 {
            t[i as usize].a += 6.2831853;
        }
    }
    for i in 0..n {
        let mut p: [[f32; 2]; 3] = [[0.0; 2]; 3];
        let np: i32 = circles(&t[i as usize], &mut p);
        for j in (i + 1)..n {
            let reach: f32 = ((t[i as usize].r + t[i as usize].half) + t[j as usize].r) + t[j as usize].half;
            let dx: f32 = t[j as usize].x - t[i as usize].x;
            let dy: f32 = t[j as usize].y - t[i as usize].y;
            if (((dx > reach) || (dx < -reach)) || (dy > reach)) || (dy < -reach) {
                continue;
            }
            let mut q: [[f32; 2]; 3] = [[0.0; 2]; 3];
            let nq: i32 = circles(&t[j as usize], &mut q);
            for a in 0..np {
                for b in 0..nq {
                    let mut x: f32 = q[b as usize][0] - p[a as usize][0];
                    let mut y: f32 = q[b as usize][1] - p[a as usize][1];
                    let rr: f32 = t[i as usize].r + t[j as usize].r;
                    let d2: f32 = (x * x) + (y * y);
                    if d2 >= (rr * rr) {
                        continue;
                    }
                    let d: f32 = libm::sqrtf(d2) + 1e-5;
                    let deep: f32 = rr - d;
                    x /= d;
                    y /= d;
                    let cx: f32 = p[a as usize][0] + (x * t[i as usize].r);
                    let cy: f32 = p[a as usize][1] + (y * t[i as usize].r);
                    let ma: f32 = if t[i as usize].held { 0.0 } else { 1.0 / t[i as usize].heavy };
                    let mb: f32 = if t[j as usize].held { 0.0 } else { 1.0 / t[j as usize].heavy };
                    let m: f32 = ma + mb;
                    if m <= 0.0 {
                        continue;
                    }
                    let out: f32 = (deep * 0.35) / m;
                    t[i as usize].x -= (x * out) * ma;
                    t[i as usize].y -= (y * out) * ma;
                    t[j as usize].x += (x * out) * mb;
                    t[j as usize].y += (y * out) * mb;
                    let vx: f32 = ((t[j as usize].vx - (t[j as usize].w * (cy - t[j as usize].y))) - t[i as usize].vx)
                        + (t[i as usize].w * (cy - t[i as usize].y));
                    let vy: f32 = ((t[j as usize].vy + (t[j as usize].w * (cx - t[j as usize].x))) - t[i as usize].vy)
                        - (t[i as usize].w * (cx - t[i as usize].x));
                    let v: f32 = (vx * x) + (vy * y);
                    if v >= 0.0 {
                        continue;
                    }
                    let f: f32 = ((-v * (if v < -6.0 { 1.25 } else { 1.0 })) / m) * 0.75;
                    shove(&mut t[i as usize], cx, cy, -x * f, -y * f);
                    shove(&mut t[j as usize], cx, cy, x * f, y * f);
                    if v < -4.0 {
                        knock(hit, &mut hits, max, i, j, -v);
                    }
                }
            }
        }
        circles(&t[i as usize], &mut p);
        for a in 0..np {
            for k in 0..2 {
                let room: f32 = (if k != 0 { high } else { wide }) - t[i as usize].r;
                let at: f32 = p[a as usize][k as usize];
                if (at <= room) && (at >= -room) {
                    continue;
                }
                let s: f32 = if at > 0.0 { 1.0 } else { -1.0 };
                let deep: f32 = (at * s) - room;
                if k != 0 {
                    t[i as usize].y -= s * deep;
                } else {
                    t[i as usize].x -= s * deep;
                }
                let cx: f32 = p[a as usize][0];
                let cy: f32 = p[a as usize][1];
                let v: f32 = (if k != 0 {
                    t[i as usize].vy + (t[i as usize].w * (cx - t[i as usize].x))
                } else {
                    t[i as usize].vx - (t[i as usize].w * (cy - t[i as usize].y))
                }) * s;
                if v <= 0.0 {
                    continue;
                }
                let f: f32 = ((v * (if v > 6.0 { 1.3 } else { 1.0 })) * t[i as usize].heavy) * 0.75;
                shove(&mut t[i as usize], cx, cy, if k != 0 { 0.0 } else { -s * f }, if k != 0 { -s * f } else { 0.0 });
                if v > 4.0 {
                    knock(hit, &mut hits, max, i, -1, v);
                }
            }
        }
        if !((t[i as usize].x < wide) && (t[i as usize].x > -wide)) {
            t[i as usize].x = if t[i as usize].x > 0.0 { wide - t[i as usize].r } else { t[i as usize].r - wide };
            t[i as usize].vx = 0.0;
        }
        if !((t[i as usize].y < high) && (t[i as usize].y > -high)) {
            t[i as usize].y = if t[i as usize].y > 0.0 { high - t[i as usize].r } else { t[i as usize].r - high };
            t[i as usize].vy = 0.0;
        }
    }
    hits
}
