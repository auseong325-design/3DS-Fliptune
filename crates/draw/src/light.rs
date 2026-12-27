// SPDX-License-Identifier: MIT
//! Light on solid things, in the numbers of the picture chip. The console and `tools/soft` use the same tables.
use crate::Tex;

/// How a solid thing takes the light: two lights and what is around it, worked out for every point of the screen.
/// Write only what differs: `Look { room: ROOM, ..Look::PAINTED }`.
///
/// In each step the sum stops at 1, so `around` and the two lights together should reach about 1 where both fall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub around: [f32; 3],
    /// Direction towards the light, as the eye sees it: x right, y up, z towards the eye
    pub key: [f32; 3],
    pub key_rgb: [f32; 3],
    pub fill: [f32; 3],
    pub fill_rgb: [f32; 3],
    /// Strength and tightness (Phong) of the bright spot. Vertex opacity scales it, so one mesh can be paper and metal.
    pub shine: f32,
    pub power: f32,
    /// The room mirrored in glossy parts: a texture seen by direction, and how strong. The picture is that of a mirror ball: a
    /// surface that faces the eye shows its middle, one that faces right, left, up or down shows that edge.
    pub room: Tex,
    pub mirror: f32,
    /// How much of the mirror is left where a surface faces the eye, 0 to 1. The rest comes towards the rims, as on lacquer
    /// (0.1) and glass (0.05); metal mirrors everywhere (1).
    pub facing: f32,
}
/// The same as the picture chip wants it
pub struct Chip {
    /// Red, green, blue. `key` and `fill`: diffuse; `spot`: specular 0 of the key light
    pub around: [u8; 3],
    pub key: [u8; 3],
    pub fill: [u8; 3],
    pub spot: [u8; 3],
    /// Contents of two `C3D_LightLut`: how bright the spot is by N.H (LUT D0), how much is mirrored by N.V (LUT FR)
    pub highlight: [u32; 256],
    pub mirror: [u32; 256],
}

impl Look {
    /// The hand-painted models of the toys
    pub const PAINTED: Look = Look {
        around: [0.35, 0.36, 0.38],
        key: [-0.42, 0.74, 0.62],
        key_rgb: [0.74, 0.69, 0.60],
        fill: [0.78, 0.05, 0.55],
        fill_rgb: [0.13, 0.17, 0.25],
        shine: 0.3,
        power: 30.0,
        room: Tex::NONE,
        mirror: 1.0,
        facing: 0.08,
    };
    /// All of it. Keep the result for as long as the look stays the same.
    pub fn chip(&self) -> Chip {
        let ([around, key, fill, spot], [highlight, mirror]) = (self.colours(), self.tables());
        Chip { around, key, fill, spot, highlight, mirror }
    }
    /// `around`, `key`, `fill` and `spot` of the chip
    pub fn colours(&self) -> [[u8; 3]; 4] {
        let rgb = |c: [f32; 3], k: f32| c.map(|v| (v * k * 255.0 + 0.5) as u8);
        [rgb(self.around, 1.0), rgb(self.key_rgb, 1.0), rgb(self.fill_rgb, 1.0), rgb(self.key_rgb, self.shine)]
    }
    /// `highlight` and `mirror` of the chip: the part that takes the time, estimated 25,000 steps of the processor
    pub fn tables(&self) -> [[u32; 256]; 2] {
        let facing = self.facing.clamp(0.0, 1.0);
        let mirror = table(|x| {
            let away = 1.0 - x;
            let q = away * away;
            self.mirror * (facing + (1.0 - facing) * q * q * away)
        });
        [highlight(self.power), mirror]
    }
    /// Both have the same `tables`.
    pub fn same_tables(&self, o: &Look) -> bool {
        (self.power, self.mirror, self.facing) == (o.power, o.mirror, o.facing)
    }
}
impl Default for Look {
    fn default() -> Look {
        Look::PAINTED
    }
}
/// x to this power, for x from 0 to 1. A look needs 257 of them, and `libm::powf` takes some hundred steps for each: with the
/// logarithms at hand the chip gets the same numbers within one of 4096.
fn highlight(power: f32) -> [u32; 256] {
    if !(power > 0.0 && power < 1e6) {
        return table(|x| libm::powf(x, power));
    }
    table(|x| if x > 0.0 { two_to(power * LOG[(x * 256.0) as usize]) } else { 0.0 })
}
/// 2 to a power of 0 or less
fn two_to(y: f32) -> f32 {
    if y < -40.0 {
        return 0.0;
    }
    let whole = y as i32 - 1;
    // 0 to 1, and there 2^x as its series around the middle
    let x = (y - whole as f32 - 0.5) * core::f32::consts::LN_2;
    let e = 1.0 + x * (1.0 + x * (1.0 / 2.0 + x * (1.0 / 6.0 + x * (1.0 / 24.0 + x * (1.0 / 120.0)))));
    e * core::f32::consts::SQRT_2 * f32::from_bits(((whole + 127) as u32) << 23)
}
/// Logarithms to the base 2 of i / 256; the first one is never asked for.
static LOG: [f32; 257] = {
    let (mut log, mut i) = ([0.0; 257], 1);
    while i <= 256 {
        let (mut x, mut whole) = (i as f64 / 256.0, 0.0);
        while x < 1.0 {
            x *= 2.0;
            whole -= 1.0;
        }
        // squared, it goes over 2 or not: the next digit
        let (mut part, mut digit) = (0.0, 0.5);
        while digit > 1e-10 {
            x *= x;
            if x >= 2.0 {
                x /= 2.0;
                part += digit;
            }
            digit /= 2.0;
        }
        log[i] = (whole + part) as f32;
        i += 1;
    }
    log
};
/// 256 steps from 0 to 1: the value in 12 bits, and the way to the next one in 11 bits and a sign (as `LightLut_FromArray`).
fn table(f: impl Fn(f32) -> f32) -> [u32; 256] {
    let mut now = f(0.0);
    core::array::from_fn(|i| {
        let next = f((i + 1) as f32 / 256.0);
        let value = ((now * 4096.0) as u32).min(0xFFF);
        let step = (((next - now).abs() * 2048.0) as u32).min(0x7FF);
        let sign = if next < now { 0x800 } else { 0 };
        now = next;
        value | (step | sign) << 12
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tables() {
        let c = Look { power: 1.0, mirror: 0.5, facing: 0.0, ..Look::PAINTED }.chip();
        // the way to the next one is 8, or a hair less
        assert!([7 << 12, 8 << 12].contains(&c.highlight[0]));
        assert!((2047..=2048).contains(&(c.highlight[128] & 0xFFF)));
        // falls from one half to nothing
        assert_eq!(c.mirror[0] & 0xFFF, 2048);
        assert_eq!(c.mirror[0] >> 23, 1);
        assert_eq!(c.mirror[255] & 0xFFF, 0);
    }
    #[test]
    fn quick_powers() {
        let value = |t: u32| ((t & 0xFFF) as i32, ((t >> 12 & 0x7FF) as i32) * if t >> 23 == 1 { -1 } else { 1 });
        for tenths in 1..4_000 {
            let power = tenths as f32 / 10.0;
            for (quick, exact) in highlight(power).into_iter().zip(table(|x| (x as f64).powf(power as f64) as f32)) {
                let (a, b) = (value(quick), value(exact));
                assert!((a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 1, "{power}: {a:?} {b:?}");
            }
        }
        for i in 0..100_000 {
            let y = i as f32 / -2_500.0;
            assert!((two_to(y) as f64 - (y as f64).exp2()).abs() < 1.0 / 65536.0, "{y}");
        }
        assert_eq!(highlight(0.0), table(|_| 1.0));
    }
}
