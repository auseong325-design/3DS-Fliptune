// SPDX-License-Identifier: MIT
//! Where the lights of the sky stand: a place on the earth, a time, and a view to the south. Everything is reckoned in the
//! equator system of the year 2000, the one of the star table; a tenth of a degree is a third of a point on the screen.
use ft_base::Date;
use ft_draw::mat::sin_cos;

pub type Vec3 = [f32; 3];
fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn sum(a: Vec3, ka: f32, b: Vec3, kb: f32) -> Vec3 {
    core::array::from_fn(|i| a[i] * ka + b[i] * kb)
}
fn unit(a: Vec3) -> Vec3 {
    let k = 1.0 / libm::sqrtf(dot(a, a)).max(1e-9);
    a.map(|v| v * k)
}
/// Sine and cosine of an angle in degrees, however large
fn turn(degrees: f64) -> (f32, f32) {
    sin_cos((degrees % 360.0) as f32 * (core::f32::consts::PI / 180.0))
}
/// Round the axis of the equator system towards the spring point, from the plane of the earth's way to the equator
fn from_ecliptic([x, y, z]: Vec3) -> Vec3 {
    const S: f32 = 0.397_777;
    const C: f32 = 0.917_482;
    [x, y * C - z * S, y * S + z * C]
}

/// Where the console is. It knows the language, not the place: Seoul, or the middle of its time zone at 40 degrees north.
#[derive(Clone, Copy)]
pub struct Place {
    pub north: f64,
    pub east: f64,
    /// Hours that the clock is ahead of the world's time
    pub ahead: f64,
}
impl Place {
    pub const SEOUL: Place = Place { north: 37.55, east: 126.98, ahead: 9.0 };
    pub const SOMEWHERE: Place = Place { north: 40.0, east: 0.0, ahead: 0.0 };
}

/// Middle of the picture, where the view goes, and its size: points for the angle 1 near the middle
const MID: (f32, f32) = (200.0, 74.0);
const HEIGHT: f64 = 42.0;
const SIZE: f32 = 160.0;

/// The view to the south at one moment
pub struct View {
    /// Centuries since the year 2000 began (at noon)
    century: f64,
    right: Vec3,
    above: Vec3,
    ahead: Vec3,
    /// Straight up from the ground
    pub up: Vec3,
}
impl View {
    pub fn new(date: &Date, place: Place) -> View {
        // days since the first of January 2000, noon; 10957 days lie between 1970 and that day
        let day = date.seconds() as f64 / 86_400.0 - 10_957.5 - place.ahead / 24.0;
        let century = day / 36_525.0;
        let (ts, tc) = turn(280.460_618 + 360.985_647_366_29 * day + place.east);
        let (ps, pc) = turn(place.north);
        let up = [pc * tc, pc * ts, ps];
        let south = [ps * tc, ps * ts, -pc];
        let west = [ts, -tc, 0.0];
        let (hs, hc) = turn(HEIGHT);
        // the axis of the earth has moved since 2000: turn the view back instead of a thousand stars forth
        let back = |v: Vec3| {
            let ((zs, zc), (ns, nc)) = (turn(0.640_616 * century), turn(0.556_753 * century));
            let v = [v[0] * zc + v[1] * zs, v[1] * zc - v[0] * zs, v[2]];
            let v = [v[0] * nc + v[2] * ns, v[1], v[2] * nc - v[0] * ns];
            [v[0] * zc + v[1] * zs, v[1] * zc - v[0] * zs, v[2]]
        };
        View {
            century,
            right: back(west),
            above: back(sum(south, -hs, up, hc)),
            ahead: back(sum(south, hc, up, hs)),
            up: back(up),
        }
    }
    /// Place on the screen; None is behind the eye. Angles stay true everywhere (stereographic), so figures keep their shape.
    pub fn place(&self, v: Vec3) -> Option<(f32, f32)> {
        let far = 1.0 + dot(v, self.ahead);
        if far < 0.4 {
            return None;
        }
        let k = 2.0 * SIZE / far;
        Some((MID.0 + k * dot(v, self.right), MID.1 - k * dot(v, self.above)))
    }
    /// Sine of the height above the ground
    pub fn high(&self, v: Vec3) -> f32 {
        dot(v, self.up)
    }
    /// A planet or the earth, seen from the sun, in distances of the earth
    fn round_sun(&self, p: &[f64; 9]) -> Vec3 {
        let t = self.century;
        let ecc = (p[1]) as f32;
        let around = (p[3] + p[6] * t - p[4] - p[7] * t) % 360.0;
        let mean = around as f32 * (core::f32::consts::PI / 180.0);
        // Kepler: the angle that the mean one belongs to
        let mut a = mean;
        for _ in 0..5 {
            let (s, c) = sin_cos(a);
            a -= (a - ecc * s - mean) / (1.0 - ecc * c);
        }
        let (s, c) = sin_cos(a);
        let (x, y) = (p[0] as f32 * (c - ecc), p[0] as f32 * libm::sqrtf(1.0 - ecc * ecc) * s);
        let ((ws, wc), (is, ic), (ns, nc)) =
            (turn(p[4] + p[7] * t - p[5] - p[8] * t), turn(p[2]), turn(p[5] + p[8] * t));
        let (x, y) = (x * wc - y * ws, x * ws + y * wc);
        [x * nc - y * ic * ns, x * ns + y * ic * nc, y * is]
    }
    /// Direction to the sun
    pub fn sun(&self) -> Vec3 {
        unit(from_ecliptic(self.round_sun(&EARTH).map(|v| -v)))
    }
    /// Direction to a planet, and how bright it is (magnitude)
    pub fn planet(&self, i: usize) -> (Vec3, f32) {
        let (p, bright) = &PLANETS[i];
        let there = self.round_sun(p);
        let v = sum(there, 1.0, self.round_sun(&EARTH), -1.0);
        let far = dot(v, v) * dot(there, there);
        (unit(from_ecliptic(v)), bright + 2.5 * libm::log10f(far))
    }
    /// Direction to the moon from here, not from the middle of the earth: it is near enough to make a difference
    pub fn moon(&self) -> Vec3 {
        let t = self.century;
        let sine = |list: &[(f32, f64, f64)]| list.iter().map(|(k, a, b)| k * turn(a + b * t).0).sum::<f32>();
        let long = 218.32 + 481_267.881 * t + sine(&MOON_LONG) as f64;
        let ((ls, lc), (bs, bc)) = (turn(long - 1.397 * t), turn(sine(&MOON_LAT) as f64));
        unit(sum(from_ecliptic([bc * lc, bc * ls, bs]), 60.3, self.up, -1.0))
    }
}
/// How many planets can be seen without a glass
pub const PLANETS_SEEN: usize = 5;
/// Mean ways round the sun (Standish, JPL, for 1800 to 2050): half axis, eccentricity, tilt, mean longitude, longitude of the
/// nearest point, of the node, and what the last three gain in a century. Degrees. The tiny changes of the others are left out.
const EARTH: [f64; 9] =
    [1.000_002_61, 0.016_711_23, 0.0, 100.464_571_66, 102.937_681_93, 0.0, 35_999.372_449_81, 0.323_273_64, 0.0];
/// Mercury, Venus, Mars, Jupiter, Saturn with their brightness at the distance 1 from the sun and the earth
const PLANETS: [([f64; 9], f32); PLANETS_SEEN] = [
    (
        [
            0.387_099_27,
            0.205_635_93,
            7.004_979,
            252.250_323_5,
            77.457_796_28,
            48.330_765_93,
            149_472.674_111_75,
            0.160_476_89,
            -0.125_340_81,
        ],
        0.0,
    ),
    (
        [
            0.723_335_66,
            0.006_776_72,
            3.394_676,
            181.979_099_5,
            131.602_467_18,
            76.679_842_55,
            58_517.815_387_29,
            0.002_683_29,
            -0.277_694_18,
        ],
        -4.2,
    ),
    (
        [
            1.523_710_34,
            0.093_394_1,
            1.849_691,
            -4.553_432_05,
            -23.943_629_59,
            49.559_538_91,
            19_140.302_684_99,
            0.444_410_88,
            -0.292_573_43,
        ],
        -1.3,
    ),
    (
        [
            5.202_887,
            0.048_386_24,
            1.304_397,
            34.396_440_51,
            14.728_479_83,
            100.473_909_09,
            3_034.746_127_75,
            0.212_526_68,
            0.204_691_06,
        ],
        -9.4,
    ),
    (
        [
            9.536_675_94,
            0.053_861_79,
            2.485_992,
            49.954_244_23,
            92.598_878_31,
            113.662_424_48,
            1_222.493_622_01,
            -0.418_972_16,
            -0.288_677_94,
        ],
        -8.6,
    ),
];
/// The moon to a third of a degree (Astronomical Almanac): degrees, angle, what it gains in a century
const MOON_LONG: [(f32, f64, f64); 6] = [
    (6.29, 135.0, 477_198.87),
    (-1.27, 259.3, -413_335.36),
    (0.66, 235.7, 890_534.22),
    (0.21, 269.9, 954_397.74),
    (-0.19, 357.5, 35_999.05),
    (-0.11, 186.5, 966_404.03),
];
const MOON_LAT: [(f32, f64, f64); 4] =
    [(5.13, 93.3, 483_202.02), (0.28, 228.2, 960_400.89), (-0.28, 318.3, 6_003.15), (-0.17, 217.6, -407_332.21)];
/// A direction of the star system of our galaxy: along the bright band from its middle, and beside it. Degrees
pub fn galaxy(along: f32, beside: f32) -> Vec3 {
    const MIDDLE: Vec3 = [-0.054_876, -0.873_437, -0.483_835];
    const ON: Vec3 = [0.494_109, -0.444_830, 0.746_982];
    const POLE: Vec3 = [-0.867_666, -0.198_076, 0.455_984];
    let ((s, c), (bs, bc)) = (turn(along as f64), turn(beside as f64));
    sum(sum(MIDDLE, c * bc, ON, s * bc), 1.0, POLE, bs)
}
