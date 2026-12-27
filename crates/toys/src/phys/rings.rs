// SPDX-License-Identifier: MIT
pub const RINGS_N: i32 = 8;
pub const PEGS_N: i32 = 3;
pub const NODES: i32 = 13;
pub const BUBBLES_N: i32 = 14;
pub const TANK_HITS: i32 = 6;
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Ring {
    pub p: [i32; 3],
    pub v: [i32; 3],
    pub n: [i32; 3],
    pub w: [i32; 3],
    pub peg: i8,
    pub rest: u8,
    pub side: u8,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Bubble {
    pub p: [i32; 3],
    pub v: [i32; 2],
    pub size: i16,
    pub phase: i16,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Pump {
    pub x: i32,
    pub v: i32,
    pub jet: i32,
}
pub const HIT_WALL: i32 = 0;
pub const HIT_FLOOR: i32 = 1;
pub const HIT_PEG: i32 = 2;
pub const HIT_RING: i32 = 3;
pub const HIT_ON: i32 = 4;
pub const HIT_OFF: i32 = 5;
pub const HIT_POP: i32 = 6;
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct TankHit {
    pub what: u8,
    pub which: u8,
    pub pan: i8,
    pub hard: i32,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Tank {
    pub curl: [[i32; 13]; 13],
    pub next: [[i32; 13]; 13],
    pub flow: [[i32; 13]; 13],
    pub u: [[i32; 13]; 13],
    pub v: [[i32; 13]; 13],
    pub ring: [Ring; 8],
    pub bubble: [Bubble; 14],
    pub pump: [Pump; 2],
    pub jet: [i32; 2],
    pub spun: i32,
    pub dry: [bool; 2],
    pub core: [[i32; 32]; 2],
    pub down: [i32; 3],
    pub stir: i32,
    pub lay: [i32; 3],
    pub calm: [i32; 2],
    pub slosh: [i32; 2],
    pub seed: u32,
    pub turn: u8,
    pub round: u8,
    pub pair: u8,
    pub curled: bool,
    pub quiet: u8,
    pub awake: u32,
    pub hit: [TankHit; 6],
    pub hits: i32,
}
pub const HZ: i32 = 80;
pub const ASLEEP: i32 = 60;
pub const PEG_AT: [[i32; 3]; 3] = [[-79953, 114688, -1310], [1310, 167116, -1310], [81264, 114688, -1310]];
fn mul(a: i32, b: i32) -> i32 {
    (((a as i64) * (b as i64)) >> 16) as i32
}
fn clamp(v: i32, a: i32, b: i32) -> i32 {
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
fn size_of(v: i32) -> i32 {
    if v < 0 {
        -v
    } else {
        v
    }
}
fn rnd(t: &mut Tank) -> i32 {
    t.seed = t.seed.wrapping_mul(1664525).wrapping_add(1013904223);
    ((t.seed >> 15) as i32) - 65536
}
fn length(mut x: i32, mut y: i32, mut z: i32) -> i32 {
    x = size_of(x);
    y = size_of(y);
    z = size_of(z);
    let mut s: i32 = 0;
    if x < y {
        s = x;
        x = y;
        y = s;
    }
    if y < z {
        s = y;
        y = z;
        z = s;
    }
    if x < y {
        s = x;
        x = y;
        y = s;
    }
    let a: i32 = (x + (y >> 2)) + (z >> 2);
    let b: i32 = ((x - (x >> 3)) + (y >> 1)) + (z >> 2);
    if a > b {
        a
    } else {
        b
    }
}
fn across(n: &[i32; 3], k: i32) -> i32 {
    let mut a: i32 = size_of(n[(if k == 0 { 1 } else { 0 }) as usize]);
    let mut b: i32 = size_of(n[(if k == 2 { 1 } else { 2 }) as usize]);
    if a < b {
        core::mem::swap(&mut a, &mut b);
    }
    let s: i32 = (a - (a >> 3)) + (b >> 1);
    if s > a {
        s
    } else {
        a
    }
}
fn root(d2: i32) -> i32 {
    let mut v: u32 = (d2 as u32) << 14;
    let mut r: u32 = 0;
    {
        let mut b: u32 = 1 << 30;
        while b != 0 {
            if v >= r.wrapping_add(b) {
                v -= r.wrapping_add(b);
                r = (r >> 1).wrapping_add(b);
            } else {
                r >>= 1;
            }
            b >>= 2;
        }
    }
    (r << 1) as i32
}
fn hit(t: &mut Tank, what: i32, which: i32, x: i32, hard: i32) {
    if t.hits < TANK_HITS {
        t.hit[({
            let prev = t.hits;
            t.hits += 1;
            prev
        }) as usize] =
            TankHit { what: (what as u8), which: (which as u8), pan: (clamp(x / 1966, -100, 100) as i8), hard };
    }
}
pub fn tank_reset(t: &mut Tank, seed: u32) {
    *t = Tank::default();
    t.seed = seed | 1;
    for i in 0..RINGS_N {
        let x: [i32; 8] = [-157286, -137625, -39321, -150732, 40632, 144179, 157286, 137625];
        t.ring[i as usize].p[0] = x[i as usize];
        t.ring[i as usize].p[1] = 13107 + (i * 13107);
        t.ring[i as usize].p[2] = ((i % 3) - 1) * 7864;
        t.ring[i as usize].n[1] = 65536;
        t.ring[i as usize].peg = -1;
    }
    t.awake = ((1 << (RINGS_N as u32)) as u32).wrapping_sub(1);
    t.calm[1] = -63569920;
    t.down[1] = -1553203;
}
pub fn tank_hang(t: &mut Tank, i: i32, peg: i32) {
    let below: i32 = tank_hanging(t, peg);
    t.ring[i as usize] = Ring::default();
    t.ring[i as usize].n[1] = 65536;
    t.ring[i as usize].p[0] = PEG_AT[peg as usize][0] + 3276;
    t.ring[i as usize].p[1] = 17039 + (below * 12451);
    t.ring[i as usize].p[2] = PEG_AT[peg as usize][2];
    t.ring[i as usize].peg = peg as i8;
    t.ring[i as usize].side = (1 << peg) as u8;
}
/// It lies still from now on, until the water, the way down or another ring moves it.
pub fn tank_lay(t: &mut Tank, i: usize) {
    t.ring[i].v = [0; 3];
    t.ring[i].w = [0; 3];
    t.ring[i].rest = ASLEEP as u8;
    t.awake &= !(1 << i);
}
/// Somebody knocks on the pane there: what lies near it hops away
pub fn tank_knock(t: &mut Tank, x: i32, y: i32) {
    for i in 0..RINGS_N as usize {
        let r = &mut t.ring[i];
        let (dx, dy) = (r.p[0] - x, r.p[1] - y);
        let near = 98304 - length(dx, dy, 0);
        if near > 0 {
            r.v[0] += dx.signum() * near * 2;
            r.v[1] += near * 5;
            r.w[2] -= dx.signum() * near * 2;
            r.rest = 0;
            t.awake |= 1 << i;
        }
    }
}
pub fn tank_hanging(t: &Tank, peg: i32) -> i32 {
    let mut n: i32 = 0;
    for i in 0..RINGS_N {
        n += (((t.ring[i as usize].peg as i32) >= 0) && ((peg < 0) || ((t.ring[i as usize].peg as i32) == peg))) as i32;
    }
    n
}
pub fn tank_swirl(t: &Tank) -> i32 {
    let mut s: i64 = 0;
    for j in 1..(NODES - 1) {
        for i in 1..(NODES - 1) {
            s += (size_of(t.u[j as usize][i as usize]) + size_of(t.v[j as usize][i as usize])) as i64;
        }
    }
    (s / (((NODES - 2) * (NODES - 2)) as i64)) as i32
}
fn bend(p: i32, w: &mut [i32; 4]) {
    let p2: i32 = mul(p, p);
    let p3: i32 = mul(p2, p);
    w[0] = (p2 - ((p + p3) >> 1)) >> 4;
    w[1] = (65536 + (((3 * p3) - (5 * p2)) >> 1)) >> 4;
    w[2] = (((p - (3 * p3)) >> 1) + (2 * p2)) >> 4;
    w[3] = ((4096 - w[0]) - w[1]) - w[2];
}
fn water_carry(t: &mut Tank, from: i32, to: i32) {
    let m: i32 = NODES - 1;
    for j in from..to {
        for i in 1..m {
            let x: i32 = clamp((i << 16) - (t.u[j as usize][i as usize] / 10), 0, (m << 16) - 1);
            let y: i32 = clamp((j << 16) - (t.v[j as usize][i as usize] / 10), 0, (m << 16) - 1);
            let a: i32 = x >> 16;
            let b: i32 = y >> 16;
            let a0: i32 = if a != 0 { a - 1 } else { 0 };
            let a3: i32 = if (a + 2) > m { m } else { a + 2 };
            if (((size_of(t.curl[b as usize][a as usize]) + size_of(t.curl[b as usize][(a + 1) as usize]))
                + size_of(t.curl[(b + 1) as usize][a as usize]))
                + size_of(t.curl[(b + 1) as usize][(a + 1) as usize]))
                < 1310
            {
                t.next[j as usize][i as usize] = 0;
                continue;
            }
            let mut wx: [i32; 4] = [0; 4];
            let mut wy: [i32; 4] = [0; 4];
            bend(x & 65535, &mut wx);
            bend(y & 65535, &mut wy);
            let mut o: i32 = 0;
            for k in 0..4 {
                let row: i32 = (b + k) - 1;
                let r: i32 = ((((t.curl[(if row < 0 {
                    0
                } else {
                    if row > m {
                        m
                    } else {
                        row
                    }
                }) as usize][a0 as usize]
                    >> 8)
                    * wx[0])
                    + ((t.curl[(if row < 0 {
                        0
                    } else {
                        if row > m {
                            m
                        } else {
                            row
                        }
                    }) as usize][a as usize]
                        >> 8)
                        * wx[1]))
                    + ((t.curl[(if row < 0 {
                        0
                    } else {
                        if row > m {
                            m
                        } else {
                            row
                        }
                    }) as usize][(a + 1) as usize]
                        >> 8)
                        * wx[2]))
                    + ((t.curl[(if row < 0 {
                        0
                    } else {
                        if row > m {
                            m
                        } else {
                            row
                        }
                    }) as usize][a3 as usize]
                        >> 8)
                        * wx[3]);
                o += (r >> 12) * wy[k as usize];
            }
            o = (o >> 4) + 256;
            o -= ((o >> 6) + (o >> 7)) + mul(o, (size_of(o) * 3) >> 13);
            if size_of(o) < 1966 {
                o = 0;
            }
            t.next[j as usize][i as usize] = o;
        }
    }
}
fn water_sleeps(t: &mut Tank, spin: i32) -> bool {
    if ((!(t.quiet != 0) || ((size_of(t.jet[0]) + size_of(t.jet[1])) > 1310)) || (size_of(t.spun - spin) > 655))
        || (t.stir > 98304)
    {
        return false;
    }
    t.jet[1] = 0;
    t.jet[0] = t.jet[1];
    t.spun = spin;
    if (t.quiet as i32) < 255 {
        t.quiet = t.quiet.wrapping_add(1);
    }
    true
}
fn water_push(t: &mut Tank, spin: i32) {
    for k in 0..2 {
        let i: i32 = if k != 0 { 10 } else { 2 };
        let f: i32 = clamp(t.jet[k as usize], -1966080, 17039360);
        t.jet[k as usize] = 0;
        if !(f != 0) {
            continue;
        }
        for j in 1..=5 {
            let s: i32 = f - ((f * (j - 1)) >> 3);
            t.next[j as usize][(i - 1) as usize] += s;
            t.next[j as usize][(i + 1) as usize] -= s;
        }
    }
    let left: i32 = clamp((t.spun - spin) * 2, -393216, 393216);
    let rough: i32 = if t.stir > 98304 { t.stir - 98304 } else { 0 };
    t.spun = spin;
    t.curled = false;
    for j in 1..(NODES - 1) {
        for i in 1..(NODES - 1) {
            let mut s: i32 = t.next[j as usize][i as usize] + left;
            if rough != 0 {
                s += mul(rnd(t), rough * 2);
            }
            t.curl[j as usize][i as usize] = clamp(s, -19660800, 19660800);
            if size_of(s) > 32768 {
                t.curled = true;
            }
        }
    }
    t.quiet = 0;
}
fn water_settle(t: &mut Tank) {
    for j in 1..(NODES - 1) {
        for i in 1..(NODES - 1) {
            let e: i32 = (((((t.flow[j as usize][(i - 1) as usize] + t.flow[j as usize][(i + 1) as usize])
                + t.flow[(j - 1) as usize][i as usize])
                + t.flow[(j + 1) as usize][i as usize])
                + (t.curl[j as usize][i as usize] >> 2))
                >> 2)
                - t.flow[j as usize][i as usize];
            t.flow[j as usize][i as usize] += e + (e >> 1);
        }
    }
}
fn water_speed(t: &mut Tank) {
    let m: i32 = NODES - 1;
    if !t.curled {
        let mut most: i32 = 0;
        for j in 1..m {
            for i in 1..m {
                if size_of(t.flow[j as usize][i as usize]) > most {
                    most = size_of(t.flow[j as usize][i as usize]);
                }
            }
        }
        if most < 6553 {
            t.curl = [[0; 13]; 13];
            t.next = [[0; 13]; 13];
            t.flow = [[0; 13]; 13];
            t.quiet = 1;
        }
    }
    for j in 1..m {
        for i in 1..m {
            t.u[j as usize][i as usize] =
                clamp(t.flow[(j + 1) as usize][i as usize] - t.flow[(j - 1) as usize][i as usize], -5898240, 5898240);
            t.v[j as usize][i as usize] =
                clamp(t.flow[j as usize][(i - 1) as usize] - t.flow[j as usize][(i + 1) as usize], -5898240, 5898240);
        }
    }
    for i in 1..m {
        t.u[0][i as usize] = t.u[1][i as usize] / 2;
        t.u[m as usize][i as usize] = t.u[(m - 1) as usize][i as usize] / 2;
        t.v[i as usize][0] = t.v[i as usize][1] / 2;
        t.v[i as usize][m as usize] = t.v[i as usize][(m - 1) as usize] / 2;
    }
}
fn water_at(t: &Tank, mut x: i32, mut y: i32, u: &mut i32, v: &mut i32, turn: &mut i32) {
    x = clamp((x + 196608) * 2, 0, ((NODES - 1) << 16) - 1);
    y = clamp(y * 2, 0, ((NODES - 1) << 16) - 1);
    let a: i32 = x >> 16;
    let b: i32 = y >> 16;
    let p: i32 = x & 65535;
    let q: i32 = y & 65535;
    let mut s0: i32 =
        t.u[b as usize][a as usize] + mul(t.u[b as usize][(a + 1) as usize] - t.u[b as usize][a as usize], p);
    let mut s1: i32 = t.u[(b + 1) as usize][a as usize]
        + mul(t.u[(b + 1) as usize][(a + 1) as usize] - t.u[(b + 1) as usize][a as usize], p);
    (*u) = s0 + mul(s1 - s0, q);
    s0 = t.v[b as usize][a as usize] + mul(t.v[b as usize][(a + 1) as usize] - t.v[b as usize][a as usize], p);
    s1 = t.v[(b + 1) as usize][a as usize]
        + mul(t.v[(b + 1) as usize][(a + 1) as usize] - t.v[(b + 1) as usize][a as usize], p);
    (*v) = s0 + mul(s1 - s0, q);
    (*turn) = t.curl[b as usize][a as usize] / 2;
}
fn core_at(t: &Tank, x: i32, y: i32) -> i32 {
    let k: i32 = (x > 0) as i32;
    let dx: i32 = size_of((size_of(x) - 131072) + (y / 7));
    let wide: i32 = 23592 + (y / 6);
    if dx >= wide {
        return 0;
    }
    let late: i32 = clamp(y / 16384, 0, 24);
    let s: i32 = t.core[k as usize][((((t.turn as i32) / 4) - late) & 31) as usize];
    if size_of(s) < 256 {
        return 0;
    }
    let q: i32 = (dx << 12) / (wide >> 4);
    let slow: i32 = (((1 << 31) / ((65536 + ((y * 3) / 8)) as u32)) << 1) as i32;
    mul(mul(s, slow), 65536 - mul(q, q))
}
fn lean(r: &mut Ring, k: i32, by: i32) {
    let a: i32 = (k + 1) % 3;
    let b: i32 = (k + 2) % 3;
    let mut m: i32 = r.n[k as usize];
    if size_of(m) < 7864 {
        m = if m < 0 { -7864 } else { 7864 };
    }
    let f: i32 = mul(by * 4, m);
    r.w[a as usize] += mul(f, r.n[b as usize]);
    r.w[b as usize] -= mul(f, r.n[a as usize]);
}
fn ring_walls(t: &mut Tank, r: &mut Ring, i: i32) {
    let lo: [i32; 3] = [-196608, 0, -47185];
    let hi: [i32; 3] = [196608, 393216, 47185];
    for k in 0..3 {
        let e: i32 = mul(across(&r.n, k), 30146) + 5898;
        let a: i32 = (lo[k as usize] + e) + (if (k == 1) && ((r.peg as i32) >= 0) { 10485 } else { 0 });
        let b: i32 = hi[k as usize] - e;
        let mut s: i32 = 0;
        if r.p[k as usize] < a {
            r.p[k as usize] = a;
            s = -r.v[k as usize];
        } else if r.p[k as usize] > b {
            r.p[k as usize] = b;
            s = r.v[k as usize];
        } else {
            continue;
        }
        if s <= 0 {
            continue;
        }
        if s > 144179 {
            hit(t, if (k == 1) && (r.p[1] < 65536) { HIT_FLOOR } else { HIT_WALL }, i, r.p[0], s);
        }
        r.v[k as usize] = if r.p[k as usize] == a { s >> 2 } else { -(s >> 2) };
        lean(r, k, s + (s >> 2));
        let rub: i32 = s >> 2;
        for q in 0..3 {
            if q != k {
                r.v[q as usize] -= clamp(r.v[q as usize], -rub, rub);
            }
            r.w[q as usize] -= clamp(r.w[q as usize], -rub >> 3, rub >> 3) + (r.w[q as usize] >> 6);
        }
    }
}
fn ring_pegs(t: &mut Tank, r: &mut Ring, i: i32) {
    for j in 0..PEGS_N {
        let dx: i32 = PEG_AT[j as usize][0] - r.p[0];
        let dz: i32 = PEG_AT[j as usize][2] - r.p[2];
        let dy: i32 = PEG_AT[j as usize][1] - r.p[1];
        let bit: u8 = (1 << j) as u8;
        if ((r.peg as i32) != j) && ((size_of(dx) > 52428) || (dy < -52428)) {
            r.side |= ((bit as i32) << 4) as u8;
            continue;
        }
        let s: i32 = (mul(dx, r.n[0]) + mul(dy, r.n[1])) + mul(dz, r.n[2]);
        let d2: i32 = (mul(dx, dx) + mul(dy, dy)) + mul(dz, dz);
        let in2: i32 = d2 - mul(s, s);
        let over: bool = s > 0;
        if ((r.side as i32) & ((bit as i32) << 4)) != 0 {
            r.side =
                (((r.side as i32) & !(((bit as i32) << 4) | (bit as i32))) | (if over { bit as i32 } else { 0 })) as u8;
        }
        let was: bool = ((r.side as i32) & (bit as i32)) != 0;
        let hole: i32 = 24248;
        if over != was {
            r.side ^= bit;
            if (r.peg as i32) == j {
                r.peg = -1;
                hit(t, HIT_OFF, i, r.p[0], length(r.v[0], r.v[1], r.v[2]));
            } else if ((r.peg as i32) < 0) && (in2 < mul(hole, hole)) {
                r.peg = j as i8;
                hit(t, HIT_ON, i, r.p[0], length(r.v[0], r.v[1], r.v[2]));
            }
        }
        if ((r.peg as i32) == j) && (((dy < -19660) || (size_of(dx) > 39321)) || (size_of(dz) > 39321)) {
            r.peg = -1;
            hit(t, HIT_OFF, i, r.p[0], 196608);
        }
        if (r.peg as i32) == j {
            let up: i32 = if r.n[1] < 0 { -r.n[1] } else { r.n[1] };
            let sg: i32 = if r.n[1] < 0 { -1 } else { 1 };
            if (up < 47185) && (dy > 0) {
                let by: i32 = (47185 - up) >> 1;
                r.n[1] += sg * by;
                r.w[0] -= mul(r.n[2] * sg, by * 24);
                r.w[2] += mul(r.n[0] * sg, by * 24);
                for k in 0..3 {
                    r.w[k as usize] -= r.w[k as usize] >> 3;
                }
            }
            let flat: i32 = mul(dx, r.n[0]) + mul(dz, r.n[2]);
            let rise: i32 = flat + (flat >> 1);
            let e2: i32 = (mul(dx, dx) + mul(dz, dz)) + mul(rise, rise);
            let room: i32 = 17039;
            let room2: i32 = mul(room, room);
            if (e2 > room2) && (dy > -6553) {
                let mut k: i32 = mul(e2 - room2, 484733);
                k = clamp(k, 0, 39321);
                r.p[0] += mul(dx, k);
                r.p[2] += mul(dz, k);
                let out: i32 = -(mul(r.v[0], dx) + mul(r.v[2], dz));
                if out > 0 {
                    if out > 36044 {
                        hit(t, HIT_PEG, i, r.p[0], out * 4);
                    }
                    r.v[0] += mul(out * 18, dx);
                    r.v[2] += mul(out * 18, dz);
                }
                r.v[1] -= r.v[1] >> 6;
            }
            continue;
        }
        if dy < -5898 {
            continue;
        }
        let level: i32 = size_of(r.n[1]);
        if ((in2 < 20971) && (size_of(s) < 9175)) && (size_of(dy) < 32768) {
            if in2 < 3276 {
                continue;
            }
            let sg: i32 = if s > 0 { -1 } else { 1 };
            let deep: i32 = 9175 - size_of(s);
            for k in 0..3 {
                r.p[k as usize] += sg * mul(r.n[k as usize], deep >> 1);
            }
            let vn: i32 = ((mul(r.v[0], r.n[0]) + mul(r.v[1], r.n[1])) + mul(r.v[2], r.n[2])) * sg;
            if vn < 0 {
                if vn < -131072 {
                    hit(t, HIT_PEG, i, r.p[0], -vn);
                }
                let b: i32 = -(vn + (vn >> 2));
                for k in 0..3 {
                    r.v[k as usize] += sg * mul(r.n[k as usize], b);
                }
                let f: [i32; 3] = [(sg * mul(r.n[0], b * 5)), (sg * mul(r.n[1], b * 5)), (sg * mul(r.n[2], b * 5))];
                r.w[0] += mul(dy, f[2]) - mul(dz, f[1]);
                r.w[1] += mul(dz, f[0]) - mul(dx, f[2]);
                r.w[2] += mul(dx, f[1]) - mul(dy, f[0]);
            }
            let inside_body: i32 = if in2 < 15254 { 52428 } else { -52428 };
            r.v[0] += mul(dx, inside_body);
            r.v[2] += mul(dz, inside_body);
        } else if dy > 0 {
            let reach: i32 = if level > 32768 { 43253 } else { 13107 };
            let mut gap: i32 = 0;
            let mut way: [i32; 2] = [0; 2];
            if level > 32768 {
                let h2: i32 = mul(dx, dx) + mul(dz, dz);
                if (h2 >= mul(reach, reach)) || (h2 < 64) {
                    continue;
                }
                let h: i32 = root(h2);
                way[0] = -((dx * 8192) / (h >> 3));
                way[1] = -((dz * 8192) / (h >> 3));
                gap = reach - h;
            } else {
                let f: i32 = mul(dx, r.n[0]) + mul(dz, r.n[2]);
                let along: i32 = mul(dx, r.n[2]) - mul(dz, r.n[0]);
                if (size_of(f) >= reach) || (size_of(along) > 30146) {
                    continue;
                }
                way[0] = if f > 0 { -r.n[0] } else { r.n[0] };
                way[1] = if f > 0 { -r.n[2] } else { r.n[2] };
                gap = reach - size_of(f);
            }
            gap = clamp(gap, 0, 7864);
            r.p[0] += mul(way[0], gap);
            r.p[2] += mul(way[1], gap);
            let vn: i32 = mul(r.v[0], way[0]) + mul(r.v[2], way[1]);
            if vn < 0 {
                if vn < -144179 {
                    hit(t, HIT_PEG, i, r.p[0], -vn);
                }
                let b: i32 = -(vn + (vn >> 2));
                r.v[0] += mul(way[0], b);
                r.v[2] += mul(way[1], b);
                r.w[2] += mul(rnd(t), b);
            }
        }
    }
}
fn ring_move(t: &mut Tank, i: i32) {
    let mut own: Ring = t.ring[i as usize];
    let p0: [i32; 3] = [own.p[0], own.p[1], own.p[2]];
    let mut u: i32 = 0;
    let mut v: i32 = 0;
    let mut turn: i32 = 0;
    let mut rel: [i32; 3] = [0; 3];
    if (t.quiet as i32) > 12 {
        turn = 0;
        v = turn;
        u = v;
    } else {
        water_at(t, own.p[0], own.p[1], &mut u, &mut v, &mut turn);
        v = clamp(v + core_at(t, own.p[0], own.p[1]), -5898240, 5898240);
    }
    if (own.rest as i32) >= ASLEEP {
        if ((((size_of(u) + size_of(v)) + size_of(t.slosh[0])) + size_of(t.slosh[1])) < 58982)
            && (((size_of(t.down[0] - t.lay[0]) + size_of(t.down[1] - t.lay[1])) + size_of(t.down[2] - t.lay[2]))
                < 163840)
        {
            return;
        }
        own.rest = 0;
    }
    if (own.peg as i32) >= 0 {
        u /= 4;
        v = clamp(v / 4, -262144, 131072);
    }
    if own.p[1] < 22937 {
        let k: i32 = (29491 + own.p[1]) + (own.p[1] >> 1);
        u = mul(u, k);
    }
    rel[0] = (own.v[0] - u) - t.slosh[0];
    rel[1] = (own.v[1] - v) - t.slosh[1];
    rel[2] = own.v[2];
    let fast: i32 = length(rel[0], rel[1], rel[2]);
    let d: i32 = (mul(rel[0], own.n[0]) + mul(rel[1], own.n[1])) + mul(rel[2], own.n[2]);
    let a: i32 = clamp(mul(fast, 737) + 327, 0, 124518);
    let b: i32 = clamp(mul(fast, 1761) + 327, 0, 124518);
    let ka: i32 = (a << 14) / ((65536 + a) >> 2);
    let kb: i32 = (b << 14) / ((65536 + b) >> 2);
    for k in 0..3 {
        let across_: i32 = mul(own.n[k as usize], d);
        own.v[k as usize] -= mul(rel[k as usize] - across_, ka) + mul(across_, kb);
        own.v[k as usize] += t.down[k as usize] / HZ;
        own.v[k as usize] = clamp(own.v[k as usize], -3276800, 3276800);
    }
    let m: i32 = mul(d, 1884);
    own.w[0] += mul(mul(own.n[1], rel[2]) - mul(own.n[2], rel[1]), m);
    own.w[1] += mul(mul(own.n[2], rel[0]) - mul(own.n[0], rel[2]), m);
    own.w[2] += mul(mul(own.n[0], rel[1]) - mul(own.n[1], rel[0]), m);
    let spin: i32 = length(own.w[0], own.w[1], own.w[2]);
    let wake: i32 = if fast > 196608 { 1228 } else { mul(fast, 409) };
    let slow: i32 = clamp((mul(spin, 778) + 204) - wake, -1310, 32768);
    own.w[2] += (turn - own.w[2]) >> 6;
    for k in 0..3 {
        own.w[k as usize] -= mul(own.w[k as usize], slow);
        own.w[k as usize] = clamp(own.w[k as usize], -1441792, 1441792);
    }
    let x: i32 = own.n[0];
    let y: i32 = own.n[1];
    let z: i32 = own.n[2];
    let wx: i32 = own.w[0] / HZ;
    let wy: i32 = own.w[1] / HZ;
    let wz: i32 = own.w[2] / HZ;
    own.n[0] = (x + mul(wy, z)) - mul(wz, y);
    own.n[1] = (y + mul(wz, x)) - mul(wx, z);
    own.n[2] = (z + mul(wx, y)) - mul(wy, x);
    for k in 0..3 {
        own.p[k as usize] += own.v[k as usize] / HZ;
    }
    ring_pegs(t, &mut own, i);
    ring_walls(t, &mut own, i);
    let mut n2: i32 = (mul(own.n[0], own.n[0]) + mul(own.n[1], own.n[1])) + mul(own.n[2], own.n[2]);
    if !(19660..=144179).contains(&n2) {
        own.n[2] = 0;
        own.n[0] = own.n[2];
        own.n[1] = 65536;
        n2 = 65536;
    }
    n2 = 98304 - (n2 / 2);
    for k in 0..3 {
        own.n[k as usize] = mul(own.n[k as usize], n2);
    }
    let moved: i32 = (size_of(p0[0] - own.p[0]) + size_of(p0[1] - own.p[1])) + size_of(p0[2] - own.p[2]);
    let less: i32 = if (moved < 1966) && (spin < 327680) { 1 } else { 8 };
    own.rest = (if (moved < 1179) && (spin < 157286) {
        (own.rest as i32) + 1
    } else {
        if (own.rest as i32) > less {
            (own.rest as i32) - less
        } else {
            0
        }
    }) as u8;
    if (own.rest as i32) >= ASLEEP {
        for k in 0..3 {
            own.w[k as usize] = 0;
            own.v[k as usize] = own.w[k as usize];
        }
    }
    t.ring[i as usize] = own;
    if (own.rest as i32) < ASLEEP {
        t.awake |= 1 << (i as u32);
    } else {
        t.awake &= !(1 << (i as u32));
    }
}
fn ring_pair(t: &mut Tank, i: i32, j: i32) {
    let mut d: [i32; 3] = [0; 3];
    let mut way: [i32; 3] = [0; 3];
    for k in 0..3 {
        d[k as usize] = t.ring[j as usize].p[k as usize] - t.ring[i as usize].p[k as usize];
        if size_of(d[k as usize]) > 60293 {
            return;
        }
    }
    let mut gap: i32 = 0;
    if ((t.ring[i as usize].peg as i32) >= 0) && ((t.ring[i as usize].peg as i32) == (t.ring[j as usize].peg as i32)) {
        if size_of(d[1]) >= 11796 {
            return;
        }
        way[2] = 0;
        way[0] = way[2];
        way[1] = if (d[1] > 0) || ((d[1] == 0) && (i < j)) { 65536 } else { -65536 };
        gap = 11796 - size_of(d[1]);
    } else {
        let c: i32 = (mul(t.ring[i as usize].n[0], t.ring[j as usize].n[0])
            + mul(t.ring[i as usize].n[1], t.ring[j as usize].n[1]))
            + mul(t.ring[i as usize].n[2], t.ring[j as usize].n[2]);
        let d2: i32 = (mul(d[0], d[0]) + mul(d[1], d[1])) + mul(d[2], d[2]);
        if size_of(c) > 49152 {
            for k in 0..3 {
                way[k as usize] = (t.ring[i as usize].n[k as usize]
                    + (if c > 0 { t.ring[j as usize].n[k as usize] } else { -t.ring[j as usize].n[k as usize] }))
                    / 2;
            }
            let s: i32 = (mul(d[0], way[0]) + mul(d[1], way[1])) + mul(d[2], way[2]);
            if (size_of(s) >= 11796) || ((d2 - mul(s, s)) > 40632) {
                return;
            }
            if s < 0 {
                for k in 0..3 {
                    way[k as usize] = -way[k as usize];
                }
            }
            gap = 11796 - size_of(s);
        } else {
            let reach: i32 = 32768;
            if d2 >= mul(reach, reach) {
                return;
            }
            let h: i32 = root(if d2 < 64 { 64 } else { d2 });
            for k in 0..3 {
                way[k as usize] = (d[k as usize] * 8192) / (h >> 3);
            }
            if d2 < 64 {
                way[2] = 0;
                way[0] = way[2];
                way[1] = 65536;
            }
            gap = (reach - h) / 2;
        }
    }
    gap = clamp(gap, 0, 6553);
    let mut vn: i32 = 0;
    for k in 0..3 {
        vn += mul(t.ring[j as usize].v[k as usize] - t.ring[i as usize].v[k as usize], way[k as usize]);
    }
    if vn < -104857 {
        t.ring[j as usize].rest = 0;
        t.ring[i as usize].rest = t.ring[j as usize].rest;
        t.awake |= (1 << (i as u32)) | (1 << (j as u32));
    }
    if vn < -163840 {
        hit(t, HIT_RING, i, t.ring[i as usize].p[0], -vn);
    }
    let pa: bool = (t.ring[i as usize].rest as i32) < ASLEEP;
    let pb: bool = (t.ring[j as usize].rest as i32) < ASLEEP;
    for k in 0..3 {
        let s: i32 = if pa && pb { mul(way[k as usize], gap) / 2 } else { mul(way[k as usize], gap) };
        let q: i32 =
            if vn < 0 { mul(way[k as usize], if pa && pb { (vn * 5) >> 3 } else { vn + (vn >> 2) }) } else { 0 };
        let e: i32 = if k == 0 {
            190709
        } else {
            if k == 1 {
                387317
            } else {
                41287
            }
        };
        let low: i32 = if k == 1 { 5898 } else { -e };
        if pa {
            t.ring[i as usize].p[k as usize] = clamp(t.ring[i as usize].p[k as usize] - s, low, e);
            t.ring[i as usize].v[k as usize] += q;
            t.ring[i as usize].w[k as usize] -= t.ring[i as usize].w[k as usize] >> 4;
        }
        if pb {
            t.ring[j as usize].p[k as usize] = clamp(t.ring[j as usize].p[k as usize] + s, low, e);
            t.ring[j as usize].v[k as usize] -= q;
            t.ring[j as usize].w[k as usize] -= t.ring[j as usize].w[k as usize] >> 4;
        }
    }
}
pub fn tank_bubble(t: &mut Tank, x: i32, y: i32, size: i32) -> bool {
    for i in 0..BUBBLES_N {
        if t.bubble[i as usize].size != 0 {
            continue;
        }
        t.bubble[i as usize] = Bubble {
            p: [clamp(x, -190054, 190054), clamp(y, 6553, 380108), mul(rnd(t), 29491)],
            v: [0, 0],
            size: (clamp(size, 3, 20) as i16),
            phase: ((rnd(t) >> 4) as i16),
        };
        return true;
    }
    false
}
fn air_move(t: &mut Tank) {
    let mut dummy: i32 = 0;
    if t.bubble.iter().all(|b| b.size == 0) {
        return;
    }
    let up = t.down.map(|v| -v);
    let len = length(up[0], up[1], up[2]).max(65536);
    let to = up.map(|v| ((v as i64 * 65536) / len as i64) as i32);
    for i in 0..BUBBLES_N {
        if !(t.bubble[i as usize].size != 0) {
            continue;
        }
        let mut u: i32 = 0;
        let mut v: i32 = 0;
        water_at(t, t.bubble[i as usize].p[0], t.bubble[i as usize].p[1], &mut u, &mut v, &mut dummy);
        v += core_at(t, t.bubble[i as usize].p[0], t.bubble[i as usize].p[1]) / 2;
        let bubble = &mut t.bubble[i as usize];
        bubble.phase = bubble.phase.wrapping_add(900 + bubble.size * 20);
        let rise: i32 = 720896 + ((t.bubble[i as usize].size as i32) * 39321);
        let q: i32 = (t.bubble[i as usize].phase as i32) & 8191;
        let swing: i32 = (if q < 4096 { q - 2048 } else { 6144 - q }) * (18 + ((t.bubble[i as usize].size as i32) * 3));
        let wx: i32 = mul(to[0], rise);
        let wy: i32 = mul(to[1], rise);
        t.bubble[i as usize].v[0] += ((((wx + u) + t.slosh[0]) + swing) - t.bubble[i as usize].v[0]) >> 2;
        t.bubble[i as usize].v[1] += (((wy + v) + t.slosh[1]) - t.bubble[i as usize].v[1]) >> 2;
        // At a wall the bubble slides along it until it reaches the
        // surface. The surface itself decides when the bubble is gone.
        let b = &mut t.bubble[i as usize];
        b.p[0] = (b.p[0] + b.v[0] / 60).clamp(-195952, 195952);
        b.p[1] = (b.p[1] + b.v[1] / 60).clamp(655, 392560);
        b.p[2] = (b.p[2] + mul(to[2], rise) / 60).clamp(-46530, 46530);
    }
}
pub fn tank_step(t: &mut Tank, pull: &[i32; 3], spin: i32, stir: i32, hand: &[i32; 2]) {
    t.hits = 0;
    let q: i32 = ({
        let prev = t.turn;
        t.turn = t.turn.wrapping_add(1);
        prev
    } as i32)
        & 7;
    t.round = (if (t.round as i32) == 11 { 0 } else { (t.round as i32) + 1 }) as u8;
    for k in 0..3 {
        t.down[k as usize] = (t.down[k as usize] >> 1) + (clamp(pull[k as usize] / 41, -4587520, 4587520) / 2);
    }
    for k in 0..2 {
        let a: i32 = clamp(pull[k as usize], -393216000, 393216000) - t.calm[k as usize];
        t.calm[k as usize] += a / 64;
        t.slosh[k as usize] = clamp((t.slosh[k as usize] + (a / 690)) - (t.slosh[k as usize] / 32), -2949120, 2949120);
    }
    for k in 0..3 {
        t.lay[k as usize] += (t.down[k as usize] - t.lay[k as usize]) / 64;
    }
    t.stir = clamp(stir, 0, 786432);
    for k in 0..2 {
        let h: i32 = clamp(hand[k as usize], 0, 65536);
        let to: i32 = mul(h, 7864) + (if h != 0 { 15728 } else { 0 });
        let want: i32 = if h != 0 {
            clamp((to - t.pump[k as usize].x) * 26, 0, 39321 + (h * 2))
        } else {
            clamp(-t.pump[k as usize].x * 12, -111411, 0)
        };
        t.pump[k as usize].v += (want - t.pump[k as usize].v) >> (if h != 0 { 4 } else { 3 });
        t.pump[k as usize].x = clamp(t.pump[k as usize].x + (t.pump[k as usize].v / 240), 0, 23592);
        t.pump[k as usize].jet = if t.dry[k as usize] {
            0
        } else if t.pump[k as usize].v > 0 {
            mul(t.pump[k as usize].v, t.pump[k as usize].v)
        } else {
            t.pump[k as usize].v >> 4
        };
        t.jet[k as usize] += t.pump[k as usize].jet * 5;
        if !((q & 3) != 0) {
            t.core[k as usize][(((t.turn as i32) / 4) & 31) as usize] = t.pump[k as usize].jet * 15;
        }
    }
    if !(t.quiet != 0) || (((t.round as i32) == 4) && !water_sleeps(t, spin)) {
        match t.round {
            0..=3 => {
                water_carry(
                    t,
                    1 + ((t.round as i32) * 3),
                    if (t.round as i32) == 3 { NODES - 1 } else { 4 + ((t.round as i32) * 3) },
                );
            }
            4 => {
                water_push(t, spin);
            }
            11 => {
                water_speed(t);
            }
            _ => {
                water_settle(t);
            }
        }
    }
    if (q & 3) == 3 {
        air_move(t);
    }
    {
        let mut i: i32 = (t.round as i32) % 3;
        while i < RINGS_N {
            {
                ring_move(t, i);
            }
            i += 3;
        }
    }
    let pairs: [[u8; 2]; 28] = [
        [0, 1],
        [2, 3],
        [4, 5],
        [6, 7],
        [0, 2],
        [1, 3],
        [4, 6],
        [5, 7],
        [0, 3],
        [1, 2],
        [4, 7],
        [5, 6],
        [0, 4],
        [1, 5],
        [2, 6],
        [3, 7],
        [0, 5],
        [1, 4],
        [2, 7],
        [3, 6],
        [0, 6],
        [1, 7],
        [2, 4],
        [3, 5],
        [0, 7],
        [1, 6],
        [2, 5],
        [3, 4],
    ];
    for _i in 0..7 {
        if (((t.awake >> (pairs[(t.pair) as usize][0] as u32)) | (t.awake >> (pairs[(t.pair) as usize][1] as u32))) & 1)
            != 0
        {
            ring_pair(t, pairs[(t.pair) as usize][0] as i32, pairs[(t.pair) as usize][1] as i32);
        }
        t.pair = (if (t.pair as i32) == 27 { 0 } else { (t.pair as i32) + 1 }) as u8;
    }
}
