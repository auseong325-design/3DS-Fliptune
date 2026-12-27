// SPDX-License-Identifier: MIT
use ft_base::{Res, Source};
use ft_books::*;
use std::{
    future::Future,
    sync::atomic::{AtomicUsize, Ordering},
};
struct Count<'a>(&'a [u8], &'a AtomicUsize);
impl Source for Count<'_> {
    fn len(&self) -> u64 {
        self.0.len() as u64
    }
    fn read_at(&mut self, a: u64, b: &mut [u8]) -> Res<usize> {
        let n = self.0.read_at(a, b)?;
        self.1.fetch_add(n, Ordering::Relaxed);
        Ok(n)
    }
}
fn run<T>(job: impl Future<Output = Res<T>>, count: &AtomicUsize) -> Res<T> {
    let mut f = std::pin::pin!(job);
    for _ in 0..20000 {
        count.store(0, Ordering::Relaxed);
        let v = step(f.as_mut());
        assert!(count.load(Ordering::Relaxed) <= 100000);
        if let Ok(done) = v? {
            return Ok(done);
        }
    }
    panic!("did not stop")
}
fn exercise(b: &[u8], name: &str) -> Res<()> {
    let count = AtomicUsize::new(0);
    let mut src = Count(b, &count);
    let book = run(open_steps(&mut src, name), &count)?;
    for i in 0..book.chapters().min(8) {
        run(
            book.chapter(&mut src, i, |p| {
                for r in &p.runs {
                    assert!(p.text.get(r.bytes.clone()).is_some())
                }
                for r in &p.paragraphs {
                    assert!(p.text.get(r.bytes.clone()).is_some())
                }
                for (r, _) in &p.links {
                    assert!(p.text.get(r.clone()).is_some())
                }
                Ok(())
            }),
            &count,
        )?;
    }
    Ok(())
}
#[test]
fn cuts_and_changes() {
    let mut seed = 1234567u32;
    let mut rng = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as usize
    };
    for (name, b) in [
        ("x.pdf", include_bytes!("data/packed.pdf").as_slice()),
        ("x.pdf", include_bytes!("data/table.pdf")),
        ("x.epub", include_bytes!("data/v3.epub")),
        ("x.cbz", include_bytes!("data/test.cbz")),
        ("x.tar", include_bytes!("data/test.cbt")),
        ("x.mobi", include_bytes!("data/test.mobi")),
        ("x.hwp", include_bytes!("data/hwp-text.hwp")),
        ("x.rtf", include_bytes!("data/test.rtf")),
        ("x.tcr", include_bytes!("data/test.tcr")),
        ("x.hwpx", include_bytes!("data/test.hwpx")),
        ("x.xlsx", include_bytes!("data/sheets.xlsx")),
        ("x.html", "<html><p>한글</p><ruby>人<rt>ひと</rt></ruby><img src='x'/></html>".as_bytes()),
        ("x.md", "*hi* **bold** [#링크](#one)\n# 끝\n".as_bytes()),
    ] {
        exercise(b, name).unwrap();
        for _ in 0..180 {
            let mut v = b.to_vec();
            for _ in 0..=rng() % 6 {
                v[rng() % b.len()] = rng() as u8
            }
            let _ = exercise(&v, name);
            let _ = exercise(&b[..rng() % b.len()], name);
        }
    }
}
#[test]
fn step_budget() {
    exercise("긴 글입니다.\n".repeat(40000).as_bytes(), "x.txt").unwrap();
}
