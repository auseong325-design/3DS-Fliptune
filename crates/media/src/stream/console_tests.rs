// SPDX-License-Identifier: MIT
//! Small generated recordings. All sample values and offsets are local to these fixtures.
use super::*;
use alloc::{sync::Arc, vec};

fn be(b: &mut [u8], p: usize, n: u32) {
    b[p..p + 4].copy_from_slice(&n.to_be_bytes());
}
fn le(b: &mut [u8], p: usize, n: u32) {
    b[p..p + 4].copy_from_slice(&n.to_le_bytes());
}
fn open(b: Vec<u8>, name: &str) -> Res<Box<dyn Demux>> {
    crate::open(Box::new(Arc::new(b)), name)
}
fn take(d: &mut dyn Demux) -> Vec<i16> {
    let mut out = [0; 4096];
    let p = d.next(&mut out).unwrap().unwrap();
    out[..p.len].as_chunks::<2>().0.iter().map(|&v| i16::from_le_bytes(v)).collect()
}

fn wave(bns: bool, code: u8) -> Vec<u8> {
    let mut b = vec![0; if bns { 288 } else { 328 }];
    b[..4].copy_from_slice(if bns { b"BNS " } else { b"RWSD" });
    be(&mut b, 4, if bns { 0xfeff0100 } else { 0xfeff0102 });
    for (p, v) in [(8, 288), (12, 0x200002), (16, 32), (20, 32), (24, 64), (28, 224), (36, 32), (68, 224)] {
        be(&mut b, p, v);
    }
    // DATA first, a non-default WAVE offset and a 4-byte prefix after LABL.
    b[32..36].copy_from_slice(b"DATA");
    b[64..68].copy_from_slice(if bns { b"INFO" } else { b"WAVE" });
    let (p, bank) = if bns {
        (72, 40)
    } else {
        be(&mut b, 72, 1);
        be(&mut b, 76, 24);
        b[288..292].copy_from_slice(b"LABL");
        be(&mut b, 292, 16);
        be(&mut b, 108, 4);
        (88, 308)
    };
    b[p..p + 4].copy_from_slice(&[if bns { 0 } else { code }, 1, 2, 0]);
    b[p + 4..p + 6].copy_from_slice(&24000u16.to_be_bytes());
    let extra = if !bns && code == 2 { 2 } else { 0 };
    be(&mut b, p + 8, 1 + extra);
    be(&mut b, p + 12, 3 + extra);
    be(&mut b, p + 16, 28);
    for c in 0..2 {
        let entry = 40 + c * 32;
        let coef = 104 + c * 48;
        let offset = 12 - c * 12;
        be(&mut b, p + 28 + 4 * c, entry as u32);
        be(&mut b, p + entry, offset as u32);
        be(&mut b, p + entry + 4, coef as u32);
        b[p + coef] = 8; // predictor 0 adds the previous sample
        let init = [100i16, -200][c];
        b[p + coef + 36..p + coef + 38].copy_from_slice(&init.to_be_bytes());
        let data = match code {
            0 => [0x81, 2, 3, 0, 0, 0],
            1 => [0x81, 1, 0, 2, 0xff, 0xfd],
            _ => [[0, 0x12, 0x30, 0, 0, 0], [0, 0xfe, 0xd0, 0, 0, 0]][c],
        };
        b[bank + offset..bank + offset + 6].copy_from_slice(&data);
    }
    b
}

#[test]
fn wave_offsets_encodings_and_channel_history() {
    for (name, code, expected) in [
        ("reversed.bns", 2, [101, -201, 103, -203, 106, -206]),
        ("padded.brwsd", 2, [101, -201, 103, -203, 106, -206]),
        ("signed.rwsd", 0, [-32512, -32512, 512, 512, 768, 768]),
        ("signed.BRWSD", 1, [-32511, -32511, 2, 2, -3, -3]),
    ] {
        assert!(crate::playable(&name.split_once('.').unwrap().1.to_ascii_lowercase()));
        let mut d = open(wave(name.ends_with(".bns"), code), name).unwrap();
        assert_eq!(d.stream().loop_points(), Some((1, 3)));
        assert_eq!(take(&mut *d), expected);
        assert_eq!(take(&mut *d), expected[2..]);
    }
    for (at, value) in [(24, 32), (72, 2), (76, 0xffff), (108, 8), (116, 4), (128, 0), (132, 180), (292, 4)] {
        let mut b = wave(false, 2);
        be(&mut b, at, value);
        assert!(open(b, "bad.rwsd").is_err(), "offset {at}");
    }
}

fn nibble(sample: u32) -> u32 {
    sample / 14 * 16 + 2 + sample % 14
}
fn hps(count: usize, back: Option<usize>) -> (Vec<u8>, Vec<i16>, u64) {
    let mut b = vec![0; 128];
    let mut pcm = Vec::new();
    b[..8].copy_from_slice(b" HALPST\0");
    be(&mut b, 8, 32000);
    be(&mut b, 12, 2);
    b[32] = 8; // left adds the previous sample, right adds the one before that
    b[90] = 8;
    let mut link = u32::MAX;
    let mut start = 0;
    for i in 0..count {
        let p = b.len();
        if back == Some(i) {
            link = p as u32;
            start = pcm.len() as u64 / 2;
        }
        let n = [5usize, 29, 17][i % 3];
        let span = n.div_ceil(14) * 8;
        let next = p + 32 + 2 * span + 8; // gap after the two channels
        b.resize(next, 0);
        be(&mut b, p, 2 * span as u32);
        be(&mut b, p + 4, nibble(n as u32 - 1));
        be(&mut b, p + 8, if i + 1 == count { link } else { next as u32 });
        let seed = 25 * (i as i16 + 1);
        b[p + 14..p + 16].copy_from_slice(&seed.to_be_bytes());
        b[p + 22..p + 24].copy_from_slice(&(-seed).to_be_bytes());
        b[p + 24..p + 26].copy_from_slice(&(-seed - 20).to_be_bytes());
        for off in (p + 32..p + 32 + span).step_by(8) {
            b[off + 1..off + 8].fill(0x11);
            b[off + span + 1..off + span + 8].fill(0xff);
        }
        for x in 0..n as i16 {
            pcm.extend([seed + x + 1, -seed - (1 - x % 2) * 20 - x / 2 - 1]);
        }
    }
    for p in [24, 80] {
        be(&mut b, p, nibble(pcm.len() as u32 / 2 - 1));
    }
    (b, pcm, start)
}

#[test]
fn variable_hps_blocks_seek_repeat_and_stop() {
    for (count, back) in [(3, None), (1, Some(0)), (521, Some(329))] {
        let (b, pcm, start) = hps(count, back);
        let end = pcm.len() as u64 / 2;
        let mut d = open(b, "linked.hps").unwrap();
        assert_eq!(d.stream().loop_points(), back.map(|_| (start, end)));
        let to = if back.is_some() { end + 2 } else { end - 7 };
        d.seek(to).unwrap();
        let pos = (if to >= end { start + 2 } else { to }) as usize * 2;
        let got = take(&mut *d);
        assert_eq!(got, pcm[pos..pos + got.len()]);
        d.seek(0).unwrap();
        let mut linear = Vec::new();
        while linear.len() < pcm.len() {
            linear.extend(take(&mut *d));
        }
        assert_eq!(linear, pcm);
        if back.is_some() {
            let got = take(&mut *d);
            assert_eq!(got, pcm[start as usize * 2..][..got.len()]);
        } else {
            assert!(d.next(&mut [0; 4096]).unwrap().is_none());
        }
    }
}
#[test]
fn broken_hps_chains() {
    for (off, v) in [(80, 3), (128, 7), (132, 1), (136, u32::MAX), (136, 129), (192, 130)] {
        let mut b = hps(2, None).0;
        be(&mut b, off, v);
        assert!(open(b, "broken.hps").is_err(), "offset {off}");
    }
}

#[test]
fn ktss_mono_tracks_keep_their_own_interleave() {
    let mut b = vec![0; 224 + 48];
    b[..4].copy_from_slice(b"KTSS");
    for (p, n) in [(4, 272), (32, 0x10002), (36, 192), (40, 0x103), (44, 24000), (48, 28)] {
        le(&mut b, p, n);
    }
    for (j, frame) in b[224..].chunks_exact_mut(8).enumerate() {
        frame[1..].fill(0x11 * (1 + j as u8));
    }
    assert_eq!(crate::probe(&mut Arc::new(b.clone()), "a.ktss").unwrap().pieces.len(), 3);
    for i in 1i16..=3 {
        let mut d = open(b.clone(), &alloc::format!("a.ktss*{i}")).unwrap();
        assert_eq!((d.stream().track_count(), d.stream().channels), (3, 1));
        let values = take(&mut *d);
        assert_eq!(values[..14], [i; 14]);
        assert_eq!(values[14..], [i + 3; 14]);
    }
    assert!(open(b, "a.ktss*4").is_err());
}

#[test]
fn ads_markers_have_to_fit_the_body_and_whole_frames() {
    for (kind, from, to, expected) in [
        (16, 4, 256, Some((112, 7168))),
        (16, 21, 7001, Some((21, 7001))),
        (2, 4, 512, Some((56, 7168))),
        (2, 4, u32::MAX, Some((56, 7168))),
        (16, 4096, u32::MAX, Some((1792, 7168))),
        (1, 5, 1900, Some((5, 1900))),
        (0x80000001, 3, 16, Some((384, 2048))),
        (1, 7, 512, Some((28, 2048))),
        (2, 3, 512, None),
        (16, 3, 101, None),
        (16, u32::MAX, u32::MAX, None),
    ] {
        let mut b = vec![0; 2048 + 8192];
        b[..4].copy_from_slice(b"SShd");
        b[32..36].copy_from_slice(b"SSbd");
        for (p, v) in [(4, 24), (8, kind), (12, 24000), (16, 2), (20, 256), (24, from), (28, to), (36, 8192)] {
            le(&mut b, p, v);
        }
        assert_eq!(open(b, "a.ss2").unwrap().stream().loop_points(), expected, "{kind}/{from}/{to}");
    }
}
