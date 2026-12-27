// SPDX-License-Identifier: MIT
//! One seed at a time. Mutate in place and restore before the next probe.
use ft_video::*;
use std::{env, fs};
fn main() {
    let mut rng = ft_base::Rng::new(42);
    for path in env::args().skip(1) {
        let mut b = fs::read(&path).unwrap();
        let mut out = Vec::new();
        for i in 0..100_000 {
            let n = b.len();
            let p = rng.below(n as u32) as usize;
            let old = b[p];
            b[p] = rng.next() as u8;
            let len = if i % 4 == 0 { rng.below(n as u32) as usize } else { n };
            if let Ok(mut f) = Film::open(&b[..len], &path) {
                if i % 8 == 0 {
                    let _ = f.seek(500_000);
                }
                for _ in 0..4 {
                    if !matches!(f.packet(&mut out), Ok(Some(_))) {
                        break;
                    }
                }
            }
            b[p] = old;
        }
        println!("{path} 100000")
    }
}
