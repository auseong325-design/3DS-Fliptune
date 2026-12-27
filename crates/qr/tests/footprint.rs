// SPDX-License-Identifier: MIT
//! One test in this process, so allocations of other tests cannot skew the high water mark.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Count;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static ALLOC: Count = Count;
// SAFETY: Size accounting never allocates. The pointer and layout reach System unchanged.
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            PEAK.fetch_max(LIVE.fetch_add(l.size(), Relaxed) + l.size(), Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}
#[test]
fn largest_symbol() {
    let text = "a".repeat(2953);
    let q = ft_drawer::qr::make_full(&text).unwrap();
    for (w, h) in [(400, 240), (640, 480)] {
        let base = LIVE.load(Relaxed);
        PEAK.store(base, Relaxed);
        let mut image = vec![255; w * h];
        let scale = h / (q.side + 8);
        for y in 0..scale * q.side {
            for x in 0..scale * q.side {
                image[(y + scale * 4) * w + x + scale * 4] = 255 - 255 * q.modules[y / scale * q.side + x / scale];
            }
        }
        let mut scanner = ft_qr::Reader::new(image, w, h).unwrap();
        let found = (0..4000).find_map(|_| scanner.step().unwrap()).unwrap();
        assert_eq!(found.text, text);
        let peak = PEAK.load(Relaxed) - base;
        println!("{w} x {h} reader peak with frame {peak} bytes");
        assert!(peak < w * h + 160 * 1024)
    }
}
