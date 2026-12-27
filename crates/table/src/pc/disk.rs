// SPDX-License-Identifier: GPL-3.0-only
use super::port::{News, Resume};
use alloc::{boxed::Box, format, string::String, vec::Vec};
use ft_base::{files::Directory, slots::Slots, Date, Entry, Error, Files, Res, Source};
use ft_drawer::{
    heard,
    store::{self, Kind, Pin, Place},
};
use ft_link::{Record, Reply, Status};

const COUNTS: &str = "/3ds/Fliptune/_dsimusic/heard";
const EPOCH: i64 = 946684800;
pub fn minutes(date: Date) -> u32 {
    ((date.seconds() - EPOCH) / 60).clamp(0, u32::MAX as i64) as u32
}
fn clock(min: u32) -> Date {
    Date::from_seconds(EPOCH + min as i64 * 60)
}
/// The virtual directory keeps the DSi installation and its counts private.
pub struct Disk<'a> {
    pub card: &'a dyn Files,
    pub id: u32,
    pub allowed: &'a (dyn Fn() -> bool + Sync),
}
impl Disk<'_> {
    fn write_now(&self) -> Res<()> {
        if (self.allowed)() {
            Ok(())
        } else {
            Err(Error::Stopped)
        }
    }
}
impl Files for Disk<'_> {
    fn open(&self, p: &str) -> Res<Box<dyn Source>> {
        if let Some(f) = p.strip_prefix(COUNTS) {
            let m = f.strip_prefix('/').and_then(|f| f.strip_suffix(".dat")).ok_or(Error::Missing)?;
            return Ok(Box::new(alloc::sync::Arc::new(heard::link::export(self.card, m, self.id)?)));
        }
        self.card.open(p)
    }
    fn directory(&self, p: &str) -> Res<Option<Box<dyn Directory>>> {
        if p == COUNTS {
            Ok(None)
        } else {
            self.card.directory(p)
        }
    }
    fn list(&self, p: &str, each: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
        if p != COUNTS {
            return self.card.list(p, each);
        }
        let mut seen = alloc::collections::BTreeSet::new();
        let r = self.card.list("/3ds/Fliptune/Drawer/Heard", &mut |e| {
            if !e.dir && (e.name.ends_with(".pc") || e.name.ends_with(".txt")) {
                if let Some((year, month)) = heard::year_month(e.name) {
                    if seen.len() < 1200 && seen.insert((year, month)) {
                        return each(Entry { name: &format!("{year:04}-{month:02}.dat"), dir: false, size: e.size });
                    }
                }
            }
            true
        });
        if r == Err(Error::Missing) {
            Ok(())
        } else {
            r
        }
    }
    fn size(&self, p: &str) -> Res<u64> {
        self.card.size(p)
    }
    fn free(&self) -> Res<u64> {
        self.card.free()
    }
    fn write(&self, p: &str, data: &[u8]) -> Res<()> {
        self.write_now()?;
        self.card.write(p, data)
    }
    fn write_at(&self, p: &str, at: u64, data: &[u8]) -> Res<()> {
        self.write_now()?;
        self.card.write_at(p, at, data)
    }
    fn make_dir(&self, p: &str) -> Res<()> {
        self.write_now()?;
        self.card.make_dir(p)
    }
    fn remove(&self, p: &str) -> Res<()> {
        self.write_now()?;
        self.card.remove(p)
    }
    fn rename(&self, p: &str, to: &str) -> Res<()> {
        self.write_now()?;
        self.card.rename(p, to)
    }
}
fn slots(name: &str) -> Slots {
    Slots::new(&format!("/3ds/Fliptune/link/{name}"), ft_base::crc32(0, name.as_bytes()), ft_link::CHUNK)
}
fn read(s: &mut Slots, card: &dyn Files) -> Res<String> {
    match s.load(card) {
        Ok(v) => String::from_utf8(v).map_err(|_| Error::Bad("link")),
        Err(Error::Missing | Error::Short | Error::Bad(_)) => Ok(String::new()),
        Err(e) => Err(e),
    }
}
pub struct Book {
    pub owners: String,
    folders: Slots,
    leave: Slots,
    pub resume: Option<Resume>,
}
impl Book {
    pub fn load(card: &dyn Files, date: Date) -> Res<Self> {
        let (mut folders, mut leave) = (slots("owners"), slots("resume"));
        let owners = read(&mut folders, card)?;
        let saved = read(&mut leave, card)?;
        let resume = (|| {
            let mut f = saved.split('\0');
            let when = f.next()?.parse().ok()?;
            let at = f.next()?.parse().ok()?;
            let path = f.next()?.into();
            let title = f.next()?.into();
            (minutes(date).abs_diff(when) <= 7 * 1440).then_some(Resume { when, at, path, title })
        })();
        Ok(Self { owners, folders, leave, resume })
    }
    pub fn record(&mut self, fs: &Disk, date: Date, r: Record) -> Reply<Option<News>> {
        use Record::*;
        match r {
            Resume(r) => {
                let when = if r.when == 0 { minutes(date) } else { r.when };
                let s = if r.done { String::new() } else { format!("{when}\0{}\0{}\0{}", r.at, r.song, r.title) };
                self.leave.save(fs, s.as_bytes())?;
                self.resume = (!r.done && minutes(date).abs_diff(when) <= 7 * 1440).then(|| super::port::Resume {
                    when,
                    at: r.at,
                    path: r.song.into(),
                    title: r.title.into(),
                });
                return Ok(Some(News::Resume(self.resume.clone().unwrap_or_default())));
            }
            Owners(s) => {
                self.folders.save(fs, s.as_bytes())?;
                self.owners = s.into()
            }
            Heard(s) => heard::link::merge(fs, fs.id, s)?,
            RecoverDrawer(_) => store::settle(fs)?,
            TrashPage(path) => {
                let file = path.get(store::ROOT.len() + 1..).ok_or(Status::Rejected)?;
                let m = file.split('/').next().ok_or(Status::Rejected)?;
                let n = store::list(fs, m)?
                    .into_iter()
                    .find(|n| n.place == Place::Ctr && n.file.eq_ignore_ascii_case(file))
                    .ok_or(Status::Rejected)?;
                store::trash(fs, &n, date)?;
            }
            Notes(notes) => {
                let mut v = Vec::new();
                for r in notes {
                    let mut n = store::Note::new(Place::Ctr, r.file)?;
                    n.kind = [
                        Kind::Memo,
                        Kind::Sticky,
                        Kind::Paint,
                        Kind::Diary,
                        Kind::Flip,
                        Kind::Voice,
                        Kind::Photo,
                        Kind::File,
                    ][r.kind as usize];
                    n.pin =
                        [Pin::None, Pin::Song, Pin::Page, Pin::Photo, Pin::List, Pin::Home, Pin::Cover][r.pin as usize];
                    n.color = r.color;
                    n.weather = r.weather;
                    n.at = (r.at != u32::MAX).then_some(r.at);
                    if r.date != 0 {
                        n.date = clock(r.date)
                    }
                    n.song = store::Song {
                        path: r.song.into(),
                        title: r.title.into(),
                        artist: r.artist.into(),
                        seconds: r.seconds,
                    };
                    v.try_reserve(1).map_err(|_| Status::Space)?;
                    v.push(n);
                }
                store::index_batch(fs, &v)?
            }
        }
        Ok(None)
    }
}
pub fn sticky(fs: &dyn Files, date: Date, color: u8, text: &str) -> Res<()> {
    let mut n = store::create(fs, date, "txt")?;
    n.kind = Kind::Sticky;
    n.color = color;
    n.date = date;
    n.pin = Pin::Home;
    store::save(fs, &n, None, |s| s.put(text.as_bytes()))?;
    Ok(())
}
