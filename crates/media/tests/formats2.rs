// SPDX-License-Identifier: MIT
//! Regenerate temporary vectors with tools/formats2.py, with CARGO_TARGET_DIR set.
use ft_base::Source;
use ft_media::{open, probe};
use std::{fs, path::PathBuf, sync::Arc};

fn cases() -> Vec<PathBuf> {
    let path = PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap()).join("formats2");
    let mut paths: Vec<_> = fs::read_dir(path)
        .unwrap()
        .map(|r| r.unwrap().path())
        .filter(|p| !matches!(p.extension().unwrap().to_str(), Some("packets" | "pcm")))
        .collect();
    paths.sort();
    paths
}
#[test]
#[ignore]
fn long_reference() {
    for path in cases() {
        let name = path.to_str().unwrap();
        eprintln!("{name}");
        let mut file = Arc::new(fs::read(&path).unwrap());
        if name.ends_with(".eac3") && !ft_media::Codec::Eac3.available() {
            assert!(matches!(probe(&mut file, name), Err(ft_base::Error::Unsupported(_))));
            assert!(matches!(open(Box::new(file), name), Err(ft_base::Error::Unsupported(_))));
            continue;
        }
        let info = probe(&mut file, name).unwrap();
        let mut d = open(Box::new(file), name).unwrap();
        assert_eq!(info.rate, d.stream().rate);
        assert_eq!(info.channels, d.stream().channels);
        let mut buf = vec![0; d.stream().packet_bytes as usize];
        let mut pkts = Vec::new();
        let mut flat = Vec::new();
        let mut check = Vec::new();
        while let Some(p) = d.next(&mut buf).unwrap() {
            pkts.extend_from_slice(&(p.len as u32).to_le_bytes());
            pkts.extend_from_slice(&buf[..p.len]);
            if let Some(f) = d.stream().pcm {
                let mut samples = vec![[0i32; 2]; p.frames as usize];
                assert_eq!(ft_media::pcm::read(&f, &buf[..p.len], &mut samples), samples.len());
                for pair in samples {
                    for x in &pair[..f.channels as usize] {
                        flat.extend_from_slice(&((x >> 16) as i16).to_le_bytes());
                    }
                }
            } else {
                flat.extend_from_slice(&buf[..p.len]);
            }
            check.push((p.at, p.frames, ft_base::crc32(0, &buf[..p.len])));
            if check.len() == 50_000 {
                break; // a loop of a few frames, heard for minutes
            }
        }
        assert!(!check.is_empty());
        if name.ends_with(".wma") {
            assert_eq!(info.title, "Packets");
            assert_eq!(&d.stream().extra[..4], &pkts[..4]);
            assert_eq!(u32::from_le_bytes(d.stream().extra[8..12].try_into().unwrap()), 128000);
        }
        assert!(
            std::path::Path::new(&format!("{name}.packets")).exists()
                || std::path::Path::new(&format!("{name}.pcm")).exists()
        );
        eprintln!("{} packets {:?} {}", check.len(), info.codec, info.ms);
        for (suffix, b) in [("packets", pkts), ("pcm", flat)] {
            if let Ok(refdata) = fs::read(format!("{name}.{suffix}")) {
                let nth = b.iter().zip(&refdata).position(|(a, b)| a != b);
                assert!(
                    nth.is_none() && (b.len() == refdata.len() || check.len() == 50_000),
                    "{name} {suffix} differs at {nth:?}, length {} vs {}",
                    b.len(),
                    refdata.len()
                );
            }
        }
        if check.len() == 50_000 {
            continue;
        }
        for &(at, frames, crc) in check.iter().rev().step_by(1 + check.len() / 40) {
            let to = at + (frames / 2) as u64;
            let start = d.seek(to).unwrap();
            assert!(start <= to);
            let mut matched = false;
            for _ in 0..=check.len() {
                let p = d.next(&mut buf).unwrap().unwrap();
                if p.at >= at {
                    assert_eq!((p.at, p.frames, ft_base::crc32(0, &buf[..p.len])), (at, frames, crc));
                    matched = true;
                    break;
                }
            }
            assert!(matched);
        }
    }
}
struct Owned(Arc<Vec<u8>>);
impl Source for Owned {
    fn len(&self) -> u64 {
        self.0.len()
    }
    fn read_at(&mut self, p: u64, b: &mut [u8]) -> ft_base::Res<usize> {
        self.0.read_at(p, b)
    }
}
#[test]
#[ignore]
fn long_damage() {
    let mut rnd = 73u32;
    let mut rand = || {
        rnd ^= rnd << 13;
        rnd ^= rnd >> 17;
        rnd ^= rnd << 5;
        rnd as usize
    };
    let mut out = vec![0; 2 << 20];
    let n = std::env::var("MUTATIONS").ok().and_then(|s| s.parse().ok()).unwrap_or(100000);
    for path in cases() {
        let name = path.to_str().unwrap();
        let b = fs::read(&path).unwrap();
        let mut a = Arc::new(b.clone());
        for j in 0..n {
            let data = Arc::get_mut(&mut a).unwrap();
            let size = data.len();
            let idx = rand() % if j % 2 == 0 { size.min(256) } else { size };
            data[idx] ^= 1 << (rand() % 8);
            if j % 9 == 0 {
                data.truncate(rand() % size)
            }
            let _ = probe(&mut Owned(a.clone()), name);
            if let Ok(mut d) = open(Box::new(Owned(a.clone())), name) {
                let _ = d.next(&mut out);
                let _ = d.seek(if j % 3 == 0 { u64::MAX } else { d.stream().length() / 2 });
                let _ = d.next(&mut out);
            }
            let data = Arc::get_mut(&mut a).unwrap();
            data.extend_from_slice(&b[data.len()..]);
            data[idx] = b[idx];
        }
        eprintln!("{name}: {n}");
    }
}

#[test]
#[ignore]
fn long_cue_damage() {
    let mut b = *b"FILE a.wav WAVE\nTRACK 01 AUDIO\nTITLE One\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nINDEX 01 12:34:56";
    let original = b;
    let mut rng = 1234567u32;
    for _ in 0..100000 {
        rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
        let k = (rng as usize) % b.len();
        b[k] = (rng >> 24) as u8;
        let _ = ft_media::cue::parse(&b);
        b[k] = original[k];
    }
}
