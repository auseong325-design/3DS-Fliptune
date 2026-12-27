// SPDX-License-Identifier: GPL-3.0-only
//! Damages a file where it hurts: sizes, counts, offsets, order, ends, and two formats in one.
use ft_base::{crc32, Rng};

/// Places where the structure of a file is: words of four letters, and the known beginnings of pages, frames and tags.
fn places(b: &[u8]) -> Vec<usize> {
    let letters = |w: &[u8]| w.iter().all(|c| c.is_ascii_alphanumeric() || b" _-+".contains(c));
    let known = |w: &[u8]| {
        matches!(w, b"OggS" | b"fLaC" | b"Xing" | b"Info" | b"APET" | b"LYRI" | b"wvpk" | b"ID3\x03" | b"ID3\x04")
    };
    let mut all = Vec::new();
    for (i, w) in b.windows(4).enumerate() {
        // letters inside of compressed sound are chance: behind the first 64 KB only what is known counts
        if known(w) || (i < 1 << 16 || i + (1 << 16) > b.len()) && letters(w) && w[0].is_ascii_alphabetic() {
            all.push(i);
        }
        if all.len() >= 4000 {
            break;
        }
    }
    all
}
fn odd(r: &mut Rng, len: usize) -> u64 {
    let n = len as u64;
    let near = r.below(33) as u64;
    match r.below(16) {
        0 => 0,
        1 => 1,
        2 => near,
        3 => n,
        4 => n + near,
        5 => n.saturating_sub(near),
        6 => 0x7FFF_FFFF,
        7 => 0x8000_0000 + near,
        8 => 0xFFFF_FFFF,
        9 => 0xFFFF_FFFF - near,
        10 => 0xFFFF,
        11 => u64::MAX,
        12 => u64::MAX >> 1,
        13 => 1 << r.below(64),
        14 => (1 << r.below(64)) - 1,
        _ => r.next().into(),
    }
}
fn put(b: &mut [u8], at: usize, v: u64, width: usize, big: bool) {
    let bytes = if big { (v << (64 - 8 * width as u32)).to_be_bytes() } else { v.to_le_bytes() };
    for (i, x) in bytes.iter().take(width).enumerate() {
        if let Some(b) = b.get_mut(at + i) {
            *b = *x;
        }
    }
}
fn get(b: &[u8], at: usize, width: usize, big: bool) -> u64 {
    let it = (0..width).map(|i| b.get(at + i).copied().unwrap_or(0) as u64);
    if big {
        it.fold(0, |v, x| v << 8 | x)
    } else {
        it.enumerate().fold(0, |v, (i, x)| v | x << (8 * i))
    }
}
fn spot(r: &mut Rng, b: &[u8], places: &[usize]) -> usize {
    let n = b.len().max(1) as u32;
    let at = match r.below(10) {
        0..=3 if !places.is_empty() => {
            // a size or a count stands shortly before or behind the name
            (places[r.below(places.len() as u32) as usize] + r.below(24) as usize).saturating_sub(8)
        }
        0..=6 => {
            let front = 1 << [6, 8, 10, 12, 13][r.below(5) as usize];
            r.below(n.min(front)) as usize
        }
        7 => (n - 1 - r.below(n.min(2048))) as usize,
        _ => r.below(n) as usize,
    };
    at.min(b.len().saturating_sub(1))
}
fn piece(r: &mut Rng, n: usize, from: usize) -> std::ops::Range<usize> {
    let most = [16, 256, 4096, 65536][r.below(4) as usize].min(n - from) as u32;
    from..from + r.below(most.max(1)) as usize
}
/// One change. `other` is a file of another kind.
fn hurt(r: &mut Rng, b: &mut Vec<u8>, other: &[u8], places: &[usize]) {
    if b.is_empty() {
        return;
    }
    let at = spot(r, b, places);
    match r.below(24) {
        0..=2 => b[at] ^= 1 << r.below(8),
        3 => b[at] = r.next() as u8,
        4..=11 => {
            let width = [1, 2, 3, 4, 4, 4, 8][r.below(7) as usize];
            let v = odd(r, b.len() - at);
            put(b, at, v, width, r.below(2) == 0);
        }
        12..=14 => {
            let (width, big) = ([1, 2, 4, 4, 8][r.below(5) as usize], r.below(2) == 0);
            let d = 1 + r.below(16) as u64;
            let v = get(b, at, width, big);
            put(b, at, if r.below(2) == 0 { v.wrapping_add(d) } else { v.wrapping_sub(d) }, width, big);
        }
        15 => {
            let p = piece(r, b.len(), at);
            b.drain(p);
        }
        16 => {
            let p = b[piece(r, b.len(), at)].to_vec();
            let to = spot(r, b, places);
            b.splice(to..to, p);
        }
        17 => {
            let p = b[piece(r, b.len(), at)].to_vec();
            let to = spot(r, b, places);
            for (i, x) in p.into_iter().enumerate() {
                if let Some(b) = b.get_mut(to + i) {
                    *b = x;
                }
            }
        }
        18 => {
            let p = piece(r, b.len(), at);
            let v = [0, 0xFF, 0x20, r.next() as u8][r.below(4) as usize];
            b[p].fill(v);
        }
        19 => {
            let p = piece(r, b.len(), at);
            b[p].iter_mut().for_each(|b| *b = r.next() as u8);
        }
        20 | 21 => b.truncate(at.max(1)),
        22 if !other.is_empty() => {
            let from = r.below(other.len() as u32) as usize;
            b.truncate(at);
            b.extend_from_slice(&other[from..]);
        }
        23 if !other.is_empty() => {
            let p = piece(r, other.len(), 0);
            b.splice(at..at, other[p].iter().copied());
        }
        _ => {
            let to = spot(r, b, places);
            b.swap(at, to);
        }
    }
}
/// Makes the checks of the pages right again, so that what is inside gets read.
fn ogg(b: &mut [u8]) {
    let mut at = 0;
    while let Some(i) = b[at..].windows(4).position(|w| w == b"OggS") {
        let p = at + i;
        at = p + 4;
        let Some(&n) = b.get(p + 26) else { return };
        let Some(lace) = b.get(p + 27..p + 27 + n as usize) else { return };
        let end = p + 27 + n as usize + lace.iter().map(|&x| x as usize).sum::<usize>();
        if end > b.len() {
            return;
        }
        b[p + 22..p + 26].fill(0);
        let sum = b[p..end].iter().fold(0u32, |c, &x| {
            (0..8).fold(c ^ (x as u32) << 24, |c, _| c << 1 ^ if c >> 31 == 1 { 0x04C1_1DB7 } else { 0 })
        });
        b[p + 22..p + 26].copy_from_slice(&sum.to_le_bytes());
    }
}
/// The same for the heads of FLAC frames.
fn flac(b: &mut [u8]) {
    for p in 0..b.len().saturating_sub(16) {
        if b[p] != 0xFF || b[p + 1] & 0xFE != 0xF8 {
            continue;
        }
        let mut n = p + 5 + (b[p + 4].leading_ones() as usize).saturating_sub(1);
        n += match b[p + 2] >> 4 {
            6 => 1,
            7 => 2,
            _ => 0,
        };
        n += match b[p + 2] & 15 {
            12 => 1,
            13 | 14 => 2,
            _ => 0,
        };
        let sum = b[p..n].iter().fold(0u8, |c, &x| (0..8).fold(c ^ x, |c, _| c << 1 ^ if c >> 7 == 1 { 7 } else { 0 }));
        b[n] = sum;
    }
}
pub fn harm(r: &mut Rng, good: &[u8], other: &[u8]) -> Vec<u8> {
    let mut b = good.to_vec();
    let places = places(&b);
    let times = [1, 1, 1, 2, 2, 3, 4, 8, 20][r.below(9) as usize];
    for _ in 0..times {
        hurt(r, &mut b, other, &places);
    }
    b.truncate(8 << 20);
    if r.below(4) > 0 {
        if b.starts_with(b"OggS") {
            ogg(&mut b);
        }
        if b.starts_with(b"fLaC") && b.len() < 1 << 20 {
            flac(&mut b);
        }
    }
    b
}
/// A name for the case that stays the same when the bytes do
pub fn sum(b: &[u8]) -> u32 {
    crc32(0, b)
}
