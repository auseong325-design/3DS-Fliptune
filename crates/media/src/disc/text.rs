// SPDX-License-Identifier: MIT
//! CD-Text as it lies on a disc: packs of 18 bytes, of which 12 are letters. A name goes on in the next pack.
use super::*;
use ft_text::charset::{self, Charset};

#[derive(Default)]
pub(crate) struct Names {
    pub title: String,
    pub artist: String,
    pub genre: String,
    /// Number, title, artist
    pub tracks: Vec<(u16, String, String)>,
}
const TITLE: u8 = 0x80;
const PERFORMER: u8 = 0x81;
const GENRE: u8 = 0x87;
const SIZES: u8 = 0x8F;

/// `size` is 18, or 16 when the sum at the end of each was left out. Only the first language is taken.
pub(crate) fn read(packs: &[u8], size: usize) -> Names {
    let packs = || packs.chunks_exact(size).take(2048).filter(|p| p[3] >> 4 & 7 == 0);
    let set = packs().find(|p| p[0] == SIZES && p[1] == 0).map(|p| p[4]);
    let mut n = Names::default();
    let text = |b: &[u8], wide: bool| match set {
        _ if wide || set == Some(0x80) => charset::decode(b, Charset::Cp932),
        // it says Latin, and it is often something else
        _ => charset::decode(b, charset::guess(b)),
    };
    for kind in [TITLE, PERFORMER, GENRE] {
        let (mut b, mut first, mut wide) = (Vec::new(), None, false);
        for p in packs().filter(|p| p[0] == kind) {
            first.get_or_insert(p[1] & 0x7F);
            wide |= p[3] & 0x80 != 0;
            b.extend_from_slice(&p[4..16]);
        }
        if kind == GENRE {
            // a number comes first
            n.genre = text(b.get(2..).unwrap_or(&[]).split(|&c| c == 0).next().unwrap_or(&[]), false);
            continue;
        }
        let mut last = String::new();
        let mut at = 0;
        for number in first.unwrap_or(0) as u16..100 {
            let Some(rest) = b.get(at..).filter(|r| !r.is_empty()) else { break };
            let end = match wide {
                true => rest.chunks_exact(2).position(|c| c == [0, 0]).map(|i| i * 2),
                false => rest.iter().position(|&c| c == 0),
            };
            let len = end.unwrap_or(rest.len());
            at += len + 1 + wide as usize;
            let mut name = text(&rest[..len], wide);
            // the same as before
            if name == "\t" || name == "\t\t" {
                name = last;
            }
            last = name.clone();
            if name.is_empty() {
                continue;
            }
            if number == 0 {
                *if kind == TITLE { &mut n.title } else { &mut n.artist } = name;
                continue;
            }
            let i = n.tracks.iter().position(|t| t.0 == number).unwrap_or_else(|| {
                n.tracks.push((number, String::new(), String::new()));
                n.tracks.len() - 1
            });
            let t = &mut n.tracks[i];
            *if kind == TITLE { &mut t.1 } else { &mut t.2 } = name;
        }
    }
    n
}

#[test]
fn packs_of_text() {
    let pack = |kind, track, wide: u8, text: &[u8]| {
        let mut p = alloc::vec![kind, track, 0, wide];
        p.extend_from_slice(text);
        p.resize(18, 0);
        p
    };
    let b = [
        pack(TITLE, 0, 0, b"An Album\0Fir"),
        pack(TITLE, 1, 0, b"st Song\0\t\0Th"),
        pack(TITLE, 3, 0, b"ird\0"),
        pack(PERFORMER, 0, 0, b"Some\0\0Guest\0"),
        pack(TITLE, 0, 0x10, b"Other tongue"),
        pack(GENRE, 0, 0, b"\0\x05Jazz\0"),
        pack(SIZES, 0, 0, &[0, 1, 3]),
    ]
    .concat();
    let n = read(&b, 18);
    assert_eq!((&n.title[..], &n.artist[..], &n.genre[..]), ("An Album", "Some", "Jazz"));
    let songs = [(1, "First Song", ""), (2, "First Song", "Guest"), (3, "Third", "")];
    assert_eq!(n.tracks, songs.map(|(i, a, b)| (i, a.into(), b.into())));
    let b = [pack(TITLE, 1, 0x80, b"\x83\x65\x83\x58\x83\x67\0\0\t\t\0\0"), pack(SIZES, 0, 0, &[0x80])].concat();
    assert_eq!(read(&b, 18).tracks[1].1, "テスト");
    let mut r = ft_base::Rng::new(1);
    for _ in 0..2000 {
        let b: Vec<u8> = (0..r.below(400))
            .map(|_| if r.below(3) == 0 { 0x80 + r.below(16) as u8 } else { r.below(4) as u8 })
            .collect();
        read(&b, 16 + 2 * r.below(2) as usize);
    }
}
