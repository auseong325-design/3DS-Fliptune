// SPDX-License-Identifier: MIT
pub const CAPS: i32 = 20;
pub const CAP_R: i32 = 2458;
pub const CAP_STEPS: i32 = 60;
pub const CAP_OUT: i32 = 0;
pub const CAP_IN: i32 = 1;
pub const CAP_SINKS: i32 = 2;
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Caps {
    pub p: [[i32; 3]; 20],
    pub v: [[i32; 3]; 20],
    pub w: [[i32; 3]; 20],
    pub r: [[i16; 9]; 20],
    pub is: [u8; 20],
    pub room: [i32; 3],
    pub felt: [i32; 3],
    pub calm: i32,
    pub alone: i32,
    pub asleep: bool,
    pub seed: u32,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct CapHit {
    pub hard: i32,
    pub x: i32,
}
pub const ONE: i32 = 4096;
pub const WIDE: i32 = 4916;
pub const HARD: i32 = 330;
pub const FAST: i32 = 2200;
fn rnd(c: &mut Caps, range: i32) -> i32 {
    c.seed = c.seed.wrapping_mul(1664525).wrapping_add(1013904223);
    ((c.seed >> 8) % (range as u32)) as i32
}
fn mul(a: i32, b: i32) -> i32 {
    (a * b) >> 12
}
fn stand(c: &mut Caps, i: i32) {
    let turn: [[i8; 9]; 6] = [
        [1, 0, 0, 0, 1, 0, 0, 0, 1],
        [0, 1, 0, 0, 0, 1, 1, 0, 0],
        [0, 0, 1, 1, 0, 0, 0, 1, 0],
        [-1, 0, 0, 0, -1, 0, 0, 0, 1],
        [0, -1, 0, 1, 0, 0, 0, 0, 1],
        [1, 0, 0, 0, 0, -1, 0, 1, 0],
    ];
    let t = turn[(rnd(c, 6)) as usize];
    for k in 0..9 {
        c.r[i as usize][k as usize] = ((t[k as usize] as i32) * 16383) as i16;
    }
    for k in 0..3 {
        c.w[i as usize][k as usize] = rnd(c, 801) - 400;
    }
}
pub fn caps_put(c: &mut Caps, i: i32) {
    c.p[i as usize][0] = rnd(c, c.room[0]) - (c.room[0] / 2);
    c.p[i as usize][1] = c.room[1];
    c.p[i as usize][2] = rnd(c, c.room[2]) - (c.room[2] / 2);
    c.v[i as usize] = [0; 3];
    c.is[i as usize] = CAP_IN as u8;
    stand(c, i);
    c.asleep = false;
    c.alone = 0;
    c.calm = c.alone;
}
pub fn caps_reset(c: &mut Caps, wide: f32, high: f32, deep: f32) {
    let seed: u32 = c.seed | 1;
    *c = Caps::default();
    c.seed = seed;
    c.room[0] = ((wide * (ONE as f32)) as i32) - CAP_R;
    c.room[1] = ((high * (ONE as f32)) as i32) - CAP_R;
    c.room[2] = ((deep * (ONE as f32)) as i32) - CAP_R;
    for i in 0..CAPS {
        caps_put(c, i);
        c.p[i as usize][0] = ((((i % 4) - 1) * ((c.room[0] * 2) / 3)) - (c.room[0] / 3)) + rnd(c, 300);
        c.p[i as usize][1] = (CAP_R + ((i / 12) * WIDE)) + rnd(c, 200);
        c.p[i as usize][2] = (((((i / 4) % 3) - 1) * c.room[2]) + rnd(c, 300)) - 150;
    }
}
pub fn caps_lowest(c: &Caps, but_not: i32) -> i32 {
    let mut best: i32 = -1;
    for i in 0..CAPS {
        if ((((c.is[i as usize] as i32) == CAP_IN) && (i != but_not)) && (c.p[i as usize][1] < (CAP_R + (CAP_R / 3))))
            && ((best < 0) || (c.p[i as usize][2] > c.p[best as usize][2]))
        {
            best = i;
        }
    }
    best
}
fn knock(hit: &mut CapHit, hard: i32, x: i32) {
    if hard > hit.hard {
        hit.hard = hard;
        hit.x = x;
    }
}
fn roll(w: &mut [i32; 3], n: &[i32; 3], v: &[i32; 3]) {
    w[0] += (((mul(n[1], v[2]) - mul(n[2], v[1])) * 5) / 12) - (w[0] / 4);
    w[1] += (((mul(n[2], v[0]) - mul(n[0], v[2])) * 5) / 12) - (w[1] / 4);
    w[2] += (((mul(n[0], v[1]) - mul(n[1], v[0])) * 5) / 12) - (w[2] / 4);
}
pub const NEAR: i32 = 5416;
pub const NEARS: i32 = 140;
fn neighbours(c: &Caps, near_: &mut [[u8; 2]; 140]) -> i32 {
    let mut n: i32 = 0;
    for i in 1..CAPS {
        if (c.is[i as usize] as i32) != CAP_IN {
            continue;
        }
        let x: i32 = c.p[i as usize][0] + NEAR;
        let y: i32 = c.p[i as usize][1] + NEAR;
        let z: i32 = c.p[i as usize][2] + NEAR;
        for j in 0..i {
            if ((((((x - c.p[j as usize][0]) as u32) > 2_u32.wrapping_mul(NEAR as u32))
                || (((y - c.p[j as usize][1]) as u32) > 2_u32.wrapping_mul(NEAR as u32)))
                || (((z - c.p[j as usize][2]) as u32) > 2_u32.wrapping_mul(NEAR as u32)))
                || ((c.is[j as usize] as i32) != CAP_IN))
                || (n == NEARS)
            {
                continue;
            }
            near_[n as usize][0] = i as u8;
            near_[({
                let prev = n;
                n += 1;
                prev
            }) as usize][1] = j as u8;
        }
    }
    n
}
fn pairs(c: &mut Caps, near_: &mut [[u8; 2]; 140], count: i32, first: bool, hit: &mut CapHit) -> i32 {
    let mut kept: i32 = 0;
    for at in 0..count {
        let i: i32 = near_[at as usize][0] as i32;
        let j: i32 = near_[at as usize][1] as i32;
        let dx: i32 = c.p[i as usize][0] - c.p[j as usize][0];
        let dy: i32 = c.p[i as usize][1] - c.p[j as usize][1];
        let dz: i32 = c.p[i as usize][2] - c.p[j as usize][2];
        let rest: i32 = (((WIDE * WIDE) - (dx * dx)) - (dy * dy)) - (dz * dz);
        if first && (rest > ((-2 * WIDE) * 420)) {
            near_[kept as usize][0] = i as u8;
            near_[({
                let prev = kept;
                kept += 1;
                prev
            }) as usize][1] = j as u8;
        }
        if rest <= 0 {
            continue;
        }
        let q: i32 = rest / ((WIDE * WIDE) >> 12);
        let f: i32 = (ONE + (q / 2)) + mul(mul(q, q), 1536 + mul(q, 1280 + (q / 2)));
        let mut n: [i32; 3] = [mul((dx * 5) / 6, f), mul((dy * 5) / 6, f), mul((dz * 5) / 6, f)];
        if q > 3900 {
            n[0] = 0;
            n[1] = ONE;
            n[2] = 0;
        }
        let deep: i32 = mul(((rest / (2 * WIDE)) * 3) / 8, ONE + (q / 2));
        if q > 1000 {
            let hop: i32 = if ((((dx >> 4) * c.felt[0]) + ((dy >> 4) * c.felt[1])) + ((dz >> 4) * c.felt[2])) <= 0 {
                i
            } else {
                j
            };
            for k in 0..3 {
                c.v[hop as usize][k as usize] -= c.felt[k as usize] / 2;
            }
        }
        let mut near: i32 = 0;
        for k in 0..3 {
            let push: i32 = mul(n[k as usize], deep);
            c.p[i as usize][k as usize] += push;
            c.p[j as usize][k as usize] -= push;
            near -= mul(n[k as usize], c.v[i as usize][k as usize] - c.v[j as usize][k as usize]);
        }
        if near <= 0 {
            continue;
        }
        if first && (near > HARD) {
            knock(hit, near, (c.p[i as usize][0] + c.p[j as usize][0]) / 2);
        }
        let j_: i32 = if near > HARD { (near * 11) / 16 } else { near / 2 };
        for k in 0..3 {
            let push: i32 = mul(n[k as usize], j_);
            c.v[i as usize][k as usize] += push;
            c.v[j as usize][k as usize] -= push;
        }
        if first {
            let v: [i32; 3] = [
                (c.v[i as usize][0] - c.v[j as usize][0]),
                (c.v[i as usize][1] - c.v[j as usize][1]),
                (c.v[i as usize][2] - c.v[j as usize][2]),
            ];
            let o: [i32; 3] = [-v[0], -v[1], -v[2]];
            let m: [i32; 3] = [-n[0], -n[1], -n[2]];
            roll(&mut c.w[i as usize], &n, &v);
            roll(&mut c.w[j as usize], &m, &o);
        }
    }
    if first {
        kept
    } else {
        count
    }
}
fn walls(c: &mut Caps, i: i32, first: bool, wheel: i32, hit: &mut CapHit) {
    let lo: [i32; 3] = [-c.room[0], CAP_R, -c.room[2]];
    for k in 0..3 {
        let side: i32 = if c.p[i as usize][k as usize] < lo[k as usize] {
            1
        } else {
            if c.p[i as usize][k as usize] > c.room[k as usize] {
                -1
            } else {
                0
            }
        };
        if !(side != 0) {
            continue;
        }
        c.p[i as usize][k as usize] = if side > 0 { lo[k as usize] } else { c.room[k as usize] };
        let inside_body: i32 = -c.v[i as usize][k as usize] * side;
        if inside_body > 0 {
            if first && (inside_body > HARD) {
                knock(hit, inside_body, c.p[i as usize][0]);
            }
            c.v[i as usize][k as usize] = if inside_body > HARD { ((inside_body * side) * 3) / 8 } else { 0 };
        }
        if !first {
            continue;
        }
        let mut n: [i32; 3] = [0, 0, 0];
        let mut along: [i32; 3] = [c.v[i as usize][0], c.v[i as usize][1], c.v[i as usize][2]];
        n[k as usize] = side * ONE;
        along[k as usize] = 0;
        if ((k == 1) && (side > 0)) && (wheel != 0) {
            let at: [i32; 3] = [mul(c.p[i as usize][2], wheel), 0, -mul(c.p[i as usize][0], wheel)];
            {
                let mut q: i32 = 0;
                while q < 3 {
                    {
                        along[q as usize] -= at[q as usize];
                        c.v[i as usize][q as usize] -= along[q as usize] / 6;
                    }
                    q += 2;
                }
            }
        } else {
            for q in 0..3 {
                if q != k {
                    c.v[i as usize][q as usize] -= c.v[i as usize][q as usize] / 48;
                }
            }
        }
        roll(&mut c.w[i as usize], &n, &along);
    }
}
fn turn(r: &mut [i16; 9], w: &[i32; 3]) {
    let mut c: [[i32; 3]; 3] = [[0; 3]; 3];
    for k in 0..3 {
        let x: i32 = r[k as usize] as i32;
        let y: i32 = r[(3 + k) as usize] as i32;
        let z: i32 = r[(6 + k) as usize] as i32;
        c[k as usize][0] = x + (((w[1] * z) - (w[2] * y)) >> 12);
        c[k as usize][1] = y + (((w[2] * x) - (w[0] * z)) >> 12);
        c[k as usize][2] = z + (((w[0] * y) - (w[1] * x)) >> 12);
    }
    for k in 0..2 {
        if k != 0 {
            let s: i32 = (((c[0][0] * c[1][0]) >> 14) + ((c[0][1] * c[1][1]) >> 14)) + ((c[0][2] * c[1][2]) >> 14);
            for q in 0..3 {
                c[1][q as usize] -= (c[0][q as usize] * s) >> 14;
            }
        }
        let len: i32 = (((c[k as usize][0] * c[k as usize][0]) >> 14) + ((c[k as usize][1] * c[k as usize][1]) >> 14))
            + ((c[k as usize][2] * c[k as usize][2]) >> 14);
        let f: i32 = ((3 * 16384) - len) >> 1;
        for q in 0..3 {
            c[k as usize][q as usize] = (c[k as usize][q as usize] * f) >> 14;
        }
    }
    c[2][0] = ((c[0][1] * c[1][2]) - (c[0][2] * c[1][1])) >> 14;
    c[2][1] = ((c[0][2] * c[1][0]) - (c[0][0] * c[1][2])) >> 14;
    c[2][2] = ((c[0][0] * c[1][1]) - (c[0][1] * c[1][0])) >> 14;
    for k in 0..3 {
        for q in 0..3 {
            let v: i32 = c[k as usize][q as usize];
            r[((q * 3) + k) as usize] = (if v > 16384 {
                16384
            } else {
                if v < -16384 {
                    -16384
                } else {
                    v
                }
            }) as i16;
        }
    }
}
pub fn caps_step(c: &mut Caps, pull: &[i32; 3], wheel: i32, hit: &mut CapHit) -> bool {
    hit.hard = 0;
    let other: i32 = ((pull[0] - c.felt[0]).abs() + (pull[1] - c.felt[1]).abs()) + (pull[2] - c.felt[2]).abs();
    if (c.asleep && (other < 24)) && !(wheel != 0) {
        return false;
    }
    if (other >= 24) || (wheel != 0) {
        c.asleep = false;
        c.alone = 0;
        c.calm = c.alone;
        c.felt = *pull;
    }
    if c.alone < 999 {
        c.alone += 1;
    }
    let drag: i32 = if c.alone > 150 {
        3
    } else {
        if c.alone > 75 {
            5
        } else {
            7
        }
    };
    for i in 0..CAPS {
        if (c.is[i as usize] as i32) == CAP_SINKS {
            c.p[i as usize][1] -= 130;
            if c.p[i as usize][1] < (-CAP_R - 200) {
                c.is[i as usize] = CAP_OUT as u8;
            }
            continue;
        }
        if (c.is[i as usize] as i32) != CAP_IN {
            continue;
        }
        for k in 0..3 {
            c.v[i as usize][k as usize] += pull[k as usize];
            c.v[i as usize][k as usize] -= c.v[i as usize][k as usize] >> drag;
            c.v[i as usize][k as usize] = if c.v[i as usize][k as usize] > FAST {
                FAST
            } else {
                if c.v[i as usize][k as usize] < -FAST {
                    -FAST
                } else {
                    c.v[i as usize][k as usize]
                }
            };
            c.p[i as usize][k as usize] += c.v[i as usize][k as usize];
        }
    }
    let mut near_: [[u8; 2]; 140] = [[0; 2]; 140];
    let mut count: i32 = neighbours(c, &mut near_);
    for pass in 0..3 {
        count = pairs(c, &mut near_, count, !(pass != 0), hit);
        for i in 0..CAPS {
            if (c.is[i as usize] as i32) == CAP_IN {
                walls(c, i, !(pass != 0), wheel, hit);
            }
        }
    }
    let mut most: i32 = 0;
    for i in 0..CAPS {
        if (c.is[i as usize] as i32) != CAP_IN {
            most = if (c.is[i as usize] as i32) == CAP_SINKS { ONE } else { most };
            continue;
        }
        let mut s: i32 = 0;
        for k in 0..3 {
            c.w[i as usize][k as usize] = if c.w[i as usize][k as usize] > 1000 {
                1000
            } else {
                if c.w[i as usize][k as usize] < -1000 {
                    -1000
                } else {
                    c.w[i as usize][k as usize]
                }
            };
            s += c.v[i as usize][k as usize].abs();
        }
        if s < 60 {
            for k in 0..3 {
                c.v[i as usize][k as usize] -= c.v[i as usize][k as usize] / 4;
                c.w[i as usize][k as usize] -= c.w[i as usize][k as usize] / 4;
            }
        }
        if s > most {
            most = s;
        }
        if ((c.w[i as usize][0].abs() + c.w[i as usize][1].abs()) + c.w[i as usize][2].abs()) > 24 {
            turn(&mut c.r[i as usize], &c.w[i as usize]);
        }
    }
    c.calm = if most < (if c.alone > 200 { 1000 } else { 420 }) { c.calm + 1 } else { 0 };
    if c.calm > 40 {
        c.asleep = true;
    }
    true
}
