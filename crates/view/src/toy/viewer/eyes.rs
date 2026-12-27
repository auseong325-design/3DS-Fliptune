// SPDX-License-Identifier: MIT
//! Photographs that were taken with two lenses, for the viewer: a file has two pictures, one for each eye. Both are read again
//! from the card for the one that is looked at, larger than the print of it, and beside each other in one texture. Of a photograph
//! that was taken with one lens both eyes get the same.
use super::film::{self, Last};
use alloc::{boxed::Box, format, string::String, vec::Vec};
use ft_base::{files::Source, Files, Res};
use ft_draw::{tiled, Fill, Tex, Upload};
use ft_image::{Fit, Loader, Picture};
use ft_photo::{inspect, Span};

/// Of each eye in points; in the texture that of the right one lies beside that of the left one.
pub const WIDE: usize = 256;
pub const HIGH: usize = 192;
/// The photographs of a disc have the pages before it.
pub const PAGE: Tex = Tex::page(7);
/// So many rows go to the picture chip at once: 32 KB
const ROWS: usize = 64;
const PARTS: usize = 2 * HIGH / ROWS;
/// Bytes that one picture of the sensor may take while it is read
const LIMIT: usize = 2 << 20;

fn dot(p: &Picture, x: usize, y: usize) -> [u8; 3] {
    let i = 3 * (y * p.w as usize + x);
    p.rgb.get(i..i + 3).map_or([0; 3], |c| [c[0], c[1], c[2]])
}
fn packed([r, g, b]: [u8; 3]) -> u16 {
    (r as u16 >> 3) << 11 | (g as u16 >> 2) << 5 | b as u16 >> 3
}
/// The picture of one eye, in steps
struct Reads(Loader);
impl Reads {
    fn new(card: &dyn Files, file: &str, part: Option<Span>, fit: Fit) -> Res<Reads> {
        let src: Box<dyn Source> = card.open(file)?;
        let src = match part {
            Some(p) => p.source(src)?,
            None => src,
        };
        Loader::open(src, fit, LIMIT).map(Reads)
    }
}

/// Both pictures, in strips for the chip: first those of the left eye
pub struct Pair {
    pub strips: Vec<Vec<u8>>,
    /// So many points of its width further to the right an eye finds the nearest things in the right picture; most often below 0
    pub near: f32,
}
/// Where the nearest things are, `Pair::near`: eight by six pieces of the left picture are looked for in the right one.
fn near(a: &Picture, b: &Picture) -> f32 {
    const STEP: usize = 4;
    const PIECE: usize = 8;
    const FAR: i32 = 9;
    let (w, h) = (WIDE / STEP, HIGH / STEP);
    let grey = |p: &Picture| -> Vec<i32> {
        let at = |i: usize| dot(p, i % w * STEP + 1, i / w * STEP + 1);
        (0..w * h).map(at).map(|[r, g, b]| (r as i32 + 2 * g as i32 + b as i32) / 4).collect()
    };
    let (a, b) = (grey(a), grey(b));
    let mut found = Vec::new();
    for by in 0..h / PIECE {
        for bx in 0..w / PIECE {
            let (x, y) = (bx * PIECE, by * PIECE);
            let far = |by: i32| {
                let dots = (0..PIECE * PIECE).map(|i| ((x + i % PIECE) as i32, y + i / PIECE));
                let (sum, n) =
                    dots.filter(|(x, _)| (0..w as i32).contains(&(x + by))).fold((0, 0), |(sum, n), (x, y)| {
                        (sum + (a[y * w + x as usize] - b[y * w + (x + by) as usize]).abs(), n + 1)
                    });
                if n < 40 {
                    i32::MAX
                } else {
                    sum * 64 / n
                }
            };
            let all: Vec<i32> = (-FAR..=FAR).map(far).collect();
            let (k, best) = all.iter().enumerate().min_by_key(|(_, v)| **v).map_or((0, 0), |(k, v)| (k, *v));
            // an empty sky fits everywhere
            let mean = all.iter().filter(|v| **v < i32::MAX).fold((0, 0), |(s, n), v| (s + v / 8, n + 1));
            if mean.0 / mean.1.max(1) * 8 > best * 2 + 300 {
                found.push(k as i32 - FAR);
            }
        }
    }
    found.sort_unstable();
    // one of them may be wrong, so not the very nearest
    found.get(found.len() / 10).map_or(0.0, |v| (*v * STEP as i32) as f32)
}

/// Reads the photograph `file`: asked again as long as it gives `None`. It cannot be read: `Some(None)`
pub fn pair(file: String) -> impl FnMut(&dyn Files) -> Option<Option<Pair>> + Send + 'static {
    const FIT: Fit = Fit { w: WIDE as u16, h: HIGH as u16, fill: true };
    let (mut right, mut reads, mut seen, mut strips) = (None::<Option<Span>>, None, Vec::<Picture>::new(), Vec::new());
    move |card| {
        if seen.len() == 2 {
            if strips.len() < PARTS {
                let k = strips.len();
                let (p, from) = (&seen[k * ROWS / HIGH], k * ROWS % HIGH);
                strips.push(tiled(WIDE, ROWS, |x, y| packed(dot(p, x, from + y))));
                return None;
            }
            let near = near(&seen[0], &seen[1]);
            return Some(Some(Pair { strips: core::mem::take(&mut strips), near }));
        }
        let mut go = || -> Res<()> {
            let Some(right) = right else {
                right = Some(inspect(&mut *card.open(&file)?, false)?.right);
                return Ok(());
            };
            let now = match &mut reads {
                Some(r) => r,
                None => reads.insert(Reads::new(card, &file, right.filter(|_| seen.len() == 1), FIT)?),
            };
            if now.0.step()? {
                if let Some(r) = reads.take() {
                    seen.push(r.0.take()?);
                }
                if right.is_none() {
                    seen.extend(seen.first().cloned());
                }
            }
            Ok(())
        };
        match go() {
            Ok(()) => None,
            Err(_) => Some(None),
        }
    }
}

/// The newest photographs with two pictures that the console itself took: at most `most`, the newest first
fn taken(card: &dyn Files, most: usize) -> Vec<String> {
    let mut folders = Vec::new();
    let _ = card.list("/DCIM", &mut |e| {
        if e.dir && e.name.len() == 8 && e.name.to_ascii_uppercase().ends_with("NIN03") {
            folders.push(String::from(e.name));
        }
        folders.len() < 900
    });
    folders.sort_unstable();
    let mut out = Vec::new();
    // two folders are 200 photographs: whoever has more has seen the older ones in the page of the photographs
    for folder in folders.iter().rev().take(2) {
        let mut names = Vec::new();
        let _ = card.list(&format!("/DCIM/{folder}"), &mut |e| {
            if !e.dir && e.name.to_ascii_uppercase().ends_with(".MPO") {
                names.push(String::from(e.name));
            }
            names.len() < 999
        });
        names.sort_unstable();
        let room = most - out.len();
        out.extend(names.iter().rev().take(room).map(|n| format!("/DCIM/{folder}/{n}")));
    }
    out
}
/// What is on the disc of the photographs: those of the camera in the drawer first, then those that the console took, the newest of
/// each first. Asked again as long as it gives `None`
pub fn disc(most: usize) -> impl FnMut(&dyn Files) -> Option<Vec<Last>> + Send + 'static {
    let (mut kept, mut own, mut all): (Option<Vec<u32>>, Option<Vec<String>>, _) = (None, None, Vec::new());
    let mut reads: Option<(Loader, String)> = None;
    move |card| {
        let Some(left) = &mut kept else {
            kept = Some(film::kept(card));
            return None;
        };
        if all.len() < most {
            if let Some(n) = left.pop() {
                all.extend(Last::read(card, n));
                return None;
            }
            let Some(own) = &mut own else {
                let mut names = taken(card, most - all.len());
                names.reverse();
                own = Some(names);
                return None;
            };
            if let Some((r, date)) = &mut reads {
                match r.step() {
                    Ok(false) => return None,
                    Err(_) => reads = None,
                    Ok(true) => {
                        let date = core::mem::take(date);
                        let picture = reads.take().and_then(|r| r.0.take().ok());
                        if let (Some(p), Some(file)) = (picture, own.pop()) {
                            let dots = film::print(p.w as usize, p.h as usize, |x, y| packed(dot(&p, x, y)));
                            all.push(Last { dots, date, name: String::new(), file });
                        }
                        return None;
                    }
                }
                own.pop();
                return None;
            }
            if let Some(file) = own.last() {
                let open = || {
                    let i = inspect(&mut *card.open(file)?, false)?;
                    let date = i.date.map_or(String::new(), |d| format!("{}. {}. {}", d.year, d.month, d.day));
                    let fit = Fit { w: 256, h: 192, fill: false };
                    Ok::<_, ft_base::Error>((Reads::new(card, file, None, fit)?.0, date))
                };
                match open() {
                    Ok(r) => reads = Some(r),
                    Err(_) => {
                        own.pop();
                    }
                }
                return None;
            }
        }
        Some(core::mem::take(&mut all))
    }
}
/// What is in the texture: the photograph with this number, and how much of it is still to come
#[derive(Default)]
pub struct Seen {
    pub photo: Option<usize>,
    pub near: f32,
    left: Vec<Vec<u8>>,
    made: bool,
    /// 0 to 1, how much of it is seen instead of the small print
    pub there: f32,
}
impl Seen {
    pub fn give(&mut self, photo: usize, pair: Option<Pair>) {
        let (strips, near) = pair.map_or((Vec::new(), 0.0), |p| (p.strips, p.near));
        *self = Seen { photo: Some(photo), near, left: strips, made: self.made, there: -1.0 };
        if self.left.is_empty() {
            // that one could not be read
            self.there = -2.0;
        }
        self.left.reverse();
    }
    /// One strip in each picture of the screen
    pub fn upload(&mut self, out: &mut Vec<Upload>) {
        let Some(tiles) = self.left.pop() else { return };
        if !self.made {
            let (w, h) = (2 * WIDE as u16, WIDE as u16);
            out.push(Upload { tex: PAGE, what: Fill::Make { w, h, clear: false, smooth: true } });
            self.made = true;
        }
        let k = PARTS - 1 - self.left.len();
        let (x, y) = (k * ROWS / HIGH * WIDE, k * ROWS % HIGH);
        let what = Fill::Part { x: x as u16, y: y as u16, w: WIDE as u16, h: ROWS as u16, tiles };
        out.push(Upload { tex: PAGE, what });
        if self.left.is_empty() {
            self.there = 0.0;
        }
    }
    pub fn gone(&mut self, out: &mut Vec<Upload>) {
        if self.made {
            out.push(Upload { tex: PAGE, what: Fill::Drop });
        }
        *self = Seen::default();
    }
    /// Comes up out of the small print. True as long as it changes
    pub fn step(&mut self) -> bool {
        let before = self.there;
        if before >= 0.0 {
            self.there = (before + 0.08).min(1.0);
        }
        before != self.there
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Stripes that nobody can take for each other, further to the left by `by` where `y` is in the lower half
    fn picture(by: i32) -> Picture {
        let mut rgb = Vec::new();
        for i in 0..WIDE * HIGH {
            let (x, y) = ((i % WIDE) as i32, i / WIDE);
            let x = if y > HIGH / 2 { x + by } else { x };
            let v = ((x / 4 * 7919 + (y / 4) as i32 * 104_729) % 251) as u8;
            rgb.extend([v, v.wrapping_mul(3), 255 - v]);
        }
        Picture { w: WIDE as u16, h: HIGH as u16, rgb }
    }
    #[test]
    fn the_nearest_things_are_found() {
        assert_eq!(near(&picture(0), &picture(0)), 0.0);
        assert_eq!(near(&picture(0), &picture(12)), -12.0);
        assert_eq!(near(&picture(0), &picture(24)), -24.0);
    }
    #[test]
    fn one_lens_or_two() {
        let both = include_bytes!("../../../../../art/viewer/card/DCIM/100NIN03/HNI_0001.MPO");
        let start = |b: &[u8]| b.windows(3).rposition(|w| w == [0xFF, 0xD8, 0xFF]).unwrap();
        let card = ft_base::files::Mem::new();
        card.put("/two.mpo", both.to_vec());
        card.put("/one.jpg", both[start(both)..].to_vec());
        card.put("/cut.mpo", both[..40].to_vec());
        let read = |file: &str| {
            let mut pair = pair(file.into());
            (0..2000).find_map(|_| pair(&card)).expect("it comes to an end")
        };
        let eyes = |p: &Pair| (p.strips[..PARTS / 2].concat(), p.strips[PARTS / 2..].concat());
        let two = read("/two.mpo").unwrap();
        let (left, right) = eyes(&two);
        assert!(left != right && two.near != 0.0);
        // both eyes see the one that is there, as large as the others
        let one = read("/one.jpg").unwrap();
        assert!(one.strips.len() == PARTS && one.near == 0.0);
        assert!(eyes(&one) == (right.clone(), right));
        for gone in ["/cut.mpo", "/none.mpo"] {
            assert!(read(gone).is_none(), "{gone}");
        }
    }
}
