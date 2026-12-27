// SPDX-License-Identifier: GPL-3.0-only
//! Where there are pictures: walks through the folders of the card, one page of a folder at each step, and hands out an envelope
//! for each one that has some. The camera of the console and the drawer have one for all their folders. The folders that had
//! some last time are looked at before all others, so that their envelopes lie there at once and always in the same places.
use alloc::{boxed::Box, collections::VecDeque, string::String, sync::Arc, vec::Vec};
use ft_base::{files::Directory, sync::Try, Entry, Error, Files, Res};
use ft_media::playable;
use ft_photo::{listed, natural};
use ft_view::work::{Bench, Go, Job, Watch, Work};
use ft_view::Intent;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Camera,
    /// What was made: of both editions
    Drawer,
    Folder,
}
/// The pictures of one place
#[derive(Clone, Debug, PartialEq)]
pub struct Envelope {
    pub what: What,
    pub dirs: Vec<String>,
    pub count: usize,
    /// The first two in the order of their names
    pub first: Vec<String>,
}
impl Envelope {
    /// The name of its folder
    pub fn name(&self) -> &str {
        self.dirs.first().map_or("", |d| d.rsplit('/').next().unwrap_or(d))
    }
    /// The folder that its folder lies in, without the slash at its beginning
    pub fn place(&self) -> &str {
        let d = self.dirs.first().map_or("", |d| d);
        match d.rsplit_once('/') {
            Some(("", _)) => "SD",
            Some((parent, _)) => parent.trim_start_matches('/'),
            None => "",
        }
    }
    pub fn holds(&self, path: &str) -> bool {
        let dir = path.rsplit_once('/').map_or("", |p| p.0);
        self.dirs.iter().any(|d| d.eq_ignore_ascii_case(dir))
    }
    /// More of the same place
    pub fn add(&mut self, more: Envelope) {
        self.dirs.extend(more.dirs);
        self.count += more.count;
        for f in more.first {
            first(&mut self.first, &f);
        }
    }
}
/// Keeps the first two names.
fn first(all: &mut Vec<String>, new: &str) {
    if all.len() == 2 && natural(&all[1], new).is_lt() {
        return;
    }
    all.push(new.into());
    all.sort_unstable_by(|a, b| natural(a, b));
    all.truncate(2);
}

const CAMERA: &str = "/DCIM";
const DRAWERS: [&str; 2] = [ft_drawer::store::ROOT, ft_drawer::store::DSI];
/// Pictures that Luma takes of the screens
const SCREENS: &str = "/luma/screenshots";
/// Where the PC puts pictures
const SENT: &str = "/3ds/Fliptune/photo";
/// Folders at the top of the card that belong to the system, or that are looked at first
const NOT: [&str; 14] = [
    "nintendo 3ds",
    "3ds",
    "luma",
    "dcim",
    "drawer",
    "_dsimusic",
    "_dsiplayer",
    "_nds",
    "cias",
    "gm9",
    "boot9strap",
    "android",
    "system volume information",
    "lost.dir",
];
/// Pictures are looked for first where their name says so.
const LIKELY: [&str; 9] = ["pic", "photo", "image", "camera", "사진", "그림", "앨범", "이미지", "wallpaper"];
/// Limits against a card that has no end
const FOLDERS: usize = 4000;
const DEEP: u8 = 8;
/// Fronts and backs of albums lie beside the songs and are no pictures of anybody.
const COVERS: [&str; 10] =
    ["cover", "folder", "front", "back", "albumart", "album", "artwork", "booklet", "inlay", "disc"];

#[derive(Clone)]
struct Folder {
    path: String,
    deep: u8,
    what: What,
    /// It had pictures last time. What lies in it is looked at when the walk comes by.
    known: bool,
}
#[derive(Default)]
struct Found {
    fresh: Vec<Envelope>,
    over: bool,
    failed: Option<Error>,
}
/// The page's side of it
pub struct Finder {
    work: Watch,
    found: Arc<Try<Found>>,
    /// All folders have been looked at, or it cannot go on.
    pub over: bool,
    pub failed: Option<Error>,
}
#[test]
fn a_dropped_walk_is_not_an_empty_album() {
    let mut out = Vec::new();
    let mut f = Finder::new(&[], &mut out);
    out.clear();
    assert!(f.step(&mut Vec::new()));
    assert!(f.over && f.failed == Some(Error::Stopped));
    assert!(!f.step(&mut Vec::new()));
}
impl Finder {
    pub fn new(known: &[String], out: &mut Vec<Intent>) -> Finder {
        let found = Arc::new(Try::new(Found::default()));
        let first = [(CAMERA, What::Camera), (DRAWERS[0], What::Drawer), (DRAWERS[1], What::Drawer)];
        let first = first.into_iter().chain([(SCREENS, What::Folder), (SENT, What::Folder)]);
        let one = |path: &str, what, known| Folder { path: path.into(), deep: 0, what, known };
        let known = known.iter().filter(|k| k.starts_with('/') && *k != SCREENS && *k != SENT);
        let known = known.map(|k| one(k, What::Folder, true));
        let dirs = first.map(|(path, what)| one(path, what, false)).chain(known);
        let dirs = dirs.chain([one("/", What::Folder, false)]).collect();
        let found_by = found.clone();
        let work = Work::read(Walk {
            dirs,
            here: None,
            now: None,
            tries: 0,
            told: Vec::new(),
            seen: 0,
            failed: None,
            ready: None,
            found: found_by,
        });
        let watch = work.send(out);
        Finder { work: watch, found, over: false, failed: None }
    }
    /// New envelopes for `all`. Those that lie there stay where they are. True when something has changed.
    pub fn step(&mut self, all: &mut Vec<Envelope>) -> bool {
        if self.over {
            return false;
        }
        let Some(mut f) = self.found.get() else { return false };
        if !f.over && self.work.is_over() {
            (f.over, f.failed) = (true, Some(Error::Stopped));
        }
        let fresh = core::mem::take(&mut f.fresh);
        let new = !fresh.is_empty() || self.failed != f.failed;
        (self.over, self.failed) = (f.over, f.failed);
        drop(f);
        for e in fresh {
            match all.iter_mut().find(|a| a.what == e.what && e.what != What::Folder) {
                Some(a) => a.add(e),
                None => all.push(e),
            }
        }
        new || self.over
    }
    pub fn stop(&self) {
        self.work.stop();
    }
}
/// The folder that is read at the moment
struct Here {
    folder: Folder,
    cursor: Option<Box<dyn Directory>>,
    dirs: Vec<String>,
    count: usize,
    first: Vec<String>,
    /// So many of them may be the covers of songs that lie there too.
    covers: usize,
    songs: bool,
}
struct Walk {
    dirs: VecDeque<Folder>,
    here: Option<Here>,
    /// The folder that is read, and how often that has failed
    now: Option<Folder>,
    tries: u8,
    /// Envelopes of folders that were known
    told: Vec<String>,
    seen: usize,
    failed: Option<Error>,
    /// What was found and is not told yet, and whether it was the last
    ready: Option<(Option<Envelope>, bool)>,
    found: Arc<Try<Found>>,
}
impl Walk {
    /// One page of a folder. What was found when that was its last one
    fn step(&mut self, card: &dyn Files) -> Res<Option<Envelope>> {
        let Some(mut h) = self.here.take() else {
            if let Some(folder) = self.dirs.pop_front() {
                self.now = Some(folder.clone());
                let cursor = card.directory(&folder.path)?;
                let h = Here { folder, cursor, dirs: Vec::new(), count: 0, first: Vec::new(), covers: 0, songs: false };
                self.here = Some(h);
            }
            return Ok(None);
        };
        let path = h.folder.path.clone();
        let mut cursor = h.cursor.take();
        let mut each = |e: Entry| {
            h.entry(&e);
            true
        };
        let more = match &mut cursor {
            Some(c) => c.page(&mut each)?,
            None => {
                card.list(&path, &mut each)?;
                false
            }
        };
        h.cursor = cursor;
        (self.tries, self.failed) = (0, None);
        if more {
            self.here = Some(h);
            return Ok(None);
        }
        Ok(self.close(h))
    }
    fn close(&mut self, mut h: Here) -> Option<Envelope> {
        let top = h.folder.path == "/";
        h.dirs.sort_unstable_by(|a, b| natural(a, b));
        if top {
            h.dirs.sort_by_key(|d| {
                let d = d.to_lowercase();
                !LIKELY.iter().any(|w| d.contains(w))
            });
        }
        // the rolls of the camera and the months of the drawer come at once; of all others those of one depth lie together
        let first = h.folder.what != What::Folder;
        if h.folder.known {
            h.dirs.clear();
        }
        let each: Box<dyn Iterator<Item = &String>> =
            if first { Box::new(h.dirs.iter().rev()) } else { Box::new(h.dirs.iter()) };
        for d in each {
            if self.seen < FOLDERS && h.folder.deep < DEEP {
                self.seen += 1;
                let dir = if top { "" } else { &h.folder.path };
                let path = [dir, "/", d].concat();
                let folder = Folder { path, deep: h.folder.deep + 1, what: h.folder.what, known: false };
                if first {
                    self.dirs.push_front(folder);
                } else {
                    self.dirs.push_back(folder);
                }
            }
        }
        // where songs lie, their covers are not worth an envelope
        let few = h.songs && h.count == h.covers;
        let again = self.told.contains(&h.folder.path);
        if h.count == 0 || few || again {
            return None;
        }
        if h.folder.known {
            self.told.push(h.folder.path.clone());
        }
        Some(Envelope {
            what: h.folder.what,
            first: h.first.iter().map(|f| [if top { "" } else { &h.folder.path }, "/", f].concat()).collect(),
            dirs: alloc::vec![h.folder.path],
            count: h.count,
        })
    }
}
impl Here {
    fn entry(&mut self, e: &Entry) {
        let what = self.folder.what;
        if e.dir {
            if self.wanted(e.name) && self.dirs.try_reserve(1).is_ok() {
                self.dirs.push(e.name.into());
            }
        } else if e.name.starts_with('.') || what == What::Drawer && self.folder.deep == 0 {
            // `.` begins what other systems keep beside the pictures
        } else if listed(e.name) {
            self.count += 1;
            first(&mut self.first, e.name);
            let stem = ft_base::files::stem(e.name).to_ascii_lowercase();
            self.covers += COVERS.iter().any(|c| stem.contains(c)) as usize;
        } else {
            let kind = e.name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            self.songs |= playable(&kind);
        }
    }
    fn wanted(&self, name: &str) -> bool {
        match (self.folder.what, self.folder.deep) {
            (_, 0) if self.folder.path == "/" => {
                !name.starts_with(['.', '$']) && !NOT.iter().any(|n| name.eq_ignore_ascii_case(n))
            }
            (What::Folder, _) => !name.starts_with('.'),
            // the months, and not what was thrown away
            (What::Drawer, 0) => name.len() == 7 && name.as_bytes()[4] == b'-',
            (What::Camera, 0) => !name.starts_with('.'),
            _ => false,
        }
    }
}
impl Job for Walk {
    fn step(&mut self, b: &Bench) -> Go {
        if b.hurry {
            return Go::Over;
        }
        let Some(card) = b.reading() else { return Go::Wait(100) };
        if self.ready.is_none() {
            let answer = match Walk::step(self, card) {
                Err(Error::Missing) => None,
                Err(e) => {
                    // the card is out: the same folder again when it is back. One that cannot be read while others can is left out
                    self.failed = Some(e);
                    let gone = self.tries < 2 || card.list("/", &mut |_| false).is_err();
                    if let Some(folder) = self.now.take().filter(|_| gone) {
                        self.dirs.push_front(folder);
                        self.tries = (self.tries + 1).min(2);
                        if let Some(mut f) = self.found.get() {
                            f.failed = self.failed;
                        }
                        return Go::Wait(700);
                    }
                    self.tries = 0;
                    None
                }
                Ok(a) => a,
            };
            let over = self.here.is_none() && self.dirs.is_empty();
            if answer.is_none() && !over {
                return Go::On;
            }
            self.ready = Some((answer, over));
        }
        // the page looks at it at this very moment
        let Some(mut f) = self.found.get() else { return Go::Wait(4) };
        let Some((answer, over)) = self.ready.take() else { return Go::On };
        f.fresh.extend(answer);
        (f.over, f.failed) = (over, self.failed);
        if over {
            Go::Over
        } else {
            Go::On
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::photos::tests::run;
    use ft_base::Mem;

    fn found(card: &Mem) -> Vec<Envelope> {
        again(card, &[])
    }
    fn again(card: &dyn Files, known: &[&str]) -> Vec<Envelope> {
        let (mut out, mut all) = (Vec::new(), Vec::new());
        let known: Vec<String> = known.iter().map(|&k| k.into()).collect();
        let mut f = Finder::new(&known, &mut out);
        run(card, &mut out);
        f.step(&mut all);
        assert!(f.over);
        all
    }
    #[test]
    fn pictures_directly_in_dcim_join_the_camera_rolls() {
        let card = Mem::new();
        for file in ["/DCIM/Grid.jpg", "/DCIM/100NIN03/HNI_0001.MPO", "/DCIM/.hidden.png", "/Drawer/icon.png"] {
            card.put(file, vec![1]);
        }
        let all = found(&card);
        assert_eq!(all.len(), 1);
        let roll = &all[0];
        assert_eq!((roll.what, roll.count), (What::Camera, 2));
        assert!(roll.holds("/DCIM/Grid.jpg") && roll.holds("/DCIM/100NIN03/HNI_0001.MPO"));
        assert_eq!(roll.first, ["/DCIM/100NIN03/HNI_0001.MPO", "/DCIM/Grid.jpg"]);
    }
    #[test]
    fn envelopes() {
        let card = Mem::new();
        for f in [
            "/DCIM/100NIN03/HNI_0002.MPO",
            "/DCIM/101NIN03/HNI_0001.JPG",
            "/Drawer/2026-01/0101-1010.png",
            "/3ds/Fliptune/Drawer/2026-12/1225-1010.png",
            "/3ds/Fliptune/Drawer/Trash/1.png",
            "/3ds/Fliptune/photo/s.jpg",
            "/luma/screenshots/a_top.bmp",
            "/Music/Band/01.mp3",
            "/Music/Band/Cover.jpg",
            "/Music/Live/01.mp3",
            "/Music/Live/stage 2.jpg",
            "/Music/Live/cover.jpg",
            "/여행/10.jpg",
            "/여행/9.jpg",
            "/여행/2.png",
            "/여행/.9.jpg",
            "/a.jpg",
            "/Pictures/b/c/d.webp",
            "/Nintendo 3DS/x.jpg",
        ] {
            card.put(f, vec![1]);
        }
        let all = found(&card);
        let short: Vec<_> = all.iter().map(|e| (e.what, e.name(), e.count)).collect();
        assert_eq!(
            short,
            [
                (What::Camera, "100NIN03", 2),
                (What::Drawer, "2026-12", 2),
                (What::Folder, "screenshots", 1),
                (What::Folder, "photo", 1),
                (What::Folder, "", 1),
                (What::Folder, "여행", 3),
                (What::Folder, "Live", 2),
                (What::Folder, "c", 1),
            ]
        );
        assert_eq!(all[5].first, ["/여행/2.png", "/여행/9.jpg"]);
        assert_eq!(all[5].place(), "SD");
        assert_eq!((all[4].first[0].as_str(), all[7].place()), ("/a.jpg", "Pictures/b"));
        assert!(all[1].holds("/Drawer/2026-01/x.png") && !all[1].holds("/Drawer/x.png"));
        assert_eq!(found(&Mem::new()), []);
        // those that were there last time come first and only once, and what lies in them is found as well
        card.put("/여행/둘째 날/1.jpg", vec![1]);
        let all = again(&card, &["/Music/Live", "/여행", "/gone", "/luma/screenshots", ""]);
        let names: Vec<_> = all.iter().map(|e| e.name()).collect();
        assert_eq!(names, ["100NIN03", "2026-12", "screenshots", "photo", "Live", "여행", "", "둘째 날", "c"]);
    }
    /// One folder is damaged, or the card comes only later.
    #[test]
    fn what_cannot_be_read() {
        use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
        let card = Mem::new();
        for f in ["/a/1.jpg", "/b/1.jpg", "/c/1.jpg"] {
            card.put(f, vec![1]);
        }
        let bad = ft_base::files::Moody { card: &card, fails: |_: &str, path: &str| path == "/b" };
        assert_eq!(again(&bad, &[]).len(), 2);
        let calls = AtomicUsize::new(0);
        let late = ft_base::files::Moody { card: &card, fails: |_: &str, _: &str| calls.fetch_add(1, Relaxed) < 40 };
        assert_eq!(again(&late, &["/c"]).iter().map(|e| e.name()).collect::<Vec<_>>(), ["c", "a", "b"]);
    }
}
