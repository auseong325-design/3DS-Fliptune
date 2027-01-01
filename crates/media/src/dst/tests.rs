// SPDX-License-Identifier: MIT
use super::*;
use alloc::{sync::Arc, vec};

fn chunk(key: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut raw = key.to_vec();
    raw.extend_from_slice(&(body.len() as u64).to_be_bytes());
    raw.extend_from_slice(body);
    if body.len() & 1 != 0 {
        raw.push(0);
    }
    raw
}

fn dff(frames: &[Vec<u8>], crc: bool, index: bool) -> Vec<u8> {
    let mut form = b"DSD ".to_vec();
    form.extend(chunk(b"FVER", &[1, 5, 0, 0]));
    let mut prop = b"SND ".to_vec();
    prop.extend(chunk(b"FS  ", &2_822_400u32.to_be_bytes()));
    prop.extend(chunk(b"CHNL", b"\0\x02SLFTSRGT"));
    prop.extend(chunk(b"CMPR", b"DST \x03DST"));
    form.extend(chunk(b"PROP", &prop));
    let mut rate = (frames.len() as u32).to_be_bytes().to_vec();
    rate.extend_from_slice(&[0, 75]);
    let mut dst = chunk(b"FRTE", &rate);
    let mut table = Vec::new();
    for (i, raw) in frames.iter().enumerate() {
        let data = 12 + form.len() + 12 + dst.len() + 12;
        table.extend_from_slice(&(data as u64).to_be_bytes());
        table.extend_from_slice(&(raw.len() as u32).to_be_bytes());
        dst.extend(chunk(b"DSTF", raw));
        if crc {
            dst.extend(chunk(b"DSTC", &(i as u32).to_be_bytes()));
        }
    }
    form.extend(chunk(b"DST ", &dst));
    if index {
        form.extend(chunk(b"DSTI", &table));
    }
    chunk(b"FRM8", &form)
}
fn plain(i: u8) -> Vec<u8> {
    let mut raw = vec![i; 1 + 2 * PLANE as usize];
    raw[0] = 0;
    raw
}

#[test]
fn padded_data_crc_index_and_seek() {
    for crc in [false, true] {
        for index in [false, true] {
            let raw = dff(&(0..7).map(plain).collect::<Vec<_>>(), crc, index);
            let info = crate::probe(&mut raw.as_slice(), "dst.dff").unwrap();
            assert_eq!((info.ms, info.channels, info.rate), (93, 2, 352800));
            let mut d = crate::open(Box::new(Arc::new(raw)), "dst.dff").unwrap();
            let t = d.stream();
            assert_eq!(t.codec, Codec::DsdMsbfPlanar);
            assert_eq!(t.extra.as_slice(), if crc { b"DST1\x01" } else { b"DST1\0" });
            assert!(t.new_only());
            let mut buf = vec![0; t.packet_bytes as usize];
            let count = u64::from(PLANE);
            let end = t.length() + u64::from(t.start);
            let mut short = [0u8; 8];
            assert!(d.next(&mut short).is_err());
            for i in [0, 1, 5, 2, 0] {
                let to = (i + 1) * count;
                assert_eq!(d.seek(to).unwrap(), i * count);
                let p = d.next(&mut buf).unwrap().unwrap();
                assert!(p.warm_up);
                assert_eq!((p.at, p.frames, p.len), (i * count, PLANE, 9409 + if crc { 4 } else { 0 }));
                assert_eq!(buf[0], 0);
                assert!(buf[1..9409].iter().all(|&x| x == i as u8));
                if crc {
                    assert_eq!(&buf[9409..9413], &(i as u32).to_be_bytes());
                }
            }
            assert_eq!(d.seek(end - 1).unwrap(), 5 * count);
            for i in [5, 6] {
                let packet = d.next(&mut buf).unwrap().unwrap();
                assert_eq!(packet.at, i * count);
                assert_eq!(buf[1], i as u8);
            }
            assert!(d.next(&mut buf).unwrap().is_none());
            assert_eq!(d.seek(end).unwrap(), 7 * count);
            assert!(d.next(&mut buf).unwrap().is_none());
        }
    }
}

#[test]
fn reject_unsupported_and_broken_frames() {
    let head = vec![plain(1), plain(2), plain(3)];
    let raw = dff(&head, true, true);
    let check = |mut b: &[u8]| crate::dsd::parse(&mut b, None).map(|_| ());
    for id in [b"FRTE", b"DSTC", b"DSTF", b"DSTI", b"CMPR"] {
        let i = raw.windows(4).position(|s| s == id).unwrap();
        let mut bad = raw.clone();
        bad[i + 4] = 0x7f;
        assert!(check(&bad).is_err());
        assert!(check(&raw[..i]).is_err());
    }
    let mut bad = raw.clone();
    let i = bad.windows(4).position(|s| s == b"DSTI").unwrap();
    bad[i + 19] = 0;
    assert!(check(&bad).is_err());
    let mut bad = raw.clone();
    let i = bad.windows(4).position(|s| s == b"FRTE").unwrap();
    bad[i + 17] = 74;
    assert!(check(&bad).is_err());
    for invalid in [vec![0], vec![0, 0], vec![0x80, 1], vec![255, 255], vec![0xff; 16 * 1024 + 1]] {
        assert!(check(&dff(&[invalid], false, false)).is_err());
    }
    // 1111, shared map/filter, two half-probability flags, 128 taps.
    let mut heavy = vec![0; SHARED_BYTES + 1];
    heavy[..2].copy_from_slice(&[0xfc, 0xfe]);
    assert!(matches!(check(&dff(&[heavy.clone()], false, false)), Err(Error::TooHeavy)));
    assert!(matches!(check(&dff(&[plain(0), heavy, plain(1)], true, true)), Err(Error::TooHeavy)));
}

#[test]
fn unindexed_checkpoints_and_variable_headers() {
    // Only the first block needs the full payload for directory inspection.
    // The skipped placeholders check alignment and directory traversal only.
    let mut frames = vec![vec![0xf0, 0, 1]; (STRIDE * 2 + 9) as usize];
    frames[0] = plain(0);
    for i in [STRIDE - 1, STRIDE, STRIDE * 2] {
        frames[i as usize] = plain(i as u8);
    }
    let raw = dff(&frames, false, false);
    let mut d = crate::open(Box::new(Arc::new(raw)), "sample.dff").unwrap();
    let mut buf = vec![0; MAX_FRAME as usize];
    for i in [STRIDE * 2, STRIDE - 1, STRIDE, 0] {
        let at = u64::from(i) * u64::from(PLANE);
        assert_eq!(d.seek(at + u64::from(PLANE)).unwrap(), at);
        assert_eq!(d.next(&mut buf).unwrap().unwrap().at, at);
        assert_eq!(buf[1], i as u8);
    }
}

#[test]
fn unsupported_profile_change_stops_reader() {
    let mut heavy = vec![0; SHARED_BYTES + 1];
    heavy[..2].copy_from_slice(&[0xfc, 0xfe]);
    let raw = dff(&[plain(1), heavy, plain(2)], false, false);
    let mut d = crate::open(Box::new(Arc::new(raw)), "later.dff").unwrap();
    let mut buf = vec![0; MAX_FRAME as usize];
    assert!(d.next(&mut buf).unwrap().is_some());
    assert!(matches!(d.next(&mut buf), Err(Error::TooHeavy)));
}
