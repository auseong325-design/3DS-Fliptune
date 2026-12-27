// SPDX-License-Identifier: MIT
//! Dump a generated test file, or a suffix of it after a seek.
use std::{io::Write, sync::Arc};
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let name = &args[1];
    let mut s = Arc::new(std::fs::read(name.split('*').next().unwrap()).unwrap());
    let info = ft_media::probe(&mut s, name.split('*').next().unwrap()).unwrap();
    eprintln!("{} pieces", info.pieces.len());
    let mut d = ft_media::open(Box::new(s), name).unwrap();
    let start: u64 = args.get(2).map_or(0, |a| a.parse().unwrap());
    let t = d.stream();
    let fmt = t.pcm.unwrap();
    assert_eq!(fmt.bytes, 2);
    let step = t.channels as usize * 2;
    let mut out = vec![0; t.packet_bytes as usize];
    assert!(d.seek(start).unwrap() <= start);
    let mut stdout = std::io::stdout().lock();
    while let Some(p) = d.next(&mut out).unwrap() {
        let skip = start.saturating_sub(p.at).min(p.frames as u64) as usize * step;
        if skip < p.len {
            if fmt.big_endian {
                for v in out[..p.len].as_chunks_mut::<2>().0 {
                    v.swap(0, 1)
                }
            }
            stdout.write_all(&out[skip..p.len]).unwrap()
        }
    }
}
