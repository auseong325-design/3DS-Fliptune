// SPDX-License-Identifier: MIT
//! File paths are relative to the SD archive. Never open or stat each entry while listing.
use super::*;
use alloc::string::String;
use ft_base::Files;
fn camera_folder(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 8
        && matches!(b[0], b'1'..=b'9')
        && b[..3].iter().all(u8::is_ascii_digit)
        && b[3..].eq_ignore_ascii_case(b"NIN03")
}
fn camera_file(name: &str) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else { return false };
    let b = stem.as_bytes();
    (ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("mpo"))
        && b.len() > 4
        && b[..4].eq_ignore_ascii_case(b"HNI_")
        && b[4..].iter().all(u8::is_ascii_digit)
}
pub use ft_image::supported;
/// These can have a prepared page file on the card even without a native decoder.
pub fn listed(name: &str) -> bool {
    ft_image::picture_kind(name).is_some()
}
fn path(dir: &str, name: &str) -> Res<String> {
    if name.is_empty() || name.len() > 1024 || name.contains(['/', '\\', '\0', ':']) || matches!(name, "." | "..") {
        return Err(BAD);
    }
    let mut s = String::new();
    let dir = dir.trim_end_matches('/');
    s.try_reserve_exact(dir.len() + name.len() + 1).map_err(|_| Error::NoMemory)?;
    s.push_str(dir);
    s.push('/');
    s.push_str(name);
    Ok(s)
}
pub struct Album {
    cursor: Option<Box<dyn ft_base::files::Directory>>,
    dirs: Vec<String>,
    next: usize,
    photos: Vec<Photo>,
    camera: bool,
    left: usize,
    pub skipped: usize,
    /// Why a folder could not be read
    failed: Option<Error>,
}
impl Album {
    /// One page per worker turn when supported. EXIF dates are filled by header requests, never guessed from file names.
    pub fn dcim(fs: &dyn Files, limit: usize) -> Res<Self> {
        let mut a = Self {
            cursor: None,
            dirs: Vec::new(),
            next: 0,
            photos: Vec::new(),
            camera: true,
            left: limit,
            skipped: 0,
            failed: None,
        };
        fs.list("/DCIM", &mut |e| {
            if e.dir && camera_folder(e.name) {
                if a.left < 64 || a.dirs.len() == 900 || a.dirs.try_reserve_exact(1).is_err() {
                    a.skipped += 1;
                    return false;
                }
                if let Ok(s) = path("/DCIM", e.name) {
                    a.left -= 64;
                    a.dirs.push(s)
                } else {
                    a.skipped += 1
                }
            }
            true
        })?;
        a.dirs.sort_unstable_by(|a, b| natural(a, b));
        Ok(a)
    }
    /// Several folders as one, in this order
    pub fn folders(dirs: &[String], limit: usize) -> Res<Self> {
        let mut all: Option<Self> = None;
        for d in dirs {
            let mut one = Self::folder(d, all.as_ref().map_or(limit, |a| a.left))?;
            match &mut all {
                Some(a) => {
                    a.dirs.try_reserve(1).map_err(|_| Error::NoMemory)?;
                    a.dirs.append(&mut one.dirs);
                    a.left = one.left;
                }
                None => all = Some(one),
            }
        }
        all.ok_or(Error::Missing)
    }
    pub fn folder(dir: &str, limit: usize) -> Res<Self> {
        if !dir.starts_with('/')
            || dir.contains(['\0', ':', '\\'])
            || dir.split('/').any(|s| matches!(s, "." | ".."))
            || dir.len() > 4096
        {
            return Err(BAD);
        }
        let left = limit.checked_sub(dir.len() + size_of::<String>()).ok_or(Error::TooBig)?;
        let mut dirs = Vec::new();
        dirs.try_reserve_exact(1).map_err(|_| Error::NoMemory)?;
        let mut s = String::new();
        s.try_reserve_exact(dir.len()).map_err(|_| Error::NoMemory)?;
        s.push_str(dir);
        dirs.push(s);
        Ok(Self { cursor: None, dirs, next: 0, photos: Vec::new(), camera: false, left, skipped: 0, failed: None })
    }
    /// True when there is no other folder. One that has gone, or that cannot be read, is left out: the others are shown without it.
    pub fn step(&mut self, fs: &dyn Files) -> Res<bool> {
        if self.next == self.dirs.len() {
            return Ok(true);
        }
        match self.page(fs) {
            Ok(true) => return Ok(false),
            Ok(false) => {}
            Err(e) => self.failed = Some(e),
        }
        self.cursor = None;
        self.next += 1;
        Ok(self.next == self.dirs.len())
    }
    /// True when this folder has more.
    fn page(&mut self, fs: &dyn Files) -> Res<bool> {
        let Some(dir) = self.dirs.get(self.next) else { return Ok(false) };
        if self.cursor.is_none() {
            self.cursor = fs.directory(dir)?
        }
        let mut add = |e: ft_base::Entry<'_>| {
            if e.dir || !(if self.camera { camera_file(e.name) } else { listed(e.name) }) {
                return true;
            }
            let Ok(path) = path(dir, e.name) else {
                self.skipped += 1;
                return true;
            };
            if self.photos.len() == self.photos.capacity() {
                let grow = self.photos.len().clamp(1, 256);
                let n = grow * size_of::<Photo>();
                if n > self.left || self.photos.try_reserve_exact(grow).is_err() {
                    self.skipped += 1;
                    return false;
                }
                self.left -= n;
            }
            if path.capacity() > self.left {
                self.skipped += 1;
                return false;
            }
            self.left -= path.capacity();
            self.photos.push(Photo { path, bytes: e.size, date: None });
            true
        };
        if let Some(cursor) = self.cursor.as_mut() {
            return cursor.page(&mut add);
        }
        fs.list(dir, &mut add).map(|_| false)
    }
    pub fn finish(mut self) -> Res<Vec<Photo>> {
        if self.next != self.dirs.len() {
            return Err(Error::Short);
        }
        if let Some(e) = self.failed.filter(|_| self.photos.is_empty()) {
            return Err(e);
        }
        self.photos.sort_unstable_by(|a, b| natural(&a.path, &b.path));
        Ok(self.photos)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read_only() {
        let fs = ft_base::Mem::new();
        for path in [
            "/DCIM/101NIN03/HNI_0001.mpo",
            "/DCIM/100nin03/hni_0002.jpg",
            "/DCIM/100nin03/HNI_0010.JPG",
            "/DCIM/099NIN03/HNI_0123.JPG",
            "/DCIM/100nin03/HNI_0012.avi",
            "/DCIM/100nin03/other.jpg",
        ] {
            fs.put(path, include_bytes!("../tests/data/pair").as_slice())
        }
        let before = fs.paths();
        let mut a = Album::dcim(&fs, 1 << 20).unwrap();
        assert!(!a.step(&fs).unwrap());
        assert!(a.step(&fs).unwrap());
        let photos = a.finish().unwrap();
        assert_eq!(photos.len(), 3);
        assert_eq!(photos[0].name(), "hni_0002.jpg");
        let mut v = Viewer::new(photos, 0, 3 << 20).unwrap();
        let r = v.request(false).unwrap();
        let j = r.open(fs.open(&v.current().path).unwrap()).unwrap();
        v.accept(r, j.finish());
        assert_eq!(v.current().date.unwrap().day, 25);
        assert_eq!(before, fs.paths())
    }
    #[test]
    fn a_month_is_missing() {
        let fs = ft_base::Mem::new();
        fs.put("/a/1.jpg", &b"x"[..]);
        fs.put("/c/3.jpg", &b"x"[..]);
        let all = |dirs: &[&str]| {
            let dirs: Vec<String> = dirs.iter().map(|&d| d.into()).collect();
            let mut a = Album::folders(&dirs, 1 << 16)?;
            while !a.step(&fs)? {}
            a.finish().map(|p| p.len())
        };
        assert_eq!(all(&["/a", "/b", "/c"]).unwrap(), 2);
        assert_eq!(all(&["/b", "/a"]).unwrap(), 1);
        assert!(all(&["/b"]).is_err());
    }
}
