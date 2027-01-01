// SPDX-License-Identifier: MIT
//! Short PCM ramps and isolated pulses, all generated in memory.
use super::*;
use alloc::{sync::Arc, vec};

fn put(b: &mut [u8], p: usize, v: u32, big: bool) {
    b[p..p + 4].copy_from_slice(&if big { v.to_be_bytes() } else { v.to_le_bytes() });
}
fn short(b: &mut [u8], p: usize, v: u16, big: bool) {
    b[p..p + 2].copy_from_slice(&if big { v.to_be_bytes() } else { v.to_le_bytes() });
}
fn link(b: &mut [u8], p: usize, kind: u16, delta: u32, big: bool) {
    short(b, p, kind, big);
    put(b, p + 4, delta, big);
}

fn blocks(f: u8, big: bool, kind: &[u8; 3], parts: &[(&[u8; 4], u16, Vec<u8>)]) -> Vec<u8> {
    let rev = f == b'R';
    let mut v = vec![0u8; 64];
    v[0] = f;
    v[1..4].copy_from_slice(kind);
    short(&mut v, 4, 0xfeff, big);
    short(&mut v, if rev { 12 } else { 6 }, 64, big);
    short(&mut v, if rev { 14 } else { 16 }, parts.len() as u16, big);
    for (i, (tag, id, part)) in parts.iter().enumerate() {
        let base = v.len();
        let size = (8 + part.len()) as u32;
        let dir = if rev { 16 + i * 8 } else { 24 + i * 12 };
        if !rev {
            short(&mut v, dir - 4, *id, big);
        }
        put(&mut v, dir, base as u32, big);
        put(&mut v, dir + 4, size, big);
        v.extend(*tag);
        v.extend([0; 4]);
        put(&mut v, base + 4, size, big);
        v.extend(part);
    }
    let n = v.len();
    put(&mut v, if rev { 8 } else { 12 }, n as u32, big);
    v
}

fn wave(f: u8, big: bool) -> Vec<u8> {
    let mut b = vec![0; 64];
    b[0] = 1;
    if f == b'R' {
        b[2] = 1;
        short(&mut b, 4, RATE as u16, big);
        put(&mut b, 16, 28, big);
        put(&mut b, 28, 32, big);
    } else {
        put(&mut b, 4, RATE, big);
        put(&mut b, 20, 1, big);
        link(&mut b, 24, 0x7100, 12, big);
    }
    put(&mut b, 12, 4096, big);
    let mut pcm = vec![0; 8192];
    for i in 0..4096 {
        short(&mut pcm, i * 2, (i % 127 + 1) as u16 * 100, big);
    }
    blocks(f, big, b"WAV", &[(b"INFO", 0x7000, b), (b"DATA", 0x7001, pcm)])
}
fn war(f: u8, big: bool) -> Vec<u8> {
    let rev = f == b'R';
    let wave = wave(f, big);
    let mut tab = vec![0; 16];
    put(&mut tab, 0, 1, big);
    link(&mut tab, 4, 0x1f00, if rev { 8 } else { 0 }, big);
    put(&mut tab, 12, wave.len() as u32, big);
    blocks(
        f,
        big,
        b"WAR",
        &[(if rev { b"TABL" } else { b"INFO" }, 0x6800, tab), (if rev { b"DATA" } else { b"FILE" }, 0x6801, wave)],
    )
}

fn bank(f: u8, big: bool) -> Vec<u8> {
    let mut b = vec![0; 128];
    if f == b'R' {
        put(&mut b, 0, 1, big);
        link(&mut b, 4, 0x0101, 12, big);
        b[16..20].fill(127);
        b[24..28].copy_from_slice(&[60, 127, 64, 0]);
        put(&mut b, 28, 1f32.to_bits(), big);
        return blocks(f, big, b"BNK", &[(b"DATA", 0, b)]);
    }
    link(&mut b, 0, 0x100, 16, big);
    link(&mut b, 8, 0x101, 28, big);
    put(&mut b, 16, 1, big);
    put(&mut b, 20, 0x05000000, big);
    put(&mut b, 28, 1, big);
    link(&mut b, 32, 0x5900, 12, big);
    for (p, kind) in [(40, 0x6000), (48, 0x5901), (56, 0x6000), (64, 0x5902)] {
        link(&mut b, p, kind, 8, big);
    }
    for (p, x) in [(76, 15), (80, 60), (84, 127), (88, 64), (92, 1f32.to_bits())] {
        put(&mut b, p, x, big);
    }
    blocks(f, big, b"BNK", &[(b"INFO", 0x5800, b)])
}

fn seq(f: u8, big: bool, ops: &[u8]) -> Vec<u8> {
    let mut data = Vec::new();
    if f == b'R' {
        data.extend(12u32.to_be_bytes());
    }
    data.extend(ops);
    blocks(f, big, b"SEQ", &[(b"DATA", 0x5000, data)])
}

fn wsd() -> Vec<u8> {
    let mut b = vec![0; 256];
    link(&mut b, 0, 0x100, 16, false);
    link(&mut b, 8, 0x101, 28, false);
    put(&mut b, 16, 1, false);
    put(&mut b, 20, 0x05000000, false);
    put(&mut b, 28, 2, false);
    for (i, p) in [(0, 48), (1, 72)] {
        link(&mut b, 32 + 8 * i, 0x4900, p as u32 - 28, false);
        link(&mut b, p, 0x4901, (112 + 12 * i - p) as u32, false);
        link(&mut b, p + 8, 0x101, (136 - p) as u32, false);
        link(&mut b, p + 16, 0x101, (196 - p) as u32, false);
        put(&mut b, 112 + 12 * i, 3, false);
        put(&mut b, 116 + 12 * i, if i == 0 { 0 } else { 127 }, false);
        put(&mut b, 120 + 12 * i, if i == 0 { 1f32 } else { 2f32 }.to_bits(), false);
    }
    put(&mut b, 136, 1, false);
    link(&mut b, 140, 0x4903, 12, false);
    link(&mut b, 148, 0, 8, false);
    put(&mut b, 156, 1, false);
    link(&mut b, 160, 0x4904, 12, false);
    put(&mut b, 168, (100f32 / RATE as f32).to_bits(), false);
    put(&mut b, 196, 1, false);
    link(&mut b, 200, 0x4902, 12, false);
    put(&mut b, 212, 2, false);
    put(&mut b, 216, 127, false);
    blocks(b'C', false, b"WSD", &[(b"INFO", 0x6800, b)])
}

struct Files(Vec<(String, Vec<u8>)>);
impl Beside for Files {
    fn open(&self, name: &str) -> Res<Box<dyn Source>> {
        let f = self.0.iter().find(|(file, _)| file == name).ok_or(Error::Missing)?;
        Ok(Box::new(Arc::new(f.1.clone())))
    }
}
fn side(f: u8, big: bool) -> Arc<Files> {
    let id = (f as char).to_ascii_lowercase();
    Arc::new(Files(vec![(format!("a.b{id}bnk"), bank(f, big)), (format!("a.b{id}war"), war(f, big))]))
}
fn open(data: &[u8], name: &str, files: Arc<Files>) -> Res<Box<dyn Demux>> {
    crate::open_with(Box::new(Arc::new(data.to_vec())), name, Some(files))
}
fn read_pcm(d: &mut dyn Demux) -> Vec<i16> {
    let mut b = vec![0; d.stream().packet_bytes as usize];
    let mut pcm = Vec::new();
    while let Some(p) = d.next(&mut b).unwrap() {
        pcm.extend(b[..p.len].chunks_exact(2).map(|v| i16::from_le_bytes([v[0], v[1]])));
    }
    pcm
}
fn play(data: &[u8], name: &str, files: Arc<Files>) -> Vec<i16> {
    let mut d = open(data, name, files).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let all = read_pcm(&mut *d);
    assert_eq!(d.stream().length(), all.len() as u64 / 2);
    for p in [934, 130, all.len() / 2 - 1, 0] {
        d.seek(p as u64).unwrap();
        assert_eq!(read_pcm(&mut *d), all[p * 2..], "{name} at {p}");
    }
    all
}

#[test]
fn all_families_and_command_endianness() {
    for (f, be) in [(b'C', false), (b'F', true), (b'F', false), (b'R', true)] {
        let cmd_be = f != b'F' || be;
        let mut ops = vec![0xfe, 0, 0, 0xe1, 0, 0, 0xb0, 48, 0x81, 0, 60, 127, 12, 0xff];
        short(&mut ops, 1, 1, cmd_be);
        short(&mut ops, 4, 120, cmd_be);
        let s = seq(f, be, &ops);
        let id = (f as char).to_ascii_lowercase();
        for ext in [format!("b{id}seq"), format!("{id}seq")] {
            assert!(crate::playable(&ext));
            let name = format!("a.{ext}");
            let files = side(f, be);
            let meta = crate::probe_with(&mut &s[..], &name, &mut None, Some(&*files)).unwrap();
            assert_eq!((meta.rate, meta.channels, meta.ms), (RATE, 2, 125));
            let pcm = play(&s, &name, files);
            assert_eq!(&pcm[..8], &[100, 100, 200, 200, 300, 300, 400, 400]);
            assert!(matches!(crate::open(Box::new(Arc::new(s.clone())), &name), Err(Error::Missing)));
            assert!(open(&s[..s.len() - 1], &name, side(f, be)).is_err());
        }
    }
}

#[test]
fn wave_notes_have_position_pan_and_pitch() {
    let data = wsd();
    let files = side(b'C', false);
    let i = crate::probe_with(&mut &data[..], "a.bcwsd", &mut None, Some(&*files)).unwrap();
    assert_eq!(i.pieces.len(), 2);
    let l = play(&data, "a.cwsd*1", files.clone());
    let r = play(&data, "a.bcwsd*2", files.clone());
    assert_eq!((l.len(), r.len()), ((100 + 4096) * 2, (100 + 2048) * 2));
    assert!(l[..200].iter().all(|&x| x == 0));
    assert_eq!(&l[200..208], &[100, 0, 200, 0, 300, 0, 400, 0]);
    assert!(r.chunks_exact(2).all(|t| t[0] == 0));
    assert!(r.iter().any(|&v| v != 0));
    assert!(open(&data, "a.bcwsd*3", files).is_err());
    assert!(open(&data, "a.bcwsd", Arc::new(Files(Vec::new()))).is_err());
}

fn sar(f: u8, big: bool) -> Vec<u8> {
    let mut info = vec![0; 512];
    let mut files = vec![war(f, big), bank(f, big), seq(f, big, &[0xee, 60, 127, 12, 0xff])];
    if f == b'C' {
        files.push(wsd());
    }
    for (refp, tag, pos) in [(0, 0x2100, 64), (8, 0x2101, 216), (16, 0x2103, 248), (48, 0x2106, 288)] {
        link(&mut info, refp, tag, pos, big);
    }
    put(&mut info, 64, if f == b'C' { 2 } else { 1 }, big);
    link(&mut info, 68, 0x2200, 24, big);
    put(&mut info, 88, 2, big);
    info[96] = 127;
    link(&mut info, 100, 0x2203, 28, big);
    link(&mut info, 116, 0x100, 20, big);
    put(&mut info, 124, 1, big);
    put(&mut info, 128, 1, big);
    put(&mut info, 132, 1, big);
    put(&mut info, 136, 1, big);
    put(&mut info, 140, 0x03000000, big);
    if f == b'C' {
        link(&mut info, 76, 0x2200, 92, big);
        put(&mut info, 156, 3, big);
        info[164] = 127;
        link(&mut info, 168, 0x2202, 28, big);
        put(&mut info, 184, 1, big);
    }
    for (p, tag, id) in [(216, 0x2206, 1), (248, 0x2207, 0)] {
        put(&mut info, p, 1, big);
        link(&mut info, p + 4, tag, 12, big);
        put(&mut info, p + 12, id, big);
    }
    put(&mut info, 288, files.len() as u32, big);
    let mut payload = vec![];
    for (i, file) in files.iter().enumerate() {
        let p = 328 + 24 * i;
        link(&mut info, 292 + i * 8, 0x220a, (p - 288) as u32, big);
        link(&mut info, p, 0x220c, 8, big);
        link(&mut info, p + 8, 0x1f00, payload.len() as u32, big);
        put(&mut info, p + 16, file.len() as u32, big);
        payload.extend(file);
    }
    blocks(f, big, b"SAR", &[(b"INFO", 0x2001, info), (b"FILE", 0x2002, payload)])
}

fn rsar(raw: bool) -> Vec<u8> {
    let mut info = vec![0; 512];
    let s = seq(b'R', true, &[60, 127, 12, 0xff]);
    let mut b = bank(b'R', true);
    let mut w = war(b'R', true);
    if raw {
        let sample = wave(b'R', true);
        w = sample[144..].to_vec();
        let mut descriptor = vec![0; 12];
        put(&mut descriptor, 0, 1, true);
        link(&mut descriptor, 4, 0x0100, 12, true);
        descriptor.extend(&sample[72..136]);
        b = blocks(b'R', true, b"BNK", &[(b"DATA", 0, b[72..].to_vec()), (b"WAVE", 0, descriptor)]);
    }
    for (p, table, row) in [(0, 40, 52), (8, 120, 132), (32, 160, 172)] {
        link(&mut info, p, 0x0100, table, true);
        put(&mut info, table as usize, 1, true);
        link(&mut info, table as usize + 4, 0x0100, row, true);
    }
    info[72] = 127;
    info[74] = 1;
    link(&mut info, 76, 0x0101, 84, true);
    put(&mut info, 136, 1, true);
    put(&mut info, 188, 592, true);
    put(&mut info, 196, 592 + (s.len() + b.len()) as u32, true);
    link(&mut info, 204, 0x0100, 216, true);
    put(&mut info, 216, 2, true);
    link(&mut info, 220, 0x0100, 240, true);
    link(&mut info, 228, 0x0100, 260, true);
    put(&mut info, 248, s.len() as u32, true);
    put(&mut info, 260, 1, true);
    put(&mut info, 264, s.len() as u32, true);
    put(&mut info, 268, b.len() as u32, true);
    put(&mut info, 276, w.len() as u32, true);
    blocks(b'R', true, b"SAR", &[(b"INFO", 0, info), (b"FILE", 0, [s, b, w].concat())])
}

#[test]
fn archives_keep_raw_tracks_then_add_linked_sounds() {
    let none = Arc::new(Files(Vec::new()));
    for (f, big) in [(b'C', false), (b'F', true), (b'F', false)] {
        let b = sar(f, big);
        let i = crate::probe(&mut &b[..], "a.bcsar").unwrap();
        assert_eq!(i.pieces.len(), if f == b'C' { 3 } else { 2 });
        let mut raw = open(&b, "a.bcsar*1", none.clone()).unwrap();
        assert_eq!(raw.stream().channels, 1);
        let one = read_pcm(&mut *raw);
        let two = play(&b, "a.bcsar*2", none.clone());
        assert_eq!(one.len(), 4096);
        let held = RATE as usize / 8;
        for (k, (v, &x)) in two.chunks_exact(2).zip(&one).take(held).enumerate() {
            assert_eq!(v, [x, x], "sample {k}, family {f}, big {big}");
        }
        if f == b'C' {
            let three = play(&b, "a.bcsar*3", none.clone());
            assert_eq!(three, play(&wsd(), "a.bcwsd*2", side(f, big)));
        }
    }
    for raw in [false, true] {
        let b = rsar(raw);
        let n = if raw { 1 } else { 2 };
        let d = play(&b, &format!("a.brsar*{n}"), none.clone());
        assert_eq!(&d[..8], &[100, 100, 200, 200, 300, 300, 400, 400]);
    }
}

#[test]
fn variable_branch_tempo_call_and_shared_tick_clock() {
    // Track 1 changes the tempo halfway through a held note on track 0.
    let ops = [0xfe, 0, 3, 0x88, 1, 0, 0, 12, 60, 127, 96, 0xff, 0x80, 48, 0xe1, 0, 60, 0xff];
    let mut source = &seq(b'C', false, &ops)[..];
    let data = Data::read(&mut source, b'C', b"SEQ", b"DATA").unwrap();
    let mut b = &bank(b'C', false)[..];
    let d = instruments::bank(&mut b, b'C').unwrap();
    let run = |s: &Data| events::sequence(s, 0, 127, None, |_, i, k, v| instruments::region(&d, i, k, v));
    let score = run(&data).unwrap();
    assert_eq!(score.notes[0].off, RATE * 3 / 2);
    assert_eq!(score.end, RATE * 3 / 2);
    let ops = [0xf0, 0x80, 0, 0, 3, 0xf0, 0x90, 0, 0, 3, 0xa2, 0x8a, 0, 0, 16, 0xff, 0xd4, 2, 60, 127, 12, 0xfc, 0xfd];
    let s = seq(b'C', false, &ops);
    let score = run(&Data::read(&mut &s[..], b'C', b"SEQ", b"DATA").unwrap()).unwrap();
    assert_eq!(score.notes.len(), 2);
    assert_eq!(score.notes[1].at, RATE / 8);
    assert_eq!(score.end, RATE / 4);
    for bad in [
        &[0x89, 0, 0, 0][..],
        &[0x8a, 0, 0, 0],
        &[0xee],
        &[0xe1, 0, 0],
        &[0x81, 1, 60, 127, 12, 0xff],
        &[0x80, 0x80],
        &[60, 127, 1, 0xde, 1, 0xff],
    ] {
        assert!(open(&seq(b'C', false, bad), "a.bcseq", side(b'C', false)).is_err());
    }
}

#[test]
fn track_automation_and_sample_bank_bounds() {
    let ops = [0xc7, 0, 60, 127, 12, 0x80, 2, 0xc0, 127, 0xc5, 12, 0xc4, 64, 0x80, 10, 0xff];
    let pcm = play(&seq(b'C', false, &ops), "a.bcseq", side(b'C', false));
    assert_eq!(&pcm[..2], &[100, 100]);
    assert_eq!(pcm[682 * 2], 0);
    assert!(pcm[682 * 2 + 1] > 0);
    let s = seq(b'C', false, &[60, 127, 12, 0xff]);
    let mut instrument = bank(b'C', false);
    for off in [0, 4, 12, 28, 36, 44, 52, 60, 68, 72, 76, 92] {
        let old = instrument[72 + off..76 + off].to_vec();
        instrument[72 + off..76 + off].fill(255);
        let files = Arc::new(Files(vec![("a.bcbnk".into(), instrument.clone()), ("a.bcwar".into(), war(b'C', false))]));
        let result = open(&s, "a.bcseq", files);
        if off != 0 && off != 28 {
            assert!(result.is_err(), "offset {off}");
        }
        instrument[72 + off..76 + off].copy_from_slice(&old);
    }
    let mut archive = war(b'C', false);
    archive.pop();
    let files = Arc::new(Files(vec![("a.bcbnk".into(), instrument), ("a.bcwar".into(), archive)]));
    assert!(open(&s, "a.bcseq", files).is_err());
}

#[test]
fn mix_peak_and_very_short_loops() {
    let build = |voices: u32, spacing: u32, ratio: f32, channels: u8| -> Res<Track> {
        let mut sc = Score::default();
        for i in 0..voices {
            sc.push(Note {
                at: i * spacing,
                off: i * spacing + 1800,
                region: Region {
                    id: WaveId(0, 0),
                    root: 60,
                    level: 127,
                    pan: 64,
                    pitch: 1.,
                    curve: [127, 127, 127, 0, 127],
                    j_env: 0,
                    one_shot: false,
                    group: 0,
                },
                ratio,
                gain: 1.,
                pan: 64,
                track: 0,
            })?;
        }
        voices::build(sc, Mode::Play, None, |_, _| {
            voices::from_pcm(vec![700, 1200, 1300, 1600, 1600, 1700], channels, RATE, 2)
        })?
        .playback()
    };
    let extra = |v, s, r, c| build(v, s, r, c).unwrap().0.extra;
    assert_eq!(extra(24, 2304, 1., 1), b"NW\x0a");
    assert_eq!(extra(24, 2048, 1., 1), b"NW\x0c");
    assert_eq!(extra(8, 0, 1.1, 1), b"NW\x20");
    assert_eq!(extra(16, 0, 1.1, 2), b"NW\x48");
    assert!(matches!(build(25, 0, 1., 1), Err(Error::TooHeavy)));
    for ch in 1..=2 {
        let (t, mut r) = build(1, 0, 31.4, ch).unwrap();
        let mut b = [0; 1024];
        let mut src = &[][..];
        let mut pcm = Vec::new();
        while let Some(p) = r.next(&mut src, &t, &mut b).unwrap() {
            pcm.extend_from_slice(&b[..p.len]);
        }
        assert!(pcm[128..1024].iter().any(|x| *x != 0));
        for at in [1, 243, 777, 910, 1599] {
            r.seek(&mut src, &t, at as u64).unwrap();
            let p = r.next(&mut src, &t, &mut b).unwrap().unwrap();
            assert_eq!(b[..p.len], pcm[4 * at..4 * at + p.len]);
        }
    }
}

mod jaudio;

// Simultaneous notes in the same exclusive group keep the last event in
// source order. Each wave is a constant test level, not a sampled instrument.
fn group_note(at: u32, id: u32) -> Note {
    Note {
        at,
        off: at + 16,
        region: Region {
            id: WaveId(0, id),
            root: 60,
            level: 127,
            pan: 64,
            pitch: 1.,
            curve: [127, 127, 127, 0, 127],
            j_env: 0,
            one_shot: false,
            group: 1,
        },
        ratio: 1.,
        gain: 1.,
        pan: 64,
        track: 0,
    }
}

fn group_pcm(notes: Vec<Note>, repeat: u32) -> Vec<i16> {
    let score = Score { notes, linear_gain: true, ..Score::default() };
    let (t, mut r) =
        voices::build(score, Mode::Play, None, |id, _| voices::from_pcm(vec![id.1 as i16; 96], 1, RATE, repeat))
            .unwrap()
            .playback()
            .unwrap();
    let mut src = &[][..];
    let mut b = [0; 1024];
    let mut out = Vec::new();
    while let Some(p) = r.next(&mut src, &t, &mut b).unwrap() {
        out.extend(b[..p.len].chunks_exact(4).map(|x| i16::from_le_bytes([x[0], x[1]])));
    }
    r.seek(&mut src, &t, 3).unwrap();
    let p = r.next(&mut src, &t, &mut b).unwrap().unwrap();
    assert!(p.len >= 4);
    assert_eq!(out[3], i16::from_le_bytes([b[0], b[1]]));
    out
}

#[test]
fn exclusive_group_at_zero_and_one_shot_tail() {
    let a = group_note(0, 123);
    let b = group_note(0, 456);
    assert_eq!(group_pcm(vec![a, b], 96), [456; 16]);
    let mut endless = b;
    endless.off = 0;
    let tail = group_pcm(vec![a, endless], 96);
    assert_eq!(tail.len(), 192 + 8 * RATE as usize);
    assert_eq!(&tail[..192], &[456; 192]);
    let mut hit = a;
    hit.region.one_shot = true;
    let mut later = b;
    later.at = 56;
    later.off = 72;
    let expected = [vec![123; 56], vec![456; 16]].concat();
    assert_eq!(group_pcm(vec![hit, later], 0), expected);
    hit.off = 0;
    hit.region.one_shot = false;
    assert_eq!(group_pcm(vec![hit, later], 0), expected);
    // The default group never cuts another note and clips only the finished sum.
    let mut plain = group_note(0, 40);
    plain.region.group = 0;
    assert_eq!(group_pcm(vec![a, plain, b], 0), [496; 16]);
}

#[test]
fn exclusive_group_respects_equal_time_source_order() {
    // CWSD collects events by track, and event tables may also be out of time order.
    let mut notes = Vec::new();
    for i in 0..48 {
        let at = 32 * (1 + ((i * 13) % 48));
        let a = group_note(at, 500 + i);
        let b = group_note(at, 800 + i);
        notes.extend([a, b]);
    }
    let pcm = group_pcm(notes, 96);
    for i in 0..48 {
        let at = 32 * (1 + ((i * 13) % 48));
        assert_eq!(&pcm[at..at + 16], &[800 + i as i16; 16]);
    }
}
