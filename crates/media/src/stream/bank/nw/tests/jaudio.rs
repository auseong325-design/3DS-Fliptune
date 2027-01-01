// SPDX-License-Identifier: MIT
//! Self-contained, synthetic single-note events and short numeric ramps.
use super::*;

fn be(b: &mut [u8], p: usize, n: u32) {
    put(b, p, n, true);
}
fn tag(b: &mut [u8], p: usize, id: &[u8; 4]) {
    b[p..p + 4].copy_from_slice(id);
}
fn ibnk(ver: u8) -> Vec<u8> {
    let mut b = vec![0; 256];
    tag(&mut b, 0, b"IBNK");
    be(&mut b, 4, if ver == 0 { 256 } else { 248 });
    be(&mut b, 8, 2);
    be(&mut b, 12, ver as u32);
    let (level, vel) = if ver == 0 {
        tag(&mut b, 32, b"BANK");
        be(&mut b, 36 + 4, 80);
        tag(&mut b, 80, b"INST");
        be(&mut b, 120, 1);
        be(&mut b, 124, 144);
        b[144] = 127;
        be(&mut b, 148, 1);
        be(&mut b, 152, 160);
        (88, 160)
    } else {
        tag(&mut b, 32, b"INST");
        be(&mut b, 36, 80);
        be(&mut b, 40, 1);
        tag(&mut b, 44, b"Inst");
        be(&mut b, 56, 1);
        b[60] = 127;
        be(&mut b, 64, 1);
        tag(&mut b, 120, b"LIST");
        be(&mut b, 124, 12);
        be(&mut b, 128, 2);
        be(&mut b, 136, 44);
        (84, 68)
    };
    b[vel] = 127;
    be(&mut b, vel + 4, (3 << 16) | 37);
    for p in [level, level + 4, vel + 8, vel + 12] {
        be(&mut b, p, 1.0f32.to_bits());
    }
    b
}
fn sidecars(version: u8, format: u8) -> Arc<Files> {
    let mut d = vec![0u8; 360];
    tag(&mut d, 0, b"WSYS");
    be(&mut d, 4, 360);
    be(&mut d, 8, 3);
    be(&mut d, 12, 38);
    be(&mut d, 16, 32);
    be(&mut d, 20, 48);
    tag(&mut d, 32, b"WINF");
    be(&mut d, 36, 1);
    be(&mut d, 40, 128);
    tag(&mut d, 48, b"WBCT");
    be(&mut d, 56, 1);
    be(&mut d, 60, 64);
    tag(&mut d, 64, b"SCNE");
    be(&mut d, 76, 96);
    tag(&mut d, 96, b"C-DF");
    be(&mut d, 100, 1);
    be(&mut d, 104, 112);
    be(&mut d, 112, 37);
    d[128..143].copy_from_slice(b"../untrusted.aw");
    be(&mut d, 240, 1);
    be(&mut d, 244, 256);
    d[257] = format;
    d[258] = 60;
    be(&mut d, 260, (RATE as f32).to_bits());
    be(&mut d, 264, 8);
    let mut aw = vec![0; 8];
    match format {
        0 => aw.extend_from_slice(&[0x31, 0x1f, 0x27, 0, 0, 0, 0, 0, 0]),
        1 => aw.extend_from_slice(&[0x10, 0b01_00_11_10, 0, 0, 0]),
        2 => aw.extend((0..16).map(|n| n * 16)),
        _ => {
            for n in -8i16..8 {
                aw.extend_from_slice(&(n * 1000).to_be_bytes());
            }
        }
    }
    be(&mut d, 268, aw.len() as u32 - 8);
    be(&mut d, 272, u32::MAX);
    be(&mut d, 276, 1);
    be(&mut d, 280, 16);
    be(&mut d, 284, 16);
    Arc::new(Files(vec![("a.ibnk".into(), ibnk(version)), ("a.wsys".into(), d), ("a.aw".into(), aw)]))
}

const NOTES: &[u8] = &[0xe1, 2, 1, 60, 1, 127, 0xf0, 12, 0x81, 0xff];

#[test]
fn bare_sequence_both_bank_layouts_and_all_four_encodings() {
    for v in [0, 1] {
        for (format, expected) in
            [(0, [8, 0, 16, 72]), (1, [8, 0, -8, -16]), (2, [0, 4096, 8192, 12288]), (3, [-8000, -7000, -6000, -5000])]
        {
            let files = sidecars(v, format);
            let info = crate::probe_with(&mut &NOTES[..], "a.bms", &mut None, Some(&*files)).unwrap();
            assert_eq!((info.rate, info.channels, info.ms), (RATE, 2, 125));
            let pcm = play(NOTES, "a.bms", files.clone());
            assert_eq!(pcm.len(), (RATE / 8) as usize * 2);
            for (i, x) in expected.iter().enumerate() {
                assert_eq!(pcm[i * 2..i * 2 + 2], [*x, *x]);
            }
            assert_eq!(pcm[32..38], pcm[2..8]);
            assert_eq!(pcm, play(&[0xe2, 2, 0xe3, 1, 60, 0, 127, 12, 0xff], "a.BMS", files));
        }
    }
}
#[test]
fn child_tracks_tempo_loop_and_parameter_clock() {
    let code = [
        0xd8, 0x62, 0, 96, 0xe1, 2, 1, 0xc1, 0, 0, 0, 18, 0xe0, 0, 120, 0xf1, 24, 0xff, 0xb8, 3, 0, 60, 1, 127, 0xba,
        3, 127, 0, 4, 0xf1, 12, 0x81, 0xff,
    ];
    let pcm = play(&code, "a.bms", sidecars(1, 3));
    assert_eq!(pcm.len(), (RATE / 8) as usize * 2);
    assert_eq!(&pcm[..2], &[-8000, 0]);
    assert!(pcm[1600..3200].chunks_exact(2).all(|x| x[0] == 0));
    assert!(pcm[1600..3200].chunks_exact(2).any(|x| x[1] != 0));
    assert!(pcm[4100..].iter().all(|&v| v == 0));
    let calls = [0xe1, 2, 1, 0xcb, 0, 2, 0xc3, 0, 0, 12, 0xcc, 0xff, 60, 0, 127, 6, 0xc5];
    let repeated = play(&calls, "a.bms", sidecars(0, 3));
    assert_eq!(repeated.len(), pcm.len());
    assert_eq!(repeated[2 * 2046..2 * 2046 + 2], [-8000, -8000]);
}
#[test]
fn refuse_text_incomplete_dynamic_or_unresolved_inputs() {
    for bad in [
        &b"#TITLE TEST\n"[..],
        &NOTES[..NOTES.len() - 1],
        &[0xc7, 0, 0, 0],
        &[0xe1, 2, 1, 0xe9, 60, 0, 100, 24, 0xff],
        &[0xe1, 2, 1, 60, 8, 127, 0, 0xff],
        &[0xe1, 2, 1, 0xc1, 0, 0xff, 0xff, 0xff, 0xff],
        &[0xe1, 2, 1, 60, 0, 127, 0, 0xff],
    ] {
        assert!(open(bad, "a.bms", sidecars(0, 0)).is_err());
    }
    assert!(open(NOTES, "a.bms*2", sidecars(1, 0)).is_err());
    for j in 0..3 {
        let mut files = sidecars(0, 0);
        Arc::get_mut(&mut files).unwrap().0.remove(j);
        assert!(matches!(open(NOTES, "a.bms", files), Err(Error::Missing)));
        let mut files = sidecars(1, 0);
        Arc::get_mut(&mut files).unwrap().0[j].1.pop();
        assert!(open(NOTES, "a.bms", files).is_err());
    }
    for (index, at, value) in [
        (0, 8, 3),
        (0, 52, 1),
        (0, 72, 38),
        (0, 84, 0x7fc00000),
        (1, 240, 2),
        (1, 20, 0xfffcfffe),
        (1, 244, u32::MAX - 3),
        (1, 276, 16),
        (1, 284, 32),
        (1, 8, 1),
    ] {
        let mut files = sidecars(1, 1);
        be(&mut Arc::get_mut(&mut files).unwrap().0[index].1, at, value);
        assert!(open(NOTES, "a.bms", files).is_err(), "file {index}, offset {at}");
    }
}

fn envelope_files(v: u8, mode: u16) -> Arc<Files> {
    let mut f = sidecars(v, 3);
    let files = &mut Arc::get_mut(&mut f).unwrap().0;
    let b = &mut files[0].1;
    let (osc, a) = if v == 0 {
        be(b, 96, 176);
        be(b, 184, 204);
        be(b, 188, 216);
        (176, 204)
    } else {
        b.copy_within(52..92, 56);
        be(b, 48, 1);
        be(b, 52, 0);
        tag(b, 140, b"OSCT");
        be(b, 144, 32);
        be(b, 148, 1);
        tag(b, 152, b"Osci");
        be(b, 164, 0);
        be(b, 168, 12);
        tag(b, 180, b"ENVT");
        be(b, 184, 24);
        (156, 188)
    };
    be(b, osc + 4, 1.0f32.to_bits());
    be(b, osc + 16, 1.0f32.to_bits());
    for (i, x) in [mode, 6, 32767, 14, 0, 0, mode, 6, 0, 15, 0, 0].into_iter().enumerate() {
        short(b, a + i * 2, x, true);
    }
    for x in files[2].1[8..].chunks_exact_mut(2) {
        x.copy_from_slice(&8000i16.to_be_bytes());
    }
    f
}

#[test]
fn volume_envelope_attack_release_and_seek() {
    for mode in [0, 1, 2] {
        let pcm = play(NOTES, "a.bms", envelope_files(0, mode));
        assert_eq!(pcm, play(NOTES, "a.bms", envelope_files(1, mode)));
        let off = RATE as usize / 8;
        assert_eq!(pcm.len(), 2 * (off + 327));
        assert!(pcm[..160].iter().all(|&x| x == 0));
        assert!(pcm[160] > 0 && pcm[160] < pcm[320] && pcm[320] < pcm[480]);
        assert!(pcm[800] >= 7998);
        assert!(pcm[off * 2 + 160] > pcm[off * 2 + 320] && pcm[off * 2 + 320] > pcm[off * 2 + 480]);
    }
    for v in [0, 1] {
        assert!(open(NOTES, "a.bms", envelope_files(v, 13)).is_err());
        let mut files = envelope_files(v, 0);
        Arc::get_mut(&mut files).unwrap().0[0].1[if v == 0 { 176 } else { 156 }] = 1;
        assert!(open(NOTES, "a.bms", files).is_err());
    }
}

#[test]
fn catalogue_checks_lengths_without_reading_aw_audio() {
    struct Unreadable;
    impl Source for Unreadable {
        fn len(&self) -> u64 {
            40
        }
        fn read_at(&mut self, _: u64, _: &mut [u8]) -> Res<usize> {
            Err(Error::Short)
        }
    }
    struct Library(Arc<Files>);
    impl Beside for Library {
        fn open(&self, name: &str) -> Res<Box<dyn Source>> {
            if name == "a.aw" {
                return Ok(Box::new(Unreadable));
            }
            self.0.open(name)
        }
    }
    let files = Arc::new(Library(sidecars(1, 3)));
    let info = crate::probe_with(&mut &NOTES[..], "a.bms", &mut None, Some(&*files)).unwrap();
    assert_eq!(info.ms, 125);
    let result = crate::open_with(Box::new(Arc::new(NOTES.to_vec())), "a.bms", Some(files));
    assert!(matches!(result, Err(Error::Short)));
}
