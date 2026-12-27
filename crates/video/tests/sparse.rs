// SPDX-License-Identifier: MIT
//! Sparse 3-hour, 30 fps film. Last sample crosses the 32-bit offset boundary.
use ft_base::{Res, Source};
use ft_video::Film;

fn atom(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut b = ((8 + data.len()) as u32).to_be_bytes().to_vec();
    b.extend(tag);
    b.extend(data);
    b
}
fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|n| n.to_be_bytes()).collect()
}
const COUNT: u32 = 324000;
const OFFSET: u64 = (1u64 << 32) - COUNT as u64 + 1;
struct Sparse {
    head: Vec<u8>,
    reads: u32,
    bytes: usize,
}
impl Source for Sparse {
    fn len(&self) -> u64 {
        OFFSET + COUNT as u64
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        assert!(buf.len() <= 32768);
        self.reads += 1;
        self.bytes += buf.len();
        let n = (self.len().saturating_sub(at)).min(buf.len() as u64) as usize;
        for (i, x) in buf[..n].iter_mut().enumerate() {
            let p = at + i as u64;
            *x = if p < self.head.len() as u64 {
                self.head[p as usize]
            } else if p >= OFFSET {
                (p - OFFSET) as u8
            } else {
                0
            }
        }
        Ok(n)
    }
}
/// `times`: how many samples follow each other with which step, `scale` steps in a second
fn long(times: &[u32], scale: u32) -> Sparse {
    let mut avc = vec![0; 78];
    avc[24..28].copy_from_slice(&[1, 144, 0, 240]);
    let table = [
        atom(b"stsd", &[words(&[0, 1]), atom(b"avc1", &avc)].concat()),
        atom(b"stts", &words(&[&[0, times.len() as u32 / 2], times].concat())),
        atom(b"stsz", &words(&[0, 1, COUNT])),
        atom(b"stsc", &words(&[0, 1, 1, COUNT, 1])),
        atom(b"co64", &[words(&[0, 1]), OFFSET.to_be_bytes().to_vec()].concat()),
        atom(b"stss", &words(&[0, 2, 1, COUNT])),
    ]
    .concat();
    let mdia = [atom(b"mdhd", &words(&[0, 0, 0, scale, COUNT, 0])), atom(b"minf", &atom(b"stbl", &table))].concat();
    let mut head = atom(b"moov", &atom(b"trak", &atom(b"mdia", &mdia)));
    head.extend(b"\0\0\0\0mdat");
    Sparse { head, reads: 0, bytes: 0 }
}
/// What a film of a phone or of a screen says about its first picture says nothing about the others.
#[test]
fn the_pace_of_uneven_steps() {
    let uneven: Vec<u32> = (0..500).flat_map(|i| [1, 33 + (i % 3 == 0) as u32]).collect();
    for (times, scale, fps) in [
        (&[COUNT, 1][..], 30, 30),
        (&[1, 15_000, COUNT, 1_001], 24_000, 24),
        (&[1, 1, COUNT, 1_001], 60_000, 60),
        (&uneven, 1_000, 30),
        (&[1, 0, COUNT, 0], 1_000, 0),
    ] {
        let mut src = long(times, scale);
        let f = Film::open(&mut src, "/a.mp4").unwrap();
        let (n, d) = f.info().fps;
        assert_eq!((n + d / 2).checked_div(d).unwrap_or(0), fps, "{:?}", &times[..2]);
    }
}
#[test]
fn sparse_co64() {
    let mut src = long(&[COUNT, 1], 30);
    let mut f = Film::open(&mut src, "/a.mp4").unwrap();
    assert_eq!(f.info().duration, 10_800_000_000);
    let key = f.seek(10_800_000_000).unwrap();
    let mut out = Vec::new();
    assert_eq!(f.packet(&mut out).unwrap().unwrap().pts, key);
    assert_eq!(out, [(COUNT - 1) as u8]);
    assert!(f.packet(&mut out).unwrap().is_none());
    drop(f);
    assert_eq!(src.reads, 2);
}
/// Every picture has its own size, place and entry for its time, 3 MB of tables. A jump looks at the part it needs, and the
/// sums on the way there are taken only once.
#[test]
fn long_tables() {
    let mut avc = vec![0; 78];
    avc[24..28].copy_from_slice(&[1, 144, 0, 240]);
    let base = 60 << 20;
    let all = |row: &dyn Fn(u32) -> Vec<u32>| (0..COUNT).flat_map(row).collect::<Vec<_>>();
    let keys: Vec<u32> = (0..COUNT).step_by(250).map(|i| i + 1).collect();
    let table = [
        atom(b"stsd", &[words(&[0, 1]), atom(b"avc1", &avc)].concat()),
        atom(
            b"stts",
            &words(&[vec![0, COUNT / 2], all(&|i| if i % 2 == 0 { vec![1, 40] } else { vec![] }), vec![]].concat()),
        ),
        atom(b"ctts", &words(&[vec![0, COUNT], all(&|i| vec![1, [0, 60, 20][i as usize % 3]])].concat())),
        atom(b"stsz", &words(&[vec![0, 0, COUNT], all(&|i| vec![1 + i % 7])].concat())),
        atom(b"stsc", &words(&[0, 2, 1, 3, 1, 1001, 1, 1])),
        atom(
            b"stco",
            &words(
                &[vec![0, COUNT - 2000], all(&|i| if i < COUNT - 2000 { vec![base + 20 * i] } else { vec![] })]
                    .concat(),
            ),
        ),
        atom(b"stss", &words(&[vec![0, keys.len() as u32], keys].concat())),
    ]
    .concat();
    // two samples in every step of the clock table
    let mut table = table;
    let at = table.windows(4).position(|w| w == b"stts").unwrap() + 12;
    (0..COUNT as usize / 2).for_each(|i| table[at + 8 * i + 3] = 2);
    let mdia = [atom(b"mdhd", &words(&[0, 0, 0, 1000, COUNT * 40, 0])), atom(b"minf", &atom(b"stbl", &table))].concat();
    let mut src = Sparse { head: atom(b"moov", &atom(b"trak", &atom(b"mdia", &mdia))), reads: 0, bytes: 0 };
    let mut out = Vec::new();
    let mut go = |places: &[u32]| {
        let mut f = Film::open(&mut src, "/a.mp4").unwrap();
        for &n in places {
            let key = n / 250 * 250;
            assert_eq!(
                f.seek(n as i64 * 40_000 + 60_000).unwrap(),
                key as i64 * 40_000 + [0, 60, 20][key as usize % 3] * 1000
            );
            for i in key..key + 4 {
                let p = f.packet(&mut out).unwrap().unwrap();
                assert_eq!((p.dts, p.key, out.len()), (i as i64 * 40_000, i == key, 1 + i as usize % 7), "{n}");
            }
        }
        drop(f);
        core::mem::take(&mut src.bytes)
    };
    let first = go(&[300_000]);
    let more = go(&[300_000, 299_700, 300_400, 1_000, 150_000]);
    assert!(more < first + 4 * 200_000, "{first} {more}");
}
