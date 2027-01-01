// SPDX-License-Identifier: MIT
use super::*;
use alloc::{sync::Arc, vec};
fn put(b: &mut [u8], p: usize, n: u32) {
    b[p..p + 4].copy_from_slice(&n.to_le_bytes())
}
fn fsb(n: usize) -> Vec<u8> {
    let mut b = vec![0; 60 + 8 * n + 8 * n + 32 * n];
    b[..4].copy_from_slice(b"FSB5");
    put(&mut b, 4, 1);
    put(&mut b, 8, n as u32);
    put(&mut b, 12, n as u32 * 8);
    put(&mut b, 16, n as u32 * 8);
    put(&mut b, 20, n as u32 * 32);
    put(&mut b, 24, 2);
    for k in 0..n {
        put(&mut b, 60 + k * 8, (k as u32) << 7 | 16);
        put(&mut b, 64 + k * 8, 64);
        put(&mut b, 60 + n * 8 + k * 4, ((n + k) * 4) as u32);
        let p = 60 + n * 12 + k * 4;
        b[p..p + 3].copy_from_slice(if k == 0 { b"One" } else { b"Two" });
        b[60 + n * 16 + k * 32] = k as u8;
    }
    b
}
fn riff(payload: &[u8], tag: u16) -> Vec<u8> {
    let mut b = vec![0; 44];
    b[..4].copy_from_slice(b"RIFF");
    put(&mut b, 4, 36 + payload.len() as u32);
    b[8..16].copy_from_slice(b"WAVEfmt ");
    put(&mut b, 16, 16);
    put(&mut b, 20, 65536 + tag as u32);
    put(&mut b, 24, 32000);
    put(&mut b, 28, 64000);
    put(&mut b, 32, if tag == 1 { 2 + 16 * 65536 } else { 36 + 4 * 65536 });
    b[36..40].copy_from_slice(b"data");
    put(&mut b, 40, payload.len() as u32);
    b.extend(payload);
    b
}
fn bnk() -> Vec<u8> {
    let a = riff(&[5, 0, 6, 0], 1);
    let mut b = vec![0; 56];
    b[..4].copy_from_slice(b"BKHD");
    put(&mut b, 4, 8);
    put(&mut b, 8, 120);
    b[16..20].copy_from_slice(b"DIDX");
    put(&mut b, 20, 24);
    put(&mut b, 24, 13);
    put(&mut b, 32, 48);
    put(&mut b, 36, 37);
    put(&mut b, 40, 48);
    put(&mut b, 44, 48);
    b[48..52].copy_from_slice(b"DATA");
    put(&mut b, 52, 96);
    b.extend(&a);
    b.extend(a);
    b
}
fn awb() -> Vec<u8> {
    let a = riff(&[5, 0, 6, 0], 1);
    let mut b = vec![0; 32];
    b[..4].copy_from_slice(b"AFS2");
    b[5] = 4;
    b[6] = 2;
    b[8] = 2;
    b[12] = 16;
    b[20] = 32;
    b[24] = 80;
    b[28] = 128;
    b.extend(&a);
    b.extend(a);
    b
}
#[test]
fn named_and_numbered() {
    for (name, b, title, want) in [("x.fsb", fsb(2), "Two", 1), ("x.bnk", bnk(), "37", 5), ("x.awb", awb(), "", 5)] {
        let mut src = Arc::new(b);
        let i = crate::probe(&mut src, name).unwrap();
        assert_eq!(i.pieces.len(), 2);
        assert_eq!(i.pieces[1].title, title);
        let mut d = crate::open(Box::new(src.clone()), &format!("{name}*2")).unwrap();
        let mut out = [0; 4096];
        d.next(&mut out).unwrap().unwrap();
        assert_eq!(out[0], want);
        assert!(crate::open(Box::new(src), &format!("{name}*3")).is_err())
    }
}
#[test]
fn large() {
    struct Meter(Vec<u8>, usize);
    impl Source for Meter {
        fn len(&self) -> u64 {
            self.0.len() as u64
        }
        fn read_at(&mut self, p: u64, b: &mut [u8]) -> Res<usize> {
            self.1 += 1;
            self.0.as_slice().read_at(p, b)
        }
    }
    let mut s = Meter(fsb(5000), 0);
    let i = crate::probe(&mut s, "x.fsb").unwrap();
    assert_eq!(i.pieces.len(), 5000);
    assert!(s.1 < 32, "{}", s.1);
}
#[test]
fn damage() {
    for (name, b) in [("x.fsb", fsb(2)), ("x.bnk", bnk()), ("x.awb", awb()), ("x.wem", riff(&[0; 36], 2))] {
        mutate(name, &b)
    }
}
pub(super) fn mutate(name: &str, b: &[u8]) {
    let mut v = 123u32;
    for i in 0..1000 {
        let mut a = b.to_vec();
        v = v.wrapping_mul(1664525).wrapping_add(1013904223);
        let p = v as usize % a.len();
        if i % 5 == 0 {
            a.truncate(p)
        } else {
            for j in a[p..].iter_mut().take(i % 4 + 1) {
                *j ^= (v >> 24) as u8
            }
        }
        let mut src = Arc::new(a);
        let _ = crate::probe(&mut src, name);
        if let Ok(mut d) = crate::open(Box::new(src), name) {
            let mut out = [0; 4096];
            let _ = d.next(&mut out);
            let _ = d.seek(11);
            let _ = d.next(&mut out);
        }
    }
}

#[test]
fn xa_interleaved() {
    let mut data = vec![0; 2352 * 8];
    for (j, b) in data.chunks_exact_mut(2352).enumerate() {
        b[1..11].fill(255);
        b[16..20].copy_from_slice(&[1, (j % 2) as u8, 100, 1]);
        b.copy_within(16..20, 20);
        b[24] = j as u8;
    }
    let mut src = Arc::new(data);
    let i = crate::probe(&mut src, "t.str").unwrap();
    assert_eq!(i.pieces.len(), 2);
    let mut d = crate::open(Box::new(src), "t.str*2").unwrap();
    let mut b = [0; 2304];
    for k in [1, 3, 5, 7] {
        d.next(&mut b).unwrap().unwrap();
        assert_eq!(b[0], k)
    }
    assert!(d.next(&mut b).unwrap().is_none());
}
#[test]
fn switch_opus() {
    let mut b = vec![0; 40];
    put(&mut b, 0, 0x80000001);
    b[9] = 2;
    put(&mut b, 12, 48000);
    put(&mut b, 16, 32);
    put(&mut b, 28, 312);
    put(&mut b, 32, 0x80000004);
    put(&mut b, 36, 440);
    for _ in 0..40 {
        b.extend([0, 0, 0, 3, 0, 0, 0, 0, 0xfc, 255, 254])
    }
    mutate("t.lopus", &b);
    let mut d = crate::open(Box::new(Arc::new(b)), "t.opus").unwrap();
    assert_eq!(d.stream().length(), 38088);
    assert_eq!(d.stream().start, 312);
    assert_eq!(d.seek(28000).unwrap(), 3840);
    let mut b = [0; 12];
    let p = d.next(&mut b).unwrap().unwrap();
    assert_eq!((p.len, p.frames, p.at), (3, 960, 3840))
}
#[test]
#[ignore]
fn long_recordings() {
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap());
    for name in [
        "test.idsp",
        "test.hps",
        "test.bns",
        "test.mca",
        "test.ktss",
        "test.ads",
        "test.msf",
        "test.vgs",
        "test.xvag",
        "v3-2.adx",
        "v4-3.adx",
        "v5-4.adx",
        "test.xwb",
        "test.sgd",
        "old3.fsb",
        "old4.fsb",
        "multi.fsb",
        "test.bnk",
        "test.awb",
        "ima.wem",
        "inline.wem",
        "wide.wem",
        "test.lopus",
        "test.nop",
        "opus.wem",
        "opus.ktss",
        "movie.thp",
    ] {
        let b = std::fs::read(root.join(name)).unwrap();
        mutate(name, &b);
    }
}

// A UTF table with one row. Each entry holds the value, the name, and any variable-sized bytes.
fn utf(fields: &[(&str, u8, &[u8])]) -> Vec<u8> {
    let mut desc = Vec::new();
    let mut row = Vec::new();
    let mut labels = Vec::new();
    let mut data = Vec::new();
    let be = |n: usize| (n as u32).to_be_bytes();
    for &(key, kind, v) in fields {
        desc.push(0x50 | kind);
        desc.extend(be(labels.len()));
        labels.extend_from_slice(key.as_bytes());
        labels.push(0);
        match kind {
            11 => {
                row.extend(be(data.len()));
                row.extend(be(v.len()));
                data.extend_from_slice(v)
            }
            10 => {
                row.extend(be(labels.len()));
                labels.extend_from_slice(v);
                labels.push(0)
            }
            _ => row.extend_from_slice(v),
        }
    }
    let r = 24 + desc.len();
    let names = r + row.len();
    let at = names + labels.len();
    let mut b = b"@UTF".to_vec();
    for x in [at + data.len(), r, names, at, 0, fields.len() * 65536 + row.len(), 1] {
        b.extend(be(x))
    }
    b.extend(desc);
    b.extend(row);
    b.extend(labels);
    b.extend(data);
    b
}
#[test]
fn acb_uses_ids_not_the_order_of_cues() {
    let mut sound = awb();
    sound[16..20].copy_from_slice(&[32, 0, 9, 0]);
    let names = utf(&[("CueIndex", 2, &[0, 0]), ("CueName", 10, b"Spring")]);
    let cues = utf(&[("ReferenceType", 0, &[2]), ("ReferenceIndex", 2, &[0, 0])]);
    let synth = utf(&[("ReferenceItems", 11, &[0, 1, 0, 0])]);
    let waves = utf(&[("MemoryAwbId", 2, &[0, 9])]);
    let b = utf(&[
        ("AwbFile", 11, &sound),
        ("CueNameTable", 11, &names),
        ("CueTable", 11, &cues),
        ("SynthTable", 11, &synth),
        ("WaveformTable", 11, &waves),
    ]);
    let mut src = Arc::new(b.clone());
    let info = crate::probe(&mut src, "set.acb").unwrap();
    assert_eq!(info.pieces[1].title, "Spring");
    let mut d = crate::open(Box::new(src), "set.acb*2").unwrap();
    let mut out = [0; 128];
    d.next(&mut out).unwrap().unwrap();
    assert_eq!(out[0], 5);
    mutate("set.acb", &b)
}

#[test]
fn named_archive_stream() {
    let mut b = vec![0; 600];
    b[..4].copy_from_slice(b"CSAR");
    b[4..6].copy_from_slice(&[255, 254]);
    b[16] = 3;
    for (j, (key, at, len)) in [(b"STRG", 64, 64), (b"INFO", 128, 176), (b"FILE", 304, 296)].into_iter().enumerate() {
        put(&mut b, 24 + j * 12, at);
        put(&mut b, 28 + j * 12, len);
        b[at as usize..at as usize + 4].copy_from_slice(key);
        put(&mut b, at as usize + 4, len)
    }
    for (p, v) in [
        (76, 16),
        (88, 1),
        (96, 16),
        (100, 6),
        (136, 0x2100),
        (140, 64),
        (184, 0x2106),
        (188, 108),
        (200, 1),
        (208, 12),
        (232, 1),
        (244, 1),
        (252, 12),
        (256, 0x220c),
        (260, 8),
        (268, 8),
        (272, 280),
    ] {
        put(&mut b, p, v)
    }
    b[104..109].copy_from_slice(b"Intro");
    let a = &mut b[320..];
    a[..4].copy_from_slice(b"CSTM");
    a[4..6].copy_from_slice(&[255, 254]);
    a[16] = 2;
    a[21] = 64;
    a[24] = 64;
    a[32] = 2;
    a[33] = 64;
    a[37] = 1;
    a[64..68].copy_from_slice(b"INFO");
    a[76] = 32;
    a[104..108].copy_from_slice(&[1, 0, 1, 0]);
    put(a, 108, 32000);
    a[116] = 4;
    a[120] = 1;
    a[124] = 8;
    a[128] = 4;
    a[140] = 8;
    a[256..260].copy_from_slice(b"DATA");
    a[264] = 7;
    let mut src = Arc::new(b.clone());
    let info = crate::probe(&mut src, "one.bcsar").unwrap();
    assert_eq!(info.title, "Intro");
    let mut d = crate::open(Box::new(src), "one.bcsar").unwrap();
    let mut out = [0; 128];
    d.next(&mut out).unwrap().unwrap();
    assert_eq!(out[0], 7);
    mutate("one.bcsar", &b)
}

#[test]
fn packages_by_header() {
    let bank = fsb(2);
    let mut fev = vec![0; 64];
    fev[..4].copy_from_slice(b"RIFF");
    put(&mut fev, 4, 56 + bank.len() as u32);
    fev[8..16].copy_from_slice(b"FEV FMT ");
    put(&mut fev, 16, 4);
    put(&mut fev, 20, 41);
    fev[24..28].copy_from_slice(b"LIST");
    put(&mut fev, 28, 32);
    fev[32..40].copy_from_slice(b"PROJBNKI");
    fev[44..48].copy_from_slice(b"SNDH");
    put(&mut fev, 48, 12);
    put(&mut fev, 56, 64);
    put(&mut fev, 60, bank.len() as u32);
    fev.extend(bank);
    let a = riff(&[5, 0, 6, 0], 1);
    let mut pck = vec![0; 72];
    pck[..4].copy_from_slice(b"AKPK");
    put(&mut pck, 4, 64);
    put(&mut pck, 8, 1);
    put(&mut pck, 20, 44);
    put(&mut pck, 28, 2);
    let mut afs = vec![0; 32];
    afs[..4].copy_from_slice(b"AFS\0");
    put(&mut afs, 4, 2);
    for j in 0..2 {
        let q = 32 + j * 20;
        put(&mut pck, q, 45 + j as u32);
        put(&mut pck, q + 4, 1);
        put(&mut pck, q + 8, a.len() as u32);
        let at = pck.len() as u32;
        put(&mut pck, q + 12, at);
        pck.extend(&a);
        let at = afs.len() as u32;
        put(&mut afs, 8 + j * 8, at);
        put(&mut afs, 12 + j * 8, a.len() as u32);
        afs.extend(&a);
    }
    for (name, b, title, want) in [("x.bank", fev, "Two", 1), ("x.pck", pck, "46", 5), ("x.afs", afs, "", 5)] {
        assert!(!known(b"unrelated file", name));
        let mut src = Arc::new(b.clone());
        assert_eq!(crate::probe(&mut src, name).unwrap().pieces[1].title, title);
        let mut d = crate::open(Box::new(src), &format!("{name}*2")).unwrap();
        let mut out = [0; 4096];
        d.next(&mut out).unwrap().unwrap();
        assert_eq!(out[0], want);
        mutate(name, &b)
    }
}

#[test]
fn repeated_sar_ids_use_first_nonempty_label_for_each_reference() {
    let mut b = vec![0u8; 4096];
    put(&mut b, 4, 64);
    put(&mut b, 64, 40);
    put(&mut b, 2052, 32);
    put(&mut b, 2080, 40);
    for row in 0..40 {
        let item = 400 + row * 32;
        put(&mut b, 72 + 8 * row, (item - 64) as u32);
        put(&mut b, item, 42);
        put(&mut b, item + 20, 1);
        put(&mut b, item + 24, row as u32);
        put(&mut b, 2088 + 12 * row, 600 + row as u32 * 8);
        put(&mut b, 2092 + 12 * row, 8);
        if row != 0 {
            b[2680 + row * 8] = b'A' + row as u8;
        }
    }
    let mut src = &b[..];
    let mut h = Head { w: Window::new(&mut src, 512), big: false };
    let mut names = sound_names(&mut h, 0, 2048, b.len() as u64, false).unwrap();
    let mut list = List { info: Info::default(), first: None, want: 0, count: 0, other: None };
    for i in 0..2 {
        list.add(&h, Item { at: 0, len: 32, ..Default::default() }, String::new()).unwrap();
        names.assign(&mut h, &mut list, i, 42);
        assert_eq!(list.info.pieces[i].title, "B");
    }
}
