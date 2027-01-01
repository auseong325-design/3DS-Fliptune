// SPDX-License-Identifier: GPL-3.0-only
use super::{
    disk::{self, Book, Disk},
    port::*,
};
use alloc::{string::String, vec::Vec};
use ft_base::{Date, Res};
use ft_link::{CardInfo, Control, Key, Now, Pc, Player, Receipt, Record, Reply, Status};
use ft_view::{Intent, Setting};

/// Settings numbers are stable. The four renamed themes retain the DSi IDs.
pub const THEMES: [&str; 36] = [
    "shop",
    "lagoon",
    "book",
    "ipod",
    "diner",
    "itunes",
    "classicamp",
    "tape",
    "matrix",
    "metro",
    "studio",
    "luna",
    "arcade",
    "folder",
    "orbit",
    "berry",
    "soda",
    "crystal",
    "matte",
    "pulse",
    "stride",
    "ion",
    "pop",
    "prism",
    "tube",
    "clear",
    "wheelblack",
    "year2027",
    "year2027n",
    "aero",
    "leopard",
    "seven",
    "snowleo",
    "canyon",
    "koi",
    "catcher",
];

pub struct Device<'a> {
    w: Worker,
    fs: &'a Disk<'a>,
    book: Book,
    local: Local,
    new: bool,
    db: i8,
    audible: i8,
    clock: fn() -> Date,
    stamp: fn(&str) -> u32,
}
impl<'a> Device<'a> {
    pub fn open(mut w: Worker, fs: &'a Disk<'a>, new: bool, clock: fn() -> Date, stamp: fn(&str) -> u32) -> Res<Self> {
        let book = Book::load(fs.card, clock())?;
        if let Some(r) = &book.resume {
            let _ = w.news.put(News::Resume(r.clone()));
        }
        Ok(Self { w, fs, book, new, local: Local::default(), db: 0, audible: 0, clock, stamp })
    }
    fn tell(&mut self, n: News) -> Reply<()> {
        self.w.news.put(n).map_err(|_| Status::Busy)
    }
    fn volume(&mut self, db: i8) -> Reply<()> {
        let db = db.clamp(-41, 0);
        self.tell(News::Do(Intent::Attenuate(db)))?;
        if db > -41 {
            self.audible = db
        }
        self.db = db;
        Ok(())
    }
}
impl Player for Device<'_> {
    fn refresh(&mut self) {
        if let Some(s) = self.w.cable.local.get() {
            self.local.clone_from(&s)
        }
    }
    fn now(&self) -> Now<'_> {
        let n = &self.local;
        Now {
            state: n.state,
            repeat: n.repeat,
            shuffle: n.shuffle,
            db: self.db,
            ms: n.ms,
            length_ms: n.len,
            path: &n.path,
            title: &n.title,
            artist: &n.artist,
        }
    }
    fn control(&mut self, c: Control) -> Reply<()> {
        use Control::*;
        let i = match c {
            Toggle => Intent::Toggle,
            Previous => Intent::Prev,
            Next => Intent::Next,
            Back10 => Intent::SeekBy(-10000),
            Ahead10 => Intent::SeekBy(10000),
            Quieter => return self.volume(self.db - 1),
            Louder => return self.volume(self.db + 1),
            Mute => return self.volume(if self.db == -41 { self.audible } else { -41 }),
            Volume(v) => return self.volume(v),
            Repeat => Intent::Repeat((self.local.repeat + 1) % 3),
            Shuffle => Intent::Shuffle(!self.local.shuffle),
            Seek(ms) => Intent::Seek(ms),
        };
        self.tell(News::Do(i))
    }
    fn track(&mut self, path: &str, play: bool) -> Reply<()> {
        self.tell(News::Track(path.into(), play))
    }
    fn theme(&mut self, set: Option<&str>) -> Reply<&str> {
        if let Some(id) = set {
            let index = THEMES.iter().position(|s| *s == id).ok_or(Status::Rejected)?;
            if index >= 3 && (ft_view::themes::ALL[index - 3].make)().is_none() {
                return Err(Status::Rejected);
            }
            self.tell(News::Do(Intent::Set(Setting::Theme, index as i32)))?;
            self.local.theme = index as i32;
        }
        THEMES.get(self.local.theme as usize).copied().ok_or(Status::Rejected)
    }
    fn is_new(&self) -> bool {
        self.new
    }
    fn info(&self) -> CardInfo {
        CardInfo { counts: true, id: self.fs.id, minutes: disk::minutes((self.clock)()) }
    }
    fn record(&mut self, r: Record) -> Reply<()> {
        if self.w.news.is_full() || !self.safe_to_write() {
            return Err(Status::Busy);
        }
        if let Some(n) = self.book.record(self.fs, (self.clock)(), r)? {
            self.tell(n)?
        }
        Ok(())
    }
    fn owners(&self) -> &str {
        &self.book.owners
    }
    fn pc(&mut self, msg: Pc) -> Receipt {
        let n = match msg {
            Pc::Hello { name, .. } => News::Hello(name.into()),
            Pc::State { state, controls, serial, ms, length_ms, output, .. } => {
                News::Play(state, controls, serial, ms, length_ms, output)
            }
            Pc::Song { serial, title, artist, album, .. } => {
                News::Song(serial, title.into(), artist.into(), album.into())
            }
            Pc::Cover(bytes) => {
                if bytes.len() != 96 * 96 * 2 {
                    return Receipt::Refused;
                }
                News::Cover(ft_draw::tiled(96, 96, |x, y| {
                    let n = 2 * (y * 96 + x);
                    let v = u16::from_le_bytes([bytes[n], bytes[n + 1]]);
                    ((v & 31) << 11) | ((v & 0x3e0) << 1) | ((v & 0x200) >> 4) | ((v >> 10) & 31)
                }))
            }
            Pc::Lyrics(lines) => {
                let mut v = Vec::<(u32, String)>::new();
                for (at, s) in lines.take(4800) {
                    if !s.is_empty() {
                        if v.try_reserve(1).is_err() {
                            return Receipt::Refused;
                        }
                        v.push((at, s.into()))
                    }
                }
                News::Lyrics(v)
            }
            Pc::Note { color, text } => {
                let saved = self.safe_to_write() && disk::sticky(self.fs, (self.clock)(), color, text).is_ok();
                let shown = self.tell(News::Note(text.into(), saved)).is_ok();
                return if saved {
                    Receipt::Saved
                } else if shown {
                    Receipt::Shown
                } else {
                    Receipt::Refused
                };
            }
            Pc::Bye => {
                while self.w.keys.take().is_some() {}
                News::Bye
            }
        };
        let _ = self.tell(n);
        Receipt::Shown
    }
    fn keeps_notes(&self) -> bool {
        true
    }
    fn key(&mut self) -> Option<Key> {
        self.w.keys.take()
    }
    fn safe_to_write(&self) -> bool {
        (self.fs.allowed)() && self.w.cable.interrupted().is_none()
    }
    fn modified(&self, path: &str) -> u32 {
        (self.stamp)(path)
    }
    fn changed(&mut self, path: &str) {
        if path.get(..20).is_some_and(|s| s.eq_ignore_ascii_case("/3ds/Fliptune/music/")) {
            let _ = self.tell(News::Changed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
    use ft_base::{Files, Mem, Mortal};

    #[test]
    fn safe_window_and_commands() {
        let fs = Mem::new();
        fs.put(ft_link::CTR_PAIR, []);
        let safe = AtomicBool::new(true);
        let disk = Disk { card: &fs, id: 42, allowed: &|| safe.load(Relaxed) };
        let (mut ui, w) = cable();
        let mut p = Device::open(w, &disk, true, Date::default, |_| 0).unwrap();
        assert!(p.is_new());
        assert_eq!(p.info().id, 42);
        assert_eq!(p.theme(Some("lagoon")), Ok("lagoon"));
        assert!(matches!(ui.news.take(), Some(News::Do(Intent::Set(Setting::Theme, 1)))));
        assert!(p.theme(Some("broken")).is_err());
        p.control(Control::Volume(-10)).unwrap();
        p.control(Control::Mute).unwrap();
        assert_eq!(p.now().db, -41);
        p.control(Control::Mute).unwrap();
        assert_eq!(p.now().db, -10);
        p.record(Record::Owners("#sync 1\nABCDEF01\tdesk\n")).unwrap();
        safe.store(false, Relaxed);
        assert_eq!(p.record(Record::Owners("#sync 1\n")), Err(Status::Busy));
        assert_eq!(disk.write("/new", &[]), Err(ft_base::Error::Stopped));
        assert_eq!(p.pc(Pc::Note { color: 2, text: "벌써 봄" }), Receipt::Shown);
        safe.store(true, Relaxed);
        assert_eq!(p.pc(Pc::Note { color: 2, text: "벌써 봄" }), Receipt::Saved);
        assert_eq!(Book::load(&disk, Date::default()).unwrap().owners, p.owners());
    }

    #[test]
    fn owners_survive_every_cut() {
        for at in 0..60 {
            let c = Mem::new();
            c.put(ft_link::CTR_PAIR, []);
            let mut b = Book::load(&c, Date::default()).unwrap();
            let a = "#sync 1\nA\tone\n";
            let z = "#sync 1\nB\ttwo\n";
            let original = Disk { card: &c, id: 1, allowed: &|| true };
            b.record(&original, Date::default(), Record::Owners(a)).unwrap();
            let cut = Disk { card: &Mortal::new(&c, at), ..original };
            let _ = b.record(&cut, Date::default(), Record::Owners(z));
            assert!([a, z].contains(&Book::load(&c, Date::default()).unwrap().owners.as_str()));
        }
    }
}
