// SPDX-License-Identifier: MIT
//! Run alone: counts all simultaneous allocations in this host process.
use ft_books::*;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};
static LIVE: AtomicUsize = AtomicUsize::new(0);
static HIGH: AtomicUsize = AtomicUsize::new(0);
struct Count;
#[global_allocator]
static ALLOC: Count = Count;
// SAFETY: forwards every request to System unchanged. Accounting never allocates.
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(l) };
        if !ptr.is_null() {
            HIGH.fetch_max(LIVE.fetch_add(l.size(), Relaxed) + l.size(), Relaxed);
        }
        ptr
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}
#[test]
fn sample_budget() {
    let t = std::thread::Builder::new()
        .stack_size(32768)
        .spawn(|| {
            let mut peak = 0;
            for mut data in [
                include_bytes!("data/v3.epub").as_slice(),
                include_bytes!("data/hwp-text.hwp"),
                include_bytes!("data/test.cbz"),
                include_bytes!("data/sheets.xlsx"),
                include_bytes!("data/test.mobi"),
                include_bytes!("data/packed.pdf"),
                include_bytes!("data/test.rtf"),
                include_bytes!("data/test.tcr"),
            ] {
                let base = LIVE.load(Relaxed);
                HIGH.store(base, Relaxed);
                let book = open(&mut data, "x").unwrap();
                for i in 0..book.chapters() {
                    finish(book.chapter(&mut data, i, |p| {
                        let mut pager = Pager::new(
                            &p,
                            &|_: &str| 8,
                            ft_books::Layout { width: 320, height: 240, line: 16, indent: 8 },
                        );
                        while pager.forward()?.is_some() {}
                        Ok(())
                    }))
                    .unwrap();
                }
                peak = peak.max(HIGH.load(Relaxed).saturating_sub(base));
            }
            peak
        })
        .unwrap();
    let high = t.join().unwrap();
    println!("Peak host heap delta {high} bytes");
    assert!(high < 3 * 1024 * 1024);
}

#[test]
#[ignore]
fn long_generator_budget() {
    for name in [
        "doc-suite/hwp-far.hwp",
        "doc-suite/hwp-large.hwp",
        "doc-suite/hwp-sector.hwp",
        "doc-suite/sheets-long.xlsx",
        "book-suite/deflate-edges.epub",
        "book-suite/sample.azw3",
    ] {
        let bytes = std::fs::read(format!("../../target/{name}")).unwrap();
        let mut data = bytes.as_slice();
        let base = LIVE.load(Relaxed);
        HIGH.store(base, Relaxed);
        let book = open(&mut data, name).unwrap();
        for i in 0..book.chapters() {
            finish(book.chapter(&mut data, i, |_| Ok(()))).unwrap()
        }
        let peak = HIGH.load(Relaxed).saturating_sub(base);
        println!("{name}: {peak}");
        assert!(peak < 3 * 1024 * 1024);
    }
}
