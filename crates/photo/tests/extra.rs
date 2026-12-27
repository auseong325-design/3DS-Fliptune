// SPDX-License-Identifier: MIT
//! Exercise the same path as embedded album art, without the optional Python card.
use ft_base::{Error, Res};
use ft_image::{Fit, Picture};
use ft_photo::{still, Answer};
use std::sync::Arc;

fn read(data: Vec<u8>, w: u16, h: u16) -> Res<Picture> {
    let (_, mut job) = still(Box::new(Arc::new(data)), Fit { w, h, fill: false }, 1 << 20)?;
    for _ in 0..1024 {
        if job.step()? {
            let Answer::Pixels(pic) = job.finish()? else { return Err(Error::Short) };
            return Ok(pic);
        }
    }
    panic!("step limit")
}
#[test]
fn registered() {
    for ext in "jp2 j2k j2c jpc jpf jpx cr3 kra ora xcf ilbm lbm iff pict pct mac macp pntg xwd ani hdr rgbe pfm fits fit fts dpx pcd ktx jls avif avifs jxl".split_whitespace(){
        let file=format!("card.{ext}");
        assert!(ft_photo::listed(&file) && ft_photo::supported(&file),"{file}");
    }
    for ext in ["heic", "jxr", "djvu", "exr"] {
        let file = format!("card.{ext}");
        assert!(ft_photo::listed(&file) && !ft_photo::supported(&file), "{file}");
    }
}
#[test]
fn pfm_bottom_up() {
    let mut data = b"Pf\n2 2\n-1.0\n".to_vec();
    for v in [0.25f32, 0.5, 1., 0.] {
        data.extend(v.to_le_bytes())
    }
    let p = read(data, 2, 2).unwrap();
    assert_eq!(p.rgb, [255, 0, 64, 128].map(|x| [x; 3]).as_flattened());
}
#[test]
fn hdr_scanline_ends() {
    let mut data = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 1 +X 8\n".to_vec();
    data.extend([2, 2, 0, 8, 136, 128, 136, 64, 136, 0, 136, 129]);
    assert_eq!(read(data.clone(), 8, 1).unwrap().rgb, [128, 85, 0].repeat(8));
    let n = data.len();
    data[n - 2] = 128 + 9;
    assert!(read(data, 8, 1).is_err());
}
#[test]
fn texture_alpha_and_dimensions() {
    let mut data = b"\xabKTX 11\xbb\r\n\x1a\n".to_vec();
    for v in [0x04030201u32, 0x1401, 1, 0x1908, 0x8058, 0x1908, 2, 1, 0, 0, 1, 1, 0, 8] {
        data.extend(v.to_le_bytes())
    }
    data.extend([0, 255, 0, 0, 255, 0, 0, 128]);
    assert_eq!(read(data.clone(), 2, 1).unwrap().rgb, [255, 255, 255, 255, 127, 127]);
    data[36..40].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(read(data, 2, 1), Err(Error::TooBig));
}
#[test]
fn xcf_wide_tile() {
    use ft_base::Source;
    // Eight byte planes of a single RGBA16 tile, each stored as one literal run.
    struct Card(Vec<u8>);
    impl Source for Card {
        fn len(&self) -> u64 {
            self.0.len() as u64
        }
        fn read_at(&mut self, pos: u64, out: &mut [u8]) -> Res<usize> {
            assert!(out.len() <= 32768);
            self.0.as_slice().read_at(pos, out)
        }
    }
    fn words(data: &mut Vec<u8>, a: &[u32]) {
        data.extend(a.iter().flat_map(|n| n.to_be_bytes()))
    }
    let mut d = b"gimp xcf v007\0".to_vec();
    words(&mut d, &[64, 64, 0, 250, 17, 1]);
    d.push(1);
    words(&mut d, &[0, 0]);
    let layer = d.len() as u32 + 12;
    words(&mut d, &[layer, 0, 0, 64, 64, 1, 2]);
    d.extend(b"L\0");
    words(&mut d, &[0, 0]);
    let hierarchy = d.len() as u32 + 8;
    words(&mut d, &[hierarchy, 0, 64, 64, 8, hierarchy + 20, 0, 64, 64, hierarchy + 36, 0]);
    for byte in [255, 255, 0, 0, 0, 0, 128, 128] {
        d.extend([128, 16, 0]);
        d.extend([byte; 4096]);
    }
    let (_, mut job) = still(Box::new(Card(d)), Fit { w: 64, h: 64, fill: false }, 1 << 20).unwrap();
    for _ in 0..100 {
        if job.step().unwrap() {
            let Answer::Pixels(pic) = job.finish().unwrap() else { panic!() };
            assert_eq!(pic.rgb, [255, 127, 127].repeat(4096));
            return;
        }
    }
    panic!("tile did not finish")
}

#[test]
fn cursor_order_and_rate() {
    use ft_photo::{Animation, Progress};
    fn chunk(tag: &[u8], payload: &[u8]) -> Vec<u8> {
        let mut b = tag.to_vec();
        b.extend((payload.len() as u32).to_le_bytes());
        b.extend(payload);
        if b.len() % 2 == 1 {
            b.push(0)
        }
        b
    }
    fn words(v: &[u32]) -> Vec<u8> {
        v.iter().flat_map(|n| n.to_le_bytes()).collect()
    }
    let mut body = b"ACON".to_vec();
    body.extend(chunk(b"anih", &words(&[36, 2, 3, 1, 1, 32, 1, 6, 3])));
    body.extend(chunk(b"rate", &words(&[3, 6, 12])));
    body.extend(chunk(b"seq ", &words(&[1, 0, 1])));
    let mut icons = b"fram".to_vec();
    for n in [10, 200] {
        let mut cur = vec![0, 0, 2, 0, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 48, 0, 0, 0, 22, 0, 0, 0];
        cur.extend(words(&[40, 1, 2, 32 << 16 | 1, 0, 4, 0, 0, 0, 0]));
        cur.extend([n, n, n, 255, 0, 0, 0, 0]);
        icons.extend(chunk(b"icon", &cur))
    }
    body.extend(chunk(b"LIST", &icons));
    let mut anim = Animation::open(Box::new(Arc::new(chunk(b"RIFF", &body))), 1 << 20).unwrap();
    let mut seen = Vec::new();
    for _ in 0..100 {
        match anim.step().unwrap() {
            Progress::Frame { delay_ms } => seen.push((delay_ms, anim.frame().unwrap()[0])),
            Progress::End => break,
            _ => {}
        }
    }
    assert_eq!(seen, [(50, 200), (100, 10), (200, 200)]);
}

/// Run after modern.py, on its generated data, with one test thread.
#[test]
#[ignore]
fn modern_frames() {
    use ft_photo::{Animation, Job, Progress};
    use std::sync::atomic::AtomicBool;
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap()).join("points");
    for ext in ["avif", "jxl"] {
        let data = Arc::new(std::fs::read(root.join(format!("seq.{ext}"))).unwrap());
        let mut animation = Animation::open(Box::new(data.clone()), 1700 << 10).unwrap();
        let mut seen = 0;
        for _ in 0..24 {
            match animation.step().unwrap() {
                Progress::More => (),
                Progress::End => break,
                Progress::Frame { delay_ms } => {
                    let p = &animation.frame().unwrap()[..4];
                    println!("{ext} {seen} {delay_ms} {p:?}");
                    assert_eq!(delay_ms, [120, 180][seen]);
                    assert!(p[2 - 2 * seen] > 240 && p[2 * seen] < 10 && p[3] == 255);
                    seen += 1;
                }
            }
        }
        assert_eq!(seen, 2);
        let fit = Fit { w: 96, h: 64, fill: false };
        let (_, mut job) = still(Box::new(data.clone()), fit, 1700 << 10).unwrap();
        let Job::Read(loader) = &mut job else { panic!() };
        loader.cancel_on(Arc::new(AtomicBool::new(true)));
        for n in 0..24 {
            if matches!(job.step(), Err(Error::Stopped)) {
                break;
            }
            assert!(n < 23, "{ext} did not stop");
        }
        let p = read((*data).clone(), 96, 64).unwrap();
        assert!(p.rgb[0] > 240 && p.rgb[2] < 10);
    }
}
