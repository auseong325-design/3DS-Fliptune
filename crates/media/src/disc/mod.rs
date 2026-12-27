// SPDX-License-Identifier: MIT
//! The image of a CD: its tracks with sound are the songs of an album. A small file says where they lie in a large one beside
//! it, or one file has both. A song ends where the next one begins, so what lies in the gap between two is heard at the end
//! of the first, as on a CD player, and nothing is missing between them.
use crate::{pcm, render, wav, Codec, Demux, Info, Piece};
use alloc::{boxed::Box, format, string::String, sync::Arc, vec::Vec};
use ft_base::{files, room, Error, Rd, Res, Source};
use render::Beside;

pub mod chd;
mod describe;
mod text;

/// Bytes of sound in a sector; a second has 75 of them.
pub const SECTOR: u64 = 2352;
const MOST: usize = 512;
/// The files that describe a disc are lists.
const LONGEST: u32 = 1 << 20;

/// Sectors one after the other in one of the files. In a CHD `at` and `len` count sectors, otherwise bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Run {
    pub file: u16,
    pub at: u64,
    pub len: u64,
    pub stride: u16,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Track {
    pub number: u16,
    pub title: String,
    pub artist: String,
    pub runs: Vec<Run>,
}
#[derive(Default)]
pub(crate) struct Disc {
    /// Beside the file that was opened. None at all: that one has everything.
    pub files: Vec<String>,
    pub tracks: Vec<Track>,
    pub title: String,
    pub artist: String,
    pub genre: String,
    /// There is a program too: most likely it is a game.
    pub data: bool,
}
/// A track before it is known where it ends
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cut {
    pub file: u16,
    pub number: u16,
    pub audio: bool,
    pub stride: u16,
    /// The gap in front of it, if that lies in the same file
    pub gap: Option<u64>,
    pub start: u64,
    /// `None`: where the next one begins, or with the file
    pub end: Option<u64>,
}
impl Disc {
    fn cuts(&mut self, cuts: &[Cut]) {
        self.data = cuts.iter().any(|c| !c.audio);
        for (i, c) in cuts.iter().enumerate().filter(|(_, c)| c.audio && c.stride as u64 >= SECTOR).take(MOST) {
            let next = cuts.get(i + 1);
            let same = next.filter(|n| n.file == c.file);
            // the gap before data belongs to the data
            let end = same.map(|n| if n.audio { n.start } else { n.gap.unwrap_or(n.start) });
            let end = end.filter(|&e| e > c.start).or(c.end).unwrap_or(u64::MAX);
            let run = |file, at: u64, end: u64, stride| Run { file, at, len: end.saturating_sub(at), stride };
            let mut runs = alloc::vec![run(c.file, c.start, end, c.stride)];
            if let Some((n, gap)) = next.filter(|n| n.file != c.file && n.audio).and_then(|n| Some((n, n.gap?))) {
                runs.push(run(n.file, gap, n.start, n.stride));
            }
            self.tracks.push(Track { number: c.number, runs, ..Track::default() });
        }
    }
    /// CD-Text: the names of the disc and of its tracks
    fn names(&mut self, t: text::Names) {
        (self.title, self.artist, self.genre) = (t.title, t.artist, t.genre);
        for (number, title, artist) in t.tracks {
            if let Some(t) = self.tracks.iter_mut().find(|t| t.number == number) {
                (t.title, t.artist) = (title, artist);
            }
        }
    }
}

/// Endings of images, `cue` not among them: most of those lie beside sound files of the usual kinds.
pub fn known(ext: &str) -> bool {
    matches!(ext, "chd" | "ccd" | "nrg" | "mds" | "toc" | "cdi" | "gdi")
}
/// Is it a small file that needs another one?
pub fn describes(ext: &str) -> bool {
    matches!(ext, "cue" | "ccd" | "mds" | "toc" | "gdi")
}
pub(crate) fn is(head: &[u8], name: &str) -> bool {
    let ext = files::ext(render::split(name).map_or(name, |n| n.0));
    head.starts_with(chd::SIGN) || head.starts_with(b"MEDIA DESCRIPTOR") || ext == "cue" || ext != "chd" && known(&ext)
}

fn read(src: &mut dyn Source, name: &str) -> Res<Disc> {
    let name = render::split(name).map_or(name, |n| n.0);
    let ext = files::ext(name);
    let mut all = || {
        let len = src.len();
        crate::second::bytes(src, 0, len, LONGEST)
    };
    let mut disc = match &ext[..] {
        "cue" => describe::cue(&all()?)?,
        "ccd" => describe::ccd(&all()?, name)?,
        "toc" => describe::toc(&all()?)?,
        "gdi" => describe::gdi(&all()?)?,
        "mds" => describe::mds(&all()?, name)?,
        "nrg" => describe::nrg(src)?,
        "cdi" => describe::cdi(src)?,
        _ => return Err(Error::Unsupported("image of a disc")),
    };
    if disc.tracks.is_empty() {
        return Err(NOTHING);
    }
    disc.tracks.truncate(MOST);
    Ok(disc)
}
/// Discs with programs or films
pub(crate) const NOTHING: Error = Error::Unsupported("disc without music");

/// The file that a description means: as it is written, without the folders of the computer it was made on, or called like
/// the description, because both were renamed.
fn beside(at: &dyn Beside, wanted: &str, name: &str) -> Res<Box<dyn Source>> {
    let mut last = Error::Missing;
    let mut open = |n: &str| match at.open(n) {
        Ok(f) => Some(f),
        Err(e) => {
            last = e;
            None
        }
    };
    let bare = wanted.rsplit(['/', '\\']).next().unwrap_or(wanted);
    let stem = files::stem(name);
    let mut found = render::names(wanted.as_bytes()).find_map(|n| open(&n)).or_else(|| open(bare));
    if found.is_none() {
        let ext = files::ext(bare);
        found = [&ext[..], "bin", "img", "mdf"].iter().find_map(|e| open(&format!("{stem}.{e}")));
    }
    found.ok_or(last)
}

/// The files of an image, or nothing but the image itself
enum All<'a> {
    One(&'a mut dyn Source),
    Beside(Vec<Option<Box<dyn Source>>>),
}
impl All<'_> {
    fn get(&mut self, i: u16) -> Res<&mut dyn Source> {
        match self {
            All::One(s) => Ok(&mut **s),
            All::Beside(all) => match all.get_mut(i as usize) {
                Some(Some(s)) => Ok(&mut **s),
                _ => Err(Error::Missing),
            },
        }
    }
    /// The runs as far as the files really go
    fn cut(&mut self, runs: &mut Vec<Run>) -> Res<()> {
        for r in runs.iter_mut() {
            let len = self.get(r.file)?.len();
            r.len = r.len.min(len.saturating_sub(r.at)) / r.stride as u64 * r.stride as u64;
        }
        runs.retain(|r| r.len > 0);
        if runs.is_empty() {
            return Err(Error::Short);
        }
        Ok(())
    }
}
fn sectors(runs: &[Run]) -> u64 {
    runs.iter().map(|r| r.len / r.stride as u64).sum()
}
fn ms(sectors: u64) -> u32 {
    (sectors * 40 / 3).min(u32::MAX as u64) as u32
}

/// Is the higher byte first? Told by the sound, which moves less from one value to the next, measured by how loud it is, when it
/// is read as it was written. `None`: silence, or noise that sounds the same both ways.
pub fn higher_first(b: &[u8]) -> Option<bool> {
    let sum = |read: fn([u8; 2]) -> i16| {
        let v = |i: usize| read([b[i], b[i + 1]]) as i64;
        (4..b.len() / 4 * 4).step_by(2).fold((0u64, 0u64), |(steps, loud), i| {
            (steps + (v(i) - v(i - 4)).unsigned_abs(), loud + v(i).unsigned_abs())
        })
    };
    let (low, high) = (sum(i16::from_le_bytes), sum(i16::from_be_bytes));
    let (low, high) = (low.0 * high.1, high.0 * low.1);
    match () {
        _ if low / 4 * 5 < high => Some(false),
        _ if high / 4 * 5 < low => Some(true),
        _ => None,
    }
}
/// The same for a track: a few places in it are asked.
fn swapped(all: &mut All, runs: &[Run]) -> Res<Option<bool>> {
    let mut b = room::zeros(SECTOR as usize)?;
    let r = runs[0];
    let n = r.len / r.stride as u64;
    for k in [2, 4, 1, 6, 7] {
        all.get(r.file)?.read_full(r.at + n * k / 8 * r.stride as u64, &mut b)?;
        if let Some(answer) = higher_first(&b) {
            return Ok(Some(answer));
        }
    }
    Ok(None)
}

pub(crate) fn probe(src: &mut dyn Source, name: &str, at: Option<&dyn Beside>) -> Res<Info> {
    if files::ext(name) == "chd" {
        let c = chd::Chd::read(src)?;
        let lens: Vec<u64> = c.disc.tracks.iter().map(|t| t.runs.iter().map(|r| r.len).sum()).collect();
        let kbps = src.len() * 8 / (c.sectors * 40 / 3).max(1);
        return Ok(info(&c.disc, name, &lens, Codec::Disc, kbps.min(1411) as u16));
    }
    let mut disc = read(src, name)?;
    let mut all = All::One(src);
    if !disc.files.is_empty() {
        let at = at.ok_or(Error::Missing)?;
        let used = |i: usize| disc.tracks.iter().any(|t| t.runs.iter().any(|r| r.file as usize == i));
        let open = |(i, f): (usize, &String)| if used(i) { beside(at, f, name).ok() } else { None };
        all = All::Beside(disc.files.iter().enumerate().map(open).collect());
    }
    for t in &mut disc.tracks {
        if all.cut(&mut t.runs).is_err() {
            t.runs.clear();
        }
    }
    let lens: Vec<u64> = disc.tracks.iter().map(|t| sectors(&t.runs)).collect();
    if lens.iter().all(|&n| n == 0) {
        return Err(Error::Missing);
    }
    Ok(info(&disc, name, &lens, Codec::Pcm, 1411))
}
fn info(disc: &Disc, name: &str, lens: &[u64], codec: Codec, kbps: u16) -> Info {
    let of = |ms| Info { codec: Some(codec), rate: 44_100, channels: 2, bits: 16, kbps, ms, ..Info::default() };
    let songs = disc.tracks.iter().zip(lens);
    let details = songs.map(|(t, &n)| Info {
        title: t.title.clone(),
        artist: if t.artist.is_empty() { disc.artist.clone() } else { t.artist.clone() },
        track: t.number,
        ..of(ms(n))
    });
    let details: Vec<Info> = details.collect();
    Info {
        // the name of a game, `One - Two`, is not that of somebody and his record
        album: if disc.data && disc.title.is_empty() { files::stem(name).into() } else { disc.title.clone() },
        album_artist: disc.artist.clone(),
        genre: disc.genre.clone(),
        pieces: details.iter().map(|i| Piece { title: i.title.clone(), ms: i.ms }).collect(),
        details,
        ..of(ms(lens.iter().sum()))
    }
}

pub(crate) fn open(mut src: Box<dyn Source>, name: &str, at: Option<Arc<dyn Beside>>) -> Res<Box<dyn Demux>> {
    let (name, song) = render::split(name).ok_or(Error::Bad("song number"))?;
    let song = song.max(1) as usize - 1;
    if files::ext(name) == "chd" {
        return chd::open(src, song);
    }
    let disc = read(&mut *src, name)?;
    let mut runs = disc.tracks.get(song).ok_or(Error::Missing)?.runs.clone();
    let mut files = Vec::new();
    if disc.files.is_empty() {
        files.push(Some(src));
    } else {
        let at = at.ok_or(Error::Missing)?;
        for (i, f) in disc.files.iter().enumerate() {
            let used = runs.iter().any(|r| r.file as usize == i);
            files.push(if used { Some(beside(&*at, f, name)?) } else { None });
        }
    }
    let mut all = All::Beside(files);
    all.cut(&mut runs)?;
    let big_endian = swapped(&mut all, &runs)?.unwrap_or(files::ext(name) == "toc");
    let format = pcm::Format { kind: pcm::Kind::Int, bytes: 2, big_endian, channels: 2 };
    let frames = sectors(&runs) * SECTOR / 4;
    Ok(wav::plain(Box::new(Sound { all, runs }), 0, frames, format, 44_100, 16))
}

/// The bare sound of a track as a file of its own
struct Sound {
    all: All<'static>,
    runs: Vec<Run>,
}
impl Source for Sound {
    fn len(&self) -> u64 {
        sectors(&self.runs) * SECTOR
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        let (mut sector, mut skip) = (at / SECTOR, at % SECTOR);
        let mut n = 0;
        for r in &self.runs {
            let stride = r.stride as u64;
            let here = r.len / stride;
            if sector >= here {
                sector -= here;
                continue;
            }
            let src = self.all.get(r.file)?;
            while sector < here && n < buf.len() {
                let from = r.at + sector * stride + skip;
                // sectors with nothing between them are read in one go
                let (whole, bare) = (SECTOR - skip, stride == SECTOR);
                let most = if bare { (here - sector) * SECTOR - skip } else { whole };
                let k = most.min((buf.len() - n) as u64) as usize;
                src.read_full(from, &mut buf[n..n + k])?;
                n += k;
                (sector, skip) = (sector + (skip + k as u64) / SECTOR, (skip + k as u64) % SECTOR);
            }
            sector = 0;
            if n == buf.len() {
                break;
            }
        }
        Ok(n)
    }
}

/// `python3 tools/discs.py --tests` has written the descriptions and says what is on the disc; its sound is made here.
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sound(first: usize, sectors: usize) -> Vec<u8> {
        let one = |n: usize, k: usize| {
            let v = ((n * k) & 0xFFFF) as i32;
            let v = if v < 32768 { v - 16384 } else { 49151 - v };
            ((v + (((n * n * 31) >> 7) & 7) as i32) as i16).to_le_bytes()
        };
        (first * 588..(first + sectors) * 588).flat_map(|n| [one(n, 97), one(n, 61)].concat()).collect()
    }
    fn data() -> Vec<u8> {
        [&b"\0"[..], &[255; 10], b"\0\0\x02\0\x01", &b"data".repeat(584)].concat().repeat(20)
    }
    fn folder() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/discs")
    }
    struct Near;
    impl Beside for Near {
        fn open(&self, name: &str) -> Res<Box<dyn Source>> {
            let raw = || [sound(0, 99), data()].concat();
            let part = |a: usize, b: usize| raw()[a * 2352..b * 2352].to_vec();
            let b = match name {
                "one.bin" | "c.img" | "m.mdf" => raw(),
                "a.bin" => sound(0, 99).chunks(2).flat_map(|c| [c[1], c[0]]).collect(),
                "1.bin" => part(0, 23),
                "2.bin" => part(23, 58),
                "3.bin" => part(58, 99),
                "4.bin" => part(99, 119),
                "track01.raw" => part(0, 28),
                "track02.raw" => part(28, 58),
                "track03.raw" => part(58, 99),
                "track04.bin" => part(99, 119),
                _ => return Err(Error::Missing),
            };
            Ok(Box::new(Arc::new(b)))
        }
    }
    fn file(name: &str) -> Vec<u8> {
        let b = std::fs::read(folder().join(name)).unwrap();
        if name.ends_with("nrg") || name.ends_with("cdi") {
            return [sound(0, 99), data(), b].concat();
        }
        b
    }
    fn info(b: &[u8], name: &str) -> Res<Info> {
        crate::probe_with(&mut Arc::new(b.to_vec()), name, &mut None, Some(&Near))
    }
    /// The song, and where it begins when somebody jumps
    fn heard(b: &[u8], name: &str, from: u64) -> Vec<u8> {
        let mut d = crate::open_with(Box::new(Arc::new(b.to_vec())), name, Some(Arc::new(Near))).unwrap();
        let (big, len) = (d.stream().pcm.unwrap().big_endian, d.stream().length());
        let (mut out, mut p) = (Vec::new(), alloc::vec![0; d.stream().packet_bytes as usize]);
        let at = d.seek(from).unwrap();
        while let Some(k) = d.next(&mut p).unwrap() {
            out.extend(p[..k.len].chunks(2).flat_map(|c| if big { [c[1], c[0]] } else { [c[0], c[1]] }));
        }
        assert_eq!(out.len() as u64, (len - at) * 4);
        out.split_off((from - at) as usize * 4)
    }

    #[test]
    fn every_description() {
        for name in [
            "one.cue",
            "many.cue",
            "c.ccd",
            "a.toc",
            "m.mds",
            "g.gdi",
            "wide.nrg",
            "old.nrg",
            "songs.nrg",
            "tao.nrg",
            "d.cdi",
        ] {
            let b = file(name);
            let i = info(&b, name).unwrap();
            assert_eq!(i.pieces.iter().map(|p| p.ms).collect::<Vec<_>>(), [373, 400, 546], "{name}");
            for (k, (at, len)) in [(0, 28), (28, 30), (58, 41)].into_iter().enumerate() {
                let song = format!("{name}*{}", k + 1);
                assert!(heard(&b, &song, 0) == sound(at, len), "{song}");
                assert!(heard(&b, &song, 7001) == sound(at, len)[7001 * 4..], "{song}");
            }
            if matches!(name, "g.gdi" | "m.mds" | "d.cdi" | "tao.nrg") {
                continue; // they have no names
            }
            assert_eq!((&i.album[..], &i.album_artist[..]), ("Open Rooms", "Nobody Inc"), "{name}");
            let song = |k: usize| (&i.details[k].title[..], &i.details[k].artist[..], i.details[k].track);
            assert_eq!(song(1), ("Second Room", "Guest", 2), "{name}");
            assert_eq!(song(2), ("Third", "Nobody Inc", 3), "{name}");
        }
    }
    #[test]
    fn chd() {
        for name in ["cdfl.chd", "cdlz.chd", "cdzl.chd", "cdzs.chd"] {
            let i = info(&file(name), name).unwrap();
            assert_eq!(i.pieces.iter().map(|p| p.ms).collect::<Vec<_>>(), [373, 400, 546], "{name}");
            assert_eq!((i.codec, i.rate, i.details[2].track), (Some(Codec::Disc), 44_100, 3));
        }
    }
    #[test]
    fn renamed_and_missing() {
        // both were renamed, or the sheet has the path of another computer
        let cue = String::from_utf8(file("one.cue")).unwrap();
        for wanted in ["D:\\Rips\\one.bin", "other.bin", "./one.bin"] {
            assert_eq!(info(cue.replace("one.bin", wanted).as_bytes(), "one.cue").unwrap().pieces.len(), 3, "{wanted}");
        }
        assert!(info(cue.as_bytes(), "x.cue").is_ok());
        assert_eq!(info(cue.replace("one.bin", "y.bin").as_bytes(), "x.cue"), Err(Error::Missing));
        assert!(crate::open(Box::new(Arc::new(cue.clone().into_bytes())), "one.cue*2").is_err());
        assert!(crate::open_with(Box::new(Arc::new(cue.into_bytes())), "one.cue*4", Some(Arc::new(Near))).is_err());
    }
    #[test]
    fn damaged() {
        let mut r = ft_base::Rng::new(4);
        for name in [
            "one.cue", "c.ccd", "a.toc", "m.mds", "g.gdi", "wide.nrg", "old.nrg", "tao.nrg", "d.cdi", "cdfl.chd",
            "cdlz.chd",
        ] {
            let good = file(name);
            // the tables of images stand at their end
            let from = if matches!(&name[name.len() - 3..], "nrg" | "cdi") { sound(0, 119).len() } else { 0 };
            for _ in 0..1000 {
                let mut b = good.clone();
                for _ in 0..1 + r.below(3) {
                    let i = from + r.below((b.len() - from) as u32).min(r.below(2000)) as usize;
                    b[i] = if r.below(2) == 0 { r.next() as u8 } else { b[i].wrapping_add(1) };
                }
                if r.below(4) == 0 {
                    b.truncate(from + r.below((b.len() - from) as u32) as usize);
                }
                let _ = info(&b, name);
                let song = format!("{name}*{}", 1 + r.below(3));
                if let Ok(mut d) = crate::open_with(Box::new(Arc::new(b)), &song, Some(Arc::new(Near))) {
                    let mut p = alloc::vec![0; d.stream().packet_bytes as usize];
                    let to = r.below(d.stream().length().min(1 << 30) as u32 + 1) as u64;
                    let _ = d.seek(to);
                    for _ in 0..20 {
                        let _ = d.next(&mut p);
                    }
                }
            }
        }
    }
}
