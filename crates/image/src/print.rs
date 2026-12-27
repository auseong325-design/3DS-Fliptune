// SPDX-License-Identifier: MIT
//! The last touch before a cover is kept.
use crate::Picture;
use ft_base::{room, Res};

/// Makes a picture clearer that was averaged down, and that the picture chip will draw a little smaller once more: every point
/// gives back a part of what its four neighbours have lent it.
pub fn crisp(p: &mut Picture) -> Res<()> {
    let (w, h) = (3 * p.w as usize, p.h as usize);
    if w == 0 || p.rgb.len() < w * h {
        return Ok(());
    }
    // the row above and this one as they were
    let (mut above, mut here) = (room::zeros(w)?, room::zeros(w)?);
    above.copy_from_slice(&p.rgb[..w]);
    for y in 0..h {
        let (row, rest) = p.rgb[y * w..].split_at_mut(w);
        here.copy_from_slice(row);
        let below = if y + 1 < h { &rest[..w] } else { &here[..] };
        for (i, out) in row.iter_mut().enumerate() {
            let (left, right) = (here[if i < 3 { i } else { i - 3 }], here[if i + 3 < w { i + 3 } else { i }]);
            let round = [left, right, above[i], below[i]].iter().map(|&v| v as i32).sum::<i32>();
            let c = here[i] as i32;
            *out = (c + (((4 * c - round) * 3 + 16) >> 5)).clamp(0, 255) as u8;
        }
        core::mem::swap(&mut above, &mut here);
    }
    Ok(())
}
/// The edge of the cardboard, one point wide. Without it a black cover in a row of others is a hole, and a white one ends nowhere.
pub fn edge(p: &mut Picture) {
    const RUBBED: [i32; 3] = [182, 174, 164];
    let (w, h) = (p.w as usize, p.h as usize);
    for (i, point) in p.rgb.as_chunks_mut::<3>().0.iter_mut().take(w * h).enumerate() {
        let (x, y) = (i % w, i / w);
        if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
            for (v, to) in point.iter_mut().zip(RUBBED) {
                *v = (*v as i32 + (to - *v as i32) * 5 / 16) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 8 x 8: dark on the left, light on the right
    fn step(dark: u8, light: u8) -> Picture {
        let rgb = (0..64).flat_map(|i| [if i % 8 < 4 { dark } else { light }; 3]).collect();
        Picture { w: 8, h: 8, rgb }
    }

    #[test]
    fn clearer_only_where_something_changes() {
        let mut p = step(80, 160);
        crisp(&mut p).unwrap();
        for row in p.rgb.chunks(24) {
            let row: alloc::vec::Vec<_> = row.iter().step_by(3).copied().collect();
            assert_eq!(row, [80, 80, 80, 73, 168, 160, 160, 160]);
        }
        // nothing beyond black and white, and nothing to do for a picture that is none
        let mut p = step(0, 255);
        crisp(&mut p).unwrap();
        assert_eq!(p, step(0, 255));
        for (w, h) in [(0, 0), (1, 1), (9, 9)] {
            let mut p = Picture { w, h, rgb: [7; 3].to_vec() };
            crisp(&mut p).unwrap();
            assert_eq!(p.rgb, [7; 3]);
        }
    }

    #[test]
    fn every_cover_has_an_edge() {
        for (v, rim) in [(0, 51..58), (255, 226..234)] {
            let mut p = step(v, v);
            edge(&mut p);
            for (i, c) in p.rgb.chunks(3).enumerate() {
                let inside = (1..7).contains(&(i % 8)) && (1..7).contains(&(i / 8));
                assert!(if inside { c == [v; 3] } else { c.iter().all(|c| rim.contains(c)) }, "{i}: {c:?}");
            }
        }
        edge(&mut Picture::default());
    }
}
