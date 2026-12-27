// SPDX-License-Identifier: GPL-3.0-only
//! Print colours and the sample book. The same patterns are used on the sheet and in the PNG.
use super::*;
use crate::paint::stamps::{self, Stamp};
use canvas::{rgb, PAINT};
use edit::Tool;
pub const PENS: [u16; 12] = [
    rgb(255, 250, 225),
    rgb(252, 45, 102),
    rgb(69, 42, 77),
    rgb(255, 170, 192),
    rgb(247, 89, 47),
    rgb(255, 218, 40),
    rgb(132, 231, 148),
    rgb(24, 166, 149),
    rgb(86, 202, 255),
    rgb(48, 95, 229),
    rgb(180, 103, 236),
    rgb(195, 188, 166),
];
const COLOURS: [(u16, u16); 12] = [
    (rgb(253, 139, 171), rgb(255, 233, 219)),
    (rgb(77, 166, 200), rgb(211, 245, 243)),
    (rgb(66, 40, 102), rgb(250, 218, 113)),
    (rgb(202, 53, 46), rgb(251, 232, 191)),
    (rgb(96, 187, 119), rgb(248, 253, 197)),
    (rgb(236, 152, 65), rgb(252, 246, 206)),
    (rgb(27, 27, 33), rgb(230, 229, 220)),
    (rgb(170, 135, 217), rgb(255, 205, 239)),
    (rgb(236, 224, 185), rgb(138, 67, 36)),
    (rgb(55, 183, 185), rgb(238, 246, 207)),
    (rgb(255, 230, 122), rgb(230, 83, 89)),
    (rgb(255, 253, 243), rgb(239, 232, 224)),
];
/// Twelve borders, from punched hearts to the unprinted paper.
pub fn border(n: usize, x: usize, y: usize) -> u16 {
    let (base, print) = COLOURS[n];
    let (i, j) = (x & 15, y & 7);
    let mask = match n {
        0 => [0, 0x36, 0x7f, 0x7f, 0x3e, 0x1c, 8, 0][j] >> (i & 15) & 1 != 0,
        1 => (x + y) % 10 < 4,
        2 => [0, 8, 8, 0x3e, 0x1c, 0x14, 0x22, 0][j] >> i & 1 != 0 || i == 11 && j == 1,
        3 => (x / 4 + y / 4) % 2 == 0,
        4 => (i as i32 - 7).abs() + (j as i32 - 3).abs() < 4,
        5 => (x / 3 + y / 3) % 2 == 0 && (x + y) % 3 != 0,
        6 => (1..=4).contains(&j) && (2..=6).contains(&i),
        7 => (i as i32 - 6).pow(2) + (j as i32 - 3).pow(2) < 7,
        8 => !x.is_multiple_of(4) && y % 4 < 1,
        9 => (x / 2 + y / 2).is_multiple_of(3),
        10 => [0, 4, 14, 31, 14, 4, 0, 0][j] >> i & 1 != 0,
        _ => false,
    };
    if mask {
        print
    } else {
        base
    }
}
pub fn film(n: usize, c: u16) -> u16 {
    if n == 0 {
        return c;
    }
    let (r, g, b) = (c & 31, c >> 5 & 31, c >> 10 & 31);
    let y = (r * 5 + g * 9 + b * 2) >> 4;
    let (r, g, b) = match n {
        1 => (y, y, y),
        2 => (y + 4, y, y * 3 / 4),
        3 => (r + 4, g + 1, b),
        4 => (r, g + 2, b + 4),
        5 => (r + 4, g * 7 / 8, b + 3),
        6 => ((r * 3 + 31) / 4, (g * 3 + 31) / 4, (b * 3 + 31) / 4),
        7 => (r * 3 / 4, g * 3 / 4, b * 3 / 4),
        8 => (r & 28, g & 28, b & 28),
        9 => (y / 2, y + 4, y),
        10 => (31 - r, 31 - g, 31 - b),
        _ => (y + 2, y * 3 / 4, y + 5),
    };
    PAINT | r.min(31) | g.min(31) << 5 | b.min(31) << 10
}
pub fn glitter(n: usize, x: usize, y: usize) -> u16 {
    let u = x.abs_diff(4);
    let v = y.abs_diff(4);
    let ink = match n % 4 {
        0 => u + v <= 2 || u == 0 || v == 0,
        1 => [0, 0x66, 0xff, 0xff, 0x7e, 0x3c, 0x18, 0, 0][y] >> x & 1 != 0,
        2 => u + v < 5 && u + v >= 2,
        _ => u * u + v * v <= 9 || u == v && v == 3,
    };
    if !ink {
        0
    } else if (x == 3 && y == 3) || u + v < 2 {
        PENS[0]
    } else {
        PENS[[5, 1, 8][n / 4]]
    }
}
pub fn sample(tool: Tool, n: usize, x: usize, y: usize, stamps: &[Stamp]) -> u16 {
    let (u, v) = (x as i32 - 16, y as i32 - 16);
    match tool {
        Tool::Sticker => {
            let Some((w, h, p)) = stamps.get(n) else { return 0 };
            // one's own may be larger than its place on the sheet
            let big = *w.max(h);
            let on = |at: i32, side: usize| {
                if big > 32 {
                    (at * big as i32 / 30) + side as i32 / 2
                } else {
                    at + side as i32 / 2
                }
            };
            let (i, j) = (on(u, *w) as usize, on(v, *h) as usize);
            if i < *w && j < *h {
                p[j * w + i]
            } else {
                0
            }
        }
        Tool::Pen | Tool::Text => {
            if n == 11 && tool == Tool::Pen {
                if u.abs() < 10 && v.abs() < 6 {
                    if u > 3 {
                        PENS[3]
                    } else {
                        PENS[8]
                    }
                } else {
                    0
                }
            } else if u * u + v * v <= 110 {
                PENS[n]
            } else if u * u + v * v <= 138 {
                rgb(138, 109, 97)
            } else {
                0
            }
        }
        Tool::Glitter => {
            if u.abs() <= 8 && v.abs() <= 8 {
                glitter(n, (x - 8) / 2, (y - 8) / 2)
            } else {
                0
            }
        }
        Tool::Frame | Tool::Film => {
            if u.abs() > 13 || v.abs() > 11 {
                return 0;
            }
            if tool == Tool::Frame && (u.abs() > 8 || v.abs() > 6) {
                return border(n, x, y);
            }
            let sun = (u - 4) * (u - 4) + (v + 3) * (v + 3) <= 9;
            let c = if sun {
                PENS[5]
            } else if v > u.abs() / 2 {
                PENS[7]
            } else if v > 2 {
                PENS[3]
            } else {
                PENS[8]
            };
            film(if tool == Tool::Film { n } else { 0 }, c)
        }
    }
}
pub fn book() -> Vec<Stamp> {
    stamps::printed().take(24).collect()
}
