// SPDX-License-Identifier: MIT
//! Single-thread allocation accounting. Source and allocator bookkeeping are outside the decoder.
use ft_photo::*;
use std::sync::Arc;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

struct Count;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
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

#[test]
#[ignore]
fn long_view() {
    for name in ["0.jpg", "1.jpg", "adam.png"] {
        let data = Arc::new(std::fs::read(format!("../../shots/photo/{name}")).unwrap());
        let start = LIVE.load(Relaxed);
        PEAK.store(start, Relaxed);
        let mut v =
            Viewer::new(vec![Photo { path: name.into(), bytes: data.len() as u64, date: None }], 0, 3_000_000).unwrap();
        for stage in 0..3 {
            if stage == 2 {
                v.zoom(2., [200., 120.])
            }
            let req = v.request(false).unwrap();
            assert!(v.used() <= 3_000_000);
            let mut job = req.open(Box::new(data.clone())).unwrap();
            for _ in 0..500000 {
                if job.step().unwrap() {
                    break;
                }
            }
            v.accept(req, job.finish());
            assert!(v.error().is_none());
        }
        let mut layers = 0;
        v.pieces(false, false, |p| {
            layers += 1;
            if name == "adam.png" {
                for (c, want) in p.pixels.rgb[0..3].iter().zip([64, 128, 192]) {
                    assert!(c.abs_diff(want) <= 2, "{c}")
                }
            }
        });
        assert_eq!(layers, 2, "{name}");
        assert!(v.used() <= 3_000_000);
        drop(v);
        let high = PEAK.load(Relaxed) - start;
        assert_eq!(LIVE.load(Relaxed), start);
        assert!(high <= 3_000_000);
        println!("{name}: peak {high} bytes");
    }
}

fn decode(data: &Arc<Vec<u8>>, fit: ft_image::Fit, limit: usize) -> ft_base::Res<(ft_image::Picture, usize, usize)> {
    let src = Box::new(data.clone());
    let start = LIVE.load(Relaxed);
    PEAK.store(start, Relaxed);
    let result = (|| {
        let (_, mut job) = still(src, fit, limit)?;
        for steps in 1..=500_000 {
            if job.step()? {
                let Answer::Pixels(p) = job.finish()? else { panic!() };
                assert_eq!(p.rgb.len(), p.w as usize * p.h as usize * 3);
                return Ok((p, steps));
            }
        }
        panic!("decoder did not finish");
    })();
    let peak = PEAK.load(Relaxed) - start;
    assert!(peak <= limit, "peak {peak}, limit {limit}");
    result.map(|(p, n)| (p, n, peak))
}

/// First generate with kinds.py. Run alone, with --test-threads=1.
#[test]
#[ignore]
fn long_kinds() {
    use std::{env, fs, path::PathBuf, time::Instant};
    let dir = PathBuf::from(env::var_os("FT_KINDS").unwrap());
    let damage = env::var_os("FT_DAMAGE").is_some();
    let mut files = fs::read_dir(&dir).unwrap().map(|f| f.unwrap().path()).collect::<Vec<_>>();
    files.sort();
    let mut rng = 0xa20c_9014u32;
    let mut rand = || {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        rng as usize
    };
    let mut failed = 0;
    for path in files {
        let name = path.file_name().unwrap().to_str().unwrap();
        if name.ends_with(".ref") || damage && !name.starts_with("small.") {
            continue;
        }
        let bytes = Arc::new(fs::read(&path).unwrap());
        let r = fs::read(dir.join(format!("{name}.ref"))).unwrap();
        let [w, h] = [0, 2].map(|k| u16::from_le_bytes([r[k], r[k + 1]]));
        let fit = ft_image::Fit { w, h, fill: false };
        if damage {
            let mut changed = Arc::new(Vec::new());
            for k in 0..1000 {
                let b = Arc::make_mut(&mut changed);
                b.clone_from(&bytes);
                if k % 5 == 0 {
                    b.truncate(rand() % b.len())
                } else {
                    for _ in 0..1 + k % 4 {
                        let pos = rand() % b.len();
                        b[pos] ^= 1 << (rand() % 8);
                    }
                    if *b == *bytes {
                        b[0] ^= 1
                    }
                }
                let _ = decode(&changed, fit, (128 << 10) + rand() % (1 << 20));
            }
            println!("{name} 1000");
            continue;
        }
        let now = Instant::now();
        let result = decode(&bytes, fit, 32 << 20);
        let time = now.elapsed().as_micros();
        let (p, n, peak) = match result {
            Ok(x) => x,
            Err(e) => {
                println!("{name} {e:?}");
                failed += 1;
                continue;
            }
        };
        assert_eq!((p.w, p.h), (w, h), "{name}");
        assert_eq!(p.rgb.len(), r.len() - 4);
        let diff = || p.rgb.iter().zip(&r[4..]).map(|(a, b)| a.abs_diff(*b) as u64);
        let mean = diff().sum::<u64>() as f64 / p.rgb.len() as f64;
        let max = diff().max().unwrap();
        println!("{name} {time}us {peak}B {n} steps mean={mean:.3} max={max}");
        failed += usize::from(mean >= 2.0);
    }
    assert_eq!(failed, 0);
}

/// Generate with points.py first. Track native JPEG 2000 allocations through the Rust bridge too.
#[test]
#[ignore]
fn long_points() {
    use std::{env, fs, path::PathBuf};
    let dir = PathBuf::from(env::var_os("CARGO_TARGET_DIR").unwrap()).join("points");
    let mut count = 0;
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        if !name.starts_with("card.") || name.ends_with(".out") {
            continue;
        }
        let bytes = Arc::new(fs::read(&path).unwrap());
        let fit = ft_image::Fit { w: 96, h: 64, fill: false };
        let (_, steps, peak) = decode(&bytes, fit, 3_000_000).unwrap();
        println!("{name} {peak}B {steps} steps");
        for n in 0..64 {
            let _ = decode(&bytes, fit, 131072 + n * 4093);
        }
        count += 1;
    }
    assert!(count >= 26);
}

/// Run alone after modern.py to include native allocations in the high-water mark.
#[test]
#[ignore]
fn modern_heap() {
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap()).join("points");
    for ext in ["avif", "jxl"] {
        for width in [640, 1000, 2000] {
            let data = Arc::new(std::fs::read(root.join(format!("{width}.{ext}"))).unwrap());
            for limit in [3200 << 10, 44 << 20] {
                let r = decode(&data, ft_image::Fit { w: 400, h: 240, fill: false }, limit).map(|(_, _, n)| n);
                println!("{width}.{ext} {limit} {r:?}");
                if limit == 3200 << 10 && (width == 2000 || ext == "avif" && width == 1000) {
                    assert!(matches!(r, Err(ft_base::Error::TooBig)));
                } else {
                    r.unwrap();
                }
            }
        }
    }
}
