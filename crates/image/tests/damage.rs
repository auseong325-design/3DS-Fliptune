// SPDX-License-Identifier: MIT
//! Single-thread allocation accounting. Source and allocator bookkeeping are outside the decoder.
use ft_base::{Error, Res, Source};
use ft_image::{look, Fit, Loader};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    fs,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

struct Count;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static READS: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static ALLOC: Count = Count;
// SAFETY: Each request is forwarded unmodified to System, only successful requests count.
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

struct Card(Vec<u8>);
impl Source for Card {
    fn len(&self) -> u64 {
        self.0.len() as u64
    }
    fn read_at(&mut self, at: u64, b: &mut [u8]) -> Res<usize> {
        assert!(b.len() <= 32768);
        READS.fetch_add(1, Relaxed);
        self.0.as_slice().read_at(at, b)
    }
}
fn exercise(raw: Vec<u8>, fit: Fit, limit: usize, expected: Option<&[u8]>) -> Res<(usize, usize)> {
    let mut input = Box::new(Card(raw));
    let _ = look(&mut *input);
    let start = LIVE.load(Relaxed);
    PEAK.store(start, Relaxed);
    let result = (|| {
        let mut l = Loader::open(input, fit, limit)?;
        for step in 1..=300000 {
            READS.store(0, Relaxed);
            let done = l.step();
            assert!(READS.load(Relaxed) <= 1);
            match done {
                Ok(true) => {
                    assert!(l.step()?);
                    let p = l.take()?;
                    assert_eq!(p.rgb.len(), p.w as usize * p.h as usize * 3);
                    if let Some(expected) = expected {
                        let err = p.rgb.iter().zip(expected).map(|(a, b)| a.abs_diff(*b) as usize).sum::<usize>();
                        assert!(err < 2 * p.rgb.len(), "error sum {err}, samples {}", p.rgb.len());
                    }
                    return Ok(step);
                }
                Ok(false) => (),
                Err(e) => {
                    assert_eq!(l.step(), Err(e));
                    return Err(e);
                }
            }
        }
        panic!("step limit")
    })();
    let peak = PEAK.load(Relaxed) - start;
    assert!(peak <= limit, "peak {peak}, limit {limit}");
    result.map(|steps| (steps, peak))
}

#[test]
#[ignore]
fn long_damage() {
    let files: Vec<_> = include_str!("data/cases.txt")
        .lines()
        .chain(include_str!("data/older.txt").lines())
        .map(|l| fs::read(format!("tests/data/{}", l.split_whitespace().next().unwrap())).unwrap())
        .collect();
    let mut state = 0x2391817u32;
    let mut rand = |n: usize| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state as usize % n
    };
    for j in 0..300000 {
        let mut data = files[rand(files.len())].clone();
        if j % 5 == 0 {
            data.truncate(rand(data.len()))
        } else {
            for _ in 0..1 + rand(6) {
                let k = rand(data.len());
                data[k] ^= if j % 3 == 0 { 1 << rand(8) } else { 1 + rand(255) as u8 }
            }
        }
        let fit = Fit { w: 1 + rand(55) as u16, h: 1 + rand(55) as u16, fill: rand(2) == 1 };
        let _ = exercise(data, fit, if j % 7 == 0 { rand(140000) } else { 400000 }, None);
    }
}

#[test]
#[ignore]
fn long_limits() {
    for (name, x, b) in [
        ("big.jpg", 128, 1_000_000),
        ("med.jpg", 256, 2_500_000),
        ("big.png", 128, 200_000),
        ("photo.jpg", 128, 500_000),
    ] {
        let src = fs::read(format!("../../shots/{name}")).unwrap();
        let fit = Fit { w: x, h: x, fill: false };
        assert_eq!(exercise(src.clone(), fit, 32768, None), Err(Error::TooBig));
        let (steps, peak) = exercise(src, fit, b, Some(&fs::read(format!("../../shots/{name}.ref")).unwrap())).unwrap();
        eprintln!("{name} steps {steps}, heap {peak}");
    }
}
