use ft_base::{Date, Files, Mem, Mortal};
use ft_drawer::store::*;
fn clock() -> Date {
    Date { year: 2026, month: 12, day: 25, hour: 9, ..Date::default() }
}
fn card() -> Mem {
    let m = Mem::new();
    m.put("/Drawer/2026-12/1225-0900.png", b"old");
    m.put("/Drawer/2026-12/1225-0900.txt", b"caption");
    m.put(
        "/Drawer/2026-12/month.ini",
        "[1225-0900.png]\r\nkind=diary\npin=song\nsong=/a\nartist=A\ntitle=눈\nlen=33\nat=0",
    );
    m
}
#[test]
fn both() {
    let m = card();
    assert_eq!(months(&m).unwrap(), ["2026-12"]);
    let n = list(&m, "2026-12").unwrap().pop().unwrap();
    assert_eq!(n.date, clock());
    let s = Song { path: "/b".into(), ..n.song.clone() };
    assert_eq!(pinned(std::slice::from_ref(&n), &s).next(), Some(&n));
    let copy = save(&m, &n, None, |s| s.put(b"ctr")).unwrap();
    for a in [&n, &copy] {
        assert!(a.is_at(&a.path()) && !a.is_at(&format!("{}x", a.path())) && !a.is_at(&a.path()[1..]));
    }
    assert!(!n.is_at(&copy.path()) && !copy.is_at(&n.path()), "the same name in the other folder");
    save(&m, &n, None, |s| s.put(b"new")).unwrap();
    assert_eq!(list(&m, "2026-12").unwrap().len(), 3);
    assert_eq!(m.read(&n.path(), 5).unwrap(), b"old");
    assert_eq!(m.read(&copy.path(), 5).unwrap(), b"ctr");
    assert!(trash(&m, &n, clock()).is_err());
    assert!(Note::new(Place::Ctr, "undated/../x").is_err());
}
#[test]
fn cuts() {
    for action in 0..4 {
        for cut in 0..1024 {
            let m = card();
            let n = list(&m, "2026-12").unwrap().pop().unwrap();
            let mut n = save(&m, &n, None, |s| s.put(b"ctr")).unwrap();
            if action >= 2 {
                n = trash(&m, &n, clock()).unwrap()
            }
            let f = Mortal::new(m, cut);
            let result = match action {
                0 => save(&f, &n, Some(b"new words"), |s| s.put(b"new")).map(drop),
                1 => trash(&f, &n, clock()).map(drop),
                2 => restore(&f, &n).map(drop),
                _ => erase(&f, &n),
            };
            let m = &f.card;
            let mut all = list(m, "2026-12").unwrap();
            all.extend(list(m, "Trash").unwrap());
            all.retain(|n| n.place == Place::Ctr);
            assert!(all.len() == 1 || (action == 3 && all.is_empty()));
            for n in all {
                let word = m.read(&format!("{ROOT}/{}", n.second().unwrap()), 64).unwrap();
                let pic = m.read(&n.path(), 64).unwrap();
                assert!(pic == b"ctr" && word == b"caption" || pic == b"new" && word == b"new words");
                assert_eq!(n.at, Some(0));
            }
            if !f.dead() {
                result.unwrap();
                break;
            }
            assert_ne!(cut, 1023);
        }
    }
}
#[test]
fn thirty() {
    let m = Mem::new();
    for i in 0..31 {
        let mut d = clock();
        d.min = i;
        let n = create(&m, d, "txt").unwrap();
        save(&m, &n, None, |s| s.put(&[i])).unwrap();
        trash(&m, &n, d).unwrap();
    }
    let t = list(&m, "Trash").unwrap();
    assert_eq!(t.len(), 30);
    assert_eq!(t.last().unwrap().deleted.min, 1);
}
// Record the boundaries of real file calls. Repeat each save with a cut at
// the first byte, middle and last byte of each write, and between renames.
use ft_base::{Entry, Res, Source};
use std::sync::Mutex;
#[derive(Default)]
struct Trace {
    m: Mem,
    sizes: Mutex<Vec<usize>>,
}
impl Trace {
    fn cost(&self, n: usize) {
        self.sizes.lock().unwrap().push(n)
    }
}
impl Files for Trace {
    fn open(&self, p: &str) -> Res<Box<dyn Source>> {
        self.m.open(p)
    }
    fn list(&self, p: &str, f: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
        self.m.list(p, f)
    }
    fn size(&self, p: &str) -> Res<u64> {
        self.m.size(p)
    }
    fn write(&self, p: &str, b: &[u8]) -> Res<()> {
        assert!(b.len() <= 16384);
        self.cost(1 + b.len());
        self.m.write(p, b)
    }
    fn write_at(&self, p: &str, at: u64, b: &[u8]) -> Res<()> {
        assert!(b.len() <= 16384);
        self.cost(b.len());
        self.m.write_at(p, at, b)
    }
    fn rename(&self, a: &str, b: &str) -> Res<()> {
        self.m.rename(a, b)?;
        self.cost(1);
        Ok(())
    }
    fn remove(&self, p: &str) -> Res<()> {
        self.m.remove(p)?;
        self.cost(1);
        Ok(())
    }
    fn make_dir(&self, p: &str) -> Res<()> {
        self.m.make_dir(p)?;
        self.cost(1);
        Ok(())
    }
}
fn every_write(save: impl Fn(&dyn Files) -> Res<()>, path: &str) {
    let log = Trace::default();
    log.m.put(path, b"previous");
    save(&log).unwrap();
    let expected = log.read(path, 1600000).unwrap();
    let mut at = 0;
    for n in log.sizes.into_inner().unwrap() {
        for cut in [at, at + n / 2, at + n] {
            let m = Mem::new();
            m.put(path, b"previous");
            let c = Mortal::new(m, cut);
            let _ = save(&c);
            months(&c.card).unwrap();
            let data = c.card.read(path, 1600000).unwrap();
            assert!(data == b"previous" || data == expected, "cut at {cut}");
        }
        at += n;
    }
}
#[test]
fn writers() {
    use ft_drawer::{
        flip::{Book, Frame},
        page::Page,
        stamps,
        tape::Tape,
        voice,
    };
    let n = Note::new(Place::Ctr, "2026-12/p.png").unwrap();
    let p = Page { w: 256, h: 192, flat: vec![0x83e0; 49152], layers: vec![0; 98304], ..Page::default() };
    every_write(|f| save(f, &n, None, |s| p.write(|b| s.put(b))).map(drop), &n.path());
    let n = Note::new(Place::Ctr, "2026-12/f.gif").unwrap();
    let book = Book { speed: 120, looping: false, frames: vec![Frame { look: 4, bits: vec![0; 12288] }] };
    every_write(|f| save(f, &n, None, |s| book.write(|b| s.put(b))).map(drop), &n.path());
    let n = Note::new(Place::Ctr, "2026-12/v.wav").unwrap();
    every_write(
        |f| save(f, &n, None, |s| voice::write(16364, voice::Format::Ima, &[0; 17000], |b| s.put(b))).map(drop),
        &n.path(),
    );
    let t = Tape::read(b"#EXTM3U\n/1.mp3\n").unwrap();
    every_write(|f| t.save(f, "t.m3u8"), &format!("{ROOT}/Mixtapes/t.m3u8"));
    let stamp = Page { w: 16, h: 16, flat: vec![0; 256], ..Page::default() };
    every_write(|f| stamps::save(f, Some("s.png"), &stamp).map(drop), &format!("{ROOT}/Stickers/s.png"));
}
#[test]
fn unfinished_dsi() {
    let m = Mem::new();
    m.put("/Drawer/2026-12/a.png.dsnew", b"new");
    m.put("/Drawer/2026-12/a.png.dsold", b"old");
    m.put("/Drawer/2026-12/a.txt.dsold", b"caption");
    m.put("/Drawer/2026-12/month.ini.dsnew", b"[a.png]\nkind=diary\n");
    let paths = m.paths();
    let v = list(&m, "2026-12").unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!(m.read(&v[0].path(), 3).unwrap(), b"new");
    assert_eq!(m.paths(), paths);
    let n = save(&m, &v[0], None, |s| s.put(b"edit")).unwrap();
    assert_eq!(n.path(), format!("{ROOT}/2026-12/a.png"));
    assert_eq!(m.read(&format!("{ROOT}/2026-12/a.txt"), 7).unwrap(), b"caption");
    assert_eq!(m.paths().into_iter().filter(|s| s.starts_with(DSI)).collect::<Vec<_>>(), paths);
}
#[test]
fn long_index() {
    let m = Mem::new();
    let n = Note::new(Place::Ctr, "2026-12/a.txt").unwrap();
    let mut b = "; 눈\n".repeat(1364);
    b.push_str("[a.txt]\npin=photo\n[b.txt]\ntitle=별\n");
    b.push_str("; comment\n".repeat(19000).as_str());
    let key = format!("{ROOT}/2026-12/month.ini");
    m.put(&key, b);
    save(&m, &n, None, |s| s.put(b"x")).unwrap();
    let out = String::from_utf8(m.read(&key, 262144).unwrap()).unwrap();
    assert!(!out.contains("pin=photo"));
    assert!(out.contains("title=별"));
    assert_eq!(out.matches("; comment").count(), 19000);
    assert_eq!(out.matches("[a.txt]").count(), 1);
}

#[test]
fn removing_or_replacing_a_photo_keeps_exactly_one_original() {
    for place in [Place::Ctr, Place::Dsi] {
        for replacement in [b"".as_slice(), b"next"] {
            for cut in 0..2000 {
                let m = Mem::new();
                let n = Note::new(place, "2026-12/1225-0900.txt").unwrap();
                m.put(&n.path(), b"before");
                let path = format!("{}/{}", place.root(), n.second().unwrap());
                m.put(&path, b"picture");
                let c = Mortal::new(&m, cut);
                let _ = save(&c, &n, Some(replacement), |s| s.put(b"after"));
                // Another cut while replaying.
                let _ = settle(&Mortal::new(&m, cut % 9));
                let all = list(&m, "2026-12").unwrap();
                let photos: Vec<_> = all.iter().filter(|n| n.kind == Kind::Photo).collect();
                let changed = all.iter().find(|n| n.kind == Kind::Memo && m.read(&n.path(), 9).unwrap() == b"after");
                assert_eq!(photos.len(), usize::from(changed.is_some()), "{place:?} {cut}");
                if let Some(note) = changed {
                    assert_eq!(m.read(&photos[0].path(), 9).unwrap(), b"picture");
                    let now = m.read(&format!("{ROOT}/{}", note.second().unwrap()), 9).ok();
                    assert_eq!(now.as_deref(), (!replacement.is_empty()).then_some(replacement));
                    save(&m, note, Some(replacement), |s| s.put(b"again")).unwrap();
                    assert_eq!(list(&m, "2026-12").unwrap().len(), all.len());
                }
                if place == Place::Dsi || changed.is_none() {
                    assert_eq!(m.read(&path, 9).unwrap(), b"picture");
                }
                if !c.dead() {
                    assert!(changed.is_some());
                    break;
                }
                assert!(cut < 1999);
            }
        }
    }
}
