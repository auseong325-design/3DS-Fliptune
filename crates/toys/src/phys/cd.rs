// SPDX-License-Identifier: MIT
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Cover {
    pub a: f32,
    pub w: f32,
    pub held: bool,
    pub hand: f32,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct CoverHit {
    pub shut: f32,
    pub stop: f32,
    pub loose: bool,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Top {
    pub a: f32,
    pub w: f32,
    pub nut: f32,
    pub nut_at: f32,
    pub lean_at: f32,
    pub x: f32,
    pub y: f32,
}
pub fn cover_step(s: &mut Cover, dt: f32) -> CoverHit {
    cover_in(s, dt, [0., 0., -1.])
}
/// The hinge runs along y. Only the component across the lid pulls it round.
pub(crate) fn cover_in(s: &mut Cover, dt: f32, down: [f32; 3]) -> CoverHit {
    let mut hit: CoverHit = CoverHit { shut: 0.0, stop: 0.0, loose: false };
    if s.held {
        let to: f32 = if s.hand < 0.0 {
            0.0
        } else {
            if s.hand > 122.0 {
                122.0
            } else {
                s.hand
            }
        };
        if (s.a <= 0.0) && (to < 6.0) {
            s.w = 0.0;
            return hit;
        }
        if s.a <= 0.0 {
            hit.loose = true;
        }
        let mut w: f32 = ((to - s.a) / dt) * 0.3;
        w = if w > 900.0 {
            900.0
        } else {
            if w < -900.0 {
                -900.0
            } else {
                w
            }
        };
        let was: f32 = s.a;
        s.a += w * dt;
        if (s.a < 2.5) && (w < 0.0) {
            hit.shut = if -w > 60.0 { -w } else { 60.0 };
            s.a = 0.0;
            w = 0.0;
        }
        if ((s.a > (122.0 - 0.4)) && (was <= (122.0 - 0.4))) && (w > 20.0) {
            hit.stop = w;
        }
        s.w = w;
        return hit;
    }
    if s.a <= 0.0 || s.w == 0.0 && s.a >= 122.0 && down[2] == -1.0 {
        s.w = 0.0;
        return hit;
    }
    let a = s.a * 0.01745329;
    let pull = 3000. * (down[2] * libm::cosf(a) - down[0] * libm::sinf(a));
    if s.a >= 122. && s.w == 0. && pull >= 0. {
        return hit;
    }
    let rub: f32 = 1500.0;
    let air: f32 = if s.a < 14.0 { 9.0 } else { 1.6 };
    let mut w: f32 = s.w + (pull * dt);
    let less: f32 = (rub + (libm::fabsf(s.w) * air)) * dt;
    if (s.w == 0.0) && (libm::fabsf(pull) <= rub) {
        return hit;
    }
    w = if w > less {
        w - less
    } else {
        if w < -less {
            w + less
        } else {
            0.0
        }
    };
    s.w = w;
    s.a += w * dt;
    if s.a <= 0.0 {
        hit.shut = -w;
        s.a = 0.0;
        s.w = 0.0;
    } else if s.a >= 122.0 {
        hit.stop = w;
        s.a = 122.0;
        s.w = if w > 60.0 { -w * 0.16 } else { 0.0 };
    }
    hit
}
pub fn top_push(s: &mut Top, mut w: f32) {
    w = if w > 90.0 {
        90.0
    } else {
        if w < -90.0 {
            -90.0
        } else {
            w
        }
    };
    let d: f32 = libm::fabsf(w - s.w) * 0.0032;
    s.nut = if (s.nut + d) > 0.2 { 0.2 } else { s.nut + d };
    s.w = w;
}
pub fn top_step(s: &mut Top, held: bool, by: f32, dt: f32) {
    if held {
        s.a += by;
        s.w += ((by / dt) - s.w) * 0.12;
        s.nut *= 0.985;
    } else if s.w != 0.0 {
        let less: f32 = (1.1 + (libm::fabsf(s.w) * 0.11)) * dt;
        s.w = if s.w > less {
            s.w - less
        } else {
            if s.w < -less {
                s.w + less
            } else {
                0.0
            }
        };
        s.a += s.w * dt;
    }
    if s.w > 90.0 {
        s.w = 90.0;
    }
    if s.w < -90.0 {
        s.w = -90.0;
    }
    if libm::fabsf(s.a) > 6.2831853 {
        s.a = libm::fmodf(s.a, 6.2831853);
    }
    let w: f32 = libm::fabsf(s.w);
    let way: f32 = (if s.w < 0.0 { -1 } else { 1 }) as f32;
    let mut quick: f32 = 2.0 * w;
    quick = if quick > 42.0 { 42.0 } else { quick };
    s.nut_at += (way * quick) * dt;
    s.nut -= (s.nut * 1.5) * dt;
    s.lean_at += (way * (if w > 0.4 { 13.0 / (w + 4.0) } else { 0.0 })) * dt;
    if libm::fabsf(s.nut_at) > 6.2831853 {
        s.nut_at = libm::fmodf(s.nut_at, 6.2831853);
    }
    if libm::fabsf(s.lean_at) > 6.2831853 {
        s.lean_at = libm::fmodf(s.lean_at, 6.2831853);
    }
    let lean: f32 = if held {
        0.0
    } else {
        if w > 0.02 {
            0.035 + ((0.55 / (w + 3.0)) * (if w < 1.5 { w / 1.5 } else { 1.0 }))
        } else {
            0.035
        }
    };
    let tx: f32 = (lean * libm::cosf(s.lean_at)) + (s.nut * libm::cosf(s.nut_at));
    let ty: f32 = (lean * libm::sinf(s.lean_at)) + (s.nut * libm::sinf(s.nut_at));
    let k: f32 = if (18.0 * dt) > 1.0 { 1.0 } else { 18.0 * dt };
    s.x += (tx - s.x) * k;
    s.y += (ty - s.y) * k;
}
pub fn disc_radius(s: f32) -> f32 {
    libm::sqrtf(
        625.0
            + (0.63662
                * (if s < 0.0 {
                    0.0
                } else {
                    if s > 3265.0 {
                        3265.0
                    } else {
                        s
                    }
                })),
    ) * 0.1
}
pub fn disc_rpm(radius: f32) -> f32 {
    (1250.0 / ((6.2831853 * radius) * 10.0)) * 60.0
}
