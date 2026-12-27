// SPDX-License-Identifier: MIT
//! Files in which a camera keeps what its sensor saw. Nobody develops that here, but every one of them carries finished JPEGs of
//! the same picture for the screen at the back of the camera. They are found by the entries of the file.
use super::*;
use crate::info::Ifd;
use ft_image::Part;

/// What was found: the largest JPEG with its size, one that is enough for a small print, how the camera was held, and when
#[derive(Default)]
pub(crate) struct Found {
    pub large: Option<(Span, u32, u32)>,
    pub small: Option<(Span, u32, u32)>,
    pub orientation: u8,
    pub date: Option<Date>,
}
/// The least width of a small one
const LEAST: u32 = 100;
/// Files say where the next list is; so many of them are followed.
const LISTS: usize = 16;

impl Found {
    pub(super) fn offer(&mut self, src: &mut dyn Source, start: u64, length: u64) {
        if length < 4 || start.checked_add(length).is_none_or(|end| end > src.len()) {
            return;
        }
        let Ok((Kind::Jpeg, w, h)) = ft_image::look(&mut Part(src, start, length)) else { return };
        let this = (Span { start, length }, w, h);
        let area = |f: &Option<(Span, u32, u32)>| f.map_or(0, |(_, w, h)| w * h);
        if w.max(h) > 32768 || w * h > 100_000_000 {
            return;
        }
        if w * h > area(&self.large) {
            self.large = Some(this)
        }
        if w >= LEAST && self.small.is_none_or(|(_, a, b)| w * h < a * b) {
            self.small = Some(this)
        }
    }
}
/// `None`: this is none of these files, nor a TIFF.
pub(crate) fn raw(src: &mut dyn Source) -> Res<Option<Found>> {
    let mut head = [0; 92];
    let n = src.len().min(92) as usize;
    src.read_full(0, &mut head[..n])?;
    let mut found = Found { orientation: 1, ..Default::default() };
    if &head[4..12] == b"ftypcrx " {
        crate::canon::preview(src, &mut found)?;
        return Ok(Some(found));
    }
    if head.starts_with(b"FUJIFILMCCD-RAW ") {
        let word = |at: usize| u32::from_be_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]) as u64;
        found.offer(src, word(84), word(88));
        return Ok(Some(found));
    }
    let little = match &head[..4] {
        b"II*\0" | b"IIU\0" | b"IIRO" | b"IIRS" => true,
        b"MM\0*" | b"MMOR" => false,
        _ => return Ok(None),
    };
    // each with the place from which its own places are counted, when that is not the beginning of the file
    let mut lists: [(u64, u64); LISTS] = [(0, 0); LISTS];
    lists[0].0 = Ifd(&head, little).word(4).ok_or(BAD)? as u64;
    let (mut many, mut k) = (1, 0);
    while k < many {
        let (at, base) = lists[k];
        k += 1;
        let mut add = |at: u64, base: u64| {
            if at > base && many < LISTS {
                lists[many] = (at, base);
                many += 1
            }
        };
        let Ok(d) = list(src, at, little) else { continue };
        let t = Ifd(&d, little);
        let Some(range) = t.entries(0) else { continue };
        if base == 0 {
            add(t.word(range.end).unwrap_or(0) as u64, 0)
        }
        // a JPEG lies in one strip, or it has two entries of its own
        let (mut packed, mut strip, mut jpeg) = (0, [0; 2], [0; 2]);
        for p in range.step_by(12) {
            let field = || Some((t.short(p)?, t.short(p + 2)?, t.word(p + 4)?, t.word(p + 8)?));
            let Some((tag, kind, n, at)) = field() else { continue };
            let v = if kind == 3 { t.short(p + 8).unwrap_or(0) as u64 } else { at as u64 };
            let mut text = [0; 20];
            match (tag, n, base > 0) {
                (259, 1, false) => packed = v,
                (273, 1, false) => strip[0] = v,
                (279, 1, false) => strip[1] = v,
                (513, 1, false) => jpeg[0] = v,
                (514, 1, false) => jpeg[1] = v,
                (274, 1, false) if k == 1 && (1..=8).contains(&v) => found.orientation = v as u8,
                // a Panasonic has it whole in one entry
                (0x2E, 1000.., false) => found.offer(src, v, n as u64),
                (330 | 34665, 1, false) => add(v, 0),
                (330, 2..=8, false) => {
                    let mut all = [0; 32];
                    if src.read_full(v, &mut all[..4 * n]).is_ok() {
                        (0..n).for_each(|k| add(Ifd(&all, little).word(4 * k).unwrap_or(0) as u64, 0))
                    }
                }
                (306 | 36867, 20, false) if src.read_full(v, &mut text).is_ok() => {
                    found.date = crate::info::date(&text).or(found.date)
                }
                // an Olympus keeps it in the notes of its own, and counts from where they begin
                (0x927C, 16.., false) if src.read_full(v, &mut text).is_ok() => {
                    if text.starts_with(b"OLYMPUS\0") {
                        add(v + 12, v)
                    } else if text.starts_with(b"OM SYSTEM\0") {
                        add(v + 16, v)
                    }
                }
                (0x2020, _, true) => add(base + v, base),
                (0x101, 1, true) => jpeg[0] = base + v,
                (0x102, 1, true) => jpeg[1] = v,
                _ => {}
            }
        }
        found.offer(src, jpeg[0], jpeg[1]);
        if matches!(packed, 6 | 7) {
            found.offer(src, strip[0], strip[1])
        }
    }
    Ok(Some(found))
}
/// The entries of a list and where the next one is
fn list(src: &mut dyn Source, at: u64, little: bool) -> Res<Vec<u8>> {
    let mut n = [0; 2];
    src.read_full(at, &mut n)?;
    let n = Ifd(&n, little).short(0).filter(|n| (1..=256).contains(n)).ok_or(BAD)? as usize;
    let mut d = bytes(6 + 12 * n)?;
    // whoever leaves the last four bytes out has no other list
    let there = src.len().saturating_sub(at).min(d.len() as u64) as usize;
    src.read_full(at, &mut d[..there])?;
    Ok(d)
}
