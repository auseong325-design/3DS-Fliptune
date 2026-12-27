// SPDX-License-Identifier: MIT
use ft_image::{write::Writer, Fit, Loader, Picture};
use std::sync::Arc;
fn page() -> Vec<u8> {
    // Four tiles on the finest level, short on both edges. Different colours prove which level was opened.
    let mut b = vec![0; 40];
    b[..8].copy_from_slice(b"DSPG\x02\0\0\0");
    b[8] = 1;
    for (k, colour) in [0xf800, 0x07e0, 0x001f].into_iter().enumerate() {
        let (w, h) = (80usize << k, 64usize << k);
        let table = b.len();
        let desc = 16 + k * 8;
        b[desc..desc + 4].copy_from_slice(&(table as u32).to_le_bytes());
        b[desc + 4..desc + 6].copy_from_slice(&(w as u16).to_le_bytes());
        b[desc + 6..desc + 8].copy_from_slice(&(h as u16).to_le_bytes());
        let mut slot = table;
        b.resize(table + 8 * w.div_ceil(256) * h.div_ceil(192), 0);
        for y in (0..h).step_by(192) {
            for x in (0..w).step_by(256) {
                let (a, d) = ((w - x).min(256), (h - y).min(192));
                let mut j = Writer::new(a, d).unwrap();
                let dots = vec![if x * y != 0 { 0xffff } else { colour }; a * d];
                while !j.step(&dots, a, 8).unwrap() {}
                let tile = j.done();
                let start = b.len() as u32;
                b[slot..slot + 4].copy_from_slice(&start.to_le_bytes());
                b[slot + 4..slot + 8].copy_from_slice(&(tile.len() as u32).to_le_bytes());
                slot += 8;
                b.extend(tile);
            }
        }
    }
    let end = b.len() as u32;
    b[12..16].copy_from_slice(&end.to_le_bytes());
    b
}
fn load(b: Vec<u8>, rect: [u16; 4], w: u16, h: u16, room: usize) -> ft_base::Res<Picture> {
    let mut l = Loader::region(Box::new(Arc::new(b)), rect, Fit { w, h, fill: false }, room)?;
    for _ in 0..25_000 {
        if l.step()? {
            return l.take();
        }
    }
    panic!("DSPG never finished")
}
#[test]
fn layers_and_crops() {
    let b = page();
    let all = [0, 0, 320, 256];
    for i in 0..3 {
        let p = load(b.clone(), all, 80 << i, 64 << i, 550_000).unwrap();
        assert!(p.rgb[i] > 240 && p.rgb[(i + 1) % 3] < 15);
    }
    let p = load(b.clone(), [240, 176, 32, 32], 32, 32, 250_000).unwrap();
    for y in 0..32 {
        for x in 0..32 {
            let at = 3 * (y * 32 + x);
            assert_eq!(p.rgb[at] > 240, x >= 16 && y >= 16);
            assert!(p.rgb[at + 2] > 240);
        }
    }
    assert!(load(b.clone(), all, 320, 256, 256_000).is_err());
    for at in [0, 4, 8, 12, 16, 24, 32, 36] {
        let mut bad = b.clone();
        bad[at..at + 4].fill(255);
        assert!(load(bad, all, 320, 256, 550_000).is_err(), "{at}");
    }
    let mut bad = b;
    let table = u32::from_le_bytes(bad[32..36].try_into().unwrap()) as usize;
    bad[table + 24..table + 28].fill(255);
    assert!(load(bad, all, 320, 256, 550_000).is_err());
}
