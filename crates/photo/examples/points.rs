// SPDX-License-Identifier: MIT
//! Decode synthetic files with the same entry point as music covers.
use ft_base::{Error, Res};
use ft_image::{Fit, Picture};
use ft_photo::{still, Answer};
use std::sync::Arc;

macro_rules! mark {
    ($name:ident, $n:expr) => {
        #[no_mangle]
        #[inline(never)]
        pub extern "C" fn $name() {
            std::hint::black_box($n);
        }
    };
}
mark!(count_player, 1);
mark!(count_worker, 2);
mark!(count_end, 3);

fn read(data: Arc<Vec<u8>>, fit: Fit, room: usize) -> Res<Picture> {
    let (turn, mut job) = still(Box::new(data), fit, room)?;
    for _ in 0..200_000 {
        if job.step()? {
            let Answer::Pixels(p) = job.finish()? else { return Err(Error::Short) };
            return p.turned(turn);
        }
    }
    panic!("step limit")
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut number = || args.next().unwrap().parse::<usize>().unwrap();
    let fit = Fit { w: number() as u16, h: number() as u16, fill: false };
    let room = number();
    let trials = number();
    for path in args {
        let src = Arc::new(std::fs::read(&path).unwrap());
        count_player();
        count_worker();
        let p = read(src.clone(), fit, room);
        count_end();
        let p = p.unwrap_or_else(|e| panic!("{path} {e:?}"));
        println!("{path} {}x{}", p.w, p.h);
        std::fs::write(format!("{path}.out"), p.rgb).unwrap();
        let mut state = 0x836a17u32;
        let mut rand = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as usize
        };
        let mut data = Arc::new(Vec::new());
        for t in 0..trials {
            let buf = Arc::make_mut(&mut data);
            buf.clear();
            buf.extend_from_slice(&src);
            if t % 4 == 0 {
                buf.truncate(rand() % src.len())
            } else {
                for _ in 0..=t % 5 {
                    buf[rand() % src.len()] ^= 1 << (rand() % 8)
                }
                if *buf == *src {
                    buf[0] ^= 1
                }
            }
            let budget = if t % 2 == 0 { 1 + rand() % room.max(1) } else { room };
            let _ = read(data.clone(), fit, budget);
        }
    }
}
