// SPDX-License-Identifier: MIT
pub const LINKS: i32 = 12;
pub const BARS: i32 = 13;
pub const SPRING_HITS: i32 = 6;
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Bar {
    pub x: i32,
    pub y: i32,
    pub a: i32,
    pub vx: i32,
    pub vy: i32,
    pub w: i32,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Grip {
    pub on: bool,
    pub bar: i8,
    pub x: i32,
    pub y: i32,
    pub turn: i32,
    pub was: i32,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Leg {
    pub n: i32,
    pub x: i32,
    pub top: i32,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct SpringHit {
    pub link: u8,
    pub hard: i32,
}
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Spring {
    pub b: [Bar; 13],
    pub hand: [Grip; 2],
    pub foot: [Grip; 2],
    pub c: [i32; 13],
    pub s: [i32; 13],
    pub shut: [bool; 12],
    pub met: [bool; 12],
    pub down: [bool; 13],
    pub held: u32,
    pub rank: [u8; 13],
    pub lift: bool,
    pub lift_t: i32,
    pub lift_len: i32,
    pub from: [i32; 3],
    pub to: [i32; 3],
    pub arch: i32,
    pub pour: i8,
    pub way: i8,
    pub pour_t: i32,
    pub steps: i32,
    pub far: i32,
    pub landed: u32,
    pub stairs: bool,
    pub left: i32,
    pub deep: i32,
    pub high: i32,
    pub palms: bool,
    pub still: i32,
    pub loose: i32,
    pub laid: i32,
    pub knot: i32,
    pub bow: i32,
    pub same: i32,
    pub was: [[i16; 2]; 13],
    pub leg: [Leg; 2],
    pub hit: [SpringHit; 6],
    pub hits: i32,
    /// How much of the push of a pour is gone, up to `PUSH`: hands that hold still do not pour any more
    pub tired: i32,
}
pub(crate) const PUSH: i32 = 409600;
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
const WAVE: [i16; 258] = [
    0, 804, 1608, 2410, 3212, 4011, 4808, 5602, 6393, 7179, 7962, 8739, 9512, 10278, 11039, 11793, 12539, 13279, 14010,
    14732, 15446, 16151, 16846, 17530, 18204, 18868, 19519, 20159, 20787, 21403, 22005, 22594, 23170, 23731, 24279,
    24811, 25329, 25832, 26319, 26790, 27245, 27683, 28105, 28510, 28898, 29268, 29621, 29956, 30273, 30571, 30852,
    31113, 31356, 31580, 31785, 31971, 32137, 32285, 32412, 32521, 32609, 32678, 32728, 32757, 32767, 32757, 32728,
    32678, 32609, 32521, 32412, 32285, 32137, 31971, 31785, 31580, 31356, 31113, 30852, 30571, 30273, 29956, 29621,
    29268, 28898, 28510, 28105, 27683, 27245, 26790, 26319, 25832, 25329, 24811, 24279, 23731, 23170, 22594, 22005,
    21403, 20787, 20159, 19519, 18868, 18204, 17530, 16846, 16151, 15446, 14732, 14010, 13279, 12539, 11793, 11039,
    10278, 9512, 8739, 7962, 7179, 6393, 5602, 4808, 4011, 3212, 2410, 1608, 804, 0, -804, -1608, -2410, -3212, -4011,
    -4808, -5602, -6393, -7179, -7962, -8739, -9512, -10278, -11039, -11793, -12539, -13279, -14010, -14732, -15446,
    -16151, -16846, -17530, -18204, -18868, -19519, -20159, -20787, -21403, -22005, -22594, -23170, -23731, -24279,
    -24811, -25329, -25832, -26319, -26790, -27245, -27683, -28105, -28510, -28898, -29268, -29621, -29956, -30273,
    -30571, -30852, -31113, -31356, -31580, -31785, -31971, -32137, -32285, -32412, -32521, -32609, -32678, -32728,
    -32757, -32767, -32757, -32728, -32678, -32609, -32521, -32412, -32285, -32137, -31971, -31785, -31580, -31356,
    -31113, -30852, -30571, -30273, -29956, -29621, -29268, -28898, -28510, -28105, -27683, -27245, -26790, -26319,
    -25832, -25329, -24811, -24279, -23731, -23170, -22594, -22005, -21403, -20787, -20159, -19519, -18867, -18204,
    -17530, -16846, -16151, -15446, -14732, -14010, -13279, -12539, -11793, -11039, -10278, -9512, -8739, -7962, -7179,
    -6393, -5602, -4808, -4011, -3212, -2410, -1608, -804, 0, 804,
];
fn sine_at(turn: u32) -> i32 {
    let i: i32 = ((turn >> 8) & 255) as i32;
    let f: i32 = (turn & 255) as i32;
    (((WAVE[i as usize] as i32) * (256 - f)) + ((WAVE[(i + 1) as usize] as i32) * f)) >> 7
}
pub fn sine(a: i32) -> i32 {
    sine_at((((a as i64) * 10430) >> 16) as u32)
}
fn turned(s: &mut Spring, i: i32) {
    let t: u32 = (((s.b[i as usize].a as i64) * 10430) >> 16) as u32;
    s.s[i as usize] = sine_at(t);
    s.c[i as usize] = sine_at(t.wrapping_add(16384));
}
fn angle(y: i32, x: i32) -> i32 {
    let ax: i32 = size_of(x);
    let ay: i32 = size_of(y);
    if !(ax != 0) && !(ay != 0) {
        return 0;
    }
    let steep: bool = ay > ax;
    let q: i32 = ((((if steep { ax } else { ay }) as i64) * 65536) / ((if steep { ay } else { ax }) as i64)) as i32;
    let mut a: i32 = mul(q, 51471 + mul(17891, 65536 - q));
    if steep {
        a = (205887 / 2) - a;
    }
    if x < 0 {
        a = 205887 - a;
    }
    if y < 0 {
        -a
    } else {
        a
    }
}
fn near_to(mut a: i32, b: i32) -> i32 {
    while (a - b) > 205887 {
        a -= 2 * 205887;
    }
    while (b - a) > 205887 {
        a += 2 * 205887;
    }
    a
}
fn dist(mut x: i32, mut y: i32) -> i32 {
    x = size_of(x);
    y = size_of(y);
    if x < y {
        core::mem::swap(&mut x, &mut y);
    }
    let s: i32 = (x - (x >> 3)) + (y >> 1);
    if s > x {
        s
    } else {
        x
    }
}
fn stair(s: &Spring, x: i32) -> i32 {
    let d: i32 = x - s.left;
    if d >= 0 {
        d / s.deep
    } else {
        -1 - ((-1 - d) / s.deep)
    }
}
pub fn spring_ground(s: &Spring, x: i32) -> i32 {
    if s.palms {
        return -1966080;
    }
    if s.stairs {
        -stair(s, x) * s.high
    } else {
        0
    }
}
pub fn spring_reset(s: &mut Spring, x: i32) {
    s.palms = false;
    s.lift = s.palms;
    s.foot[1].on = s.lift;
    s.foot[0].on = s.foot[1].on;
    s.hand[1].on = s.foot[0].on;
    s.hand[0].on = s.hand[1].on;
    s.pour = 0;
    s.steps = 0;
    let g: i32 = spring_ground(s, x);
    s.b = [Bar::default(); 13];
    for i in 0..BARS {
        s.b[i as usize].x = x;
        s.b[i as usize].y = (g + 8519) + (i * 17039);
        s.b[i as usize].a = 205887 / 2;
        turned(s, i);
        s.down[i as usize] = i == 0;
    }
    for i in 0..LINKS {
        s.met[i as usize] = true;
        s.shut[i as usize] = s.met[i as usize];
    }
    s.leg[1].n = 0;
    s.leg[0].n = s.leg[1].n;
    s.knot = s.leg[0].n;
    s.laid = s.knot;
    s.loose = s.laid;
    s.hits = s.loose;
    s.bow = s.hits;
    s.same = s.bow;
    s.still = s.same;
}
pub fn spring_palms(s: &mut Spring, x0: i32, y0: i32, x1: i32, y1: i32) {
    spring_reset(s, x0);
    s.palms = true;
    for i in 0..BARS {
        let k: i32 = if i < 8 { 0 } else { i - 7 };
        s.b[i as usize].y = y0 + (i * 17039);
        if !(k != 0) {
            continue;
        }
        let t: i32 = (k * 65536) / 5;
        s.b[i as usize].x = x0 + mul(x1 - x0, t);
        s.b[i as usize].y = ((y0 + (7 * 17039)) + mul((y1 - y0) - (7 * 17039), t)) + mul(mul(t, 65536 - t), 589824);
        s.b[i as usize].a = (205887 / 2) - (k * (205887 / 5));
        turned(s, i);
        s.met[(i - 1) as usize] = false;
        s.shut[(i - 1) as usize] = s.met[(i - 1) as usize];
    }
    s.down[0] = false;
    for h in 0..2 {
        s.hand[h as usize] = Grip {
            on: true,
            bar: ((if h != 0 { LINKS } else { 0 }) as i8),
            x: (if h != 0 { x1 } else { x0 }),
            y: (if h != 0 { y1 } else { y0 }),
            turn: (if h != 0 { -205887 / 2 } else { 205887 / 2 }),
            was: 0,
        };
    }
}
pub fn spring_near(s: &Spring, x: i32, y: i32, reach: i32) -> i32 {
    let mut best: i32 = -1;
    let mut near: i32 = reach;
    for i in 0..BARS {
        let dx: i32 = x - s.b[i as usize].x;
        let dy: i32 = y - s.b[i as usize].y;
        let along: i32 = size_of(mul(dx, s.c[i as usize]) + mul(dy, s.s[i as usize]));
        let off: i32 = size_of(mul(dy, s.c[i as usize]) - mul(dx, s.s[i as usize])) - 114688;
        let d: i32 = dist(along, if off > 0 { off } else { 0 }) - (if (i == 0) || (i == LINKS) { 58982 } else { 0 });
        if d < near {
            near = d;
            best = i;
        }
    }
    best
}
pub fn spring_length(s: &Spring) -> i32 {
    let mut n: i32 = 17039;
    for i in 0..LINKS {
        n += dist(s.b[(i + 1) as usize].x - s.b[i as usize].x, s.b[(i + 1) as usize].y - s.b[i as usize].y);
    }
    n
}
pub fn spring_stacked(s: &Spring) -> bool {
    for i in 0..LINKS {
        if !s.met[i as usize] {
            return false;
        }
    }
    (s.down[0] != s.down[LINKS as usize]) && (size_of(s.c[0]) < 19660)
}
pub fn spring_shift(s: &mut Spring, dx: i32, dy: i32) {
    for i in 0..BARS {
        s.b[i as usize].x += dx;
        s.b[i as usize].y += dy;
    }
    for h in 0..2 {
        s.hand[h as usize].x += dx;
        s.hand[h as usize].y += dy;
    }
    for h in 0..2 {
        s.foot[h as usize].x += dx;
        s.foot[h as usize].y += dy;
        s.leg[h as usize].x += dx;
        s.leg[h as usize].top += dy;
    }
    s.from[0] += dx;
    s.from[1] += dy;
    s.to[0] += dx;
    s.to[1] += dy;
}
fn chord(s: &Spring, near: i32) -> i32 {
    near_to(angle(s.b[LINKS as usize].y - s.b[0].y, s.b[LINKS as usize].x - s.b[0].x), near)
}
fn upright(e: i32, near: i32) -> i32 {
    near_to(if e != 0 { -205887 / 2 } else { 205887 / 2 }, near)
}
fn plant(s: &mut Spring, e: i32, mut x: i32) {
    if s.stairs {
        let mid: i32 = (s.left + (stair(s, x) * s.deep)) + (s.deep / 2);
        x = clamp(x, mid - 22937, mid + 22937);
    }
    s.foot[e as usize] = Grip {
        on: true,
        bar: ((if e != 0 { LINKS } else { 0 }) as i8),
        x,
        y: (spring_ground(s, x) + 8519),
        turn: upright(e, s.b[(if e != 0 { LINKS } else { 0 }) as usize].a),
        was: 0,
    };
}
pub fn spring_take(s: &mut Spring, h: i32, bar: i32) {
    if !(0..BARS).contains(&bar) {
        return;
    }
    if (bar == 0) || (bar == LINKS) {
        s.foot[(bar != 0) as usize].on = false;
    }
    if h == 0 {
        if s.lift {
            s.hand[1].on = false;
            s.lift = s.hand[1].on;
        }
        s.pour = 0;
        s.steps = 0;
    }
    s.hand[h as usize] = Grip {
        on: true,
        bar: (bar as i8),
        x: s.b[bar as usize].x,
        y: s.b[bar as usize].y,
        turn: s.b[bar as usize].a,
        was: 0,
    };
    s.hand[h as usize].was = chord(s, (s.b[0].a + s.b[LINKS as usize].a) / 2);
    s.still = 0;
}
pub fn spring_aim(s: &mut Spring, h: i32, x: i32, y: i32) {
    let low: i32 = spring_ground(s, x) + 8519;
    s.hand[h as usize].x = x;
    s.hand[h as usize].y = if y < low { low } else { y };
    s.still = 0;
}
pub fn spring_let(s: &mut Spring, h: i32) {
    if (s.hand[h as usize].on && (((s.hand[h as usize].bar as i32) == 0) || ((s.hand[h as usize].bar as i32) == LINKS)))
        && !s.palms
    {
        let e: i32 = ((s.hand[h as usize].bar as i32) != 0) as i32;
        let other: bool = s.leg[(!(e != 0)) as usize].n > 0;
        if (((s.b[(s.hand[h as usize].bar) as usize].y - spring_ground(s, s.b[(s.hand[h as usize].bar) as usize].x))
            < 45875)
            && (size_of(s.c[(s.hand[h as usize].bar) as usize]) < 22937))
            && (!other
                || (size_of(
                    s.b[(s.hand[h as usize].bar) as usize].x
                        - s.b[(LINKS - (s.hand[h as usize].bar as i32)) as usize].x,
                ) > 217907))
        {
            plant(s, e, s.b[(s.hand[h as usize].bar) as usize].x);
            if other && !s.foot[(!(e != 0)) as usize].on {
                plant(s, !(e != 0) as i32, s.b[(LINKS - (s.hand[h as usize].bar as i32)) as usize].x);
            }
            if other && (s.laid < 84) {
                s.way = (if s.b[(s.hand[h as usize].bar) as usize].x
                    > s.b[(LINKS - (s.hand[h as usize].bar as i32)) as usize].x
                {
                    1
                } else {
                    -1
                }) as i8;
                s.pour = (if e != 0 { 1 } else { -1 }) as i8;
                s.steps = 0;
                s.pour_t = s.steps;
            }
        } else if ((other
            && ((s.hand[h as usize].y - spring_ground(s, s.hand[h as usize].x))
                < (45875 + (if s.stairs { s.high } else { 0 }))))
            && (size_of(s.hand[h as usize].x - s.b[(LINKS - (s.hand[h as usize].bar as i32)) as usize].x) > 217907))
            && (dist(
                s.hand[h as usize].x - s.b[(s.hand[h as usize].bar) as usize].x,
                s.hand[h as usize].y - s.b[(s.hand[h as usize].bar) as usize].y,
            ) < 262144)
        {
            s.way =
                (if s.hand[h as usize].x > s.b[(LINKS - (s.hand[h as usize].bar as i32)) as usize].x { 1 } else { -1 })
                    as i8;
            s.from[0] = s.b[(s.hand[h as usize].bar) as usize].x;
            s.from[1] = s.b[(s.hand[h as usize].bar) as usize].y;
            s.from[2] = s.b[(s.hand[h as usize].bar) as usize].a;
            s.to[0] = s.hand[h as usize].x;
            s.to[1] = spring_ground(s, s.hand[h as usize].x) + 8519;
            s.to[2] = upright(e, s.hand[h as usize].was);
            s.arch = if size_of(
                s.b[(s.hand[h as usize].bar) as usize].x - s.b[(LINKS - (s.hand[h as usize].bar as i32)) as usize].x,
            ) < 229376
            {
                32768
            } else {
                0
            };
            s.lift_len = (16
                + ((dist(
                    s.to[0] - s.b[(s.hand[h as usize].bar) as usize].x,
                    s.to[1] - s.b[(s.hand[h as usize].bar) as usize].y,
                ) * 7)
                    >> 16))
                + ((size_of(s.to[2] - s.b[(s.hand[h as usize].bar) as usize].a) * 8) >> 16);
            s.steps = 0;
            s.lift_t = s.steps;
            s.lift = true;
            s.hand[1] = Grip {
                on: true,
                bar: s.hand[h as usize].bar,
                x: s.b[(s.hand[h as usize].bar) as usize].x,
                y: s.b[(s.hand[h as usize].bar) as usize].y,
                turn: s.b[(s.hand[h as usize].bar) as usize].a,
                was: s.hand[h as usize].was,
            };
            if !s.foot[(!(e != 0)) as usize].on {
                plant(s, !(e != 0) as i32, s.b[(LINKS - (s.hand[h as usize].bar as i32)) as usize].x);
            }
        }
    }
    s.hand[h as usize].on = false;
    s.still = 0;
}
pub fn spring_rear(s: &Spring, way: i32) -> i32 {
    let dx: i32 = s.b[LINKS as usize].x - s.b[0].x;
    if size_of(dx) < 114688 {
        return if s.b[LINKS as usize].y >= s.b[0].y { LINKS } else { 0 };
    }
    if (dx > 0) == (way > 0) {
        0
    } else {
        LINKS
    }
}
pub fn spring_behind(s: &Spring, way: i32) -> i32 {
    let e: i32 = spring_rear(s, way);
    let d: i32 = if e != 0 { -1 } else { 1 };
    let mut n: i32 = 0;
    {
        let mut i: i32 = e;
        while (n < LINKS) && s.met[(if d > 0 { i } else { i - 1 }) as usize] {
            {
                n += 1;
            }
            i += d;
        }
    }
    n
}
fn carry(s: &mut Spring, beyond: bool) {
    let e: i32 = spring_rear(s, s.way as i32);
    let stack: bool = size_of(s.b[e as usize].x - s.b[(LINKS - e) as usize].x) < 114688;
    let left: i32 = s.steps;
    let way: i32 = s.way as i32;
    s.hand[1].on = false;
    spring_take(s, 1, e);
    if s.down[(LINKS - e) as usize] || !beyond {
        plant(s, (e == 0) as i32, s.b[(LINKS - e) as usize].x);
    }
    s.lift = true;
    s.pour = 0;
    s.steps = left;
    s.lift_t = 0;
    s.lift_len = if beyond {
        if stack {
            100
        } else {
            104
        }
    } else {
        84
    };
    s.from[0] = s.b[e as usize].x;
    s.from[1] = s.b[e as usize].y;
    s.from[2] = s.b[e as usize].a;
    let mut foot: i32 = s.b[(LINKS - e) as usize].x;
    if beyond {
        foot = if s.stairs {
            (s.left + ((stair(s, s.b[(LINKS - e) as usize].x) + way) * s.deep)) + (s.deep / 2)
        } else {
            clamp(s.b[(LINKS - e) as usize].x + (way * s.far), -471859, 471859)
        };
    }
    let level: i32 = near_to(
        (205887 / 2) + (if sine(s.b[(LINKS - e) as usize].a) < 0 { 205887 } else { 0 }),
        s.b[(LINKS - e) as usize].a,
    );
    s.to[0] = foot;
    s.to[1] = (spring_ground(s, foot) + 8519) + (if beyond { 0 } else { (LINKS * 17039) + 22937 });
    s.to[2] = if beyond { level - (way * 205887) } else { level };
    s.arch = if !beyond {
        170393
    } else {
        if stack {
            314572
        } else {
            419430
        }
    };
}
pub fn spring_go(s: &mut Spring, way: i32, far: i32, steps: i32) -> bool {
    if (s.hand[0].on || s.palms) || s.lift {
        return false;
    }
    if (s.pour != 0) && (way == (s.way as i32)) {
        s.steps += steps;
        return true;
    }
    s.way = way as i8;
    s.far = far;
    s.steps = steps;
    s.still = 0;
    let rear: i32 = spring_rear(s, way);
    let front: i32 = LINKS - rear;
    if !s.down[front as usize] {
        s.loose = 1000;
        return false;
    }
    if size_of(s.b[0].x - s.b[LINKS as usize].x) <= 114688 {
        s.steps -= 1;
        carry(s, true);
        return true;
    }
    if !s.foot[(front != 0) as usize].on {
        plant(s, (front != 0) as i32, s.b[front as usize].x);
    }
    s.pour = (if rear != 0 { -1 } else { 1 }) as i8;
    s.pour_t = 0;
    true
}
fn lift_on(s: &mut Spring) {
    let n: i32 = {
        s.lift_t += 1;
        s.lift_t
    };
    let len: i32 = s.lift_len;
    if n <= len {
        let t: i32 = (n * 65536) / len;
        let e: i32 = mul(mul(t, t), (3 * 65536) - (2 * t));
        let q: i32 = (t + e) / 2;
        s.hand[1].x = s.from[0] + mul(s.to[0] - s.from[0], q);
        s.hand[1].y = (s.from[1] + mul(s.to[1] - s.from[1], t)) + (4 * mul(mul(q, 65536 - q), s.arch));
        s.hand[1].turn = s.from[2] + mul(s.to[2] - s.from[2], e);
        return;
    }
    let top: bool = (s.b[(s.hand[1].bar) as usize].y - spring_ground(s, s.b[(s.hand[1].bar) as usize].x)) > 65536;
    if top && (n < (len + 30)) {
        let mut lie: i32 = 0;
        for i in 0..LINKS {
            lie += s.met[i as usize] as i32;
        }
        if lie < (LINKS - 1) {
            return;
        }
    }
    s.hand[1].on = false;
    s.lift = s.hand[1].on;
    if top {
        return;
    }
    plant(s, ((s.hand[1].bar as i32) != 0) as i32, s.to[0]);
    s.pour = (if s.hand[1].bar != 0 { 1 } else { -1 }) as i8;
    s.pour_t = 0;
    s.landed = s.landed.wrapping_add(1);
}
fn legs(s: &mut Spring) {
    for e in 0..2 {
        let d: i32 = if e != 0 { -1 } else { 1 };
        let mut i: i32 = if e != 0 { LINKS } else { 0 };
        s.leg[e as usize].n = 0;
        if (s.palms || !s.down[i as usize]) || (size_of(s.c[i as usize]) > 22937) {
            continue;
        }
        s.leg[e as usize].x = s.b[i as usize].x;
        {
            s.leg[e as usize].n = 1;
            while (((s.leg[e as usize].n < BARS) && s.met[(if e != 0 { i - 1 } else { i }) as usize])
                && s.shut[(if e != 0 { i - 1 } else { i }) as usize])
                && (size_of(s.c[(i + d) as usize]) < 22937)
            {
                {
                    i += d;
                }
                s.leg[e as usize].n += 1;
            }
        }
        s.leg[e as usize].top =
            (s.b[(if e != 0 { LINKS } else { 0 }) as usize].y + (s.leg[e as usize].n * 17039)) - 8519;
    }
}
fn inside(s: &Spring, l: &Leg, i: i32, x: i32, y: i32, more: i32, up: &mut i32, side: &mut i32, at: &mut i32) -> bool {
    let half: i32 = mul(size_of(s.s[i as usize]), 114688);
    let dx: i32 = x - l.x;
    if (size_of(dx) >= (114688 + half)) || (y > ((l.top + more) + 114688)) {
        return false;
    }
    let a: i32 = clamp(-half, -114688 - dx, 114688 - dx);
    let b: i32 = clamp(half, -114688 - dx, 114688 - dx);
    let mut low: i32 = 0;
    (*at) = 0;
    if half > 3276 {
        let slope: i32 = (((-s.c[i as usize] as i64) * 65536) / (s.s[i as usize] as i64)) as i32;
        let ya: i32 = mul(a, slope);
        let yb: i32 = mul(b, slope);
        (*at) = if ya < yb { a } else { b };
        low = if ya < yb { ya } else { yb };
    } else {
        low = -mul(size_of(s.c[i as usize]), 114688);
    }
    (*up) = ((l.top + mul(more, ((((b - a) as i64) << 16) / 229376) as i32)) + mul(size_of(s.s[i as usize]), 8519))
        - (y + low);
    (*side) = if dx >= 0 { (114688 + half) - dx } else { -((114688 + half) + dx) };
    (*up) > 0
}
fn room(s: &Spring, i: i32, x: &mut i32, y: &mut i32) {
    for e in 0..2 {
        let mut l: Leg = s.leg[e as usize];
        let below: i32 = if e != 0 { LINKS - i } else { i };
        let mut up: i32 = 0;
        let mut side: i32 = 0;
        let mut at: i32 = 0;
        if !(l.n != 0) || !(below != 0) {
            continue;
        }
        if l.n > below {
            l.top -= (l.n - below) * 17039;
            l.n = below;
        }
        if !inside(s, &l, i, *x, *y, (below - l.n) * 17039, &mut up, &mut side, &mut at) {
            continue;
        }
        let lift: i32 = dist((*x) - s.b[i as usize].x, ((*y) + up) - s.b[i as usize].y);
        let beside: i32 = dist(((*x) + side) - s.b[i as usize].x, (*y) - s.b[i as usize].y);
        if lift <= beside {
            (*y) += up;
        } else {
            (*x) += side;
        }
    }
}
fn place(dx: i32, dy: i32, da: i32, b: &mut Bar) {
    b.x += dx;
    b.y += dy;
    b.a += da;
    b.vx = dx * 240;
    b.vy = dy * 240;
    b.w = da * 240;
}
fn foot_hold(s: &mut Spring, e: i32) {
    let age: i32 = {
        s.foot[e as usize].was += 1;
        s.foot[e as usize].was
    };
    if (((age > 120) || s.hand[0].on)
        && (dist(
            s.b[((s.foot[e as usize].bar as i32) + (if e != 0 { -1 } else { 1 })) as usize].x
                - s.b[(s.foot[e as usize].bar) as usize].x,
            s.b[((s.foot[e as usize].bar as i32) + (if e != 0 { -1 } else { 1 })) as usize].y
                - s.b[(s.foot[e as usize].bar) as usize].y,
        ) > (if s.hand[0].on { 98304 } else { 157286 })))
        || (((age > 120) && !s.lift) && spring_stacked(s))
    {
        s.foot[e as usize].on = false;
        return;
    }
    place(
        clamp((s.foot[e as usize].x - s.b[(s.foot[e as usize].bar) as usize].x) / 4, -13107, 13107),
        clamp((s.foot[e as usize].y - s.b[(s.foot[e as usize].bar) as usize].y) / 4, -13107, 13107),
        clamp((s.foot[e as usize].turn - s.b[(s.foot[e as usize].bar) as usize].a) / 4, -3932, 3932),
        &mut s.b[(s.foot[e as usize].bar) as usize],
    );
}
fn hand_hold(s: &mut Spring, h: i32, user: bool) {
    if (user && !s.palms) && (((s.hand[h as usize].bar as i32) == 0) || ((s.hand[h as usize].bar as i32) == LINKS)) {
        s.hand[h as usize].was = chord(s, s.hand[h as usize].was);
        let free: bool = !s.down[(LINKS - (s.hand[h as usize].bar as i32)) as usize];
        let want: i32 = if free {
            near_to(
                (205887 / 2) + (if sine(s.hand[h as usize].was) < 0 { 205887 } else { 0 }),
                s.b[(s.hand[h as usize].bar) as usize].a,
            )
        } else {
            s.b[(LINKS - (s.hand[h as usize].bar as i32)) as usize].a
                + clamp(
                    2 * (s.hand[h as usize].was - s.b[(LINKS - (s.hand[h as usize].bar as i32)) as usize].a),
                    -301465,
                    301465,
                )
        };
        s.hand[h as usize].turn += clamp(want - s.hand[h as usize].turn, -3276, 3276);
        if (s.hand[h as usize].y - spring_ground(s, s.hand[h as usize].x)) < 65536 {
            s.hand[h as usize].turn += clamp(
                (if s.leg[((s.hand[h as usize].bar as i32) == 0) as usize].n != 0 {
                    if size_of(s.hand[h as usize].x - s.b[(LINKS - (s.hand[h as usize].bar as i32)) as usize].x)
                        > 183500
                    {
                        upright(((s.hand[h as usize].bar as i32) != 0) as i32, s.hand[h as usize].was)
                    } else {
                        upright(((s.hand[h as usize].bar as i32) == 0) as i32, s.hand[h as usize].turn)
                    }
                } else {
                    near_to(
                        (205887 / 2) + (if sine(s.hand[h as usize].turn) < 0 { 205887 } else { 0 }),
                        s.hand[h as usize].turn,
                    )
                }) - s.hand[h as usize].turn,
                -6553,
                6553,
            );
        }
    } else if user && !s.palms {
        s.hand[h as usize].turn = s.b[(s.hand[h as usize].bar) as usize].a;
    }
    let k: i32 = if user { 6 } else { 2 };
    let mut fast: i32 = if user { 27525 } else { 45875 };
    for d in [-1, 1] {
        if ((user && (((s.hand[h as usize].bar as i32) + d) >= 0)) && (((s.hand[h as usize].bar as i32) + d) < BARS))
            && (dist(
                s.b[((s.hand[h as usize].bar as i32) + d) as usize].x - s.b[(s.hand[h as usize].bar) as usize].x,
                s.b[((s.hand[h as usize].bar as i32) + d) as usize].y - s.b[(s.hand[h as usize].bar) as usize].y,
            ) > 249036)
        {
            fast = 5242;
        }
    }
    let mut x: i32 = s.hand[h as usize].x;
    let mut y: i32 = s.hand[h as usize].y;
    if user && !s.palms {
        for e in 0..2 {
            let far: i32 = dist(
                x - s.b[(if e != 0 { LINKS } else { 0 }) as usize].x,
                y - s.b[(if e != 0 { LINKS } else { 0 }) as usize].y,
            );
            let most: i32 =
                (if e != 0 { LINKS - (s.hand[h as usize].bar as i32) } else { s.hand[h as usize].bar as i32 }) * 144179;
            if !s.foot[e as usize].on || (far <= most) {
                continue;
            }
            x = s.b[(if e != 0 { LINKS } else { 0 }) as usize].x
                + (((((x - s.b[(if e != 0 { LINKS } else { 0 }) as usize].x) as i64) * (most as i64)) / (far as i64))
                    as i32);
            y = s.b[(if e != 0 { LINKS } else { 0 }) as usize].y
                + (((((y - s.b[(if e != 0 { LINKS } else { 0 }) as usize].y) as i64) * (most as i64)) / (far as i64))
                    as i32);
        }
        let e: i32 = ((s.hand[h as usize].bar as i32) == LINKS) as i32;
        let i: i32 = s.hand[h as usize].bar as i32;
        room(s, i, &mut x, &mut y);
        let mut low: i32 = 8519 + mul(size_of(s.c[i as usize]), 114688);
        if (i == 0) || (i == LINKS) {
            if (s.s[i as usize] > 0) == (e != 0) {
                {
                    let mut k: i32 = i;
                    while s.shut[(if e != 0 { k - 1 } else { k }) as usize] && (low < (LINKS * 17039)) {
                        {
                            low += 17039;
                            if k == (if e != 0 { 1 } else { LINKS - 1 }) {
                                break;
                            }
                        }
                        k += if e != 0 { -1 } else { 1 };
                    }
                }
            }
            if ((((s.leg[(!(e != 0)) as usize].n != 0) && (s.leg[(!(e != 0)) as usize].n < LINKS))
                && ((s.s[i as usize] > -13107) == (e != 0)))
                && ((s.s[i as usize] < 13107) == (e == 0)))
                && (low < 114688)
            {
                low = 114688;
            }
        }
        if y < (spring_ground(s, x) + low) {
            y = spring_ground(s, x) + low;
        }
        let lies: bool = (s.down[(s.hand[h as usize].bar) as usize]
            && (size_of(x - s.b[(s.hand[h as usize].bar) as usize].x) < 7864))
            && ((s.b[(s.hand[h as usize].bar) as usize].y
                - spring_ground(s, s.b[(s.hand[h as usize].bar) as usize].x))
                < 17039);
        s.laid = if lies { s.laid + 1 } else { 0 };
    }
    place(
        clamp((x - s.b[(s.hand[h as usize].bar) as usize].x) / k, -fast, fast),
        clamp((y - s.b[(s.hand[h as usize].bar) as usize].y) / k, -fast, fast),
        clamp(
            (s.hand[h as usize].turn - s.b[(s.hand[h as usize].bar) as usize].a) / (if user { 10 } else { 3 }),
            -5898,
            5898,
        ),
        &mut s.b[(s.hand[h as usize].bar) as usize],
    );
}
fn hit(s: &mut Spring, link: i32, hard: i32) {
    if s.hits < SPRING_HITS {
        s.hit[({
            let prev = s.hits;
            s.hits += 1;
            prev
        }) as usize] = SpringHit { link: (link as u8), hard };
    }
}
fn springs(s: &mut Spring) {
    for i in 0..LINKS {
        let c: i32 = (s.c[i as usize] + s.c[(i + 1) as usize]) / 2;
        let n: i32 = (s.s[i as usize] + s.s[(i + 1) as usize]) / 2;
        let dx: i32 = s.b[(i + 1) as usize].x - s.b[i as usize].x;
        let dy: i32 = s.b[(i + 1) as usize].y - s.b[i as usize].y;
        let e: i32 = mul(dx, c) + mul(dy, n);
        let q: i32 = mul(dy, c) - mul(dx, n);
        let bend: i32 = s.b[(i + 1) as usize].a - s.b[i as usize].a;
        if e < -104857 {
            let mean: i32 = (s.b[i as usize].a + s.b[(i + 1) as usize].a) / 2;
            let off: i32 = clamp((near_to(angle(dy, dx), mean) - mean) / 16, -5242, 5242);
            s.b[i as usize].a += off;
            s.b[(i + 1) as usize].a += off;
        }
        let dvx: i32 = s.b[(i + 1) as usize].vx - s.b[i as usize].vx;
        let dvy: i32 = s.b[(i + 1) as usize].vy - s.b[i as usize].vy;
        let ve: i32 = mul(dvx, c) + mul(dvy, n);
        let vq: i32 = mul(dvy, c) - mul(dvx, n);
        let open: i32 = e - 17039;
        let f: i32 = if open > 0 {
            (-mul(open, 709973) - (if open > 72089 { mul(open - 72089, 2184533) } else { 0 })) - (ve >> 5)
        } else {
            0
        };
        let g: i32 = -mul(q, 3276800) - (vq >> 4);
        let m: i32 = -mul(bend, 666016) - ((s.b[(i + 1) as usize].w - s.b[i as usize].w) >> 4);
        let px: i32 = mul(f, c) - mul(g, n);
        let py: i32 = mul(f, n) + mul(g, c);
        s.b[i as usize].vx -= px;
        s.b[i as usize].vy -= py;
        s.b[(i + 1) as usize].vx += px;
        s.b[(i + 1) as usize].vy += py;
        let t: i32 = mul(mul(f, q) - mul(g, e), 26640);
        s.b[i as usize].w += t - m;
        s.b[(i + 1) as usize].w += t + m;
    }
}
fn press(s: &mut Spring, i: i32, mut ka: i32) {
    let c: i32 = (s.c[i as usize] + s.c[(i + 1) as usize]) / 2;
    let n: i32 = (s.s[i as usize] + s.s[(i + 1) as usize]) / 2;
    let dx: i32 = s.b[(i + 1) as usize].x - s.b[i as usize].x;
    let dy: i32 = s.b[(i + 1) as usize].y - s.b[i as usize].y;
    let e: i32 = mul(dx, c) + mul(dy, n);
    let open: i32 = e - 17039;
    let bend: i32 = s.b[(i + 1) as usize].a - s.b[i as usize].a;
    let tilt: i32 = mul(if size_of(bend) > 78643 { 78643 } else { size_of(bend) }, 114688);
    let gap: i32 = open - tilt;
    if gap > 786 {
        s.shut[i as usize] = false;
        if gap > 3932 {
            s.met[i as usize] = false;
        }
        return;
    }
    s.shut[i as usize] = true;
    if (gap >= 0) || ((ka >= 0) && (size_of(bend) > 32768)) {
        return;
    }
    if ka < 0 {
        ka = if !s.met[i as usize] || ((s.rank[i as usize] as i32) == (s.rank[(i + 1) as usize] as i32)) {
            1
        } else {
            if (s.rank[i as usize] as i32) < (s.rank[(i + 1) as usize] as i32) {
                0
            } else {
                2
            }
        };
    }
    let held: u32 = (s.held >> (i as u32)) & 3;
    if held != 0 {
        if held == 3 {
            return;
        }
        ka = if held == 1 { 0 } else { 2 };
    }
    let kb: i32 = 2 - ka;
    let rim: i32 = mul(-gap, 18779);
    let turn: i32 = mul(rim, 93242);
    let mut way: i32 = rim;
    let mut by: i32 = turn;
    let flat: bool = ((open + rim) < mul(size_of(bend) - turn, -114688)) || (turn >= size_of(bend));
    if flat {
        way = if open < 0 { -open } else { 0 };
        by = size_of(bend);
    }
    if bend < 0 {
        by = -by;
    }
    s.b[i as usize].x -= (mul(way, c) * ka) / 2;
    s.b[i as usize].y -= (mul(way, n) * ka) / 2;
    s.b[i as usize].a += (by * ka) / 2;
    s.b[(i + 1) as usize].x += (mul(way, c) * kb) / 2;
    s.b[(i + 1) as usize].y += (mul(way, n) * kb) / 2;
    s.b[(i + 1) as usize].a -= (by * kb) / 2;
    let q: i32 = (mul(dy, c) - mul(dx, n)) / (if flat && (size_of(bend) < 6553) { 4 } else { 12 });
    s.b[i as usize].x -= (mul(q, n) * ka) / 2;
    s.b[i as usize].y += (mul(q, c) * ka) / 2;
    s.b[(i + 1) as usize].x += (mul(q, n) * kb) / 2;
    s.b[(i + 1) as usize].y -= (mul(q, c) * kb) / 2;
    if tilt > 13107 {
        s.met[i as usize] = false;
    } else if !s.met[i as usize] && flat {
        s.met[i as usize] = true;
        if gap < -819 {
            hit(s, i, -gap * 240);
        }
    }
}
fn leash(s: &mut Spring, i: i32) -> bool {
    let dx: i32 = s.b[(i + 1) as usize].x - s.b[i as usize].x;
    let dy: i32 = s.b[(i + 1) as usize].y - s.b[i as usize].y;
    let d: i32 = dist(dx, dy);
    let bend: i32 = s.b[(i + 1) as usize].a - s.b[i as usize].a;
    let held: u32 = (s.held >> (i as u32)) & 3;
    let ka: i32 = if held == 1 {
        0
    } else {
        if held == 2 {
            2
        } else {
            1
        }
    };
    let kb: i32 = 2 - ka;
    if (held == 3) || ((d <= 222822) && (size_of(bend) <= 104857)) {
        return false;
    }
    if d > 222822 {
        let k: i32 = ((((d - 222822) as i64) << 15) / (d as i64)) as i32;
        s.b[i as usize].x += mul(dx, k) * ka;
        s.b[i as usize].y += mul(dy, k) * ka;
        s.b[(i + 1) as usize].x -= mul(dx, k) * kb;
        s.b[(i + 1) as usize].y -= mul(dy, k) * kb;
    }
    if size_of(bend) > 104857 {
        let k: i32 = (if bend > 0 { bend - 104857 } else { bend + 104857 }) / 4;
        s.b[i as usize].a += k * ka;
        s.b[(i + 1) as usize].a -= k * kb;
    }
    true
}
fn tidy(s: &mut Spring) {
    let mut most: i32 = 0;
    for i in 0..LINKS {
        let e: i32 = mul(s.b[(i + 1) as usize].x - s.b[i as usize].x, (s.c[i as usize] + s.c[(i + 1) as usize]) / 2)
            + mul(s.b[(i + 1) as usize].y - s.b[i as usize].y, (s.s[i as usize] + s.s[(i + 1) as usize]) / 2);
        let bend: i32 = size_of(s.b[(i + 1) as usize].a - s.b[i as usize].a);
        let deep: i32 = (17039 - e) + mul(bend, 114688);
        if (deep > most) && (bend < 32768) {
            most = deep;
        }
    }
    if most < 655 {
        return;
    }
    let first: bool = s.foot[0].on || (s.down[0] && (s.s[0] > 0));
    let last: bool = s.foot[1].on || (s.down[LINKS as usize] && (s.s[LINKS as usize] < 0));
    let top: i32 = if first == last {
        LINKS / 2
    } else {
        if first {
            LINKS
        } else {
            0
        }
    };
    if first || last {
        for i in 0..top {
            press(s, i, 0);
        }
        for i in (top..LINKS).rev() {
            press(s, i, 2);
        }
    } else {
        for i in top..LINKS {
            press(s, i, 0);
        }
        for i in (0..top).rev() {
            press(s, i, 2);
        }
    }
}
fn ground(s: &mut Spring, i: i32, old: &mut Bar, friction: i32) {
    s.down[i as usize] = false;
    let level: i32 = spring_ground(s, s.b[i as usize].x);
    if s.b[i as usize].y > ((level + 131727) + (if s.stairs { s.high } else { 0 })) {
        return;
    }
    let thick: i32 = mul(size_of(s.s[i as usize]), 8519);
    let half: i32 = mul(size_of(s.s[i as usize]), 114688);
    let slope: i32 = mul(size_of(s.c[i as usize]), 114688);
    let deep: i32 = (level + thick) - s.b[i as usize].y;
    if ((((deep + 262) >= slope) && (slope < 19660)) && (spring_ground(s, s.b[i as usize].x - half) == level))
        && (spring_ground(s, s.b[i as usize].x + (half / 2)) == level)
    {
        if (deep > 2730) && (old.vy < -655360) {
            hit(s, LINKS, deep * 240);
        }
        if deep > 0 {
            s.b[i as usize].y += deep;
            if old.y < (level + thick) {
                old.y = level + thick;
            }
        }
        s.b[i as usize].a += if s.s[i as usize] > 0 { s.c[i as usize] } else { -s.c[i as usize] };
        s.down[i as usize] = true;
    } else {
        for k in [-1, 1] {
            let rx: i32 = -k * mul(s.s[i as usize], 114688);
            let ry: i32 = (k * mul(s.c[i as usize], 114688)) - thick;
            let deep: i32 = spring_ground(s, s.b[i as usize].x + rx) - (s.b[i as usize].y + ry);
            if deep < -786 {
                continue;
            }
            if s.stairs && (deep > 0) {
                let out: i32 = (s.left + ((stair(s, s.b[i as usize].x + rx) + 1) * s.deep)) - (s.b[i as usize].x + rx);
                if (out < deep) && ((deep > 32768) || (out < 16384)) {
                    s.b[i as usize].x += out >> 1;
                    old.x += out >> 1;
                    continue;
                }
            }
            s.down[i as usize] = true;
            if deep <= 0 {
                continue;
            }
            if ((k < 0) && (deep > 2730)) && (old.vy < -655360) {
                hit(s, LINKS, deep * 240);
            }
            let up: i32 = ((((if s.stairs && (deep > 32768) { 32768 } else { deep }) as i64) * 65536)
                / ((65536 + mul(mul(rx, rx), 53281)) as i64)) as i32;
            s.b[i as usize].y += up;
            s.b[i as usize].a += mul(mul(up, rx), 53281);
            let was: i32 = spring_ground(s, old.x + rx) - (old.y + ry);
            if was > 0 {
                old.y += if was < up { was } else { up };
            }
        }
    }
    if !s.down[i as usize] {
        return;
    }
    let mut load: i32 = 1;
    {
        let mut k: i32 = i;
        while (k < LINKS) && s.shut[k as usize] {
            {
                load += 1;
            }
            k += 1;
        }
    }
    {
        let mut k: i32 = i;
        while (k > 0) && s.shut[(k - 1) as usize] {
            {
                load += 1;
            }
            k -= 1;
        }
    }
    let rub: i32 = load * friction;
    s.b[i as usize].x -= clamp(s.b[i as usize].x - old.x, -rub, rub);
}
fn spare(push: i32, moved: i32) -> i32 {
    if ((push > 0) == (moved > 0)) || !(moved != 0) {
        return push;
    }
    if size_of(push) > size_of(moved) {
        push + moved
    } else {
        0
    }
}
fn blocks(s: &mut Spring, old: &mut [Bar; 13]) {
    for e in 0..2 {
        if !(s.leg[e as usize].n != 0) {
            continue;
        }
        for k in s.leg[e as usize].n..BARS {
            let i: i32 = if e != 0 { LINKS - k } else { k };
            let mut up: i32 = 0;
            let mut side: i32 = 0;
            let mut at: i32 = 0;
            if (k == s.leg[e as usize].n) && (size_of(s.c[i as usize]) < 6553) {
                continue;
            }
            if (((s.held >> (i as u32)) & 1) != 0)
                || !inside(
                    s,
                    &s.leg[e as usize],
                    i,
                    s.b[i as usize].x,
                    s.b[i as usize].y,
                    0,
                    &mut up,
                    &mut side,
                    &mut at,
                )
            {
                continue;
            }
            let above: bool = old[i as usize].y > (s.leg[e as usize].top - 6553);
            if if above { up < (3 * size_of(side)) } else { up < size_of(side) } {
                let by: i32 = ((((if up > 19660 { 19660 } else { up }) as i64) << 16)
                    / ((65536 + mul(mul(at, at), 53281)) as i64)) as i32;
                let turn: i32 = mul(mul(by, at), 53281);
                old[i as usize].y += spare(by, s.b[i as usize].y - old[i as usize].y);
                old[i as usize].a += spare(turn, s.b[i as usize].a - old[i as usize].a);
                s.b[i as usize].y += by;
                s.b[i as usize].a += turn;
            } else {
                let by: i32 = clamp(side, -13107, 13107);
                old[i as usize].x += spare(by, s.b[i as usize].x - old[i as usize].x);
                s.b[i as usize].x += by;
            }
            turned(s, i);
        }
    }
}
fn speed2(mut v: i32) -> i32 {
    v >>= 14;
    (v * v) >> 4
}
fn integrate(s: &mut Spring, pull_x: i32, pull_y: i32, friction: i32) {
    if s.lift {
        lift_on(s);
    }
    if s.palms {
        let fall: i32 = s.b[0].y - s.b[LINKS as usize].y;
        s.pour = (if fall > 78643 {
            1
        } else {
            if fall < -78643 {
                -1
            } else {
                0
            }
        }) as i8;
        s.way = (if (s.b[LINKS as usize].x > s.b[0].x) == ((s.pour as i32) > 0) { 1 } else { -1 }) as i8;
    }
    let mut old: [Bar; 13] = [Bar::default(); 13];
    s.held = 0;
    for h in 0..2 {
        if s.hand[h as usize].on {
            s.held |= 1 << (s.hand[h as usize].bar as u32);
        }
        if s.foot[h as usize].on {
            s.held |= 1 << (s.foot[h as usize].bar as u32);
        }
    }
    tidy(s);
    springs(s);
    let front: i32 = s.b[(if (s.pour as i32) > 0 { LINKS } else { 0 }) as usize].x;
    s.bow = if (((s.leg[0].n != 0) && (s.leg[1].n != 0)) && !s.lift) && !(s.pour != 0) { s.bow + 1 } else { 0 };
    let calm: i32 = if !(s.bow != 0) {
        0
    } else {
        if (s.bow < 480) || s.hand[0].on {
            4
        } else {
            if s.bow < 720 {
                4 - 1
            } else {
                4 - 2
            }
        }
    };
    let mut before: i32 = 0;
    for i in 0..BARS {
        if (s.pour != 0)
            && ((if (s.way as i32) > 0 { front - s.b[i as usize].x } else { s.b[i as usize].x - front }) > 52428)
        {
            let fast: i32 =
                (s.pour as i32) * (mul(s.b[i as usize].vx, s.c[i as usize]) + mul(s.b[i as usize].vy, s.s[i as usize]));
            if fast < 3276800 {
                s.b[i as usize].vx += (s.pour as i32) * mul(s.c[i as usize], PUSH - s.tired);
                s.b[i as usize].vy += (s.pour as i32) * mul(s.s[i as usize], PUSH - s.tired);
            }
        }
        s.b[i as usize].vx =
            clamp((s.b[i as usize].vx + (pull_x / 240)) - (s.b[i as usize].vx >> 10), -9830400, 9830400);
        s.b[i as usize].vy =
            clamp((s.b[i as usize].vy + (pull_y / 240)) - (s.b[i as usize].vy >> 10), -13107200, 6553600);
        s.b[i as usize].w = clamp(s.b[i as usize].w - (s.b[i as usize].w >> 9), -5898240, 5898240);
        if calm != 0 {
            s.b[i as usize].vx -= s.b[i as usize].vx >> calm;
            s.b[i as usize].vy -= s.b[i as usize].vy >> calm;
            s.b[i as usize].w -= s.b[i as usize].w >> calm;
        }
        before += speed2(s.b[i as usize].vx) + speed2(s.b[i as usize].vy);
        old[i as usize] = s.b[i as usize];
        s.rank[i as usize] = (if !s.down[i as usize] {
            60
        } else {
            if ((i == 0) && (s.s[0] > 0)) || ((i == LINKS) && (s.s[LINKS as usize] < 0)) {
                0
            } else {
                30
            }
        }) as u8;
        s.b[i as usize].x += s.b[i as usize].vx / 240;
        s.b[i as usize].y += s.b[i as usize].vy / 240;
        s.b[i as usize].a += s.b[i as usize].w / 240;
    }
    for h in 0..4 {
        let g = if h < 2 { s.foot[h as usize] } else { s.hand[(h - 2) as usize] };
        if !g.on {
            continue;
        }
        s.b[(g.bar) as usize] = old[(g.bar) as usize];
        if h < 2 {
            foot_hold(s, h);
        } else {
            hand_hold(s, h - 2, (h == 2) || s.palms);
        }
        s.rank[(g.bar) as usize] = 0;
    }
    for i in 0..BARS {
        turned(s, i);
    }
    for i in 0..LINKS {
        if s.met[i as usize] && ((s.rank[(i + 1) as usize] as i32) > ((s.rank[i as usize] as i32) + 1)) {
            s.rank[(i + 1) as usize] = ((s.rank[i as usize] as i32) + 1) as u8;
        }
    }
    for i in (0..LINKS).rev() {
        if s.met[i as usize] && ((s.rank[i as usize] as i32) > ((s.rank[(i + 1) as usize] as i32) + 1)) {
            s.rank[i as usize] = ((s.rank[(i + 1) as usize] as i32) + 1) as u8;
        }
    }
    if !s.palms {
        for i in 0..BARS {
            ground(s, i, &mut old[i as usize], friction);
        }
        legs(s);
        blocks(s, &mut old);
    }
    for i in 0..LINKS {
        press(s, i, -1);
    }
    for i in (0..LINKS).rev() {
        press(s, i, -1);
    }
    let mut tight: bool = false;
    for i in 0..LINKS {
        tight |= leash(s, i);
    }
    if tight {
        tight = false;
        for i in (0..LINKS).rev() {
            tight |= leash(s, i);
        }
        if tight {
            for i in 0..LINKS {
                leash(s, i);
            }
        }
    }
    let mut most: i32 = 0;
    let mut after: i32 = 0;
    for i in 0..BARS {
        if !s.stairs && !s.palms {
            s.b[i as usize].x = clamp(s.b[i as usize].x, -471859, 471859);
            if s.b[i as usize].y < 0 {
                s.b[i as usize].y = 0;
                if old[i as usize].y < 0 {
                    old[i as usize].y = 0;
                }
            }
        }
        s.b[i as usize].vx = (s.b[i as usize].x - old[i as usize].x) * 240;
        s.b[i as usize].vy = (s.b[i as usize].y - old[i as usize].y) * 240;
        s.b[i as usize].w = (s.b[i as usize].a - old[i as usize].a) * 240;
        if s.down[i as usize] && (s.b[i as usize].vy > 1966080) {
            s.b[i as usize].vy = if old[i as usize].vy > 1966080 {
                if old[i as usize].vy < s.b[i as usize].vy {
                    old[i as usize].vy
                } else {
                    s.b[i as usize].vy
                }
            } else {
                1966080
            };
        }
        after += speed2(s.b[i as usize].vx) + speed2(s.b[i as usize].vy);
        let v: i32 = (size_of(s.b[i as usize].vx) + size_of(s.b[i as usize].vy)) + size_of(s.b[i as usize].w);
        if v > most {
            most = v;
        }
        turned(s, i);
    }
    if after > (before + (if s.hand[0].on || s.hand[1].on { 400 } else { 100 })) {
        // The linear estimate of sqrt(before / after) never goes below half. A folded stack
        // pulled through itself can spend more than the whole chain's velocity budget on a
        // contact correction. In that case preserve incoming energy, not the correction.
        let k = if after > BARS * (150 * 150 + 200 * 200) {
            (65536. * libm::sqrtf(before as f32 / after as f32)) as i32
        } else {
            32768 + (((before as i64) << 15) / (after as i64)) as i32
        };
        for i in 0..BARS {
            s.b[i as usize].vx = mul(s.b[i as usize].vx, k);
            s.b[i as usize].vy = mul(s.b[i as usize].vy, k);
        }
    }
    if ((s.b[0].a + s.b[LINKS as usize].a) > (4 * 205887)) || ((s.b[0].a + s.b[LINKS as usize].a) < (-4 * 205887)) {
        let t: i32 = if (s.b[0].a + s.b[LINKS as usize].a) > 0 { -2 * 205887 } else { 2 * 205887 };
        for i in 0..BARS {
            s.b[i as usize].a += t;
        }
        for h in 0..2 {
            s.hand[h as usize].turn += t;
            s.hand[h as usize].was += t;
            s.foot[h as usize].turn += t;
        }
        s.from[2] += t;
        s.to[2] += t;
    }
    if ((s.pour != 0) && !s.palms) && !s.foot[((s.pour as i32) > 0) as usize].on {
        s.pour = 0;
    }
    if ((s.pour != 0) && !s.palms)
        && (({
            s.pour_t += 1;
            s.pour_t
        } > 260)
            || ((s.pour_t > 20) && (spring_behind(s, s.way as i32) < 2)))
    {
        let on: bool = s.steps > 0;
        if on {
            s.steps -= 1;
        }
        carry(s, on);
    }
    let mut knot: bool = false;
    if (!s.hand[0].on && !s.lift) && !s.palms {
        {
            let mut i: i32 = 0;
            while (i < LINKS) && !knot {
                {
                    knot = (mul(
                        s.b[(i + 1) as usize].x - s.b[i as usize].x,
                        (s.c[i as usize] + s.c[(i + 1) as usize]) / 2,
                    ) + mul(
                        s.b[(i + 1) as usize].y - s.b[i as usize].y,
                        (s.s[i as usize] + s.s[(i + 1) as usize]) / 2,
                    )) < 1310;
                }
                i += 1;
            }
        }
        knot |= (((s.leg[0].n != 0) && (s.leg[1].n != 0)) && ((s.leg[0].n + s.leg[1].n) < BARS))
            && (size_of(s.leg[0].x - s.leg[1].x) < 194969);
    }
    s.knot = if knot { s.knot + 1 } else { 0 };
    if s.knot > 40 {
        s.pour = 0;
        s.loose = 301;
    }
    if (((s.hand[0].on || s.lift) || (s.pour != 0)) || s.palms)
        || ((s.knot <= 40) && ((s.foot[0].on && s.foot[1].on) || spring_stacked(s)))
    {
        s.loose = 0;
    } else if (({
        s.loose += 1;
        s.loose
    } > 300)
        && ((((most < 3932160) || (s.same > 100)) || (s.knot > 40)) || (s.loose > 900)))
        && ((s.down[0] || s.down[LINKS as usize]) || (s.loose > 900))
    {
        s.steps = 0;
        s.loose = s.steps;
        s.way = (if (s.b[0].y < s.b[LINKS as usize].y) == (s.b[0].x > s.b[LINKS as usize].x) { 1 } else { -1 }) as i8;
        carry(s, false);
    }
    s.still = if ((most < 78643) && !s.hand[0].on) && !s.lift { s.still + 1 } else { 0 };
    if ((s.hand[0].on || s.lift) || (s.pour != 0)) || s.palms {
        s.same = 0;
    } else if !(({
        s.same += 1;
        s.same
    } & 15)
        != 0)
    {
        for i in 0..BARS {
            let x: i16 = (s.b[i as usize].x >> 8) as i16;
            let y: i16 = (s.b[i as usize].y >> 8) as i16;
            if ((((s.same > 16) && (((x as i32) - (s.was[i as usize][0] as i32)) < 12))
                && (((s.was[i as usize][0] as i32) - (x as i32)) < 12))
                && (((y as i32) - (s.was[i as usize][1] as i32)) < 12))
                && (((s.was[i as usize][1] as i32) - (y as i32)) < 12)
            {
                continue;
            }
            for k in 0..BARS {
                s.was[k as usize][0] = (s.b[k as usize].x >> 8) as i16;
                s.was[k as usize][1] = (s.b[k as usize].y >> 8) as i16;
            }
            s.same = 16;
            break;
        }
    }
    if (s.same > 136) && (!(s.loose != 0) || ((s.leg[0].n != 0) && (s.leg[1].n != 0))) {
        s.still = 101;
    }
    if s.still > 100 {
        for i in 0..BARS {
            s.b[i as usize].w = 0;
            s.b[i as usize].vy = s.b[i as usize].w;
            s.b[i as usize].vx = s.b[i as usize].vy;
        }
    }
}
pub fn spring_step(s: &mut Spring, pull_x: i32, pull_y: i32) {
    s.hits = 0;
    if (size_of(pull_x) > 9830400) || (size_of(pull_y + 32112640) > 19660800) {
        s.still = 0;
    }
    if s.still > 100 {
        return;
    }
    integrate(s, pull_x, pull_y, 327);
}

/// A change of pose wakes it in Walker. A steady pull, even upwards,
/// must let it rest. Do not set it back on its feet across the room.
pub(crate) fn held_step(s: &mut Spring, x: i32, y: i32) {
    s.hits = 0;
    if s.still > 100 {
        return;
    }
    let edge = !s.palms && !s.hand[0].on && !s.lift && s.pour == 0 && y > -392 * 65536;
    // The same desk contact works at the opposite edge of the screen.
    // Reflect both position and angular motion, then undo the change
    // of frame before the picture or a finger uses these coordinates.
    // With no vertical component a throw still coasts all the way
    // to an edge. Use the nearer contact plane for a level throw.
    let reverse = edge && s.b[6].y > 212992;
    if edge {
        s.loose = 0;
    }
    if reverse {
        reflect(s);
    }
    // A desk on its side exerts no pressure on a flat coil.
    let rub = (size_of(y) as i64 * 327 / (490 * 65536)) as i32;
    integrate(s, x, if reverse { -y } else { y }, rub);
    if reverse {
        reflect(s);
    }
    if edge && s.same > 64 {
        s.still = 101;
        for b in &mut s.b {
            (b.vx, b.vy, b.w) = (0, 0, 0);
        }
    }
}

fn reflect(s: &mut Spring) {
    for (k, b) in s.b.iter_mut().enumerate() {
        b.y = 425984 - b.y; // 6.5 cm
        b.vy = -b.vy;
        b.a = -b.a;
        b.w = -b.w;
        s.s[k] = -s.s[k];
    }
}

// Outside spring_step so the unconstrained solver stays identical to the C reference.
pub(crate) fn palm_friction(s: &mut Spring, last: &[Bar; 13], gain: u16) {
    let scale = |d: i32| ((d as i64 * gain as i64) / 128) as i32;
    for (i, old) in last.iter().enumerate() {
        let b = &mut s.b[i];
        b.x = old.x + scale(b.x - old.x);
        b.y = old.y + scale(b.y - old.y);
        b.a = old.a + scale(b.a - old.a);
        b.vx = scale(b.vx);
        b.vy = scale(b.vy);
        b.w = scale(b.w);
        turned(s, i as i32);
    }
}

/// A coil that hangs over the edge of a step lies on the edge; `ground` knows only its two rims.
pub(crate) fn corners(s: &mut Spring) {
    for i in 0..BARS as usize {
        // outwards along its axis. Only what slopes down like the stairs can have an edge between its rims
        let back = s.s[i] < 0;
        let (nx, ny) = if back { (-s.c[i], -s.s[i]) } else { (s.c[i], s.s[i]) };
        if nx <= 0 {
            continue;
        }
        let own = stair(s, s.b[i].x);
        for step in [own, own - 1] {
            let b = &mut s.b[i];
            let (x, y) = (s.left + (step + 1) * s.deep - b.x, -step * s.high - b.y);
            let (deep, along) = (mul(x, nx) + mul(y, ny), mul(y, nx) - mul(x, ny));
            if deep <= 0 || deep > 2 * 65536 || size_of(along) >= 114688 {
                continue;
            }
            let push = ((deep.min(26214) as i64 * 65536) / (65536 + mul(mul(along, along), 53281)) as i64) as i32;
            b.a -= mul(mul(push, along), 53281);
            // a coil that is nearly level does not slide off
            let (dx, dy) = (if ny < 52000 { mul(push, nx) } else { 0 }, mul(push, ny));
            // and takes along what lies on it
            let mut k = i;
            loop {
                let b = &mut s.b[k];
                b.x += dx;
                b.y += dy;
                let into = mul(b.vx, nx) + mul(b.vy, ny);
                if into < 0 {
                    b.vx -= mul(into, nx);
                    b.vy -= mul(into, ny);
                }
                let shut = if back { k > 0 && s.shut[k - 1] } else { k < s.shut.len() && s.shut[k] };
                let next = if back { k.wrapping_sub(1) } else { k + 1 };
                if !shut {
                    break;
                }
                k = next;
            }
            turned(s, i as i32);
        }
    }
}
/// Throws the free part up by `up` and to the side, cm/s in 16.16: most what is furthest from the ground or from both hands
pub(crate) fn toss(s: &mut Spring, up: i32, side: i32) {
    let bow = s.palms || size_of(s.b[0].x - s.b[LINKS as usize].x) > 114688;
    let first = s.b[0].y < s.b[LINKS as usize].y;
    for i in 0..BARS {
        let k = (if first { i } else { LINKS - i } * 65536) / LINKS;
        let k = if bow { 4 * mul(k, 65536 - k) } else { k };
        let b = &mut s.b[i as usize];
        b.vx += mul(side, k);
        b.vy += mul(up, k);
    }
    s.still = 0;
    s.same = 0;
}
/// The furthest that any coil went since `old`
pub(crate) fn went(s: &Spring, old: &[Bar; 13]) -> i32 {
    s.b.iter().zip(old).map(|(a, b)| size_of(a.x - b.x).max(size_of(a.y - b.y))).max().unwrap_or(0)
}
