// SPDX-License-Identifier: MIT
//! Print the packet manifest and optionally export decoder inputs.
use ft_video::*;
use std::{env, fs, io::Write};
fn main() {
    let mut args = env::args().skip(1);
    let path = args.next().unwrap();
    let data = fs::read(&path).unwrap();
    let mut f = Film::open(data.as_slice(), &path).unwrap();
    let info = f.info();
    let id = info.tracks.iter().position(|t| matches!(t.kind, Kind::Picture(_))).unwrap();
    let mut file = args.next().map(|name| fs::File::create(name).unwrap());
    let mut write = |b: &[u8]| {
        if let Some(ref mut dst) = file {
            dst.write_all(b).unwrap()
        }
    };
    let t = &info.tracks[id];
    let (code, w, h) = info.code(t);
    for v in [code, w as u32, h as u32, t.extra.len() as u32] {
        write(&v.to_le_bytes())
    }
    write(&t.extra);
    eprintln!("{:?} {}x{} {:?} {}", info.video(), info.width, info.height, info.fps, info.duration);
    // where one eye is made out of the other, the decoder wants both
    let other = info.other.filter(|_| !info.video().unwrap().alone());
    let mut b = Vec::new();
    let mut keys = Vec::new();
    while let Some(p) = f.packet(&mut b).unwrap() {
        println!("{} {} {} {} {}", p.track, p.pts, p.dts, b.len(), p.key as u8);
        if p.track == id || Some(p.track) == other {
            if p.key && p.track == id {
                keys.push(p.pts)
            }
            write(&(b.len() as u32).to_le_bytes());
            write(&p.pts.to_le_bytes());
            write(&b);
        }
    }
    for key in keys.into_iter().rev().take(4) {
        assert_eq!(f.seek(key.saturating_add(1000)).unwrap(), key);
        while let Some(p) = f.packet(&mut b).unwrap() {
            if p.track == id {
                assert!(p.key);
                assert_eq!(p.pts, key);
                break;
            }
        }
    }
}
