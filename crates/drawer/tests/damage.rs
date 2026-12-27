// SPDX-License-Identifier: MIT
//! Files of the drawer as a dying card or another program may leave them: an answer in every case, and never a fall.
use ft_base::{crc32, Date, Files, Mem, Rng};
use ft_drawer::{days, flip, memo, page, stamps, store, store::Place, tape, todo, voice};

fn hurt(r: &mut Rng, good: &[u8]) -> Vec<u8> {
    let mut b = good.to_vec();
    for _ in 0..1 + r.below(4) {
        let at = r.below(b.len().max(1) as u32) as usize;
        match r.below(8) {
            0 => b.truncate(at),
            1 => drop(b.drain(at..(at + 1 + r.below(40) as usize).min(b.len()))),
            2 => {
                let to = (at + 1 + r.below(200) as usize).min(b.len());
                b.extend_from_within(at..to)
            }
            3 => b.iter_mut().skip(at).take(4).for_each(|x| *x = [0, 255][r.below(2) as usize]),
            4 => b.iter_mut().skip(at).take(512).for_each(|x| *x = 0),
            _ => b.iter_mut().skip(at).take(1).for_each(|x| *x = r.next() as u8),
        }
    }
    b
}
/// Makes the checksums right again, so that what is inside gets read.
fn seal(b: &mut [u8]) {
    if b.starts_with(b"\x89PNG") {
        let mut at = 8;
        while let Some(n) = b.get(at..at + 4).map(|n| u32::from_be_bytes(n.try_into().unwrap()) as usize) {
            let Some(body) = b.get(at + 4..).and_then(|b| b.get(..n.saturating_add(4))) else { return };
            let sum = crc32(0, body).to_be_bytes();
            let Some(place) = b.get_mut(at + 8 + n..at + 12 + n) else { return };
            place.copy_from_slice(&sum);
            at += 12 + n;
        }
    } else if b.starts_with(b"GIF8") && b.len() > 32 {
        let at = b.len() - 21;
        let sum = crc32(0, &b[..at]).to_le_bytes();
        b[at..at + 15].copy_from_slice(b"\x21\xff\x0bDSiDRAW1END\x04");
        b[at + 15..at + 19].copy_from_slice(&sum);
        b[at + 19..].copy_from_slice(&[0, 59]);
    }
}
fn written(emit: impl FnOnce(&mut dyn FnMut(&[u8]) -> ft_base::Res<()>) -> ft_base::Res<()>) -> Vec<u8> {
    let mut b = vec![];
    emit(&mut |p| {
        b.extend(p);
        Ok(())
    })
    .unwrap();
    b
}
fn drawing() -> Vec<u8> {
    let (w, h) = (96, 64);
    let mut p = page::Page { w, h, layers: vec![0; w * h * 2], trail: b"a trail".to_vec(), ..Default::default() };
    p.flat = (0..w * h).map(|i| if i % 7 == 0 { 0x8000 | i as u16 } else { 0 }).collect();
    p.thumb = p.thumbnail().unwrap();
    written(|put| p.write(put))
}
fn film() -> Vec<u8> {
    let frame = |i: usize| flip::Frame { look: 8, bits: (0..12288).map(|k| (k * i / 50) as u8 & 0x11).collect() };
    written(|put| flip::Book { looping: true, speed: 120, frames: (0..5).map(frame).collect() }.write(put))
}
/// A picture book of another program: with palettes, holes and rows in another order
fn foreign() -> Vec<u8> {
    let mut b = b"GIF89a\x08\0\x08\0\x80\0\0\0\0\0\xff\xff\xff".to_vec();
    for kind in [0u8, 0x40, 0x80] {
        b.extend(b"\x21\xf9\x04\x0d\x05\0\0\0\x2c\0\0\0\0\x08\0\x08\0");
        b.push(kind);
        if kind == 0x80 {
            b.extend([9; 6]);
        }
        b.extend([2, 21]);
        // clear before every second pair: codes of three bits
        let (mut bits, mut n) = (0u64, 0);
        let mut out = vec![];
        for code in (0..64).flat_map(|i| if i % 2 == 0 { vec![4u64, i / 2 % 2] } else { vec![1] }).chain([5]) {
            bits |= code << n;
            n += 3;
            while n >= 8 {
                out.push(bits as u8);
                bits >>= 8;
                n -= 8;
            }
        }
        out.push(bits as u8);
        *b.last_mut().unwrap() = out.len() as u8;
        b.extend(out);
        b.push(0);
    }
    b.push(59);
    b
}
fn note() -> Vec<u8> {
    let count = 6usize;
    let frame = {
        let mut f = vec![0x80 | 0x10];
        f.extend((0..96u8).map(|i| i.wrapping_mul(37)));
        for j in 0..384usize {
            match (((j / 4) as u8).wrapping_mul(37) >> (2 * (j % 4))) & 3 {
                0 => {}
                3 => f.extend([j as u8; 32]),
                _ => f.extend([0x80, 0, 0, 1, 7, 8]),
            }
        }
        f
    };
    let mut frames: Vec<Vec<u8>> = vec![frame.clone(); count];
    frames[3][0] = 0x30;
    frames[3].splice(1..1, [3, 0xF9]);
    let size = 8 + 4 * count + frames.iter().map(Vec::len).sum::<usize>();
    let mut b = vec![0; 0x6a0];
    b[..4].copy_from_slice(b"PARA");
    b[4..8].copy_from_slice(&(size as u32).to_le_bytes());
    b[12..14].copy_from_slice(&(count as u16 - 1).to_le_bytes());
    b.extend((4 * count as u16).to_le_bytes());
    b.extend([0; 6]);
    let mut at = 0u32;
    for f in &frames {
        b.extend(at.to_le_bytes());
        at += f.len() as u32;
    }
    b.extend(frames.concat());
    b.extend(vec![1; count]);
    b.resize(b.len().next_multiple_of(4), 0);
    for n in [60u32, 0, 20, 0] {
        b.extend(n.to_le_bytes());
    }
    b.extend([4, 4]);
    b.extend([0; 14]);
    b.extend([3; 80]);
    b
}
fn all(b: &[u8]) -> [bool; 5] {
    let a = page::read(b).is_ok_and(|p| {
        assert_eq!(p.flat.len(), p.w * p.h);
        assert!(p.layers.is_empty() || p.layers.len() == p.flat.len() * (1 + (p.layers.len() > p.flat.len()) as usize));
        _ = p.thumbnail();
        true
    });
    _ = page::preview(&mut &b[..]).inspect(|p| assert_eq!(p.len(), 1728));
    let c = flip::read(b).is_ok_and(|f| {
        assert!((1..=300).contains(&f.frames.len()) && f.frames.iter().all(|f| f.bits.len() == 12288));
        written(|put| f.write(put));
        true
    });
    let d = memo::Memo::read(b).is_ok_and(|m| {
        let mut layers = [0; 12288];
        for i in 0..m.frames() {
            _ = m.advance(i, &mut layers);
        }
        m.seek(m.thumbnail, &mut layers).unwrap();
        m.thumbnail_pixels().unwrap();
        for t in 0..4 {
            _ = m.track(t).map(|t| t.count());
        }
        true
    });
    let e = voice::Wav::read(b).is_ok_and(|w| {
        let mut out = [0; 700];
        let mut at = 0;
        while at < w.frames.min(100_000) {
            let n = w.samples(at, &mut out);
            assert!(n > 0, "{at} of {}", w.frames);
            at += n;
        }
        w.samples(w.frames.saturating_sub(5), &mut out);
        w.samples(usize::MAX, &mut out);
        true
    });
    let f = tape::Tape::read(b).is_ok_and(|t| {
        _ = (t.time(false), t.time(true));
        if let Ok(text) = t.encode() {
            // what was kept is read again as the same
            assert_eq!(tape::Tape::read(text.as_bytes()).unwrap().tracks.len(), t.tracks.len());
        }
        true
    });
    [a, c, d, e, f]
}
fn files(rounds: u32) {
    let sound: Vec<i16> = (0..3000).map(|i| (i * 97 % 9000) as i16).collect();
    let good = [
        drawing(),
        film(),
        foreign(),
        note(),
        written(|put| voice::write(16364, voice::Format::Ima, &sound, put)),
        written(|put| voice::write(16364, voice::Format::Pcm, &sound, put)),
        "\u{feff}#EXTM3U\r\n#PLAYLIST:밤\r\n#DSI-TAPE:kind=C90,side=B,color=3,date=2026-01-02\r\n#EXTINF:61.5 a=\"b\",제목\r\n/Music/a.mp3\r\n#DSI-SIDE:B\r\n#EXTINF:-1,\r\n/Music/b.flac\r\n# end\r\n".into(),
    ];
    let (mut r, mut opened) = (Rng::new(77), [0; 7]);
    for (k, g) in good.iter().enumerate() {
        assert!(all(g).contains(&true), "{k}");
        for _ in 0..rounds {
            let mut b = hurt(&mut r, g);
            if r.below(3) > 0 {
                seal(&mut b);
            }
            opened[k] += all(&b).contains(&true) as u32;
        }
    }
    assert!(opened.iter().all(|&n| n > rounds / 50), "{opened:?}");
}
#[test]
fn damaged_files() {
    files(300);
}
#[test]
#[ignore]
fn long_damage() {
    files(60_000);
}
const TODAY: Date = Date { year: 2026, month: 2, day: 28, hour: 9, min: 30, sec: 0 };
/// What is written about the pages may be damaged as it likes: the pages are listed, and the next one can be put to them.
#[test]
fn damaged_lists() {
    let mut r = Rng::new(5);
    let ini = "[a.png]\nkind=page\ndate=2026-02-03 04:05\npin=song\nsong=/Music/가.mp3\nat=61\ncolor=3\n\n[b.wav]\nkind=voice\ndate=2026-02-04 04:05\n";
    let lines = "2026-02-29 x\n2-28 birthday\n- [x] 3/1 뒤\n2월 30일 없음\n9999-99-99 a\n[ ] no day\n12/31, end\n";
    for _ in 0..3000 {
        let fs = Mem::new();
        let root = Place::Ctr.root();
        fs.put(&format!("{root}/2026-02/a.png"), drawing());
        fs.put(&format!("{root}/2026-02/b.wav"), *b"RIFF");
        fs.put(&format!("{root}/2026-02/month.ini"), hurt(&mut r, ini.as_bytes()));
        fs.put(&format!("{root}/Days.txt"), hurt(&mut r, lines.as_bytes()));
        fs.put(&format!("{root}/Todo.txt"), hurt(&mut r, lines.as_bytes()));
        assert_eq!(store::list(&fs, "2026-02").map(|v| v.len()), Ok(2));
        let new = store::create(&fs, TODAY, "png").unwrap();
        store::save(&fs, &new, None, |s| s.put(b"new")).unwrap();
        assert_eq!(store::list(&fs, "2026-02").map(|v| v.len()), Ok(3));
        for list in [days::open(&fs, Place::Ctr, TODAY), todo::open(&fs, Place::Ctr, TODAY)] {
            let Ok(mut list) = list else { continue };
            for item in list.entries().collect::<Vec<_>>() {
                _ = list.set(Some(0), &item);
            }
            list.save(&fs).unwrap();
        }
        _ = stamps::list(&fs, Place::Ctr);
        assert!(fs.size(&format!("{root}/2026-02/a.png")).unwrap() > 1000);
    }
}
