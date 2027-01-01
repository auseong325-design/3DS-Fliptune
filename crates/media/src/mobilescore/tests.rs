// SPDX-License-Identifier: MIT
//! Hand-built events. All fixtures use a single test pitch or malformed data.
use super::*;

const HPS: &[u8] = &[0, 0, 0x30, 0, 0, 0x20, 0x80, 0x40, 0x80, 0x70, 0, 0, 0];
const MOBILE: &[u8] = &[0, 0xc0, 0, 0, 0x90, 60, 127, 0x81, 0x40, 0x81, 0x70, 0xff, 0x2f, 0];
const MFI: &[u8] = &[0, 255, 0xc3, 125, 0, 15, 96, 96, 255, 0xdf, 0];

fn chunk(tag: &[u8; 4], bytes: &[u8]) -> Vec<u8> {
    let mut out = tag.to_vec();
    out.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    out.extend_from_slice(bytes);
    out
}

fn mfi(version: u8, attr: bool, tracks: &[&[u8]]) -> Vec<u8> {
    let mut meta = vec![1, 1, tracks.len() as u8];
    meta.extend_from_slice(b"vers\0\x04");
    meta.extend_from_slice(&[b'0', b'0' + version, b'0', b'0']);
    meta.extend_from_slice(b"titl\0\x05Probeauth\0\x05Noise");
    if attr {
        meta.extend_from_slice(b"note\0\x02\0\x01");
    }
    let mut body = (meta.len() as u16).to_be_bytes().to_vec();
    body.extend(meta);
    for t in tracks {
        body.extend(chunk(b"trac", t));
    }
    chunk(b"melo", &body)
}

// Direct bit-by-bit CRC-16/GENIBUS, independent of the reader.
fn crc(raw: &[u8]) -> u16 {
    let mut s = 0xffffu16;
    for &v in raw {
        for bit in (0..8).rev() {
            let feedback = (s >> 15) ^ u16::from((v >> bit) & 1);
            s = (s << 1) ^ (feedback * 0x1021);
        }
    }
    s ^ 0xffff
}
fn seal(raw: &mut [u8]) {
    let n = raw.len() - 2;
    let c = crc(&raw[..n]);
    raw[n..].copy_from_slice(&c.to_be_bytes());
}
fn mmmd(mut body: Vec<u8>) -> Vec<u8> {
    body.extend([0, 0]);
    let mut raw = chunk(b"MMMD", &body);
    seal(&mut raw);
    raw
}
fn mtr(index: u8, kind: u8, seq: &[u8], extra: &[u8]) -> Vec<u8> {
    let mut track = vec![kind, 0, 2, 3];
    track.resize(if kind == 0 { 6 } else { 20 }, 0);
    track.extend_from_slice(extra);
    track.extend(chunk(b"Mtsq", seq));
    chunk(&[b'M', b'T', b'R', index], &track)
}
fn mmf(kind: u8, seq: &[u8]) -> Vec<u8> {
    let mut body = chunk(b"CNTI", b"\0\0\0\0\0ST:Probe,AN:Noise,");
    body.extend(mtr(0, kind, seq, &[]));
    mmmd(body)
}

// Emit the full depth-eight prefix tree so every byte codes as itself.
fn huffman(seq: &[u8]) -> Vec<u8> {
    fn node(bits: &mut Vec<u8>, depth: u8, v: u8) {
        bits.push(u8::from(depth != 0));
        if depth == 0 {
            for i in (0..8).rev() {
                bits.push((v >> i) & 1);
            }
        } else {
            node(bits, depth - 1, v * 2);
            node(bits, depth - 1, v * 2 + 1);
        }
    }
    let mut bits = Vec::new();
    node(&mut bits, 8, 0);
    for v in seq {
        for i in (0..8).rev() {
            bits.push((v >> i) & 1);
        }
    }
    while bits.len() % 8 != 0 {
        bits.push(0);
    }
    let mut body = (seq.len() as u32).to_be_bytes().to_vec();
    body.extend(bits.chunks_exact(8).map(|x| x.iter().fold(0, |a, &b| (a << 1) | b)));
    body
}

fn scores() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("test.MLD", mfi(1, false, &[MFI])),
        ("test.mfi", mfi(2, false, &[MFI])),
        ("test.MMF", mmf(0, HPS)),
        ("test.mmf", mmf(1, &huffman(MOBILE))),
        ("test.mmf", mmf(2, MOBILE)),
    ]
}

fn read(data: &[u8]) -> Res<Score> {
    Score::read(&mut &data[..])
}

#[test]
fn score_probe_open_and_seek() {
    assert_eq!(crc(b"123456789"), 0xd64e);
    for (name, data) in scores() {
        assert!(known(&mut data.as_slice(), name).unwrap());
        let info = crate::probe(&mut data.as_slice(), name).unwrap();
        assert_eq!((info.title.as_str(), info.artist.as_str()), ("Probe", "Noise"));
        assert_eq!((info.ms, info.rate, info.channels), (960, RATE, 2));
        assert_eq!(info.codec, Some(Codec::Render));
        let song = read(&data).unwrap();
        assert_eq!((song.notes, song.end), (1, 31419));
        assert!(song.events.iter().any(|e| (e.at, e.status, e.key, e.value) == (0, 0x90, 60, 127)));
        assert!(song.events.iter().any(|e| (e.at, e.status, e.key) == (31419, 0x80, 60)));
        let mut d = crate::open(Box::new(Arc::new(data)), name).unwrap();
        let stream = d.stream();
        assert_eq!((stream.rate, stream.channels), (RATE, 2));
        let file = stream.whole.as_ref().unwrap();
        assert_eq!(file.kind, 2);
        assert_eq!(file.name, name);
        assert_eq!(file.bytes, song.smf().unwrap());
        let mut buf = [0u8; 12];
        for at in [0, 15710, 37] {
            assert_eq!(d.seek(at).unwrap(), at);
            let p = d.next(&mut buf).unwrap().unwrap();
            assert_eq!((p.at, p.frames), (at, 1024));
            assert_eq!(buf[..8], at.to_le_bytes());
        }
    }
}

#[test]
fn mfi_tracks_tempo_gates_and_finite_loop() {
    let tempo = [0, 255, 0xc3, 125, 48, 255, 0xc3, 250, 48, 255, 0xdf, 0];
    let instrument = [0, 255, 0xe1, 2, 0, 255, 0xe0, 17, 0, 15, 96, 131, 96, 255, 0xdf, 0];
    for major in 2..=5 {
        let song = read(&mfi(major, true, &[&tempo, &instrument])).unwrap();
        assert_eq!((song.notes, song.end), (1, 23564));
        assert!(song.events.iter().any(|e| e.status == 0xc0 && e.key == 17));
        assert!(song.events.iter().any(|e| (e.status, e.key, e.value) == (0x90, 48, 65)));
        assert!(song.events.iter().any(|e| (e.at, e.status, e.key) == (23564, 0x80, 48)));
    }
    let repeated = [0, 255, 0xdd, 0, 0, 15, 24, 24, 255, 0xdd, 5, 0, 255, 0xdf, 0];
    let song = read(&mfi(2, false, &[&repeated])).unwrap();
    assert_eq!((song.notes, song.end), (2, 15709));
    assert_eq!(song.events.iter().filter(|e| e.at == 7855).map(|e| e.status).collect::<Vec<_>>(), [0x80, 0x90]);
    let extended = [0, 15, 48, 24, 15, 72, 0, 255, 0xdc, 1, 0, 255, 0xdf, 0];
    let song = read(&mfi(3, false, &[&extended])).unwrap();
    assert_eq!((song.notes, song.end), (1, 91638));
    assert_eq!(song.events.last().unwrap().at, 31419);
}

#[test]
fn smaf_streams_share_timing_and_instrument() {
    let h = read(&mmf(0, HPS)).unwrap().smf().unwrap();
    let c = read(&mmf(1, &huffman(MOBILE))).unwrap().smf().unwrap();
    let u = read(&mmf(2, MOBILE)).unwrap().smf().unwrap();
    assert_eq!(c, u);
    assert_eq!(h, u);
    let mut dual = mtr(0, 0, HPS, &[]);
    dual.extend(mtr(1, 2, MOBILE, &chunk(b"Mtsu", b"\xf0\x05\x7e\x7f\x09\x01\xf7")));
    let song = read(&mmmd(dual)).unwrap();
    assert_eq!((song.notes, song.end), (2, 31419));
    assert!(song.events.iter().any(|e| e.status == 0x91));
    let score = [0, 0xb0, 7, 90, 0, 0x90, 60, 81, 32, 40, 0x80, 60, 32, 40, 255, 47, 0];
    let s = read(&mmf(2, &score)).unwrap();
    assert_eq!((s.notes, s.end), (2, 10473));
    assert_eq!(s.events.iter().filter(|e| e.status == 0x90 && e.value == 81).count(), 2);
}

#[test]
fn recorded_mmf_dispatch_and_rejection() {
    let recording = mmmd(chunk(b"ATR\0", b"\0MTR\0"));
    assert!(!known(&mut recording.as_slice(), "a.mmf").unwrap());
    let mut both = chunk(b"ATR\0", b"\0");
    both.extend(mtr(0, 0, HPS, &[]));
    let mixed = mmmd(both);
    assert!(known(&mut mixed.as_slice(), "a.mmf").unwrap());
    assert!(read(&mixed).is_err());
    assert!(!known(&mut mixed.as_slice(), "a.mld").unwrap());
    let mut broken = mmf(2, MOBILE);
    broken[10] ^= 1;
    assert!(read(&broken).is_err());
    for bad in [
        mmmd(mtr(0, 2, MOBILE, &chunk(b"Mtsu", b"\xf0\x02\x43\xf7"))),
        mmmd(mtr(0, 2, MOBILE, &chunk(b"Mtsp", &[]))),
        mmf(2, &[&[0, 0xb0, 0, 9][..], MOBILE].concat()),
        mmf(2, &[&[0, 0xf0, 1, 0xf7][..], MOBILE].concat()),
        mmf(2, &[&[0x81, 0x81, 0x81, 0x81][..], MOBILE].concat()),
        mmf(1, &[0, 0x10, 0, 0, 0, 0]),
        mmf(1, &[0, 0, 1, 0, 0xff]),
        mmf(1, &[0xff; 40]),
        mmf(2, &MOBILE[..MOBILE.len() - 4]),
        mfi(3, false, &[&[&[0, 255, 0xe1, 17][..], MFI].concat()]),
        mfi(3, false, &[&[&[0, 255, 0xff, 0][..], MFI].concat()]),
        mfi(2, false, &[&[0, 255, 0xdd, 0, 0, 15, 24, 24, 255, 0xdd, 1, 0, 255, 0xdf, 0]]),
        mfi(1, true, &[MFI]),
        mfi(6, false, &[MFI]),
    ] {
        assert!(read(&bad).is_err());
    }
}

#[test]
fn bounded_input_count_and_duration() {
    let mut many = [0, 0x90, 60, 127, 1].repeat(65);
    many.extend_from_slice(&[1, 255, 47, 0]);
    assert!(matches!(read(&mmf(2, &many)), Err(Error::TooHeavy)));
    let mut burst = [0, 0xb0, 10, 64].repeat(513);
    burst.extend_from_slice(MOBILE);
    assert!(matches!(read(&mmf(2, &burst)), Err(Error::TooHeavy)));
    let mut many = [0, 0xb0, 10, 64].repeat(MAX_EVENTS);
    many.extend_from_slice(MOBILE);
    assert!(matches!(read(&mmf(2, &many)), Err(Error::TooBig)));
    let long = [0, 0x90, 60, 100, 0x87, 0xff, 0xff, 0x7f, 1, 255, 47, 0];
    assert!(matches!(read(&mmf(2, &long)), Err(Error::TooBig)));
    assert!(matches!(read(&vec![0; LIMIT as usize + 1]), Err(Error::TooBig)));
}

#[test]
fn truncated_and_damaged_inputs() {
    for (_, mut raw) in scores() {
        for n in 0..raw.len() {
            assert!(read(&raw[..n]).is_err());
        }
        let mmf = raw.starts_with(b"MMMD");
        for pos in 8..raw.len() - if mmf { 2 } else { 0 } {
            let original = raw[pos];
            for val in [0, 0x80, 0xff] {
                raw[pos] = val;
                if mmf {
                    seal(&mut raw);
                }
                if let Ok(score) = read(&raw) {
                    assert!(score.smf().unwrap().len() <= 32 + 7 * MAX_EVENTS);
                    assert!((1..=MAX_FRAMES).contains(&score.end));
                }
            }
            raw[pos] = original;
        }
    }
}

/// Set FT_MOBILE_RENDER_TEST to the host codec/render/test.c executable
/// linked with assets/midi.bank. No external fixture files are needed.
#[test]
fn built_in_bank_if_available() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let Some(exe) = std::env::var_os("FT_MOBILE_RENDER_TEST") else { return };
    let mut reference = None;
    for (name, raw) in scores() {
        let d = crate::open(Box::new(Arc::new(raw)), name).unwrap();
        let file = d.stream().whole.as_ref().unwrap();
        let render = |mode| {
            let mut input = Vec::new();
            for n in [u32::from(file.kind), file.bytes.len() as u32, RATE, mode, 1] {
                input.extend_from_slice(&n.to_le_bytes());
            }
            input.extend_from_slice(&file.bytes);
            let mut label = [0u8; 36];
            let mut path = *b"song.mid";
            path[5..].copy_from_slice(&name.as_bytes()[5..]);
            label[..8].copy_from_slice(&path);
            input.extend_from_slice(&label);
            let mut child =
                Command::new(&exe).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
            child.stdin.take().unwrap().write_all(&input).unwrap();
            let result = child.wait_with_output().unwrap();
            let log = String::from_utf8_lossy(&result.stderr);
            assert!(result.status.success(), "{} {name}: {log}", result.status);
            if mode == 0 {
                eprint!("{log}");
            }
            result.stdout
        };
        render(0);
        let pcm = render(u32::MAX);
        assert_eq!(pcm.len() % 8, 0);
        assert!(pcm.len() >= 31419 * 8);
        assert!(pcm.iter().any(|v| *v != 0));
        if name.ends_with("mmf") || name.ends_with("MMF") {
            if let Some(a) = &reference {
                assert!(a == &pcm);
            } else {
                reference = Some(pcm);
            }
        }
    }
}
