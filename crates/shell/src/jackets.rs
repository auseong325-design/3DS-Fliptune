// SPDX-License-Identifier: GPL-3.0-only
//! Photo choices live beside the library, independently from the original files and from drawings.
//! Only the worker touches the card. A new picture is decoded successfully before it can replace a choice.
use alloc::{collections::BTreeMap, format, string::String, vec::Vec};
use ft_base::{crc32, slots::Slots, Error, Files, Rd, Res, Wr};
use ft_library::{
    covers::{Look, Seen},
    mark, Library, HOME,
};

const LIMIT: usize = 128 << 10;
const KIND: u32 = u32::from_le_bytes(*b"JKT1");
const BAD: Error = Error::Bad("cover choices");
type Key = (bool, u64);
pub type Request = (bool, u64, Option<String>);

fn valid(path: &str) -> bool {
    path.len() <= 1024
        && path.starts_with('/')
        && !path.contains(['\0', '\\', ':'])
        && path[1..].split('/').all(|s| !matches!(s, "" | "." | ".."))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choices(BTreeMap<Key, (String, u64)>);
impl Choices {
    fn read(file: &mut Slots, fs: &dyn Files) -> Res<Self> {
        let bytes = match file.load_for_update(fs) {
            Err(Error::Missing) => return Ok(Self::default()),
            other => other?,
        };
        let mut r = Rd::new(&bytes);
        let mut map = BTreeMap::new();
        while r.left() != 0 {
            let scope = r.u8()?;
            let key = (scope != 0, r.u64le()?);
            let stamp = r.u64le()?;
            let path = r.str()?;
            if scope > 1 || stamp == 0 || !valid(&path) || map.insert(key, (path, stamp)).is_some() {
                return Err(BAD);
            }
        }
        Ok(Self(map))
    }
    fn file() -> Slots {
        Slots::new(&format!("{HOME}/jackets"), KIND, LIMIT)
    }
    pub fn load(fs: &dyn Files) -> Res<Self> {
        Self::read(&mut Self::file(), fs)
    }
    pub fn get(&self, album: bool, id: u64) -> Option<&(String, u64)> {
        self.0.get(&(album, id))
    }
    fn change(fs: &dyn Files, key: Key, value: Option<(String, u64)>) -> Res<Self> {
        // Merge against the newest intact slot, never against a stale snapshot of another card.
        let mut slots = Self::file();
        let mut next = Self::read(&mut slots, fs)?;
        if let Some((path, stamp)) = value {
            if !valid(&path) || stamp == 0 {
                return Err(BAD);
            }
            next.0.insert(key, (path, stamp));
        } else {
            next.0.remove(&key);
        }
        let mut w = Wr::new();
        for (&(album, id), (path, stamp)) in &next.0 {
            w.u8(album as u8).u64(id).u64(*stamp).str(path);
        }
        if w.data.len() > LIMIT {
            return Err(Error::Full);
        }
        fs.make_dir(HOME)?;
        slots.save(fs, &w.data)?;
        Ok(next)
    }
}

/// Verification is incremental, with exactly the same scaling, memory limits and format support as playback.
#[derive(Default)]
pub struct Work {
    queue: alloc::collections::VecDeque<Request>,
    look: Option<Look>,
    stamp: Option<u64>,
}
impl Work {
    pub fn ask(&mut self, request: Request) {
        self.queue.push_back(request);
    }
    pub fn pending(&self) -> bool {
        !self.queue.is_empty()
    }
    pub fn check(&mut self, fs: &dyn Files, lib: &Library, new: bool) -> Res<bool> {
        let Some((_, _, Some(path))) = self.queue.front() else { return Ok(true) };
        if self.stamp.is_some() {
            return Ok(true);
        }
        if !valid(path) {
            return Err(BAD);
        }
        let look = self.look.get_or_insert_with(|| {
            Look::new(lib, Vec::new(), 256, crate::covers::limit(new)).first(path.clone(), None)
        });
        match look.step(fs)? {
            Seen::Working => Ok(false),
            Seen::Nothing => Err(BAD),
            Seen::Picture(image) => {
                self.stamp = Some((mark(path) ^ (crc32(0, &image.rgb) as u64).rotate_left(23)).max(1));
                self.look = None;
                Ok(true)
            }
        }
    }
    pub fn save(&self, fs: &dyn Files) -> Res<Choices> {
        let (album, id, path) = self.queue.front().ok_or(BAD)?;
        let value = match path {
            Some(p) => Some((p.clone(), self.stamp.ok_or(BAD)?)),
            None => None,
        };
        Choices::change(fs, (*album, *id), value)
    }
    pub fn done(&mut self) {
        self.look = None;
        self.stamp = None;
        self.queue.pop_front();
    }
    pub fn finish(&mut self, fs: &dyn Files, lib: &Library, new: bool) -> Res<()> {
        let mut result = Ok(());
        while self.pending() {
            match self.check(fs, lib, new) {
                Ok(false) => continue,
                Ok(true) => {
                    if let Err(e) = self.save(fs) {
                        result = Err(e);
                    }
                }
                Err(e) => result = Err(e),
            }
            self.done();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::Mem;
    #[test]
    fn independent_scopes_and_previous_good_slot() {
        let fs = Mem::new();
        assert_eq!(Choices::load(&fs), Ok(Choices::default()));
        let one = Choices::change(&fs, (true, 7), Some(("/음악/앨범.jpg".into(), 8))).unwrap();
        let both = Choices::change(&fs, (false, 7), Some(("/DCIM/01.png".into(), 1))).unwrap();
        assert_eq!(Choices::load(&fs), Ok(both.clone()));
        assert_eq!(both.get(true, 7), one.get(true, 7));
        assert_ne!(both.get(false, 7), one.get(false, 7));
        assert!(Choices::change(&fs, (false, 7), Some(("/../bad.png".into(), 2))).is_err());
        assert_eq!(Choices::load(&fs), Ok(both.clone()));
        assert_eq!(Choices::change(&fs, (false, 7), None), Ok(one));
        fs.write(&format!("{HOME}/jackets.a"), b"interrupted").unwrap();
        assert_eq!(Choices::load(&fs), Ok(both));
    }
    #[test]
    fn a_missing_or_broken_photo_preserves_the_last_choice() {
        let fs = Mem::new();
        let expected = Choices::change(&fs, (false, 17), Some(("/DCIM/before.png".into(), 42))).unwrap();
        fs.write("/bad.png", b"not pixels").unwrap();
        for path in ["/missing.jpg", "/bad.png"] {
            let mut w = Work::default();
            w.ask((false, 17, Some(path.into())));
            assert!(w.finish(&fs, &Library::default(), false).is_err());
            assert_eq!(Choices::load(&fs), Ok(expected.clone()));
            assert!(!w.pending());
        }
    }
}
