// SPDX-License-Identifier: MIT
use super::*;
use alloc::sync::Arc;
use alloc::vec;

fn open(bytes: Vec<u8>, name: &str) -> Res<Box<dyn Demux>> {
    crate::open(Box::new(Arc::new(bytes)), name)
}

fn take(d: &mut dyn Demux) -> Vec<i16> {
    let mut b = vec![0; d.stream().packet_bytes as usize];
    let n = d.next(&mut b).unwrap().unwrap().len;
    b[..n].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect()
}

#[test]
fn disc_nibbles_and_boundary_checks() {
    let mut file = vec![0; 32 * 10];
    for row in file.chunks_exact_mut(32) {
        row[..4].copy_from_slice(&[12, 11, 12, 11]);
        row[4..].fill(0xf1);
    }
    for name in ["disc.dtk", "disc.trk"] {
        let mut d = open(file.clone(), name).unwrap();
        assert_eq!(take(&mut *d), [1, -2].repeat(280));
        assert!(open(file[1..].to_vec(), name).is_err());
        assert!(open(vec![0; 320], name).is_err());
    }
}

fn u32_at(b: &mut [u8], at: usize, value: usize, le: bool) {
    b[at..at + 4].copy_from_slice(&if le { (value as u32).to_le_bytes() } else { (value as u32).to_be_bytes() });
}
fn u16_at(b: &mut [u8], at: usize, value: i32, le: bool) {
    b[at..at + 2].copy_from_slice(&if le { (value as u16).to_le_bytes() } else { (value as u16).to_be_bytes() });
}
fn key(b: &mut [u8], at: usize, value: &[u8]) {
    b[at..at + value.len()].copy_from_slice(value);
}
fn le(b: &mut [u8], at: usize, value: usize) {
    u32_at(b, at, value, true)
}
fn be(b: &mut [u8], at: usize, value: usize) {
    u32_at(b, at, value, false)
}
fn head(b: &mut [u8], p: usize, frames: usize, channel: usize, little: bool) {
    u32_at(b, p, frames * 14, little);
    u32_at(b, p + 4, frames * 16, little);
    u32_at(b, p + 8, 32000, little);
    u32_at(b, p + 24, 2, little);
    u16_at(b, p + 28, 2048, little);
    u16_at(b, p + 64, [11, -17][channel], little);
}

fn sound(frames: usize, ch: usize) -> Vec<u8> {
    let mut v = vec![0; frames * 8];
    for (i, bytes) in v.chunks_mut(8).enumerate() {
        bytes[1..].fill(if (i + ch) % 2 == 0 { 0x11 } else { 0xff });
    }
    v
}
fn weave(l: &[u8], r: &[u8], width: usize) -> Vec<u8> {
    let mut v = Vec::new();
    for (a, b) in l.chunks(width).zip(r.chunks(width)) {
        v.extend(a);
        v.extend(b);
    }
    v
}
fn paired(frames: usize, width: usize) -> Vec<u8> {
    weave(&sound(frames, 0), &sound(frames, 1), width)
}
fn expected(frames: usize, seeds: [i16; 2]) -> Vec<i16> {
    let mut v = Vec::new();
    for i in 0..frames * 14 {
        let n = (i % 28) as i16;
        let x = if n < 14 { n + 1 } else { 27 - n };
        v.extend([seeds[0] + x, seeds[1] - x]);
    }
    v
}
fn pair_in_file(frames: usize, little: bool) -> [Vec<u8>; 2] {
    core::array::from_fn(|c| {
        let mut v = vec![0; 96];
        head(&mut v, 0, frames, c, little);
        v.extend(sound(frames, c));
        v
    })
}

fn check(name: &str, bytes: &[u8], pcm: &[i16], rate: u32) {
    let ext = name.split_once('.').unwrap().1;
    assert!(crate::playable(ext), "{ext}");
    let mut src = Arc::new(bytes.to_vec());
    let i = crate::probe(&mut src, name).unwrap_or_else(|e| panic!("{name} probe {e:?}"));
    assert_eq!((i.rate, i.channels), (rate, 2), "{name}");
    let mut d = crate::open(Box::new(src), name).unwrap_or_else(|e| panic!("{name} open {e:?}"));
    assert_eq!(d.stream().length() as usize * 2, pcm.len(), "{name}");
    let mut pos = 0;
    while pos < pcm.len() {
        let actual = take(&mut *d);
        let end = pos + actual.len();
        if let Some((i, (left, right))) = actual.iter().zip(&pcm[pos..end]).enumerate().find(|(_, (a, b))| a != b) {
            panic!("{name} at {}: {left} != {right}", pos + i);
        }
        pos = end;
    }
    assert!(d.next(&mut [0; 4]).unwrap().is_none());
    for goal in [pcm.len() / 2 - 1, 0, 1, pcm.len() / 4] {
        let start = 2 * d.seek(goal as u64).unwrap() as usize;
        let around = take(&mut *d);
        assert!(start <= 2 * goal && 2 * goal < start + around.len());
        assert_eq!(around, pcm[start..start + around.len()], "seek {name} {goal}");
    }
    assert!(open(bytes[..bytes.len() - 1].to_vec(), name).is_err(), "truncated {name}");
}

#[test]
fn separate_channels_and_shared_headers() {
    let frames = 3;
    let pcm = expected(frames, [11, -17]);
    let [left, right] = pair_in_file(frames, false);
    let [l, r] = pair_in_file(frames, true);
    let pair = [left.clone(), right].concat();
    let little = [l.clone(), r].concat();
    check("song.ddsp", &pair, &pcm, 32000);
    let mut d = open(pair.clone(), "dual.dsp").unwrap();
    assert_eq!(take(&mut *d), pcm);
    check("song.switch_audio", &little, &pcm, 32000);
    let mut mono = open(l, "mono.switch_audio").unwrap();
    assert_eq!(mono.stream().channels, 1);
    assert_eq!(take(&mut *mono), pcm.iter().step_by(2).copied().collect::<Vec<_>>());
    let mut bad = pair.clone();
    be(&mut bad, left.len() + 8, 44100);
    assert!(open(bad, "mismatch.ddsp").is_err());

    let mut b = vec![0; 32];
    be(&mut b, 0, 32);
    be(&mut b, 4, 32 + left.len());
    be(&mut b, 8, left.len());
    be(&mut b, 12, left.len());
    b.extend(&pair);
    check("song.wsd", &b, &pcm, 32000);
    b[..32].fill(0);
    key(&mut b, 0, b"DSPW");
    be(&mut b, 8, 32 + pair.len());
    be(&mut b, 24, 2);
    check("song.dspw", &b, &pcm, 32000);
    b.extend(b"mrkr\0\0\0\0tIME");
    b.extend([0; 12]);
    let n = b.len();
    be(&mut b, 8, n);
    check("markers.dspw", &b, &pcm, 32000);

    let mut b = vec![0; 28];
    key(&mut b, 0, b"ADPX");
    le(&mut b, 4, left.len());
    le(&mut b, 8, left.len());
    b.extend(&little);
    check("planes.adpcmx", &b, &pcm, 32000);
    b[..28].fill(0);
    le(&mut b, 0, 2);
    le(&mut b, 4, 28);
    le(&mut b, 8, left.len());
    le(&mut b, 12, 28 + left.len());
    le(&mut b, 16, left.len());
    check("song.mcadpcm", &b, &pcm, 32000);
    le(&mut b, 12, 17);
    assert!(open(b, "overlap.mcadpcm").is_err());

    let frames = 0xf000 / 8 + 3;
    let mut b = vec![0; 96];
    head(&mut b, 0, frames * 2, 0, false);
    b.extend(paired(frames, 0xf000));
    let pcm = expected(frames, [11, 11]);
    for e in ["test.ste", "test.mpdsp"] {
        check(e, &b, &pcm, 32000);
    }
}

#[test]
fn block_geometry_and_short_last_block() {
    for (name, p, width, little) in [
        ("test.mdsp", 0, 16, false),
        ("test.itl", 0, 0x23c0, false),
        ("test.lstm", 0x40, 32, false),
        ("test.iadp", 32, 32, false),
        ("test.was", 32, 32, false),
        ("test.isws", 32, 32, false),
        ("test.ndp", 24, 4, false),
        ("test.adpcmx", 16, 8, true),
    ] {
        let frames = 27;
        let mut b = vec![0; p + 192];
        head(&mut b, p, frames, 0, little);
        head(&mut b, p + 96, frames, 1, little);
        match name {
            "test.mdsp" => {
                u16_at(&mut b, 74, 2, false);
                u16_at(&mut b, 76, 2, false);
            }
            "test.iadp" => {
                key(&mut b, 0, b"iadp");
                be(&mut b, 4, 2);
                be(&mut b, 8, width);
                be(&mut b, 28, p + 192);
            }
            "test.was" | "test.isws" => {
                key(&mut b, 0, b"iSWS");
                be(&mut b, 4, p - 8);
                be(&mut b, 8, 2);
                be(&mut b, 16, width);
            }
            "test.ndp" => {
                key(&mut b, 0, b"NDP\0");
                le(&mut b, 8, 192 + frames * 16);
                le(&mut b, 16, 2);
            }
            "test.adpcmx" => {
                key(&mut b, 0, b"ADPY");
                u16_at(&mut b, 6, 2, true);
            }
            "test.lstm" => {
                b[0] = 2;
                be(&mut b, 4, 2);
                be(&mut b, 8, width - 1);
            }
            _ => (),
        }
        b.extend(paired(frames, width));
        check(name, &b, &expected(frames, [11, -17]), 32000);
        b[p + 62] = 1;
        assert!(open(b, name).is_err(), "{name} predictor");
    }
    for (name, step, frames) in [("first.kwa", 112, 29), ("first.itl", 0x10000, 0x10000 / 8 + 5)] {
        let mut b = vec![];
        if name.ends_with("kwa") {
            b.resize(32, 0);
            be(&mut b, 0, 3);
            be(&mut b, 4, 2);
            be(&mut b, 12, step);
        }
        let [l, r] = pair_in_file(frames, false);
        b.extend(weave(&l, &r, step));
        check(name, &b, &expected(frames, [11, -17]), 32000);
    }
}

#[test]
fn ds_frame_histories_and_loops() {
    let blocks = 1100;
    let mut f = vec![0; 0x100];
    key(&mut f, 0, b"sadl");
    f[0x32] = 2;
    f[0x33] = 0x74;
    le(&mut f, 0x40, 0x100 + 32 * blocks);
    le(&mut f, 0x48, 0x100);
    u16_at(&mut f, 0x80, 100, true);
    u16_at(&mut f, 0x84, -100, true);
    let mut pcm = Vec::new();
    for j in 0..blocks {
        f.extend([0x11; 16]);
        f.extend([0x99; 16]);
        for i in 0..32 {
            let x = (101 + i + j * 32) as i32;
            pcm.extend([x.min(32767) as i16, (-x).max(-32768) as i16]);
        }
    }
    check("test.sad", &f, &pcm, 32728);
    f[0x82] = 89;
    assert!(open(f.clone(), "bad.sadl").is_err());
    f[0x33] = 0xb2;
    for row in f[0x100..].chunks_exact_mut(32) {
        row[..15].fill(0x91);
        row[15] = 0x86;
        row[16..31].fill(0x6e);
        row[31] = 0x86;
    }
    check("test.sadl", &f, &[64, -64].repeat(blocks * 30), 16364);
    f[0x31] = 1;
    le(&mut f, 0x54, 0x120);
    let mut d = open(f.clone(), "archive.sadl").unwrap();
    assert_eq!(d.stream().loop_points(), Some((30, (blocks * 30) as u64)));
    d.seek((blocks * 30 + 5) as u64).unwrap();
    assert_eq!(&take(&mut *d)[..2], &[64, -64]);
    le(&mut f, 0x54, 0x121);
    assert!(open(f, "archive.sadl").is_err());
}

#[test]
fn svag_variants_and_stma_layouts() {
    for snk in [false, true] {
        let mut f = vec![0; if snk { 0x20 } else { 0x800 }];
        key(&mut f, 0, if snk { b"VAGm" } else { b"Svag" });
        le(&mut f, 4, 32);
        le(&mut f, 8, 22050);
        le(&mut f, 12, 2);
        le(&mut f, 16, if snk { 1 } else { 16 });
        for val in [0x11, 0xff] {
            f.extend([12, 0]);
            f.extend([val; 14]);
        }
        check("test.svag", &f, &[1, -1].repeat(28), 22050);
    }
    for (big, bits) in [(true, 4), (false, 4), (false, 16), (true, 16)] {
        let mut f = vec![0; 0x800];
        key(&mut f, 0, if big { b"AMTS" } else { b"STMA" });
        for (i, x) in [8, 32000, bits, 2, 32].into_iter().enumerate() {
            u32_at(&mut f, 8 + i * 4, x, !big);
        }
        let pcm = match (bits, big) {
            (4, true) => {
                head(&mut f, 32, 2, 0, false);
                head(&mut f, 128, 2, 1, false);
                f.extend(paired(2, 8));
                expected(2, [11, -17])
            }
            (4, false) => {
                f.extend(weave(&[0x19; 16], &[0x91; 16], 8));
                [1, -1, 0, 0].repeat(16)
            }
            _ => {
                f.resize(0x820, 0);
                for i in 0..16 {
                    u16_at(&mut f, 0x800 + 2 * i, i as i32 * 123 - 500, !big);
                }
                (0..16).map(|i| i * 123 - 500).collect()
            }
        };
        check("test.lstm", &f, &pcm, 32000);
    }
}

fn wii(frames: usize) -> Vec<u8> {
    let mut f = vec![0; 0x800];
    key(&mut f, 0, b"WiiBGM\0\0");
    be(&mut f, 16, frames * 14);
    f[0x23] = 2;
    u16_at(&mut f, 0x26, 32000, false);
    for c in 0..2 {
        u16_at(&mut f, 0x5c + c * 96, 2048, false);
    }
    f.extend(paired(frames, 1));
    f
}

fn g1l(a: &[u8], b: &[u8], kind: usize, little: bool) -> Vec<u8> {
    let mut f = vec![0; 36];
    key(&mut f, 0, if little { b"_L1G0000" } else { b"G1L_0000" });
    let second = 36 + a.len();
    for (i, v) in [second + b.len(), 36, kind, 3, second, 36, second].into_iter().enumerate() {
        u32_at(&mut f, 8 + 4 * i, v, little);
    }
    f.extend(a);
    f.extend(b);
    f
}

#[test]
fn g1l_order_and_bounds() {
    let a = wii(2500);
    let b = wii(34);
    check("one.g1l", &a, &expected(2500, [0, 0]), 32000);
    for little in [false, true] {
        let f = g1l(&a, &b, 9, little);
        let t = crate::probe(&mut &f[..], "bank.g1l").unwrap();
        assert_eq!(t.pieces.iter().map(|i| i.ms).collect::<Vec<_>>(), [14, 1093, 14]);
        for (name, n) in [("bank.g1l*1", 34), ("bank.g1l*2", 2500), ("bank.g1l*3", 34)] {
            let mut d = open(f.clone(), name).unwrap();
            assert_eq!(d.stream().length(), n * 14);
            assert_eq!(take(&mut *d), expected(n as usize, [0, 0])[..(n * 14).min(1024) as usize * 2]);
        }
        assert!(open(f.clone(), "bank.g1l*4").is_err());
        assert!(open(f[..f.len() - 1].to_vec(), "bank.g1l*2").is_err());
        let mut f = f.clone();
        u32_at(&mut f, 24, 37, little);
        assert!(open(f, "bank.g1l*2").is_err());
    }
    let mut wave = vec![0; 44];
    key(&mut wave, 0, b"RIFF");
    key(&mut wave, 8, b"WAVEfmt ");
    key(&mut wave, 36, b"data");
    for (i, n) in [(4, 40), (16, 16), (20, 0x00020001), (24, 32000), (28, 128000), (32, 0x00100004), (40, 4)] {
        le(&mut wave, i, n);
    }
    wave.extend([21, 0, 12, 0]);
    let mut d = open(g1l(&wave, &wave, 6, true), "bank.g1l*2").unwrap();
    assert_eq!(take(&mut *d), [21, 12]);
    assert!(open(g1l(&wave, &wave, 10, true), "bank.g1l*2").is_err());
}

fn region(dst: &mut Vec<u8>, tag: &[u8], payload: &[u8], little: bool) {
    let p = dst.len();
    dst.resize(p + 24, 0);
    key(dst, p, tag);
    u32_at(dst, p + if little { 4 } else { 8 }, payload.len(), little);
    dst.extend(payload);
}
#[test]
fn retro_chunks_and_sample_loops() {
    let mut f = vec![0; 16];
    key(&mut f, 0, b"CSMP\0\0\0\x01DATA");
    let [mut blob, _] = pair_in_file(1, false);
    u16_at(&mut blob, 12, 1, false);
    be(&mut blob, 16, 5);
    be(&mut blob, 20, 12);
    be(&mut f, 12, blob.len());
    f.extend(blob);
    let mut d = open(f.clone(), "mono.csmp").unwrap();
    assert_eq!(d.stream().loop_points(), Some((5, 13)));
    assert_eq!(take(&mut *d), (12..25).collect::<Vec<_>>());
    assert_eq!(take(&mut *d), (17..25).collect::<Vec<_>>());
    assert!(d.single_pass().is_err());
    let mut once = open(f.clone(), "mono.csmp").unwrap();
    once.single_pass().unwrap();
    assert_eq!(once.stream().loop_points(), None);
    assert_eq!(once.stream().length(), 14);
    assert_eq!(take(&mut *once), (12..26).collect::<Vec<_>>());
    assert!(once.next(&mut [0; 64]).unwrap().is_none());
    assert_eq!(once.seek(12).unwrap(), 12);
    assert_eq!(take(&mut *once), vec![24, 25]);
    assert!(open(f[..f.len() - 1].to_vec(), "mono.csmp").is_err());

    for (v, ras) in [(10, false), (17, false), (18, false), (31, false), (46, false), (46, true)] {
        let modern = v >= 31;
        let mut f = vec![0; 32];
        key(&mut f, 0, b"RFRM");
        key(&mut f, 20, b"CSMP");
        u32_at(&mut f, 24, v, modern);
        region(&mut f, b"FMTA", if v == 46 { &[0, 0, 2, 0] } else { &[2, 0, 0, 0] }, modern);
        let mut data = Vec::new();
        if modern {
            data.resize(256, 0);
            head(&mut data, 0, 6, 0, true);
            head(&mut data, 128, 6, 1, true);
            if ras {
                let mut desc = [0; 36];
                le(&mut desc, 0, 32);
                le(&mut desc, 8, 28);
                le(&mut desc, 12, 14);
                region(&mut f, b"RAS3", &desc, true);
                data.extend([0xff; 8]);
                data.extend(sound(6, 0)[..8].iter());
                data.extend([0xff; 8]);
                data.extend(sound(6, 1)[..8].iter());
                data.extend(weave(&sound(6, 0)[8..], &sound(6, 1)[8..], 16));
            } else {
                data.extend(paired(6, 48));
            }
        } else {
            if v == 10 {
                data.extend([0; 3]);
            }
            data.extend(pair_in_file(6, v != 10).concat());
        }
        region(&mut f, b"DATA", &data, modern);
        check("game.csmp", &f, &expected(6, [11, -17]), 32000);
        f[0x24..0x2c].fill(255);
        assert!(open(f, "game.csmp").is_err());
    }
}

#[test]
fn bms_requires_an_audio_signature() {
    let mut f = vec![0; 168];
    key(&mut f, 0, b"CWAV\xff\xfe");
    le(&mut f, 16, 2);
    for i in 0..2 {
        le(&mut f, 20 + 12 * i, 0x7000 + i);
        le(&mut f, 24 + 12 * i, 64 + 96 * i);
        le(&mut f, 100 + 8 * i, 20 + 16 * i);
        le(&mut f, 116 + 16 * i, 4 * i);
    }
    key(&mut f, 64, b"INFO");
    le(&mut f, 76, 24000);
    le(&mut f, 84, 4);
    le(&mut f, 92, 2);
    key(&mut f, 160, b"DATA");
    f.extend([1, 2, 3, 4, 255, 254, 253, 252]);
    check("stream.bms", &f, &[256, -256, 512, -512, 768, -768, 1024, -1024], 24000);
    assert!(open(b"#TITLE A\n#ARTIST B\n#BPM 120\n".to_vec(), "rhythm.bms").is_err());
    assert!(open(vec![0; 512], "sequence.bms").is_err());
}

#[test]
fn cache_handles_partial_reads_and_rejects_late_bad_frames() {
    struct Count(Vec<u8>, usize, usize);
    impl Source for Count {
        fn len(&self) -> u64 {
            self.0.len() as u64
        }
        fn read_at(&mut self, p: u64, b: &mut [u8]) -> Res<usize> {
            self.1 += 1;
            let n = b.len().min(self.2);
            (&self.0[..]).read_at(p, &mut b[..n])
        }
    }
    for step in [16384, 7] {
        let mut src = Count(wii(2500), 0, step);
        let (t, mut r) = recordings::parse(&mut src, "one.g1l").unwrap();
        src.1 = 0;
        let mut b = vec![0; t.packet_bytes as usize];
        let mut n = 0;
        while let Some(p) = r.next(&mut src, &t, &mut b).unwrap() {
            n += p.frames;
        }
        assert_eq!(n, 35000);
        if step == 16384 {
            assert!(src.1 <= 9, "{} reads", src.1);
        }
    }
    let mut f = vec![0; 32 * 40];
    for row in f.chunks_exact_mut(32) {
        row[..4].copy_from_slice(&[12; 4]);
    }
    f[20 * 32] = 0x40;
    let mut d = open(f, "bad.dtk").unwrap();
    assert!(d.next(&mut [0; 4096]).is_err());
}
