// SPDX-License-Identifier: MIT
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Roll {
    pub a: f32,
    pub w: f32,
    pub held: bool,
    pub hand: f32,
    pub drive: i32,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct RollHit {
    pub up: f32,
    pub lie: f32,
    pub over: bool,
}
pub fn roll_rests(s: &Roll) -> bool {
    (!s.held && (s.w == 0.0)) && ((s.a <= 0.0) || (s.a >= 90.0))
}
pub fn roll_step(s: &mut Roll, dt: f32) -> RollHit {
    let mut hit: RollHit = RollHit { up: 0.0, lie: 0.0, over: false };
    let was: f32 = s.a;
    if s.held {
        let side: f32 = if s.a > 45.0 { 1.0 } else { -1.0 };
        let room: f32 = if s.a > 45.0 { 90.0 - s.a } else { s.a };
        let mut want: f32 = s.hand + (side * (if room < 12.0 { room * 0.5 } else { 6.0 }));
        want = if want < 0.0 {
            0.0
        } else {
            if want > 90.0 {
                90.0
            } else {
                want
            }
        };
        let mut v: f32 = (want - s.a) * 38.0;
        v = if v < -900.0 {
            -900.0
        } else {
            if v > 900.0 {
                900.0
            } else {
                v
            }
        };
        s.w += (v - s.w) * (if (dt * 70.0) > 1.0 { 1.0 } else { dt * 70.0 });
        s.drive = 0;
    } else if (s.drive != 0) && (if s.drive > 0 { s.a < (45.0 + 2.0) } else { s.a > (45.0 - 2.0) }) {
        s.w += (((s.drive as f32) * 430.0) - s.w) * (if (dt * 30.0) > 1.0 { 1.0 } else { dt * 30.0 });
    } else {
        s.drive = 0;
        s.w += ((if s.a > 45.0 { 5200.0 } else { -5200.0 }) - (s.w * 3.0)) * dt;
    }
    s.a += s.w * dt;
    if (s.a <= 0.0) || (s.a >= 90.0) {
        let into: f32 = if s.a <= 0.0 { -s.w } else { s.w };
        if into > 25.0 {
            if s.a <= 0.0 {
                hit.up = into;
            } else {
                hit.lie = into;
            }
        }
        s.a = if s.a <= 0.0 { 0.0 } else { 90.0 };
        if !((s.drive != 0) && (into < 0.0)) {
            s.w = if (into > 240.0) && !s.held { -s.w * 0.13 } else { 0.0 };
        }
    }
    hit.over = (was <= 45.0) != (s.a <= 45.0);
    hit
}
