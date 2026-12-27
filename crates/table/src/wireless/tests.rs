// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::hands::TODAY;
use ft_base::{Entry, Mem, Mortal, Source};
use ft_drawer::{store::Place, tape::Track};
use std::sync::{
    atomic::{AtomicUsize, Ordering::Relaxed},
    Mutex,
};

fn desk(card: &dyn Files) -> Bench<'_> {
    Bench::new(card, (true, true), TODAY, 7, false)
}
fn picture_file(w: usize, h: usize) -> Vec<u8> {
    let p = page::Page {
        w,
        h,
        flat: vec![0x8fff; w * h],
        layers: vec![0x8010; w * h * 2],
        trail: b"undo history".to_vec(),
        ..Default::default()
    };
    let mut v = Vec::new();
    p.write(|b| {
        v.extend_from_slice(b);
        Ok(())
    })
    .unwrap();
    v.extend_from_slice(b"private");
    v
}
fn source(kind: Kind, png: bool) -> Parcel {
    let card = Mem::new();
    let mut n = store::create(&card, TODAY, if png { "png" } else { "txt" }).unwrap();
    n.kind = kind;
    n.pin = Pin::Song;
    n.song.path = "/private/song.flac".into();
    n.color = 2;
    n.weather = 3;
    let data = match kind {
        Kind::Diary => picture_file(256, 384),
        Kind::Paint => picture_file(105, 94),
        Kind::Sticky if png => picture_file(192, 144),
        _ => "반가워".as_bytes().to_vec(),
    };
    card.put(&n.path(), data);
    if let Some(p) = n.second() {
        card.put(&format!("{}/{}", store::ROOT, p), if png { "leaf" } else { "private" }.as_bytes());
    }
    let p = page_to_give(&card, &n).unwrap();
    assert!(!p.bytes().windows(7).any(|s| s == b"private"));
    p
}
fn songs() -> Parcel {
    let t = Tape {
        title: "Kind".into(),
        date: "private".into(),
        tail: vec!["#private".into()],
        tracks: vec![Track {
            path: "/private/June.flac".into(),
            directives: vec!["#private".into()],
            ..Default::default()
        }],
        ..Default::default()
    };
    let p = tape(t).unwrap();
    assert!(!p.bytes().windows(7).any(|s| s == b"private"));
    p
}
#[test]
fn five_kinds_and_both_faces_of_a_sticky() {
    let card = Mem::new();
    for (kind, png) in
        [(Kind::Memo, false), (Kind::Sticky, false), (Kind::Sticky, true), (Kind::Diary, true), (Kind::Paint, true)]
    {
        let p = source(kind, png);
        let fresh = Paper::read(p).unwrap();
        fresh.put(&desk(&card)).unwrap().unwrap();
    }
    let all = store::list(&card, "2026-12").unwrap();
    assert_eq!(all.len(), 5);
    for n in all {
        assert!(n.song.path.is_empty());
        if n.kind == Kind::Sticky {
            assert_eq!((n.pin, n.color), (Pin::Home, 2))
        }
        let b = card.read(&n.path(), LIMIT).unwrap();
        if n.file.ends_with(".png") {
            let p = page::read(&b).unwrap();
            assert_eq!(p.layers[0], 0x8010);
            assert!(p.trail.is_empty());
        } else {
            assert_eq!(b, "반가워".as_bytes())
        }
        if n.kind == Kind::Diary {
            assert_eq!(n.weather, 3);
            assert_eq!(card.read(&format!("{}/{}", store::ROOT, n.second().unwrap()), 400).unwrap(), b"leaf");
        }
    }
    Paper::read(songs()).unwrap().put(&desk(&card)).unwrap().unwrap();
    let t = Tape::open(&card, Place::Ctr, "Kind.m3u8").unwrap();
    assert_eq!(t.tracks[0].title, "June");
    assert_eq!(t.tracks[0].path, "Track-0001");
}
#[test]
fn stranger_never_selects_paths_or_supplies_a_song() {
    for k in [What::Note, What::Sticky, What::Ink, What::Drawing, What::Diary, What::Tape] {
        for d in [vec![0], vec![255; 21], b"\0ID3\x00mp3".to_vec(), vec![0, 1, 0, 0]] {
            assert!(Paper::read(Parcel::new(k, d).unwrap()).is_err());
        }
    }
    for b in [b"../../path".as_slice(), b"#EXTM3U\n#EXTINF:1,a\n/music/track.mp3", b"#EXTM3U\n"] {
        assert!(Paper::read(Parcel::new(What::Tape, b.to_vec()).unwrap()).is_err());
    }
    let mut fake = vec![2, 0, 0];
    fake.extend_from_slice(&picture_file(96, 72));
    assert!(Paper::read(Parcel::new(What::Diary, fake).unwrap()).is_err());
    let card = Mem::new();
    for ext in ["jpg", "wav", "gif", "mp3"] {
        assert!(page_to_give(&card, &store::create(&card, TODAY, ext).unwrap()).is_err())
    }
}

// Measure Mortal's spending at each actual card operation. Include cuts just
// before, within and immediately after every write, including the commit and replay.
#[derive(Default)]
struct Trace(Mem, Mutex<Vec<usize>>);
impl Trace {
    fn cost(&self, c: usize) {
        self.1.lock().unwrap().push(c)
    }
}
impl Files for Trace {
    fn open(&self, p: &str) -> Res<Box<dyn Source>> {
        self.0.open(p)
    }
    fn list(&self, p: &str, f: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
        self.0.list(p, f)
    }
    fn size(&self, p: &str) -> Res<u64> {
        self.0.size(p)
    }
    fn write(&self, p: &str, b: &[u8]) -> Res<()> {
        assert!(b.len() <= 16384);
        self.cost(b.len() + 1);
        self.0.write(p, b)
    }
    fn write_at(&self, p: &str, o: u64, b: &[u8]) -> Res<()> {
        assert!(b.len() <= 16384);
        self.cost(b.len());
        self.0.write_at(p, o, b)
    }
    fn rename(&self, p: &str, q: &str) -> Res<()> {
        self.cost(1);
        self.0.rename(p, q)
    }
    fn remove(&self, p: &str) -> Res<()> {
        self.cost(1);
        self.0.remove(p)
    }
    fn make_dir(&self, p: &str) -> Res<()> {
        self.cost(1);
        self.0.make_dir(p)
    }
}
fn fresh() -> Mem {
    let card = Mem::new();
    let old = Paper::read(Parcel::new(What::Note, b"before".to_vec()).unwrap()).unwrap();
    old.put(&desk(&card)).unwrap().unwrap();
    card
}
fn visible(card: &Mem) -> Vec<(String, Vec<u8>)> {
    store::settle(card).unwrap();
    let mut v = card
        .paths()
        .into_iter()
        .filter(|p| !p.contains("/.ft-"))
        .filter_map(|p| Some((p.clone(), card.read(&p, LIMIT).ok()?)))
        .collect::<Vec<_>>();
    v.sort();
    v
}
#[test]
fn every_write_can_lose_power_or_the_eight_seconds() {
    for p in [
        source(Kind::Diary, true),
        source(Kind::Memo, false),
        source(Kind::Sticky, false),
        source(Kind::Sticky, true),
        source(Kind::Paint, true),
        songs(),
    ] {
        let p = Paper::read(p).unwrap();
        let trace = Trace(fresh(), Mutex::default());
        let before = visible(&trace.0);
        let calls = AtomicUsize::new(0);
        p.put(&desk(&trace).watched(&|| {
            calls.fetch_add(1, Relaxed);
            true
        }))
        .unwrap()
        .unwrap();
        let after = visible(&trace.0);
        assert_ne!(before, after);
        let costs = trace.1.into_inner().unwrap();
        assert_eq!(calls.load(Relaxed), costs.len());
        let mut at = 0;
        for (i, cost) in costs.into_iter().enumerate() {
            for cut in [at, at + cost / 2, at + cost.saturating_sub(1), at + cost] {
                let card = Mortal::new(fresh(), cut);
                let result = p.put(&desk(&card)).unwrap();
                let got = visible(&card.card);
                assert!(got == after || got == before && result.is_err(), "cut {cut}");
            }
            at += cost;
            let card = fresh();
            assert!(p.put(&Bench::new(&card, (true, false), TODAY, 0, false)).is_none());
            let count = AtomicUsize::new(0);
            let answer = p.put(&desk(&card).watched(&|| count.fetch_add(1, Relaxed) != i));
            assert_eq!(count.load(Relaxed), i + 1);
            answer.unwrap_or_else(|| p.put(&desk(&card)).unwrap()).unwrap();
            assert_eq!(visible(&card), after, "refusal {i}");
        }
    }
}
