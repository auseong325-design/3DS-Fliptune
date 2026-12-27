// SPDX-License-Identifier: MIT
//! First picture of a PDF, at native resolution for fixtures or fitted to the screens.
use ft_base::{Error, Res};
use ft_books::{finish, open, Format, Kind};
use ft_image::{Fit, Picture};
use std::{fs, path::Path, sync::Arc};

fn render(mut src: Arc<Vec<u8>>, screen: bool) -> Res<(Format, Picture)> {
    let book = open(&mut src, "input.pdf")?;
    let mut found = None;
    finish(book.chapter(&mut src, 0, |p| {
        for row in p.paragraphs {
            if let Kind::Picture(id) = row.kind {
                found.get_or_insert(id);
            }
        }
        Ok(())
    }))?;
    let id = found.ok_or(Error::Missing)?;
    let (w, h) = finish(book.scan_size(&mut src, id))?;
    let fit =
        if screen { Fit { w: 320, h: 480, fill: false } } else { Fit { w: w.min(1024), h: h.min(1024), fill: false } };
    Ok((book.format, finish(book.scan(src, id, fit))?))
}

fn main() {
    let mut screen = false;
    let mut broken = false;
    for arg in std::env::args().skip(1) {
        if arg == "--screen" {
            screen = true;
            continue;
        }
        if arg == "--broken" {
            broken = true;
            continue;
        }
        let path = Path::new(&arg);
        let data = fs::read(path).unwrap();
        if broken {
            let mut state = 47u32;
            let mut next = |n: usize| {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                state as usize % n
            };
            let start = data.windows(7).rposition(|s| s == b"stream\n").unwrap_or(0);
            let image = data.windows(8).position(|s| s == b"5 0 obj\n").unwrap();
            let start = data[image..].windows(7).position(|s| s == b"stream\n").map_or(start, |i| image + i + 7);
            let size = data[start..].windows(9).position(|s| s == b"endstream").unwrap();
            for _ in 0..1000 {
                let mut b = data.clone();
                for _ in 0..1 + next(9) {
                    b[start + next(size)] ^= 1 << next(8);
                }
                let _ = render(Arc::new(b), true);
            }
            println!("{} 1000 mutations", arg);
            continue;
        }
        match render(Arc::new(data), screen) {
            Ok((fmt, p)) => {
                println!("{} {:?} {}x{}", arg, fmt, p.w, p.h);
                if !screen {
                    fs::write(path.with_extension("rgb"), p.rgb).unwrap();
                } else {
                    std::hint::black_box(p);
                }
            }
            Err(e) => println!("{} {:?}", arg, e),
        }
    }
}
