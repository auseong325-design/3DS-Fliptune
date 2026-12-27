// SPDX-License-Identifier: MIT
use crate::{hash::Hash, path, word, Access, Player, Record, Reply, Status, View, CHUNK, ROOT};
use alloc::{boxed::Box, string::String};
use core::fmt::Write;
use ft_base::{Error, Files, Source};
use Status::*;

pub(super) const PARTS: &str = "/3ds/Fliptune/.link-parts";
pub(super) const BIN: &str = "/3ds/Fliptune/.link-trash";
const MAX: u64 = i32::MAX as u64;
const SAMPLE: u32 = 65536;

#[derive(Default, PartialEq, Clone, Copy)]
enum Mode {
    #[default]
    Idle,
    List,
    Fetch,
    Put,
    Sum,
    Resume,
}
#[derive(Default, PartialEq, Clone, Copy)]
enum Work {
    #[default]
    Request,
    MkDir(usize),
    Check,
    Part,
    Limit,
    Remove,
    Room,
    Create,
    Open,
    Rehash,
    Finish,
    Move,
    Collision,
    Publish,
    Rollback,
    Delete,
    BadHash,
    Fingerprint,
    List,
    ListOpen,
    ListPage,
    Track,
}
pub(super) struct Transfer {
    mode: Mode,
    work: Work,
    src: Option<Box<dyn Source>>,
    hash: Hash,
    target: String,
    temp: String,
    trash: String,
    expected: Option<[u8; 32]>,
    flags: u8,
    have: u32,
    old: bool,
    trash_only: bool,
    attempt: u8,
    directory: Option<Box<dyn ft_base::files::Directory>>,
    timed: bool,
    skip: usize,
    listed: usize,
    pages: usize,
    more: bool,
}
impl Default for Transfer {
    fn default() -> Self {
        Self {
            mode: Mode::Idle,
            work: Work::Request,
            src: None,
            hash: Hash::new(),
            target: String::new(),
            temp: String::new(),
            trash: String::new(),
            expected: None,
            flags: 0,
            have: 0,
            old: false,
            trash_only: false,
            attempt: 1,
            directory: None,
            timed: false,
            skip: 0,
            listed: 0,
            pages: 0,
            more: false,
        }
    }
}
impl From<Error> for Status {
    fn from(e: Error) -> Self {
        match e {
            Error::Full | Error::NoMemory => Space,
            Error::Stopped => Stop,
            _ => Disk,
        }
    }
}
pub(super) struct Turn<'a> {
    pub card: &'a dyn Files,
    pub player: &'a mut dyn Player,
    pub view: &'a mut View,
    pub op: u8,
    pub p: &'a [u8],
    pub out: &'a mut [u8],
    pub now: u64,
}
pub(super) type Result = Reply<Option<(Status, usize)>>;
fn done(n: usize) -> Result {
    Ok(Some((OkStatus, n)))
}
fn again(out: &mut [u8], at: u32, more: bool) -> Result {
    out[..4].copy_from_slice(&at.to_le_bytes());
    Ok(Some((if more { Again } else { OkStatus }, 4)))
}
fn reserve(s: &mut String, n: usize) -> Reply<()> {
    s.try_reserve(n).map_err(|_| Space)
}
fn checked(p: &[u8], a: Access) -> Reply<&str> {
    core::str::from_utf8(p).ok().filter(|s| path::allowed(s, a)).ok_or(Rejected)
}
fn size(c: &dyn Files, path: &str) -> Reply<Option<u32>> {
    match c.size(path) {
        Ok(n) if n <= MAX => Ok(Some(n as u32)),
        Err(Error::Missing) => Ok(None),
        _ => Err(Disk),
    }
}
fn read(f: &mut Option<Box<dyn Source>>, at: u32, p: &mut [u8]) -> Reply<()> {
    if f.as_mut().ok_or(Disk)?.read_at(at as u64, p)? != p.len() {
        return Err(Disk);
    }
    Ok(())
}
impl Transfer {
    pub fn active(&self) -> bool {
        self.mode != Mode::Idle || self.work != Work::Request
    }
    fn finish(&mut self, n: usize) -> Result {
        *self = Self::default();
        done(n)
    }
    fn path(&mut self, t: &mut Turn<'_>, a: Access, from: usize) -> Reply<()> {
        let s = checked(&t.p[from..], a)?;
        t.view.start(s, t.now)?;
        reserve(&mut self.target, ROOT.len() + s.len() + 1)?;
        self.target.push_str(ROOT);
        if !s.is_empty() {
            self.target.push('/');
            self.target.push_str(s)
        }
        Ok(())
    }
    pub fn one(&mut self, t: &mut Turn<'_>) -> Result {
        if self.more {
            if t.op != 3 || !t.p.is_empty() {
                return Err(Invalid);
            }
            self.more = false;
        }
        if self.work != Work::Request {
            return self.advance(t);
        }
        if self.mode == Mode::List && t.op != 3 {
            *self = Self::default()
        }
        let p = t.p;
        if self.mode != Mode::Idle {
            let v = &mut *t.view;
            let left = (v.total - v.done) as usize;
            match (self.mode, t.op, p.len()) {
                (Mode::List, 3, 0) => return self.list(t),
                (Mode::Resume, 3, 0) => return self.rehash(t),
                (Mode::Fetch, 9, 0) if left > 0 => {
                    let n = CHUNK.min(left);
                    read(&mut self.src, v.done, &mut t.out[..n])?;
                    self.hash.add(&t.out[..n]);
                    v.progress(n, t.now);
                    return done(n);
                }
                (Mode::Fetch, 10, 0) if left == 0 => {
                    t.out[..32].copy_from_slice(&core::mem::replace(&mut self.hash, Hash::new()).finish());
                    return self.finish(32);
                }
                (Mode::Put, 6, n) if n > 0 && n <= left => {
                    if !t.player.safe_to_write() {
                        return Err(Busy);
                    }
                    t.card.write_at(&self.temp, v.done as u64, p)?;
                    self.hash.add(p);
                    v.progress(n, t.now);
                    return done(0);
                }
                (Mode::Put, 7, n) if n == if self.expected.is_some() { 0 } else { 32 } => {
                    let sum = core::mem::replace(&mut self.hash, Hash::new()).finish();
                    let wanted = self.expected.as_ref().map_or(p, |d| &d[..]);
                    self.work = if left != 0 || sum != wanted { Work::BadHash } else { Work::Finish };
                    return Ok(None);
                }
                _ => return Err(Invalid),
            }
        }
        match t.op {
            2 | 16 => {
                self.path(t, Access::List, 0)?;
                self.timed = t.op == 16;
                self.mode = Mode::List;
                self.work = Work::List;
            }
            5 | 17 => {
                let matched = t.op == 17;
                let offset = if matched { 37 } else { 4 };
                if p.len() <= offset {
                    return Err(Invalid);
                }
                let total = word(p);
                if total > i32::MAX as u32 {
                    return Err(Rejected);
                }
                self.path(t, if matched { Access::Match } else { Access::Put }, offset)?;
                t.view.total = total;
                reserve(&mut self.temp, PARTS.len() + 72)?;
                self.temp.push_str(PARTS);
                self.temp.push('/');
                if matched {
                    self.flags = p[4];
                    if self.flags > 3 {
                        return Err(Rejected);
                    }
                    let mut hash = [0; 32];
                    hash.copy_from_slice(&p[5..37]);
                    for b in hash {
                        write!(self.temp, "{b:02x}").map_err(|_| Space)?
                    }
                    self.expected = Some(hash);
                } else {
                    self.temp.push_str("upload")
                }
                self.temp.push_str(".part");
                self.mode = Mode::Put;
                self.work = Work::Check;
            }
            8 | 19 => {
                self.path(t, Access::Read, 0)?;
                let f = t.card.open(&self.target)?;
                if f.len() > MAX {
                    return Err(Disk);
                }
                t.view.total = f.len() as u32;
                self.src = Some(f);
                t.out[..4].copy_from_slice(&t.view.total.to_le_bytes());
                if t.op == 8 {
                    self.mode = Mode::Fetch;
                    return done(4);
                }
                self.mode = Mode::Sum;
                self.hash.add(&t.out[..4]);
                self.work = Work::Fingerprint;
            }
            12 | 13 => {
                self.path(t, Access::Track, 0)?;
                if size(t.card, &self.target)?.is_none() {
                    return Err(Disk);
                }
                self.work = Work::Track
            }
            18 => {
                self.path(t, Access::Match, 0)?;
                self.trash_only = true;
                self.flags = 3;
                self.work = Work::Check
            }
            _ => return Err(Invalid),
        }
        Ok(None)
    }

    fn advance(&mut self, t: &mut Turn<'_>) -> Result {
        use Work::*;
        let v = &mut *t.view;
        let c = t.card;
        let drawer = v.file.split('/').next().is_some_and(|s| s.eq_ignore_ascii_case("drawer"));
        if matches!(self.work, MkDir(_) | Remove | Create | Move | Publish | Rollback | Delete | BadHash)
            && !t.player.safe_to_write()
        {
            return Err(Busy);
        }
        match self.work {
            Request => return Err(Invalid),
            Track => {
                t.player.track(&self.target, t.op == 12)?;
                return self.finish(0);
            }
            List => {
                if drawer && self.timed {
                    if !t.player.safe_to_write() {
                        return Err(Busy);
                    }
                    t.player.record(Record::RecoverDrawer(&self.target))?
                }
                self.work = Work::ListOpen;
            }
            ListOpen => {
                self.directory = t.card.directory(&self.target)?;
                self.work = Work::ListPage;
                return Ok(None);
            }
            ListPage => {
                self.work = Request;
                return self.list(t);
            }
            Check => {
                self.old = size(c, &self.target)?.is_some();
                if self.old && self.flags & 1 == 0 {
                    return Err(Exists);
                }
                if self.trash_only {
                    if !self.old {
                        return Err(Disk);
                    }
                    self.work = Move
                } else {
                    self.work = MkDir(ROOT.len() + 1)
                }
            }
            MkDir(start) => {
                if let Some(n) = self.target[start..].find('/') {
                    c.make_dir(&self.target[..start + n])?;
                    self.work = MkDir(start + n + 1);
                    if self.expected.is_some() {
                        self.more = true;
                        return again(t.out, 0, true);
                    }
                } else {
                    self.work = if self.expected.is_some() { Part } else { Room }
                }
            }
            Part => {
                if let Some(n) = size(c, &self.temp)? {
                    if n <= v.total {
                        self.have = n;
                        self.work = Room
                    } else {
                        self.work = Remove
                    }
                } else {
                    self.work = Limit
                }
            }
            Limit => {
                // Never evict an unrecognised file.
                let mut count = 0;
                let mut first = [0; 69];
                let mut oldest = u32::MAX;
                c.list(PARTS, &mut |e| {
                    let name = e.name;
                    if !e.dir
                        && name.len() == 69
                        && name.ends_with(".part")
                        && name.as_bytes()[..64].iter().all(u8::is_ascii_hexdigit)
                    {
                        let mut path = [0u8; 128];
                        let n = PARTS.len();
                        path[..n].copy_from_slice(PARTS.as_bytes());
                        path[n] = b'/';
                        path[n + 1..n + 70].copy_from_slice(name.as_bytes());
                        let stamp = t.player.modified(core::str::from_utf8(&path[..n + 70]).unwrap_or(""));
                        if count == 0 || stamp < oldest {
                            first.copy_from_slice(name.as_bytes());
                            oldest = stamp
                        }
                        count += 1;
                    }
                    true
                })?;
                if count >= 8 {
                    reserve(&mut self.trash, PARTS.len() + 70)?;
                    self.trash.push_str(PARTS);
                    self.trash.push('/');
                    self.trash.push_str(core::str::from_utf8(&first).map_err(|_| Disk)?);
                    self.work = Remove
                } else {
                    self.work = Room
                }
            }
            Remove => {
                c.remove(if self.trash.is_empty() { &self.temp } else { &self.trash })?;
                self.trash.clear();
                self.work = Room;
                self.more = true;
                return again(t.out, 0, true);
            }
            Room => {
                if c.free().is_ok_and(|n| n < u64::from(v.total - self.have)) {
                    return Err(Space);
                }
                self.work = if self.have != 0 { Open } else { Create }
            }
            Create => {
                c.write(&self.temp, &[])?;
                self.work = Request;
                return if self.expected.is_some() { again(t.out, 0, false) } else { done(0) };
            }
            Open => {
                let f = c.open(&self.temp)?;
                if f.len() != self.have as u64 {
                    return Err(Disk);
                }
                self.src = Some(f);
                self.mode = Mode::Resume;
                self.work = Rehash
            }
            Rehash => return self.rehash(t),
            Fingerprint => {
                let whole = v.total <= 3 * SAMPLE;
                let end = if whole { v.total } else { 3 * SAMPLE };
                if v.done == end {
                    let digest = core::mem::replace(&mut self.hash, Hash::new()).finish();
                    t.out[..4].copy_from_slice(&v.total.to_le_bytes());
                    t.out[4..36].copy_from_slice(&digest);
                    return self.finish(36);
                }
                let at = if whole {
                    v.done
                } else {
                    [0, (v.total / 2 - SAMPLE / 2) & !511, v.total - SAMPLE][(v.done / SAMPLE) as usize]
                        + v.done % SAMPLE
                };
                let n = (end - v.done).min(SAMPLE - v.done % SAMPLE).min(CHUNK as u32) as usize;
                read(&mut self.src, at, &mut t.out[..n])?;
                self.hash.add(&t.out[..n]);
                v.progress(n, t.now)
            }
            Finish => {
                if size(c, &self.temp)? != Some(v.total) {
                    return Err(Mismatch);
                }
                self.work = if self.old { Move } else { Publish }
            }
            Move => {
                if drawer {
                    t.player.record(Record::TrashPage(&self.target))?;
                } else {
                    self.trash.clear();
                    reserve(&mut self.trash, BIN.len() + v.file.len() + 16)?;
                    // Keep the original leaf and a short, stable discriminator for its folder.
                    let leaf = ft_base::files::name(&self.target);
                    let id = ft_base::crc32(0, v.file.as_bytes());
                    write!(self.trash, "{BIN}/{id:08x}-{:02}-{leaf}", self.attempt).map_err(|_| Space)?;
                    if c.rename(&self.target, &self.trash).is_err() {
                        if self.attempt == 99 {
                            return Err(Disk);
                        }
                        self.attempt += 1;
                        self.work = Work::Collision;
                        return Ok(None);
                    }
                }
                if self.trash_only {
                    t.player.changed(&self.target);
                    return self.finish(0);
                }
                self.work = Publish
            }
            Collision => {
                if size(c, &self.trash)?.is_none() {
                    return Err(Disk);
                }
                self.work = Move
            }
            Publish => {
                if c.rename(&self.temp, &self.target).is_err() {
                    if self.old && !drawer {
                        self.work = Rollback;
                        return Ok(None);
                    }
                    return Err(Disk);
                }
                t.player.changed(&self.target);
                if self.old && !drawer && self.flags & 2 == 0 && !t.player.now().path.eq_ignore_ascii_case(&v.file) {
                    self.work = Delete;
                    return Ok(None);
                }
                return self.placed(t);
            }
            Rollback => {
                let _ = c.rename(&self.trash, &self.target);
                return Err(Disk);
            }
            Delete => {
                let _ = c.remove(&self.trash);
                return self.placed(t);
            }
            BadHash => {
                let _ = c.remove(&self.temp);
                return Err(Mismatch);
            }
        }
        Ok(None)
    }
    fn placed(&mut self, t: &mut Turn<'_>) -> Result {
        if self.expected.is_some() {
            t.out[..4].copy_from_slice(&t.player.modified(&self.target).to_le_bytes());
            self.finish(4)
        } else {
            self.finish(0)
        }
    }
    fn rehash(&mut self, t: &mut Turn<'_>) -> Result {
        let v = &mut *t.view;
        let n = (self.have - v.done).min(CHUNK as u32) as usize;
        read(&mut self.src, v.done, &mut t.out[..n])?;
        self.hash.add(&t.out[..n]);
        v.progress(n, t.now);
        let more = v.done < self.have;
        if !more {
            self.src = None;
            self.mode = Mode::Put;
            v.rate_from = t.now;
            v.base = v.done
        }
        self.work = Work::Request;
        again(t.out, v.done, more)
    }

    fn list(&mut self, t: &mut Turn<'_>) -> Result {
        let mut used = 0;
        let mut scanned = 0;
        let folder = &t.view.file;
        let mut more = false;
        let fixed = if self.timed { 11 } else { 7 };
        let mut skip = self.skip;
        let mut long = false;
        let mut row = |e: ft_base::Entry| {
            if skip != 0 {
                skip -= 1;
                return true;
            }
            if scanned >= 160 || used + fixed + e.name.len().min(240) > CHUNK {
                more = true;
                return false;
            }
            scanned += 1;
            if !path::name(e.name)
                || (!e.dir && e.size > MAX)
                || (folder.is_empty() && (!e.dir || !path::root(e.name)))
                || (folder == path::HEARD && (e.dir || !path::heard(e.name)))
                || folder.len() + usize::from(!folder.is_empty()) + e.name.len() > 460
            {
                return true;
            }
            if self.listed >= 50000 {
                long = true;
                return false;
            }
            let dst = &mut t.out[used..];
            dst[0] = e.dir as u8;
            dst[1..5].copy_from_slice(&(if e.dir { 0 } else { e.size as u32 }).to_le_bytes());
            if self.timed {
                let mut pathbuf = [0; 512];
                let n = self.target.len();
                pathbuf[..n].copy_from_slice(self.target.as_bytes());
                pathbuf[n] = b'/';
                pathbuf[n + 1..n + 1 + e.name.len()].copy_from_slice(e.name.as_bytes());
                let stamp = t.player.modified(core::str::from_utf8(&pathbuf[..n + 1 + e.name.len()]).unwrap_or(""));
                dst[5..9].copy_from_slice(&stamp.to_le_bytes())
            }
            dst[fixed - 2..fixed].copy_from_slice(&(e.name.len() as u16).to_le_bytes());
            dst[fixed..fixed + e.name.len()].copy_from_slice(e.name.as_bytes());
            used += fixed + e.name.len();
            self.listed += 1;
            true
        };
        if let Some(dir) = self.directory.as_mut() {
            // Even 32 maximum-length names and dates fit in a single response.
            more = dir.page(&mut row)?;
        } else {
            t.card.list(&self.target, &mut row)?;
            self.skip += scanned;
        }
        self.pages += 1;
        if long || self.pages > 4096 {
            return Err(Invalid);
        }
        if more {
            Ok(Some((Again, used)))
        } else {
            self.finish(used)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    struct Rows(usize);
    impl ft_base::files::Directory for Rows {
        fn page(&mut self, each: &mut dyn FnMut(ft_base::Entry) -> bool) -> ft_base::Res<bool> {
            let from = self.0;
            for i in from..(from + 32).min(2000) {
                let name = alloc::format!("{i:04}.mp3");
                assert!(each(ft_base::Entry { name: &name, dir: false, size: i as u64 }));
                self.0 += 1;
            }
            Ok(self.0 != from)
        }
    }
    #[test]
    fn forward_pages() {
        let c = crate::tests::card();
        let mut player = crate::tests::Stub::default();
        let mut view = View::new(crate::Ipv4Addr::LOCALHOST);
        view.start("music", 0).unwrap();
        let mut out = crate::buffer().unwrap();
        let mut t =
            Turn { card: &c, player: &mut player, view: &mut view, op: 3, p: &[], out: &mut out[..CHUNK], now: 0 };
        let mut f =
            Transfer { mode: Mode::List, directory: Some(Box::new(Rows(0))), timed: true, ..Transfer::default() };
        let mut count = 0;
        for page in 0..64 {
            let (status, n) = f.one(&mut t).unwrap().unwrap();
            assert_eq!(status, if page == 63 { OkStatus } else { Again });
            assert!(n <= 32 * 19);
            for row in t.out[..n].as_chunks::<19>().0 {
                assert_eq!(word(&row[1..]), count);
                count += 1;
            }
        }
        assert_eq!(count, 2000);
        assert!(!f.active())
    }
}
