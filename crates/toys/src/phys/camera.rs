// SPDX-License-Identifier: MIT
pub const CORD: i32 = 13;
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Cord {
    pub p: [[i32; 3]; 13],
    pub q: [[i32; 3]; 13],
}
fn mul(a: i32, b: i32) -> i32 {
    (((a as i64) * (b as i64)) >> 12) as i32
}
pub fn cord_reset(c: &mut Cord, a: &[i32; 3], b: &[i32; 3]) {
    for i in 0..CORD {
        let down: i32 = if i < (CORD / 2) { i } else { (CORD - 1) - i };
        for k in 0..3 {
            c.p[i as usize][k as usize] = a[k as usize] + (((b[k as usize] - a[k as usize]) * i) / (CORD - 1));
        }
        c.p[i as usize][0] += (((i != 0) && (i < (CORD - 1))) as i32) * 600;
        c.p[i as usize][1] -= ((down * 1720) * 7) / 8;
        c.p[i as usize][2] += i * 40;
    }
    c.q = c.p;
}
fn push_out(c: &mut Cord, m: &[[i32; 4]; 3], half: &[i32; 3]) -> i32 {
    let mut hard: i32 = 0;
    for i in 1..(CORD - 1) {
        let mut d: [i32; 3] = [0; 3];
        let mut l: [i32; 3] = [0; 3];
        for k in 0..3 {
            d[k as usize] = c.p[i as usize][k as usize] - m[k as usize][3];
        }
        let mut best: i32 = -1;
        let mut deep: i32 = 1 << 30;
        for k in 0..3 {
            l[k as usize] = (mul(d[0], m[0][k as usize]) + mul(d[1], m[1][k as usize])) + mul(d[2], m[2][k as usize]);
            let inside_body: i32 = half[k as usize] - (if l[k as usize] < 0 { -l[k as usize] } else { l[k as usize] });
            if inside_body <= 0 {
                best = -1;
                break;
            }
            if inside_body < deep {
                deep = inside_body;
                best = k;
            }
        }
        if best < 0 {
            continue;
        }
        let out: i32 = if l[best as usize] < 0 { -deep } else { deep };
        let mut v: i32 = 0;
        for k in 0..3 {
            v += mul(c.p[i as usize][k as usize] - c.q[i as usize][k as usize], m[k as usize][best as usize]);
        }
        for k in 0..3 {
            let along: i32 =
                (c.p[i as usize][k as usize] - c.q[i as usize][k as usize]) - mul(v, m[k as usize][best as usize]);
            c.p[i as usize][k as usize] += mul(m[k as usize][best as usize], out);
            c.q[i as usize][k as usize] = c.p[i as usize][k as usize] - (along / 2);
        }
        if v < 0 {
            v = -v;
        }
        if v > hard {
            hard = v;
        }
    }
    hard
}
pub fn cord_step(c: &mut Cord, a: &[i32; 3], b: &[i32; 3], m: &[[i32; 4]; 3], half: &[i32; 3]) -> i32 {
    for i in 1..(CORD - 1) {
        for k in 0..3 {
            let mut v: i32 = c.p[i as usize][k as usize] - c.q[i as usize][k as usize];
            v -= v / (if !(-60..=60).contains(&v) { 14 } else { 4 });
            if v > 3200 {
                v = 3200;
            }
            if v < -3200 {
                v = -3200;
            }
            c.q[i as usize][k as usize] = c.p[i as usize][k as usize];
            c.p[i as usize][k as usize] += v
                - (if k == 1 {
                    140
                } else {
                    if k == 2 {
                        140 / 8
                    } else {
                        0
                    }
                });
        }
    }
    c.p[0] = *a;
    c.p[(CORD - 1) as usize] = *b;
    let mut hard: i32 = 0;
    for pass in 0..6 {
        for j in 0..(CORD - 1) {
            let i: i32 = if (pass & 1) != 0 { (CORD - 2) - j } else { j };
            let mut d: [i32; 3] = [0; 3];
            let mut far: i64 = 0;
            for k in 0..3 {
                d[k as usize] = c.p[(i + 1) as usize][k as usize] - c.p[i as usize][k as usize];
                far += (d[k as usize] as i64) * (d[k as usize] as i64);
            }
            let l2: i64 = 1720 * 1720;
            let sum: u32 = if far > (60 * l2) { ((61 * l2) >> 12) as u32 } else { ((far + l2) >> 12) as u32 };
            let w: i32 = (4096 / 2) - (((l2 as u32) / sum) as i32);
            let fixed_s: i32 = (i == 0) as i32;
            let fixed_t: i32 = (i == (CORD - 2)) as i32;
            for k in 0..3 {
                let e: i32 = mul(d[k as usize], w);
                if !(fixed_s != 0) {
                    c.p[i as usize][k as usize] += if fixed_t != 0 { 2 * e } else { e };
                }
                if !(fixed_t != 0) {
                    c.p[(i + 1) as usize][k as usize] -= if fixed_s != 0 { 2 * e } else { e };
                }
            }
        }
        if (pass == (6 / 2)) || (pass == (6 - 1)) {
            let v: i32 = push_out(c, m, half);
            if v > hard {
                hard = v;
            }
        }
    }
    hard
}
