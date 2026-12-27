// SPDX-License-Identifier: MIT
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Comb {
    pub tone: i8,
    pub uses: u8,
    pub cut: u8,
    pub turn: u8,
    pub first: u8,
}
pub const SNOW_N: i32 = 96;
pub const CM: i32 = 65536;
pub const SNOW_ROOM: i32 = 171704;
pub const BUBBLE_AT: i32 = 174326;
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Globe {
    pub p: [[i32; 3]; 96],
    pub eddy: [[i32; 3]; 96],
    pub water: [f32; 3],
    pub swirl: f32,
    pub current: f32,
    pub bubble: [f32; 3],
    pub bv: [f32; 3],
    pub lying: i32,
    /// It was tipped so far that snow left the ground, and not all of it is back yet.
    pub tipped: bool,
    pub seed: u32,
}
impl Default for Globe {
    fn default() -> Self {
        Self {
            p: [[0; 3]; 96],
            eddy: [[0; 3]; 96],
            water: [0.0; 3],
            swirl: 0.0,
            current: 0.0,
            bubble: [0.0; 3],
            bv: [0.0; 3],
            lying: 0,
            tipped: false,
            seed: 0,
        }
    }
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Pluck {
    pub at: u16,
    pub tone: i8,
}
pub const TEETH: i32 = 18;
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
fn dice(s: &mut Globe) -> i32 {
    s.seed = s.seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (((s.seed >> 8) & 0xFFFF_u32) as i32) - 32768
}
pub fn globe_ground(r2: i32) -> i32 {
    -110100 - ((r2 * 3) / 40)
}
fn square(mut a: i32) -> i32 {
    a >>= 8;
    a * a
}
pub fn globe_reset(s: &mut Globe) {
    *s = Globe::default();
    s.seed = 70;
    for i in 0..SNOW_N {
        let mut x: i32 = 0;
        let mut z: i32 = 0;
        let mut r2: i32 = 0;
        loop {
            {
                x = dice(s) * 4;
                z = dice(s) * 4;
                r2 = square(x) + square(z);
            }
            if !(r2 > ((34 * CM) / 10)) {
                break;
            }
        }
        s.p[i as usize][0] = x;
        s.p[i as usize][2] = z;
        s.p[i as usize][1] = globe_ground(r2) + 1966;
    }
    s.lying = SNOW_N;
    s.bubble[1] = 2.5;
}
pub fn globe_step(s: &mut Globe, down: &[f32; 3], spin: &[f32; 3], jolt: f32, song: f32) {
    let dt: f32 = 1.0 / 60.0;
    let mut rel: [f32; 3] = [0.0; 3];
    let mut n: f32 = 0.0;
    for i in 0..3 {
        s.water[i as usize] += ((spin[i as usize] - s.water[i as usize]) * dt) * 0.9;
        rel[i as usize] = clamp(s.water[i as usize] - spin[i as usize], -9.0, 9.0);
        n += rel[i as usize] * rel[i as usize];
    }
    s.swirl = clamp(
        s.swirl
            + (((((jolt * 1.6) + ((if n > 1e-4 { libm::sqrtf(n) } else { 0.0 }) * 0.8)) - (s.swirl * 0.55)) * dt)
                * 2.0),
        0.0,
        9.0,
    );
    s.current += (clamp(song, 0.0, 1.0) - s.current) * (if song > s.current { 0.02 } else { 0.008 });
    if s.current < 0.002 {
        s.current = 0.0;
    }
    let turn: f32 = (CM as f32) / 60.0;
    let mut w: [i32; 3] = [0; 3];
    let mut fall: [i32; 3] = [0; 3];
    for i in 0..3 {
        w[i as usize] = (rel[i as usize] * turn) as i32;
        fall[i as usize] = ((down[i as usize] * turn) * 0.34) as i32;
    }
    let round_: i32 = ((s.current * turn) * 0.85) as i32;
    let up: i32 = ((s.current * turn) * 0.95) as i32;
    let mix: i32 = (((s.swirl * turn) * 4.8) as i32) >> 8;
    let kick: i32 = ((s.swirl * turn) * 1.35) as i32;
    let lift: bool = s.swirl > 0.5;
    let level: bool = down[1] < -0.5;
    let steep = level && down[0] * down[0] + down[2] * down[2] > 0.022;
    let chance: u32 = if s.current > 0.12 { ((s.current - 0.12) * 500.0) as u32 } else { 0 };
    w[1] += round_;
    s.tipped |= !level;
    s.lying = 0;
    for i in 0..SNOW_N {
        let r2: i32 = square(s.p[i as usize][0]) + square(s.p[i as usize][2]);
        let mut g: i32 = globe_ground(r2);
        let mut lying: bool = level && (s.p[i as usize][1] < (g + 3900));
        if lying && !lift && steep && globe_slide(&mut s.p[i as usize], i, down) {
            continue;
        }
        if lying {
            s.lying += 1;
            if !lift {
                if !(chance != 0) || (((dice(s) + 32768) as u32) >= chance) {
                    continue;
                }
                s.eddy[i as usize][1] = (up * 5) + (dice(s) >> 5);
                s.p[i as usize][1] = g + 6000;
                lying = false;
            }
        }
        let still = s.eddy[i as usize].iter().map(|v| v.abs()).sum::<i32>() < 1500;
        if !level && !lift && still && globe_lies(&s.p[i as usize], i, down) {
            s.eddy[i as usize] = [0; 3];
            s.lying += 1;
            continue;
        }
        let x: i32 = s.p[i as usize][0] >> 5;
        let y: i32 = s.p[i as usize][1] >> 5;
        let z: i32 = s.p[i as usize][2] >> 5;
        let size: i32 = 8 + (i & 7);
        for j in 0..3 {
            s.eddy[i as usize][j as usize] += (((dice(s) * mix) >> 7) - s.eddy[i as usize][j as usize]) >> 4;
        }
        let mut v: [i32; 3] = [0; 3];
        v[0] = ((((w[1] * z) - (w[2] * y)) >> 11) + ((fall[0] * size) >> 3)) + s.eddy[i as usize][0];
        v[1] = (((((w[2] * x) - (w[0] * z)) >> 11) + ((fall[1] * size) >> 3)) + s.eddy[i as usize][1])
            + (if lying { kick } else { 0 });
        v[2] = ((((w[0] * y) - (w[1] * x)) >> 11) + ((fall[2] * size) >> 3)) + s.eddy[i as usize][2];
        if (up != 0) && level {
            let inside_body: i32 = (3 * CM) - r2;
            v[1] += ((up >> 4) * (inside_body >> 10)) >> 4;
            let o: i32 = if y > -900 { y + 700 } else { -200 };
            v[0] += ((((up >> 3) * (x >> 3)) >> 8) * o) >> 13;
            v[2] += ((((up >> 3) * (z >> 3)) >> 8) * o) >> 13;
        }
        for j in 0..3 {
            s.p[i as usize][j as usize] += v[j as usize];
        }
        let r: i32 = (square(s.p[i as usize][0]) + square(s.p[i as usize][1])) + square(s.p[i as usize][2]);
        if r > 449800 {
            let k: f32 = 2.619 / libm::sqrtf((r as f32) / (CM as f32));
            for j in 0..3 {
                s.p[i as usize][j as usize] = ((s.p[i as usize][j as usize] as f32) * k) as i32;
            }
        }
        if s.tipped && level && !lift {
            globe_wall(&mut s.p[i as usize], i);
        }
        g = globe_ground(square(s.p[i as usize][0]) + square(s.p[i as usize][2])) + 1966;
        if s.p[i as usize][1] < g {
            s.p[i as usize][1] = g;
        }
    }
    s.tipped &= !level || s.lying < SNOW_N;
    let mut out: f32 = 0.0;
    let mut along: f32 = 0.0;
    for j in 0..3 {
        let a: i32 = (j + 1) % 3;
        let c: i32 = (j + 2) % 3;
        s.bv[j as usize] += (((-down[j as usize] * 26.0) - (s.bv[j as usize] * 3.2))
            + (((rel[a as usize] * s.bubble[c as usize]) - (rel[c as usize] * s.bubble[a as usize])) * 1.2))
            * dt;
        s.bubble[j as usize] += s.bv[j as usize] * dt;
        out += s.bubble[j as usize] * s.bubble[j as usize];
    }
    out = 2.66 / (libm::sqrtf(out) + 1e-6);
    for j in 0..3 {
        s.bubble[j as usize] *= out;
        along += (s.bv[j as usize] * s.bubble[j as usize]) * (1.0 / 2.66);
    }
    for j in 0..3 {
        s.bv[j as usize] -= (along * s.bubble[j as usize]) * (1.0 / 2.66);
    }
    if s.bubble[1] < -1.2 {
        s.bubble[1] = -1.2;
        if s.bv[1] < 0.0 {
            s.bv[1] = 0.0;
        }
    }
}
/// On its side or on its head the snow comes to lie on the glass, around the lowest place: one flake beside the other, or all of
/// them would run into one point.
fn globe_lies(p: &[i32; 3], i: i32, down: &[f32; 3]) -> bool {
    if square(p[0]) + square(p[1]) + square(p[2]) < 439000 {
        return false;
    }
    let low = (0..3).map(|k| p[k] as f32 * down[k]).sum::<f32>() / CM as f32;
    low > 0. && low * low > 6.85 - 1.7 * ((i * 37 % SNOW_N) as f32 + 0.5) / SNOW_N as f32
}
/// Snow that runs down the wall when the glass is set upright again spreads on the way, or a heap from there would land in one point.
fn globe_wall(p: &mut [i32; 3], i: i32) {
    let own = (i * 37 % SNOW_N) - SNOW_N / 2;
    let r = square(p[0]) + square(p[1]) + square(p[2]);
    // from 2.61 cm inwards to 2.0
    if r < 356000 - own * 1870 {
        return;
    }
    let side = (i * 53 % SNOW_N) - SNOW_N / 2;
    let (x, z) = (p[0], p[2]);
    p[0] += (z >> 13) * side - (x >> 8);
    p[2] -= (x >> 13) * side + (z >> 8);
}
/// Snow that lies on a slope creeps to its low side and stops there one flake before the other, so that it lies as a heap.
/// False if this one has come to rest.
fn globe_slide(p: &mut [i32; 3], i: i32, down: &[f32; 3]) -> bool {
    let (x, z) = (p[0] as f32 / CM as f32, p[2] as f32 / CM as f32);
    let steep = libm::sqrtf(down[0] * down[0] + down[2] * down[2]);
    let (a, b) = (down[0] / steep, down[2] / steep);
    // along the slope and across it
    let (along, across) = (x * a + z * b, x * b - z * a);
    let rim = libm::sqrtf((3.15 - across * across).max(0.0));
    let end = rim - 0.018 * (i * 37 % 64) as f32;
    if along > end - 0.002 {
        return false;
    }
    let by = (steep * (1.0 + 0.14 * (i & 7) as f32) / 60.0).min(end - along);
    let (x, z) = (x + a * by, z + b * by);
    (p[0], p[2]) = ((x * CM as f32) as i32, (z * CM as f32) as i32);
    p[1] = globe_ground(square(p[0]) + square(p[2])) + 1966;
    true
}
/// What lies on the ground goes round with it by `angle`.
pub fn globe_carry(s: &mut Globe, angle: f32) {
    let k = (angle * 65536.0) as i64;
    for p in &mut s.p {
        if p[1] < globe_ground(square(p[0]) + square(p[2])) + 3900 {
            // one after the other: the circle does not grow
            p[0] += ((p[2] as i64 * k) >> 16) as i32;
            p[2] -= ((p[0] as i64 * k) >> 16) as i32;
        }
    }
}
/// A finger at (`x`, `y`) on the front of a glass that is turned by the angle with this sine and cosine. The snow before it is
/// pushed away, and the knock runs down the glass and lifts some of what lies below.
pub fn globe_tap(s: &mut Globe, x: f32, y: f32, (sin, cos): (f32, f32)) {
    let (sin, cos) = ((sin * 256.0) as i32, (cos * 256.0) as i32);
    let cx: i32 = (clamp(x, -4.0, 4.0) * (CM as f32)) as i32;
    let cy: i32 = (clamp(y, -4.0, 4.0) * (CM as f32)) as i32;
    for i in 0..SNOW_N {
        let dx: i32 = (s.p[i as usize][0] >> 8) * cos + (s.p[i as usize][2] >> 8) * sin - cx;
        let dy: i32 = s.p[i as usize][1] - cy;
        let lying = s.p[i as usize][1] < globe_ground(square(s.p[i as usize][0]) + square(s.p[i as usize][2])) + 3900;
        let up: i32 = if square(dx) + square(dy) <= (9 * CM) / 10 {
            3400
        } else if lying && dy < 0 && square(dx) <= CM / 2 && i % 3 != 0 {
            2700 + (i * 29 % 16) * 130 + dy / 256
        } else {
            continue;
        };
        let p = s.p[i as usize];
        if !lying && square(p[0]) + square(p[1]) + square(p[2]) > 439000 {
            // from the glass that is knocked at
            (0..3).for_each(|k| s.eddy[i as usize][k] -= (p[k] >> 8) * up / 670);
            continue;
        }
        s.eddy[i as usize][0] += (dx >> 13) * cos;
        s.eddy[i as usize][2] += (dx >> 13) * sin;
        s.eddy[i as usize][1] += up;
        s.p[i as usize][1] += 5000;
    }
}
pub fn comb_file(n: &[Pluck], count: i32, tone: &mut [i8; 18], tooth: &mut [u8]) {
    let mut v: [Comb; 18] = [Comb::default(); 18];
    let count = count.min(n.len().min(tooth.len()) as i32);
    let mut kinds: i32 = 0;
    let mut at: i32 = 0;
    // how often each tone is plucked
    let mut often = [0i32; 60];
    for n in &n[..count.max(0) as usize] {
        if let Some(k) = often.get_mut((n.tone as i32 + 24) as usize) {
            *k += 1;
        }
    }
    for t in -24..36 {
        if kinds >= TEETH {
            break;
        }
        let uses = often[(t + 24) as usize];
        if !(uses != 0) {
            continue;
        }
        v[kinds as usize].tone = t as i8;
        v[kinds as usize].uses = uses as u8;
        v[kinds as usize].cut = 1;
        v[({
            let prev = kinds;
            kinds += 1;
            prev
        }) as usize]
            .turn = 0;
    }
    {
        let mut left: i32 = if kinds != 0 { TEETH - kinds } else { 0 };
        while left > 0 {
            {
                let mut best: i32 = 0;
                for i in 1..kinds {
                    if ((v[i as usize].uses as i32) * (v[best as usize].cut as i32))
                        > ((v[best as usize].uses as i32) * (v[i as usize].cut as i32))
                    {
                        best = i;
                    }
                }
                v[best as usize].cut = v[best as usize].cut.wrapping_add(1);
            }
            left -= 1;
        }
    }
    for i in 0..kinds {
        v[i as usize].first = at as u8;
        for _k in 0..(v[i as usize].cut as i32) {
            tone[({
                let prev = at;
                at += 1;
                prev
            }) as usize] = v[i as usize].tone;
        }
    }
    for i in 0..count {
        for k in 0..kinds {
            if (v[k as usize].tone as i32) == (n[i as usize].tone as i32) {
                tooth[i as usize] = ((v[k as usize].first as i32) + (v[k as usize].turn as i32)) as u8;
                v[k as usize].turn = (((v[k as usize].turn as i32) + 1) % (v[k as usize].cut as i32)) as u8;
            }
        }
    }
}
