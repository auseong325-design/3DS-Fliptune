// SPDX-License-Identifier: MIT
//! Which points a triangle covers, and how something is mixed with what is there.
use crate::texture::Point;
use ft_draw::Blend;

/// Colour and depth of one screen. Depth as on the chip: 0 far, `u32::MAX >> 8` near.
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<Point>,
    pub depth: Vec<u32>,
    /// Left, top, right, bottom
    pub clip: [i32; 4],
    /// Points filled so far
    pub filled: u64,
}

/// The factors of the picture chip
#[derive(Clone, Copy, PartialEq)]
pub enum Mix {
    Flat(Blend),
    /// ONE, ONE_MINUS_SRC_ALPHA
    Glass,
}

impl Canvas {
    pub fn new(w: usize, h: usize, ground: Point) -> Canvas {
        let full = [0, 0, w as i32, h as i32];
        Canvas { w, h, rgba: vec![ground; w * h], depth: vec![0; w * h], clip: full, filled: 0 }
    }
    /// Calls `each` with the place in memory of every point whose middle lies in the triangle, and the shares of the three
    /// corners there. Corners in 1/16 of a point. A middle right on an edge belongs to the triangle only on its right and lower
    /// edges, so that neighbours share no point and leave none out. (Left and upper ones for the chip, whose screen lies on its
    /// side; seen in the emulator, the console was not asked.)
    pub fn cover(&mut self, p: [[i32; 2]; 3], mut each: impl FnMut(&mut Canvas, usize, [f64; 3])) {
        let p = p.map(|[x, y]| [x as i64, y as i64]);
        let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        if area == 0 {
            return;
        }
        let sign = area.signum();
        let range = |i: usize| (p.iter().map(|c| c[i]).min().unwrap(), p.iter().map(|c| c[i]).max().unwrap());
        let ((x0, x1), (y0, y1)) = (range(0), range(1));
        let first = |v: i64, low: i32| ((v + 8) >> 4).max(low as i64);
        let end = |v: i64, high: i32| ((v + 8) >> 4).min(high as i64);
        let (x0, x1) = (first(x0, self.clip[0]), end(x1, self.clip[2]));
        let (y0, y1) = (first(y0, self.clip[1]), end(y1, self.clip[3]));
        // edge i lies opposite corner i
        let edge: [_; 3] = std::array::from_fn(|i| {
            let (a, b) = (p[(i + 1) % 3], p[(i + 2) % 3]);
            let (dx, dy) = ((b[0] - a[0]) * sign, (b[1] - a[1]) * sign);
            let right_or_low = dy > 0 || dy == 0 && dx < 0;
            (a, dx, dy, if right_or_low { 0 } else { 1 })
        });
        let inv = 1.0 / (area * sign) as f64;
        for y in y0..y1 {
            let cy = 16 * y + 8;
            let mut at = edge.map(|(a, dx, dy, _)| dx * (cy - a[1]) - dy * (16 * x0 + 8 - a[0]));
            for x in x0..x1 {
                if at[0] >= edge[0].3 && at[1] >= edge[1].3 && at[2] >= edge[2].3 {
                    let share = at.map(|v| v as f64 * inv);
                    each(self, y as usize * self.w + x as usize, share);
                }
                for i in 0..3 {
                    at[i] -= edge[i].2 * 16;
                }
            }
        }
    }
    pub fn mix(&mut self, i: usize, s: Point, how: Mix) {
        self.filled += 1;
        let d = &mut self.rgba[i];
        let (a, rest) = (s[3] as u32, 255 - s[3] as u32);
        for k in 0..3 {
            let (sk, dk) = (s[k] as u32, d[k] as u32);
            let v = match how {
                Mix::Flat(Blend::Solid) => sk,
                Mix::Flat(Blend::Alpha) => (sk * a + dk * rest) / 255,
                Mix::Flat(Blend::Add) => (sk * a + dk * 255) / 255,
                // the combiner has already moved the colour towards white by its opacity
                Mix::Flat(Blend::Multiply) => dk * ((sk * a + 255 * rest) / 255) / 255,
                Mix::Glass => (sk * 255 + dk * rest) / 255,
            };
            d[k] = v.min(255) as u8;
        }
    }
}
