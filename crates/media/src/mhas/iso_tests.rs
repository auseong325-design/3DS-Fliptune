// SPDX-License-Identifier: MIT
//! Small generated sample tables. Payload bytes exercise packet boundaries,
//! without running the native decoder or requiring an encoder on the host.
use crate::mp4;
use crate::Codec;
use alloc::{boxed::Box, sync::Arc, vec, vec::Vec};
use ft_base::{Error, Source};

const CFG: &[u8] = &[11, 25, 0, 128, 2, 18, 1, 128, 0];
const COUNT: u32 = 100;

fn atom(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut b = ((data.len() + 8) as u32).to_be_bytes().to_vec();
    b.extend_from_slice(kind);
    b.extend_from_slice(data);
    b
}
fn ints(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn source(data: Vec<u8>) -> Box<dyn Source> {
    Box::new(Arc::new(data))
}
fn at(data: &[u8], kind: &[u8; 4]) -> usize {
    data.windows(4).position(|x| x == kind).unwrap() + 4
}

fn make(framed: bool, wide: bool) -> Vec<u8> {
    let mut file = atom(b"ftyp", b"mp42\0\0\0\x01mp42isom");
    let mut offsets = ints(&[0, 2]);
    let mut sizes = ints(&[0, if framed { 0 } else { 2 }, COUNT]);
    for chunk in 0..2 {
        let offset = file.len() + 8;
        if wide {
            offsets.extend((offset as u64).to_be_bytes());
        } else {
            offsets.extend((offset as u32).to_be_bytes());
        }
        let mut media = vec![];
        for i in chunk * 50..(chunk + 1) * 50 {
            let from = media.len();
            if framed {
                if i % 25 == 0 {
                    media.extend([0xc0, 1, 0xa5, 0x28, CFG.len() as u8]);
                    media.extend_from_slice(CFG);
                }
                media.extend([0x48, 2]);
            }
            media.extend([if i % 25 == 0 { 128 } else { 0 }, i as u8]);
            if framed {
                sizes.extend(((media.len() - from) as u32).to_be_bytes());
            }
        }
        file.extend(atom(b"mdat", &media));
        file.extend(atom(b"free", b"gap"));
    }

    let mut e = vec![0; 28];
    e[7] = 1;
    e[24..26].copy_from_slice(&48000u16.to_be_bytes());
    if !framed {
        let mut h = vec![1, 11, 2, 0, CFG.len() as u8];
        h.extend_from_slice(CFG);
        e.extend(atom(b"mhaC", &h));
    }
    let mut desc = ints(&[0, 1]);
    desc.extend(atom(if framed { b"mhm1" } else { b"mha1" }, &e));
    let mut tables = atom(b"stsd", &desc);
    tables.extend(atom(b"stsc", &ints(&[0, 1, 1, 50, 1])));
    tables.extend(atom(b"stts", &ints(&[0, 1, COUNT, 1024])));
    tables.extend(atom(if wide { b"co64" } else { b"stco" }, &offsets));
    tables.extend(atom(b"stsz", &sizes));
    let mut mdia = atom(b"mdhd", &ints(&[0, 0, 0, 48000, COUNT * 1024, 0]));
    mdia.extend(atom(b"hdlr", b"\0\0\0\0\0\0\0\0soun"));
    mdia.extend(atom(b"minf", &atom(b"stbl", &tables)));
    file.extend(atom(b"moov", &atom(b"trak", &atom(b"mdia", &mdia))));
    file
}

#[test]
fn raw_and_in_band_across_chunks() {
    for framed in [false, true] {
        for wide in [false, true] {
            let bytes = make(framed, wide);
            assert!(matches!(mp4::open(source(bytes.clone()), false), Err(Error::TooHeavy)));
            let mut f = mp4::open(source(bytes), true).unwrap();
            let s = f.stream();
            assert_eq!(
                (s.codec, s.rate, s.channels, s.start, s.frames),
                (Codec::Mpegh, 48000, 2, 496, Some(102400 - 496))
            );
            assert_eq!(s.extra, CFG);
            let mut out = [0; 2];
            assert!(matches!(f.next(&mut out[..1]), Err(Error::Short)));
            for i in 0..COUNT {
                let p = f.next(&mut out).unwrap().unwrap();
                assert_eq!((p.at, p.len, p.frames, p.warm_up), (u64::from(i) * 1024, 2, 1024, false));
                assert_eq!(out[1], i as u8);
            }
            assert!(f.next(&mut out).unwrap().is_none());
            for i in [90u64, 4, 57, 99, 1] {
                let k = i.saturating_sub(4) / 25 * 25;
                assert_eq!(f.seek(i * 1024 + 37).unwrap(), k * 1024);
                let p = f.next(&mut out).unwrap().unwrap();
                assert_eq!((p.at, p.warm_up, out), (k * 1024, k < i, [128, k as u8]));
            }
            assert_eq!(f.seek(u64::MAX).unwrap(), 102400);
            assert!(f.next(&mut out).unwrap().is_none());
        }
    }
}

#[test]
fn bad_extents_and_inconsistent_tables() {
    let data = make(true, true);
    for (kind, offset) in [(b"co64", 8), (b"stts", 12), (b"stsc", 16), (b"stsz", 8), (b"stsd", 4)] {
        let mut b = data.clone();
        let p = at(&b, kind) + offset;
        b[p..p + 4].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(mp4::open(source(b), true).is_err(), "{kind:?}");
    }
    let mut b = data;
    let p = at(&b, b"co64") + 8;
    b[p..p + 8].copy_from_slice(&12u64.to_be_bytes());
    assert!(mp4::open(source(b), true).is_err());
    let mut b = make(false, false);
    let p = at(&b, b"mhaC");
    b[p + 2] = 6;
    assert!(mp4::open(source(b), true).is_err());
}
