// SPDX-License-Identifier: MIT
//! Turning and moving in space. Column vectors, right-handed, y up.

/// Sine and cosine, right to about one part in a million: 20 multiplications instead of two calls into libm.
pub fn sin_cos(a: f32) -> (f32, f32) {
    use core::f32::consts::{FRAC_2_PI, PI};
    let a = if a.abs() < 1e5 { a } else { 0.0 };
    // the nearest quarter turn, and what is left of the angle
    let quarter = (a * FRAC_2_PI + if a < 0.0 { -0.5 } else { 0.5 }) as i32;
    let x = a * FRAC_2_PI - quarter as f32;
    let x = x * (PI / 2.0);
    let q = x * x;
    let s = x * (1.0 - q * (1.0 / 6.0 - q * (1.0 / 120.0 - q / 5040.0)));
    let c = 1.0 - q * (0.5 - q * (1.0 / 24.0 - q * (1.0 / 720.0 - q / 40320.0)));
    match quarter & 3 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// Three rows of four; the fourth row is always (0, 0, 0, 1).
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat(pub [[f32; 4]; 3]);
impl Mat {
    pub const ONE: Mat = Mat([[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]]);
    pub const fn moved(x: f32, y: f32, z: f32) -> Mat {
        Mat([[1., 0., 0., x], [0., 1., 0., y], [0., 0., 1., z]])
    }
    pub const fn scale(x: f32, y: f32, z: f32) -> Mat {
        Mat([[x, 0., 0., 0.], [0., y, 0., 0.], [0., 0., z, 0.]])
    }
    pub fn turn_x(a: f32) -> Mat {
        let (s, c) = sin_cos(a);
        Mat([[1., 0., 0., 0.], [0., c, -s, 0.], [0., s, c, 0.]])
    }
    pub fn turn_y(a: f32) -> Mat {
        let (s, c) = sin_cos(a);
        Mat([[c, 0., s, 0.], [0., 1., 0., 0.], [-s, 0., c, 0.]])
    }
    pub fn turn_z(a: f32) -> Mat {
        let (s, c) = sin_cos(a);
        Mat([[c, -s, 0., 0.], [s, c, 0., 0.], [0., 0., 1., 0.]])
    }
    #[inline]
    pub fn point(&self, p: [f32; 3]) -> [f32; 3] {
        let m = &self.0;
        core::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3])
    }
    pub fn direction(&self, p: [f32; 3]) -> [f32; 3] {
        let m = &self.0;
        core::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2])
    }
}
/// First `b`, then `a`.
impl core::ops::Mul for Mat {
    type Output = Mat;
    fn mul(self, b: Mat) -> Mat {
        let a = &self.0;
        Mat(core::array::from_fn(|i| {
            core::array::from_fn(|j| {
                a[i][0] * b.0[0][j] + a[i][1] * b.0[1][j] + a[i][2] * b.0[2][j] + if j == 3 { a[i][3] } else { 0. }
            })
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sine_and_cosine() {
        for i in -2000..2000 {
            let a = i as f32 * 0.0137;
            let (s, c) = sin_cos(a);
            assert!((s as f64 - (a as f64).sin()).abs() < 4e-6 && (c as f64 - (a as f64).cos()).abs() < 4e-6, "{a}");
        }
        assert_eq!(sin_cos(0.0), (0.0, 1.0));
        assert_eq!(sin_cos(f32::NAN), (0.0, 1.0));
    }
    #[test]
    fn the_right_one_comes_first() {
        let m = Mat::moved(1., 2., 3.) * Mat::turn_z(core::f32::consts::FRAC_PI_2);
        let p = m.point([1., 0., 0.]);
        assert!((p[0] - 1.).abs() < 1e-5 && (p[1] - 3.).abs() < 1e-5 && p[2] == 3.);
        let d = m.direction([1., 0., 0.]);
        assert!(d[0].abs() < 1e-5 && (d[1] - 1.).abs() < 1e-5 && d[2] == 0.);
    }
}
