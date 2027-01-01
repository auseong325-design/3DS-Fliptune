// SPDX-License-Identifier: MIT
//! A packed file is an album. Keep old addresses, adding New-only programs last.
//! Stored members play in place. The rest are unpacked during playback. `a.zip*3` is the third song.
//!
//! Where many songs were packed as one piece, the next one goes on where the last one stopped (`Left`). Whoever begins with
//! the tenth waits until the nine before it are unpacked, and so does who jumps back: DEFLATE keeps a mark every now and then,
//! the others begin anew. `Beside::rest` tells how far that is, and may put an end to it.
use crate::{cue, render, sdat::Part, Codec, Demux, Info, Packet, Piece, Place, Stream, Study, Wrapping};
use alloc::{boxed::Box, format, string::String, sync::Arc, vec::Vec};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use ft_base::sync::Try;
use ft_base::{files, room, why, Error, Res, Source};
use ft_image::Deflate;
use ft_pack::archive::{Archive, How, Member};
use ft_pack::Unpack;
use ft_text::charset;
use render::Beside;

/// Smaller members are kept in memory as a whole.
const SMALL: u64 = 1 << 20;
/// So much is unpacked to find out what the songs of one file say about themselves: about a second on the older consoles,
/// estimated, because a card may hold hundreds of such files. DEFLATE counts half: it is
/// faster, but reads more from the card.
const LOOKS: u64 = 1 << 20;
/// A song says what it has to say before this, if it has no large picture in front.
const LEAST: u64 = 32 << 10;
/// A picture is not worth more.
const NEAR: u64 = 4 << 20;
const SONGS: usize = 1_000;
const NOTHING: Error = Error::Unsupported("an archive without music");

pub fn known(ext: &str) -> bool {
    matches!(
        ext,
        "zip"
            | "7z"
            | "rar"
            | "rsn"
            | "lzh"
            | "lha"
            | "tar"
            | "tgz"
            | "txz"
            | "tbz"
            | "tbz2"
            | "gz"
            | "xz"
            | "bz2"
            | "iso"
    ) || module(ext).is_some()
}
/// One packed song of a tracker, often without the right ending inside
fn module(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "mdz" | "mdr" => "mod",
        "s3z" => "s3m",
        "xmz" => "xm",
        "itz" => "it",
        _ => return None,
    })
}
pub(crate) fn is(name: &str) -> bool {
    known(&files::ext(render::split(name).map_or(name, |n| n.0)))
}
/// Is it music here? Films are not, and what is packed twice is not looked for.
fn song(ext: &str) -> bool {
    crate::song_ending(ext) && !matches!(ext, "txtp" | "mp4" | "mov" | "3gp" | "3g2" | "mkv" | "webm" | "wmv" | "asf")
}
fn added(ext: &str) -> bool {
    matches!(
        ext,
        "3ga"
            | "dfpwm"
            | "mld"
            | "mfi"
            | "mmf"
            | "rtttl"
            | "rttl"
            | "rtx"
            | "imy"
            | "imelody"
            | "emy"
            | "ott"
            | "lc3"
            | "lc3plus"
            | "latm"
            | "loas"
            | "ssar"
            | "bcseq"
            | "cseq"
            | "bfseq"
            | "fseq"
            | "brseq"
            | "rseq"
            | "bcwsd"
            | "cwsd"
            | "mdsp"
            | "ste"
            | "mpdsp"
            | "ddsp"
            | "dspw"
            | "iadp"
            | "csmp"
            | "g1l"
            | "dtk"
            | "svag"
            | "kwa"
            | "itl"
            | "lstm"
            | "mcadpcm"
            | "ndp"
            | "adpcmx"
            | "wsd"
            | "was"
            | "isws"
            | "trk"
            | "switch_audio"
            | "sad"
            | "sadl"
            | "bms"
            | "oxm"
            | "m15"
            | "stk"
            | "ice"
            | "st26"
            | "sfx2"
            | "mms"
            | "pt36"
            | "mmcmp"
            | "pp"
            | "pp20"
            | "xpk"
            | "cba"
            | "etx"
            | "gmc"
            | "xmf"
            | "gtk"
            | "dsym"
            | "itp"
            | "puma"
            | "ftm"
            | "667"
            | "fmt"
    ) || render::kind(ext) == Some(render::ATARI)
}
/// What lies beside songs and says nothing about what the whole is for
fn beside_songs(ext: &str) -> bool {
    ft_image::supported(&format!("a.{ext}"))
        || ext.ends_with("lib")
        || matches!(
            ext,
            "" | "txt"
                | "nfo"
                | "diz"
                | "m3u"
                | "m3u8"
                | "pls"
                | "wpl"
                | "cue"
                | "log"
                | "accurip"
                | "sfv"
                | "md5"
                | "ffp"
                | "pdf"
                | "url"
                | "htm"
                | "html"
                | "ini"
                | "db"
                | "lrc"
                | "cdg"
                | "txtp"
                | "ibnk"
                | "wsys"
                | "aw"
                | "bcbnk"
                | "bfbnk"
                | "brbnk"
                | "sbnk"
                | "swar"
                | "d15"
                | "d8"
                | "wvc"
                | "sf2"
                | "sf3"
                | "doc"
                | "rtf"
                | "json"
                | "xml"
                | "bmp"
                | "tif"
                | "tiff"
        )
}
/// 1, 2, 10; capitals do not matter. The numbers of the songs in the library count by this, whatever the language is: it has to
/// stay as it is.
fn place(name: &str) -> Vec<u8> {
    let (mut key, mut digits) = (Vec::new(), 0);
    for c in name.chars().flat_map(char::to_lowercase) {
        let c = if c == '/' { '\0' } else { c };
        if !c.is_ascii_digit() {
            digits = 0;
        } else if digits == 0 {
            // how long the number is comes first
            key.extend([b'0', 1]);
            digits = key.len();
        } else if key[digits] == b'0' {
            key.pop();
        } else {
            key[digits - 1] = key[digits - 1].saturating_add(1);
        }
        key.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
    }
    key
}
/// Kinds of which one file may have several songs
fn several(ext: &str) -> bool {
    matches!(
        ext,
        "nsf" | "nsfe" | "gbs" | "ay" | "sap" | "kss" | "hes" | "sid" | "psid" | "rsid" | "sdat" | "ssar" | "ncsf"
    ) || crate::stream::bank::playable(ext)
}

/// One file, read at several places by one thread
#[derive(Clone)]
struct Shared<'a>(Arc<Try<Box<dyn Source + 'a>>>, u64);
impl<'a> Shared<'a> {
    fn new(src: Box<dyn Source + 'a>) -> Self {
        let len = src.len();
        Shared(Arc::new(Try::new(src)), len)
    }
}
impl Source for Shared<'_> {
    fn len(&self) -> u64 {
        self.1
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        self.0.get().ok_or(BUSY)?.read_at(at, buf)
    }
}
const BUSY: Error = Error::Bad("two threads in one file");

/// Where a song leaves its unpacker for the next one: behind it, in the same block, that one goes on without any delay, and one
/// before it is read out of the window. That may be large, so whoever opens another file takes it away.
#[derive(Default)]
pub struct Left(Try<Option<Stopped<'static>>>);
struct Stopped<'a> {
    block: u16,
    /// So much of the block is unpacked.
    at: u64,
    from: Box<dyn Unpack + 'a>,
}
impl Stopped<'_> {
    fn reaches(&self, block: u16, to: u64) -> bool {
        self.block == block && self.at.saturating_sub(to) <= self.from.kept()
    }
}
impl Left {
    pub fn clear(&self) {
        if let Some(mut l) = self.0.get() {
            *l = None;
        }
    }
}
/// The same for a `Flow` of any life
trait Keep<'a>: Send + Sync {
    fn keep(&self, it: Stopped<'a>);
    /// If that place lies before it or is still in its window. In any case it is gone then.
    fn take(&self, block: u16, to: u64) -> Option<Stopped<'a>>;
}
struct Kept(Arc<dyn Beside>);
impl Keep<'static> for Kept {
    fn keep(&self, it: Stopped<'static>) {
        if let Some(mut l) = self.0.left().and_then(|l| l.0.get()) {
            *l = Some(it);
        }
    }
    fn take(&self, block: u16, to: u64) -> Option<Stopped<'static>> {
        self.0.left()?.0.get()?.take().filter(|s| s.reaches(block, to))
    }
}
/// For one look through a file
struct Own<'a>(Try<Option<Stopped<'a>>>);
impl Own<'_> {
    fn reached(&self, block: u16) -> Option<u64> {
        self.0.get()?.as_ref().filter(|s| s.block == block).map(|s| s.at)
    }
}
impl<'a> Keep<'a> for Own<'a> {
    fn keep(&self, it: Stopped<'a>) {
        if let Some(mut l) = self.0.get() {
            *l = Some(it);
        }
    }
    fn take(&self, block: u16, to: u64) -> Option<Stopped<'a>> {
        self.0.get()?.take().filter(|s| s.reaches(block, to))
    }
}

/// Unpacks a member from its beginning to its end while it is read, and once more from a mark if somebody goes back.
struct Flow<'a> {
    src: Shared<'a>,
    archive: Arc<Archive>,
    how: How,
    size: u64,
    now: Now<'a>,
    /// Bytes before the member that are still to come
    ahead: u64,
    /// What was unpacked last, and where it ends
    buf: Vec<u8>,
    at: u64,
    marks: Vec<(u64, u64, Deflate)>,
    /// While a song is opened: only tags are looked for in its last bytes. Nobody unpacks all of it for that.
    opening: Option<Arc<AtomicBool>>,
    /// Nothing behind this is unpacked.
    most: u64,
    rest: Option<Check>,
    left: Option<Arc<dyn Keep<'a> + 'a>>,
    /// Half of the bytes that were unpacked, or all of them if that takes longer (`LOOKS`)
    spent: Arc<AtomicU32>,
}
enum Now<'a> {
    /// It has failed, or is about to begin anew.
    Nothing,
    /// With the place of the next packed byte
    Deflate(Deflate, u64, Vec<u8>),
    Other(Box<dyn Unpack + 'a>),
}
/// So much of what was unpacked stays, for those who look back a little
const KEPT: usize = 64 << 10;
const STEP: usize = 8 << 10;
impl<'a> Flow<'a> {
    /// To the beginning of the member
    fn begin(&mut self) -> Res<()> {
        // the last window goes before there is a new one
        self.now = Now::Nothing;
        (self.at, self.ahead) = (0, 0);
        self.now = match self.how {
            How::Deflated { at, .. } => Now::Deflate(Deflate::new(true)?, at, room::zeros(4096)?),
            How::Block { block, skip } => {
                let (at, mut u) = match self.left.as_ref().and_then(|l| l.take(block, skip)) {
                    Some(s) => (s.at, s.from),
                    None => self.archive.unpack(block, Box::new(self.src.clone()), skip)?,
                };
                (self.ahead, self.at) = (skip.saturating_sub(at), at.saturating_sub(skip));
                let all = self.ahead + self.size.min(self.most).saturating_sub(self.at);
                u.expect(all).map_err(large)?;
                Now::Other(u)
            }
            _ => return Err(BAD),
        };
        Ok(())
    }
    fn more(&mut self) -> Res<()> {
        if self.at >= self.most {
            return Err(Error::TooBig);
        }
        if self.buf.len() + STEP > self.buf.capacity() {
            self.buf.drain(..self.buf.len() - KEPT);
        }
        let old = self.buf.len();
        // not into what comes behind it, so that the next song can go on there
        let left = (self.ahead + self.size).saturating_sub(self.at).min(STEP as u64) as usize;
        self.buf.resize(old + left, 0);
        let n = self.unpack(old);
        self.buf.truncate(old + *n.as_ref().unwrap_or(&0));
        if n.is_err() {
            // nobody goes on with this one
            self.now = Now::Nothing;
        }
        let n = n?;
        if n == 0 {
            return Err(Error::Short);
        }
        self.spent.fetch_add(if let Now::Deflate(..) = self.now { n / 2 } else { n } as u32, Relaxed);
        let skip = self.ahead.min(n as u64) as usize;
        self.buf.drain(old..old + skip);
        self.ahead -= skip as u64;
        self.at += (n - skip) as u64;
        // a mark is about 40 KB
        let every = (self.size / 32).max(512 << 10);
        if let Now::Deflate(d, from, _) = &self.now {
            if self.at >= every * (self.marks.len() as u64 + 1) {
                // without room it takes longer to go back
                if let Ok(d) = d.mark() {
                    self.marks.push((self.at, *from, d));
                }
            }
        }
        Ok(())
    }
    /// Fills the buffer from `old` on.
    fn unpack(&mut self, old: usize) -> Res<usize> {
        let out = &mut self.buf[old..];
        let mut n = 0;
        match &mut self.now {
            Now::Nothing => return Err(BAD),
            Now::Other(u) => n = u.read(out).map_err(large)?,
            Now::Deflate(d, from, input) => {
                let How::Deflated { at, len } = self.how else { return Err(BAD) };
                let mut done = false;
                while n < out.len() && !done {
                    let left = (at + len).saturating_sub(*from);
                    let k = left.min(input.len() as u64) as usize;
                    self.src.read_full(*from, &mut input[..k])?;
                    let (took, gave, end) = d.decode(&input[..k], k as u64 == left, &mut out[n..])?;
                    (*from, n, done) = (*from + took as u64, n + gave, end);
                    if took + gave == 0 && !end {
                        return Err(Error::Short);
                    }
                }
            }
        }
        Ok(n)
    }
    /// What was unpacked before, if it is still in the window. Without that a jump back takes as long as the whole block.
    fn again(&self, at: u64, buf: &mut [u8]) -> Option<usize> {
        let Now::Other(u) = &self.now else { return None };
        let far = self.at.saturating_sub(at);
        (far > self.buf.len() as u64 && far <= u.kept()).then(|| u.again(far, buf))
    }
    fn back(&mut self, to: u64) -> Res<()> {
        self.buf.clear();
        if let Some((at, from, d)) = self.marks.iter().rev().find(|m| m.0 <= to) {
            if let Now::Deflate(now, place, _) = &mut self.now {
                (*now, *place, self.at) = (d.mark()?, *from, *at);
                return Ok(());
            }
        }
        self.begin()
    }
}
impl Drop for Flow<'_> {
    fn drop(&mut self) {
        if let (Some(l), How::Block { block, skip }) = (&self.left, self.how) {
            if let Now::Other(from) = core::mem::replace(&mut self.now, Now::Nothing) {
                l.keep(Stopped { block, at: skip - self.ahead + self.at, from });
            }
        }
    }
}
/// Without room for the window of an archive its songs are no larger than others: it is how they were packed.
fn large(e: Error) -> Error {
    match e {
        Error::NoMemory => Error::Unsupported(why::LARGE),
        e => e,
    }
}
const BAD: Error = Error::Bad("packed song");
impl Source for Flow<'_> {
    fn len(&self) -> u64 {
        self.size
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        let n = buf.len().min(self.size.saturating_sub(at) as usize);
        let buf = &mut buf[..n];
        let opening = self.opening.as_ref().is_some_and(|o| o.load(Relaxed));
        if opening && at + KEPT as u64 >= self.size && at > self.at + 4 * KEPT as u64 {
            buf.fill(0);
            return Ok(n);
        }
        if at + (self.buf.len() as u64) < self.at || matches!(self.now, Now::Nothing) {
            if let Some(n) = self.again(at, buf) {
                return Ok(n);
            }
            self.back(at)?;
            // the song before this one may have left its window
            if let Some(n) = self.again(at, buf) {
                return Ok(n);
            }
        }
        let (mut done, mut worked) = (0, 0);
        let left = |f: &Self| f.ahead + (at + n as u64).saturating_sub(f.at);
        let all = left(self);
        while done < n {
            let from = self.at - self.buf.len() as u64;
            let want = at + done as u64;
            if want < self.at {
                let i = (want - from) as usize;
                let k = (n - done).min(self.buf.len() - i);
                buf[done..done + k].copy_from_slice(&self.buf[i..i + k]);
                done += k;
                continue;
            }
            self.more()?;
            worked += STEP;
            // 3 to 8 ms of work on the older consoles, estimated
            let turn = if matches!(self.now, Now::Deflate(..)) { KEPT / 4 } else { KEPT / 8 };
            if worked % turn == 0 {
                match &self.rest {
                    Some(Check::Opening(r)) => r.rest(all - left(self).min(all), all)?,
                    Some(Check::Decoding(r)) if r.cancelled() => return Err(Error::Stopped),
                    _ => {}
                }
            }
        }
        Ok(n)
    }
}

/// A song: its member, the name of that, and which part of it if a sheet beside it says that there are several
#[derive(Clone)]
struct Song {
    member: usize,
    name: String,
    part: Option<Arc<Cut>>,
}
/// A song on a sheet, in 1/75 s, and the name of the album
struct Cut {
    track: cue::Track,
    album: String,
    genre: String,
}
struct Set {
    archive: Arc<Archive>,
    songs: Vec<Song>,
    names: Vec<String>,
    /// A small block as a whole: its members are often opened one after the other.
    block: Option<(u16, Arc<Vec<u8>>)>,
}
/// A decoder reading a companion may be on a different turn from the file opener.
#[derive(Clone)]
enum Check {
    Opening(Arc<dyn Beside>),
    Decoding(Arc<dyn Beside>),
}
/// How a member is to be opened
#[derive(Clone)]
struct Ways<'a> {
    opening: Option<Arc<AtomicBool>>,
    most: u64,
    rest: Option<Check>,
    left: Option<Arc<dyn Keep<'a> + 'a>>,
    spent: Arc<AtomicU32>,
}
impl Default for Ways<'_> {
    fn default() -> Self {
        Ways { opening: None, most: u64::MAX, rest: None, left: None, spent: Arc::default() }
    }
}
impl Set {
    fn read(src: &mut dyn Source, name: &str) -> Res<Set> {
        Self::for_console(src, name, true)
    }
    fn for_console(src: &mut dyn Source, name: &str, new: bool) -> Res<Set> {
        let name = render::split(name).map_or(name, |n| n.0);
        let ext = files::ext(name);
        let archive = match Archive::read(src, &ext) {
            Ok(a) => a.ok_or(Error::Bad("archive"))?,
            // nobody knows whether there is music in it
            Err(Error::Unsupported(_)) => return Err(NOTHING),
            Err(e) => return Err(e),
        };
        let old: Vec<&[u8]> =
            archive.members.iter().map(|m| &m.name[..]).filter(|n| core::str::from_utf8(n).is_err()).collect();
        let set = charset::guess(&old.join(&b'\n'));
        let mut names = Vec::new();
        for m in &archive.members {
            let mut s = match core::str::from_utf8(&m.name) {
                Ok(s) => String::from(s),
                // `\` of old programs, unless it is the second half of a letter
                Err(_) => charset::decode(&m.name, set).replace('\\', "/"),
            };
            if s.is_empty() {
                s = String::from(files::stem(files::name(name)));
            }
            names.push(s);
        }
        let mut songs = Vec::new();
        let (mut others, mut pictures, mut why) = (0, 0, None);
        for (i, (m, name)) in archive.members.iter().zip(&names).enumerate() {
            let hidden = name.split('/').any(|p| p.starts_with('.') || p == "__MACOSX");
            if hidden || m.size == 0 {
                continue;
            }
            let ext_here = files::ext(name);
            if !new && crate::new_ending(&ext_here) {
                continue;
            }
            let mut name = name.clone();
            match module(&ext) {
                Some(kind) if archive.members.len() == 1 && !song(&ext_here) => name = format!("{name}.{kind}"),
                _ if song(&ext_here) => {}
                _ => {
                    others += !beside_songs(&ext_here) as usize;
                    pictures += ft_image::supported(&name) as usize;
                    continue;
                }
            }
            match m.how {
                How::No(reason) => why = why.or(Some(reason)),
                _ => songs.push(Song { member: i, name, part: None }),
            }
        }
        if songs.is_empty() {
            return Err(why.map_or(NOTHING, Error::Unsupported));
        }
        // the sounds of a program are no album, and neither is a comic with a tune
        if songs.len() < others || (pictures > 9 && songs.len() * 9 < pictures) {
            return Err(NOTHING);
        }
        // The Dreamcast and Direct Stream Digital share .dsf. Inspect only a
        // bounded prefix. Do this on *both* models so recording numbers match.
        let mut set = Set { archive: Arc::new(archive), songs: Vec::new(), names, block: None };
        let mut dreamcast = Vec::new();
        if songs.iter().any(|s| files::ext(&s.name) == "dsf") {
            let shared = Shared::new(Box::new(&mut *src));
            let mut budget = LOOKS;
            for s in songs.iter().take(SONGS).filter(|s| files::ext(&s.name) == "dsf") {
                let m = &set.archive.members[s.member];
                if m.size < 4 {
                    continue;
                }
                let how = set.archive.place(&mut shared.clone(), m.how)?;
                let bytes = match how {
                    How::Stored { .. } => 0,
                    How::Block { skip, .. } => skip.saturating_add(LEAST),
                    _ => LEAST,
                };
                if bytes > budget {
                    continue;
                }
                budget -= bytes;
                let mut head = [0; 4];
                let read = set
                    .open_prefix(s.member, &shared, &Ways { most: 4, ..Ways::default() }, true)
                    .and_then(|mut file| file.read_full(0, &mut head));
                match read {
                    Ok(()) if &head == b"PSF\x12" => dreamcast.push(s.member),
                    Err(e @ (Error::Io(_) | Error::NoMemory)) => return Err(e),
                    _ => {}
                }
            }
            if !new {
                songs.retain(|s| dreamcast.binary_search(&s.member).is_err());
            }
            if songs.is_empty() {
                return Err(NOTHING);
            }
        }
        // Preserve the existing common tracks, then additions. Put New-only
        // programs last so moving a card never renumbers a common track.
        songs.sort_by_cached_key(|s| {
            let ext = files::ext(&s.name);
            let group = if render::usf_ending(&ext) {
                2
            } else if crate::new_ending(&ext) || dreamcast.binary_search(&s.member).is_ok() {
                3
            } else {
                added(&ext) as u8
            };
            (group, place(&s.name))
        });
        songs.truncate(SONGS);
        for s in &mut songs {
            // the sign for a number behind a name
            s.name = s.name.replace('*', "_");
        }
        set.songs = songs;
        set.sheets(src);
        Ok(set)
    }
    /// Cuts the songs that a CUE sheet in the same folder says are several.
    fn sheets(&mut self, src: &mut dyn Source) {
        let near = |how| !matches!(how, How::Block { skip, .. } if skip > LOOKS);
        let members = self.archive.members.iter().zip(&self.names).enumerate();
        let sheets = members.filter(|(_, (m, n))| files::ext(n) == "cue" && m.size <= 256 << 10 && near(m.how));
        let sheets: Vec<usize> = sheets.map(|(i, _)| i).take(50).collect();
        if sheets.is_empty() {
            return;
        }
        let src = Shared::new(Box::new(src));
        for i in sheets {
            let mut b = Vec::new();
            let read = self.open(i, &src, &Ways::default()).and_then(|mut s| {
                b = room::zeros(s.len() as usize)?;
                s.read_full(0, &mut b)
            });
            let Ok(sheet) = read.and_then(|()| cue::parse(&b)) else { continue };
            let folder = files::folder(&self.names[i]);
            for tracks in sheet.tracks.chunk_by(|a, b| a.file == b.file).filter(|t| t.len() > 1) {
                // `Album.wav` may have become `Album.flac` since
                let stem = files::stem(files::name(&tracks[0].file.replace('\\', "/"))).to_lowercase();
                let of = |s: &Song| {
                    let name = &self.names[s.member];
                    s.part.is_none()
                        && files::folder(name) == folder
                        && files::stem(files::name(name)).to_lowercase() == stem
                };
                let Some(k) = self.songs.iter().position(of) else { continue };
                if self.songs.len() + tracks.len() > SONGS {
                    return;
                }
                let whole = self.songs.remove(k);
                let one = |t: &cue::Track| {
                    let (album, genre) = (sheet.title.clone(), sheet.genre.clone());
                    Song { part: Some(Arc::new(Cut { track: t.clone(), album, genre })), ..whole.clone() }
                };
                self.songs.splice(k..k, tracks.iter().map(one));
            }
        }
    }
    /// A member as a file of its own
    fn open<'a>(&mut self, i: usize, src: &Shared<'a>, ways: &Ways<'a>) -> Res<Box<dyn Source + 'a>> {
        self.open_prefix(i, src, ways, false)
    }
    fn open_prefix<'a>(
        &mut self,
        i: usize,
        src: &Shared<'a>,
        ways: &Ways<'a>,
        head_only: bool,
    ) -> Res<Box<dyn Source + 'a>> {
        let m = &self.archive.members[i];
        let (size, mut src) = (m.size, src.clone());
        let how = self.archive.place(&mut src, m.how)?;
        match how {
            How::Stored { at } if at.checked_add(size).is_some_and(|e| e <= src.len()) => {
                return Ok(Box::new(Part { src, at, len: size }));
            }
            How::Stored { .. } => return Err(Error::Short),
            How::No(why) => return Err(Error::Unsupported(why)),
            _ => {}
        }
        let flow = |how, size: u64, most: u64| -> Res<Flow<'a>> {
            let mut buf = Vec::new();
            buf.try_reserve_exact(KEPT + STEP).map_err(|_| Error::NoMemory)?;
            let (src, archive) = (src.clone(), self.archive.clone());
            let Ways { opening, rest, left, spent, .. } = ways.clone();
            let (now, marks) = (Now::Nothing, Vec::new());
            let mut f =
                Flow { src, archive, how, size, now, ahead: 0, buf, at: 0, marks, opening, most, rest, left, spent };
            f.begin()?;
            Ok(f)
        };
        if head_only {
            return Ok(Box::new(flow(how, size, ways.most)?));
        }
        let whole = |how, size: u64| -> Res<Arc<Vec<u8>>> {
            let mut all = room::zeros(size as usize)?;
            let mut f = flow(how, size, u64::MAX)?;
            f.read_full(0, &mut all)?;
            Ok(Arc::new(all))
        };
        if let How::Block { block, skip } = how {
            let ends = self.archive.members.iter().filter_map(|m| match m.how {
                How::Block { block: b, skip } if b == block => Some(skip.saturating_add(m.size)),
                _ => None,
            });
            let all = ends.max().unwrap_or(0);
            if size <= SMALL && all > size && all <= 4 * SMALL {
                if self.block.as_ref().is_none_or(|b| b.0 != block) {
                    self.block = None;
                    let b = whole(How::Block { block, skip: 0 }, all)?;
                    self.block = Some((block, b));
                }
                if let Some((_, b)) = &self.block {
                    return Ok(Box::new(Part { src: b.clone(), at: skip, len: size }));
                }
            }
        }
        if size <= SMALL {
            return Ok(Box::new(whole(how, size)?));
        }
        let mut f = flow(how, size, ways.most)?;
        // the length of the others is told by their end
        if !matches!(
            &files::ext(&self.names[i])[..],
            "mp3" | "mp2" | "mp1" | "mpa" | "aac" | "adts" | "flac" | "tta" | "ape" | "wv" | "mpc"
        ) {
            f.opening = None;
        }
        Ok(Box::new(f))
    }
    /// How many songs are in song `k`. The scan and the player count the same way, so that a number always means the same one.
    fn count(&mut self, k: usize, src: &Shared) -> usize {
        let Song { member: i, name, part } = self.songs[k].clone();
        if part.is_some() || !several(&files::ext(&name)) || self.archive.members[i].size > SMALL {
            return 1;
        }
        let info = self.open(i, src, &Ways::default()).and_then(|mut s| crate::probe(&mut *s, &name));
        info.map_or(1, |i| i.pieces.len().max(1))
    }
    /// Finds number `n`, from 1 on: the song, and which part of it if it has several.
    fn find(&mut self, n: usize, src: &Shared) -> Res<(usize, Option<usize>)> {
        let mut left = n;
        for k in 0..self.songs.len() {
            let here = self.count(k, src);
            if left <= here {
                return Ok((k, (here > 1).then_some(left)));
            }
            left -= here;
        }
        Err(Error::Missing)
    }
    /// The picture that looks most like the front of a record
    fn cover(&self, src: &mut dyn Source) -> Place {
        let score = |i: usize| {
            let (m, name) = (&self.archive.members[i], self.names[i].to_lowercase());
            let fits = ft_image::supported(&name) && (1..8 << 20).contains(&m.size) && !name.contains("__macosx");
            let near = match m.how {
                How::Block { skip, .. } => skip + m.size <= NEAR,
                How::No(_) => false,
                _ => true,
            };
            let front = ["cover", "folder", "front", "album"].iter().any(|w| files::name(&name).contains(w));
            (fits && near).then_some((!front, name.matches('/').count(), i))
        };
        let Some((.., i)) = (0..self.names.len()).filter_map(score).min() else { return Place::default() };
        match self.archive.place(src, self.archive.members[i].how) {
            Ok(How::Stored { at }) => Place { at, len: self.archive.members[i].size as u32, kind: Wrapping::Plain },
            Ok(How::Deflated { at, len }) => Place { at, len: len as u32, kind: Wrapping::Deflate },
            Ok(How::Block { .. }) => {
                Place { at: i as u64, len: self.archive.members[i].size as u32, kind: Wrapping::Member }
            }
            _ => Place::default(),
        }
    }
}

/// What nobody has looked into still has a name and most likely this inside.
fn unseen(name: &str) -> Info {
    let codec = match &files::ext(name)[..] {
        e if crate::omitted(e) => return Info::default(),
        "flac" => Codec::Flac,
        "m4a" | "m4b" | "aac" | "adts" => Codec::Aac,
        "ogg" | "oga" => Codec::Vorbis,
        "opus" => Codec::Opus,
        "wav" | "aif" | "aiff" => Codec::Pcm,
        e if render::kind(e).is_some() => Codec::Render,
        _ => Codec::Mp3,
    };
    Info { codec: Some(codec), rate: 44_100, channels: 2, ..Info::default() }
}
/// `01 - One.mp3` is the song `One`.
fn title(name: &str) -> String {
    let stem = files::stem(files::name(name));
    let bare = stem.trim_start_matches(|c: char| c.is_ascii_digit());
    let cut = stem.len() - bare.len();
    let rest = bare.trim_start_matches([' ', '.', '-', '_', ')']);
    let numbered = (1..=3).contains(&cut) && rest.len() < bare.len() && rest.chars().any(char::is_alphabetic);
    String::from(if numbered { rest } else { stem })
}
impl Info {
    /// One more song: that part of the member which `cut` says
    fn cut(&mut self, cut: &Cut, whole: &Info, k: usize) {
        let ms = |cd: u32| (cd as u64 * 40 / 3) as u32;
        let t = &cut.track;
        let or = |a: &str, b: &str| String::from(if a.trim().is_empty() { b } else { a });
        let title = if t.title.is_empty() { format!("Track {}", t.number) } else { t.title.clone() };
        let ms = t.end.map_or(whole.ms, ms).saturating_sub(ms(t.start));
        self.details.push(Info {
            title: title.clone(),
            artist: or(&t.performer, &whole.artist),
            album: or(&cut.album, &whole.album),
            genre: or(&cut.genre, &whole.genre),
            track: k as u16 + 1,
            pieces: Vec::new(),
            ms,
            ..whole.clone()
        });
        self.ms = self.ms.saturating_add(ms);
        self.pieces.push(Piece { title, ms });
    }
    /// Songs that nobody has looked into belong to the album of those beside them, as far as these agree. `from`: the member
    /// of each, and was it looked into?
    fn kin(&mut self, set: &Set, from: &[(usize, bool)]) {
        let folder = |k: usize| files::folder(&set.names[from[k].0]);
        for k in (0..self.details.len()).filter(|&k| !from[k].1) {
            let known: Vec<&Info> = (0..self.details.len())
                .filter(|&j| from[j].1 && folder(j) == folder(k))
                .map(|j| &self.details[j])
                .collect();
            let same = |of: fn(&Info) -> &str| match known.first().map(|i| of(i)) {
                Some(s) if known.iter().all(|i| of(i) == s) => String::from(s),
                _ => String::new(),
            };
            let (album, album_artist, genre) = (same(|i| &i.album), same(|i| &i.album_artist), same(|i| &i.genre));
            let artist = same(|i| &i.artist);
            let sure = album_artist.is_empty() && known.iter().all(|i| !i.compilation) || artist == album_artist;
            let first = known.first().filter(|_| !album.is_empty()).map(|i| (i.year, i.cover, i.compilation));
            let one = &mut self.details[k];
            if let Some((year, cover, compilation)) = first {
                (one.year, one.compilation) = (year, compilation);
                if one.cover.len == 0 {
                    one.cover = cover;
                }
            }
            if sure {
                one.artist = artist;
            }
            (one.album, one.album_artist, one.genre) = (album, album_artist, genre);
        }
    }
}
pub(crate) fn probe(src: &mut dyn Source, name: &str) -> Res<Info> {
    for_console(src, name, true, true)
}
/// Which songs there are, by their names alone: nothing is unpacked, unless only the songs themselves know how many they are.
pub fn names(src: &mut dyn Source, name: &str) -> Res<Info> {
    for_console(src, name, false, true)
}
/// The same member numbers on both generations, without listing New-only programs on older models.
pub fn for_console(src: &mut dyn Source, name: &str, inside: bool, new: bool) -> Res<Info> {
    let mut set = Set::for_console(src, name, new)?;
    let inside = inside || set.songs.iter().any(|s| several(&files::ext(&s.name)));
    let cover = set.cover(src);
    let src = Shared::new(Box::new(src));
    let own = Arc::new(Own(Try::new(None)));
    let opening = Some(Arc::new(AtomicBool::new(true)));
    let mut ways = Ways { opening, left: Some(own.clone()), ..Ways::default() };
    let mut hint = None;
    let mut all = Info { rate: 44_100, channels: 2, ..Info::default() };
    let mut computed = true;
    let mut last: Option<(usize, Info)> = None;
    let mut from = Vec::new();
    for k in 0..set.songs.len() {
        let Song { member: i, name, part } = set.songs[k].clone();
        if let (Some(cut), Some((_, info))) = (&part, last.as_ref().filter(|l| l.0 == i)) {
            all.cut(cut, info, k);
            from.push((i, true));
            continue;
        }
        let Member { size, how, .. } = set.archive.members[i];
        let at = match set.archive.place(&mut src.clone(), how) {
            Ok(How::Stored { at }) => Some(at),
            _ => None,
        };
        let least = if size <= SMALL { size } else { LEAST };
        // with what lies before it in the same block, if that is not in memory as a whole
        let cost = match how {
            _ if at.is_some() => 0,
            How::Block { block, .. } if set.block.as_ref().is_some_and(|b| b.0 == block) => 0,
            How::Block { block, skip } => skip - own.reached(block).filter(|r| *r <= skip).unwrap_or(0) + least,
            _ => least / 2,
        };
        let left = LOOKS.saturating_sub(ways.spent.load(Relaxed) as u64);
        ways.most = left * if let How::Block { .. } = how { 1 } else { 2 };
        let pieces = several(&files::ext(&name));
        let mut info = unseen(&name);
        let mut look = inside && cost <= left || pieces;
        if look {
            match set.open(i, &src, &ways).and_then(|mut s| crate::probe_in(&mut *s, &name, &mut hint)) {
                Ok(i) => info = i,
                Err(e @ (Error::Io(_) | Error::NoMemory)) => return Err(e),
                Err(Error::Unsupported(_)) if !crate::ALL_CODECS => info.codec = None,
                // a song behind a picture for which there was too little left tells as little as one without a look
                Err(e) => look = e != Error::TooBig,
            }
        }
        computed &= info.codec == Some(Codec::Render);
        (info.sheet, info.lyrics) = (None, Place::default());
        info.cover = match (at, info.cover) {
            (Some(at), c) if c.len > 0 && matches!(c.kind, Wrapping::Plain | Wrapping::Unsync) => {
                Place { at: at + c.at, ..c }
            }
            // it is unpacked once more when somebody wants to see it
            (None, c) if c.len > 0 && !matches!(how, How::Block { skip, .. } if skip > NEAR) => {
                Place { at: i as u64, len: c.len, kind: Wrapping::Member }
            }
            _ => cover,
        };
        if info.title.trim().is_empty() {
            info.title = title(&name);
        }
        if let Some(cut) = &part {
            all.cut(cut, &info, k);
            from.push((i, true));
            last = Some((i, info));
            continue;
        }
        let mut many = core::mem::take(&mut info.pieces);
        info.details.clear();
        if many.len() < 2 || !pieces {
            many = alloc::vec![Piece { title: info.title.clone(), ms: info.ms }];
        }
        let n = many.len();
        for (j, mut p) in many.into_iter().enumerate() {
            if all.pieces.len() >= SONGS {
                break;
            }
            if p.title.is_empty() {
                p.title = if n > 1 { format!("{} #{}", info.title, j + 1) } else { info.title.clone() };
            }
            all.details.push(Info {
                title: p.title.clone(),
                ms: p.ms,
                track: all.pieces.len() as u16 + 1,
                ..info.clone()
            });
            all.ms = all.ms.saturating_add(p.ms);
            all.pieces.push(p);
            from.push((i, look));
        }
    }
    all.kin(&set, &from);
    let first = all.details.first().ok_or(Error::Missing)?;
    (all.codec, all.rate, all.channels, all.bits) = (first.codec, first.rate, first.channels, first.bits);
    if computed {
        all.album = files::stem(name).into();
    }
    Ok(all)
}

/// The companion with the same name as the numbered member, in the same folder inside a ZIP.
pub fn companion(mut src: Box<dyn Source>, name: &str, ext: &str) -> Res<Box<dyn Source>> {
    let (file, n) = render::split(name).ok_or(Error::Missing)?;
    if files::ext(file) != "zip" {
        return Err(Error::Missing);
    }
    let mut set = Set::read(&mut *src, file)?;
    let src = Shared::new(src);
    let (song, _) = set.find(n.max(1) as usize, &src)?;
    let own = &set.names[set.songs[song].member];
    let (stem, _) = own.rsplit_once('.').ok_or(Error::Missing)?;
    let want = format!("{stem}.{ext}");
    let i = set.names.iter().position(|other| other.eq_ignore_ascii_case(&want)).ok_or(Error::Missing)?;
    set.open(i, &src, &Ways::default())
}

/// The files of an archive for a song in it that wants others. The decoder asks in its own thread, so it has its own view of
/// the archive.
struct Within {
    outer: Arc<dyn Beside>,
    name: String,
    song: usize,
    set: Try<Option<(Set, Shared<'static>)>>,
}
impl Beside for Within {
    fn new_console(&self) -> bool {
        self.outer.new_console()
    }
    fn cancelled(&self) -> bool {
        self.outer.cancelled()
    }
    fn open(&self, name: &str) -> Res<Box<dyn Source>> {
        if name == render::BANK {
            return self.outer.open(name);
        }
        let mut held = self.set.get().ok_or(BUSY)?;
        if held.is_none() {
            let mut src = self.outer.open(render::SELF)?;
            let set = Set::read(&mut *src, &self.name)?;
            *held = Some((set, Shared::new(src)));
        }
        let Some((set, src)) = &mut *held else { return Err(Error::Missing) };
        let own = set.songs.get(self.song).ok_or(Error::Missing)?.member;
        let folder = files::folder(&set.names[own]);
        let near = |i: &usize| files::folder(&set.names[*i]) == folder;
        let member = match name {
            render::SELF => Some(own),
            // the scan has counted without lists
            _ if files::ext(name) == "m3u" => None,
            // the first with this ending, or the second
            _ if name.starts_with('*') => {
                let n = name.as_bytes().get(1).map_or(0, |c| c.wrapping_sub(b'0')) as usize;
                let same = |i: &usize| files::ext(&set.names[*i]) == files::ext(name);
                (0..set.names.len()).filter(near).filter(same).nth(n)
            }
            _ => {
                let want = files::join(folder, name);
                let want = want.trim_start_matches('/');
                (0..set.names.len()).find(|&i| set.names[i].eq_ignore_ascii_case(want))
            }
        };
        match member {
            Some(i) => {
                let ways = Ways { rest: Some(Check::Decoding(self.outer.clone())), ..Ways::default() };
                set.open(i, src, &ways)
            }
            None if files::ext(name) == "m3u" || name.starts_with('*') => Err(Error::Missing),
            None => self.outer.open(name),
        }
    }
}
pub(crate) fn open(mut src: Box<dyn Source>, name: &str, beside: Option<Arc<dyn Beside>>) -> Res<Box<dyn Demux>> {
    let (file, n) = render::split(name).ok_or(Error::Bad("song number"))?;
    let mut set = Set::read(&mut *src, file)?;
    let src = Shared::new(src);
    let (song, piece) = set.find(n.max(1) as usize, &src)?;
    let Song { member: i, name: mut inner, part } = set.songs[song].clone();
    let opening = Arc::new(AtomicBool::new(true));
    let left = beside.clone().map(|b| -> Arc<dyn Keep<'static>> { Arc::new(Kept(b)) });
    let ways =
        Ways { opening: Some(opening.clone()), rest: beside.clone().map(Check::Opening), left, ..Ways::default() };
    let member = set.open(i, &src, &ways)?;
    if let Some(p) = piece {
        inner = format!("{inner}*{p}");
    }
    let within = beside
        .map(|outer| -> Arc<dyn Beside> { Arc::new(Within { outer, name: file.into(), song, set: Try::new(None) }) });
    let d = crate::open_with(member, &inner, within);
    opening.store(false, Relaxed);
    match part {
        Some(cut) => Ok(Box::new(Slice::new(d?, &cut.track)?)),
        None => d,
    }
}
/// One song of a long one, with a time of its own
struct Slice {
    inner: Box<dyn Demux>,
    s: Stream,
    /// Decoded position of the inner one that is 0 here
    zero: u64,
}
impl Slice {
    fn new(mut inner: Box<dyn Demux>, t: &cue::Track) -> Res<Self> {
        let mut s = inner.stream().clone();
        let (from, to) = t.range(s.rate);
        let whole = s.start as u64 + s.length();
        let place = |at: u64| if s.length() > 0 { (s.start as u64 + at).min(whole) } else { s.start as u64 + at };
        let (from, to) = (place(from), to.map(place));
        if s.whole.is_some() {
            return Err(Error::Bad("CUE sheet of computed music"));
        }
        let zero = inner.seek(from)?;
        s.guess = whole.saturating_sub(from);
        s.frames = match to {
            Some(to) => Some(to.saturating_sub(from)),
            None => s.frames.map(|_| s.guess),
        };
        s.start = u32::try_from(from - zero).map_err(|_| BAD)?;
        Ok(Slice { inner, s, zero })
    }
}
impl Demux for Slice {
    fn stream(&self) -> &Stream {
        &self.s
    }
    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        let end = self.s.frames.map(|n| self.s.start as u64 + n);
        let p = self.inner.next(out)?.map(|p| Packet { at: p.at.saturating_sub(self.zero), ..p });
        Ok(p.filter(|p| p.warm_up || end.is_none_or(|e| p.at < e)))
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        Ok(self.inner.seek(to.saturating_add(self.zero))?.saturating_sub(self.zero))
    }
    fn study(&mut self) -> Res<Study> {
        Ok(Study { length: None, ..self.inner.study()? })
    }
}
/// The picture of member `at`, or the one that lies in that song
pub(crate) fn member(mut src: Box<dyn Source>, at: u64) -> Res<Box<dyn Source>> {
    let mut set = Set::read(&mut *src, "")?;
    let i = usize::try_from(at).ok().filter(|i| *i < set.names.len()).ok_or(Error::Missing)?;
    let name = set.names[i].clone();
    let (size, src) = (set.archive.members[i].size, Shared::new(src));
    let mut file = set.open(i, &src, &Ways { most: NEAR, ..Ways::default() })?;
    if ft_image::supported(&name) {
        if size > NEAR {
            return Err(Error::TooBig);
        }
        let mut all = room::zeros(size as usize)?;
        file.read_full(0, &mut all)?;
        return Ok(Box::new(Arc::new(all)));
    }
    let cover = crate::probe(&mut *file, &name)?.cover;
    if cover.kind == Wrapping::Member || cover.len == 0 {
        return Err(Error::Missing);
    }
    crate::at_place(file, cover)
}
/// A picture, packed by itself. Nobody has written down how large it becomes.
pub(crate) fn picture(src: Box<dyn Source>, place: Place) -> Res<Box<dyn Source>> {
    let mut u = ft_pack::Inflate::new(ft_pack::In::new(src, place.at, place.len as u64)?)?;
    let mut all = Vec::new();
    loop {
        let old = all.len();
        if old >= 8 << 20 {
            return Err(Error::TooBig);
        }
        all.try_reserve(STEP).map_err(|_| Error::NoMemory)?;
        all.resize(old + STEP, 0);
        let n = u.read(&mut all[old..])?;
        all.truncate(old + n);
        if n == 0 {
            return Ok(Box::new(Arc::new(all)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> Arc<Vec<u8>> {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/packed");
        Arc::new(std::fs::read(folder.join(name)).unwrap())
    }
    /// As tools/archives.py makes it
    fn sound(n: i16) -> Vec<u8> {
        let one = |i: usize| [(i % 500) as i16 * (n + 1) - 700, (i >> 14) as i16 + n];
        (0..800_000).flat_map(one).flat_map(i16::to_le_bytes).collect()
    }
    struct Alone(Arc<Vec<u8>>);
    impl Beside for Alone {
        fn open(&self, name: &str) -> Res<Box<dyn Source>> {
            if name == render::SELF {
                Ok(Box::new(self.0.clone()))
            } else {
                Err(Error::Missing)
            }
        }
    }
    fn play(b: &Arc<Vec<u8>>, name: &str) -> Res<Box<dyn Demux>> {
        crate::open_with(Box::new(b.clone()), name, Some(Arc::new(Alone(b.clone()))))
    }
    /// From sample `from` on, no more than `most` bytes
    fn heard(d: &mut dyn Demux, from: u64, most: usize) -> Vec<u8> {
        let at = d.seek(from).unwrap();
        let skip = (from - at) as usize * 4;
        let (mut out, mut p) = (Vec::new(), alloc::vec![0; d.stream().packet_bytes as usize]);
        while out.len() < skip + most {
            let Some(k) = d.next(&mut p).unwrap() else { break };
            out.extend_from_slice(&p[..k.len]);
        }
        out.truncate(skip + most);
        out.split_off(skip)
    }

    #[test]
    fn an_album() {
        for name in ["album.zip", "album.7z"] {
            let b = file(name);
            let info = crate::probe(&mut b.clone(), name).unwrap();
            let titles: Vec<_> = info.pieces.iter().map(|p| (&p.title[..], p.ms)).collect();
            // far inside of a solid block nobody looks while the card is read
            assert_eq!(titles[0], ("Two", if name.ends_with("zip") { 18_140 } else { 0 }), "{name}");
            assert!(titles[1..4].iter().all(|t| t.0.starts_with("Chips")), "{titles:?}");
            assert_eq!((titles[4], titles.len(), info.details.len()), (("Last", 18_140), 5, 5));
            assert_eq!((info.details[0].codec, info.details[2].codec), (Some(Codec::Pcm), Some(Codec::Render)));
            let cover = info.details[4].cover;
            let mut c = crate::at_place(Box::new(b.clone()), cover).unwrap();
            let mut png = alloc::vec![0; c.len() as usize];
            c.read_full(0, &mut png).unwrap();
            assert!(png.starts_with(b"\x89PNG") && png.ends_with(b"IEND\xaeB`\x82"));
            if name.ends_with("zip") {
                assert_eq!(cover.kind, Wrapping::Deflate);
            } else {
                assert_eq!((cover.kind, cover.len > 0), (Wrapping::Member, true));
            }
            for (n, sound) in [(1, sound(2)), (5, sound(3))] {
                let mut d = play(&b, &format!("{name}*{n}")).unwrap();
                assert!(heard(&mut *d, 0, usize::MAX) == sound, "{name} {n}");
                // there and back
                for at in [799_000, 3, 500_000, 420_000, 640_123, 100_000] {
                    let from = at as usize * 4;
                    let end = (from + 40_000).min(sound.len());
                    assert!(heard(&mut *d, at, 40_000) == sound[from..end], "{name} {n} {at}");
                }
            }
            let d = play(&b, &format!("{name}*4")).unwrap();
            assert_eq!(d.stream().codec, Codec::Render);
            assert!(matches!(play(&b, &format!("{name}*6")), Err(Error::Missing)));
        }
        let e = crate::probe(&mut file("comic.zip"), "comic.zip");
        assert!(matches!(e, Err(NOTHING)));
    }
    /// Counts what is unpacked, and may lose its patience.
    struct Solid {
        b: Arc<Vec<u8>>,
        left: Left,
        /// The longest way that was told, and after how much of it nobody waits any more
        way: Try<(u64, u64)>,
    }
    impl Beside for Solid {
        fn open(&self, _: &str) -> Res<Box<dyn Source>> {
            Ok(Box::new(self.b.clone()))
        }
        fn rest(&self, done: u64, all: u64) -> Res<()> {
            let mut way = self.way.get().unwrap();
            assert!(done <= all);
            way.0 = way.0.max(all);
            if done >= way.1 {
                return Err(Error::Stopped);
            }
            Ok(())
        }
        fn left(&self) -> Option<&Left> {
            Some(&self.left)
        }
    }
    #[test]
    fn one_song_after_the_other() {
        let b = file("album.7z");
        let s = Arc::new(Solid { b: b.clone(), left: Left::default(), way: Try::new((0, u64::MAX)) });
        let open = |n: u32| crate::open_with(Box::new(b.clone()), &format!("album.7z*{n}"), Some(s.clone()));
        let way = |most: u64| core::mem::replace(&mut *s.way.get().unwrap(), (0, most)).0;
        // the first in the block, and then the one behind it: only the end of the first and a few small files lie between
        assert!(heard(&mut *open(5).unwrap(), 0, usize::MAX) == sound(3));
        assert!(way(u64::MAX) <= 40_000);
        assert!(heard(&mut *open(1).unwrap(), 0, usize::MAX) == sound(2));
        assert!(way(1 << 20) <= 40_000);
        // back in a song, and back to the one before it: out of the window
        let mut d = open(5).unwrap();
        assert!(heard(&mut *d, 0, usize::MAX) == sound(3) && heard(&mut *d, 0, usize::MAX) == sound(3));
        drop(d);
        assert!(heard(&mut *open(1).unwrap(), 0, usize::MAX) == sound(2));
        assert!(heard(&mut *open(5).unwrap(), 0, usize::MAX) == sound(3));
        assert!(way(1 << 20) <= 40_000);
        // without that all from the beginning. Whoever loses patience has not waited in vain.
        s.left.clear();
        assert!(matches!(open(1), Err(Error::Stopped)));
        assert!(way(u64::MAX) > 3_200_000);
        assert!(heard(&mut *open(1).unwrap(), 0, usize::MAX) == sound(2));
        assert!((2_000_000..2_300_000).contains(&way(u64::MAX)));
        // another file takes it away
        s.left.clear();
        assert!(s.left.0.get().unwrap().is_none());
    }
    fn zip(files: &[(&str, &[u8])]) -> Arc<Vec<u8>> {
        let (mut out, mut rows) = (Vec::new(), Vec::new());
        for (n, d) in files {
            let (at, size) = ((out.len() as u32).to_le_bytes(), (d.len() as u32).to_le_bytes());
            let same = [&[0; 16][..], &size, &size, &(n.len() as u16).to_le_bytes(), &[0; 2]].concat();
            out.extend([b"PK\x03\x04", &same[2..], n.as_bytes(), d].concat());
            rows.extend([b"PK\x01\x02", &same[..], &[0; 10], &at, n.as_bytes()].concat());
        }
        let (at, len, n) = (out.len() as u32, rows.len() as u32, files.len() as u16);
        out.extend(rows);
        let n = n.to_le_bytes();
        out.extend([b"PK\x05\x06", &[0; 4][..], &n, &n, &len.to_le_bytes(), &at.to_le_bytes(), &[0; 2]].concat());
        Arc::new(out)
    }
    fn wav(pcm: &[u8]) -> Vec<u8> {
        let n = pcm.len() as u32;
        let head = b"WAVEfmt \x10\0\0\0\x01\0\x02\0\x44\xac\0\0\x10\xb1\x02\0\x04\0\x10\0data";
        [b"RIFF", &(36 + n).to_le_bytes()[..], head, &n.to_le_bytes(), pcm].concat()
    }
    #[test]
    fn recorded_and_computed_dsf_have_distinct_headers() {
        let z = zip(&[
            ("a.dsf", b"PSF\x12\0\0\0\0\0\0\0\0\0\0\0\0"),
            ("b.minidsf", b"PSF\x12"),
            ("c.ssf", b"PSF\x11"),
            ("d.dsflib", b"PSF\x12"),
            ("e.ssflib", b"PSF\x11"),
            ("z.dsf", b"DSD \x1c\0\0\0"),
            ("y.wav", &wav(&[0; 128])),
        ]);
        let entries = |new| {
            Set::for_console(&mut z.clone(), "both.zip", new)
                .unwrap()
                .songs
                .into_iter()
                .map(|s| s.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(entries(false), ["y.wav", "z.dsf"]);
        assert_eq!(entries(true), ["y.wav", "z.dsf", "a.dsf", "b.minidsf", "c.ssf"]);
        let only = zip(&[("only.dsf", b"PSF\x12")]);
        assert!(matches!(Set::for_console(&mut only.clone(), "one.zip", false), Err(NOTHING)));
    }
    struct New(Arc<Vec<u8>>, AtomicBool);
    impl Beside for New {
        fn open(&self, name: &str) -> Res<Box<dyn Source>> {
            Alone(self.0.clone()).open(name)
        }
        fn new_console(&self) -> bool {
            true
        }
        fn cancelled(&self) -> bool {
            self.1.load(Relaxed)
        }
        fn rest(&self, _: u64, _: u64) -> Res<()> {
            panic!("the file opener and the decoder have different turns")
        }
    }
    #[test]
    fn packed_usf_keeps_numbers_companions_and_the_fast_clock() {
        let mini = b"PSF!\0\0\0\0\0\0\0\0\0\0\0\0[TAG]_lib=lib/set.usflib\nlength=0:02\n";
        let usf = b"PSF!\0\0\0\0\0\0\0\0\0\0\0\0[TAG]length=0:03\n";
        let z = zip(&[
            ("A/a2.USF", usf),
            ("A/a1.miniUSF", mini),
            ("A/lib/SET.usflib", b"bank"),
            ("Y.wav", &wav(&[0; 4000])),
            ("Z.wav", &wav(&[0; 8000])),
        ]);
        for inside in [false, true] {
            let old = for_console(&mut z.clone(), "x.zip", inside, false).unwrap();
            let new = for_console(&mut z.clone(), "x.zip", inside, true).unwrap();
            assert_eq!((old.pieces.len(), new.pieces.len()), (2, 4));
            assert_eq!(new.pieces[..2], old.pieces);
            if inside {
                assert_eq!((new.pieces[2].ms, new.pieces[3].ms), (2000, 3000));
            }
            let mut only = zip(&[("one.usf", usf), ("two.miniusf", mini), ("set.usflib", b"bank")]);
            assert!(matches!(for_console(&mut only, "x.zip", inside, false), Err(NOTHING)));
        }
        assert_eq!(play(&z, "x.zip*2").unwrap().stream().frames, Some(2000));
        assert!(matches!(play(&z, "x.zip*3"), Err(Error::TooHeavy)));
        let outer = Arc::new(New(z.clone(), AtomicBool::new(false)));
        let d = crate::open_with(Box::new(z), "x.zip*3", Some(outer.clone())).unwrap();
        assert_eq!(d.stream().work(), Some(100));
        let whole = d.stream().whole.as_ref().unwrap();
        assert_eq!((whole.name.as_str(), whole.kind), ("A/a1.miniUSF", render::USF));
        let beside = whole.beside.as_ref().unwrap();
        let mut data = [0; 4];
        beside.open("lib/set.usflib").unwrap().read_full(0, &mut data).unwrap();
        assert_eq!(&data, b"bank");
        outer.1.store(true, Relaxed);
        assert!(beside.cancelled());
    }
    #[test]
    fn decoder_can_cancel_a_far_archive_read() {
        for name in ["album.zip", "album.7z"] {
            let outer = Arc::new(New(file(name), AtomicBool::new(false)));
            let w = Within { outer: outer.clone(), name: name.into(), song: 0, set: Try::new(None) };
            let mut src = w.open(render::SELF).unwrap();
            let mut data = [0; 4];
            src.read_full(0, &mut data).unwrap();
            outer.1.store(true, Relaxed);
            let end = src.len() - 4;
            assert_eq!(src.read_full(end, &mut data), Err(Error::Stopped), "{name}");
        }
    }
    #[test]
    fn a_missing_decoder_never_renumbers_an_archive() {
        let (a, b) = (wav(&[0; 4000]), wav(&[0; 8000]));
        let mut frame = [0; 128];
        frame[..6].copy_from_slice(&[11, 119, 0, 63, 0x34, 128]);
        let file = frame.repeat(20);
        for ext in ["ec3", "eac3", "at9", "xma"] {
            let name = format!("a.{ext}");
            let z = zip(&[(&name, &file), ("b.wav", &a), ("c.wav", &b)]);
            let info = crate::probe(&mut z.clone(), "x.zip").unwrap();
            assert_eq!(info.pieces.len(), 3, "{ext}");
            assert_eq!(play(&z, "x.zip*2").unwrap().stream().frames, Some(1000));
            if !crate::ALL_CODECS {
                assert_eq!(info.details[0].codec, None);
                assert!(matches!(play(&z, "x.zip*1"), Err(Error::Unsupported(_))));
            }
        }
    }
    #[test]
    fn numbered_karaoke() {
        let pcm = wav(&sound(1));
        let archive = zip(&[("a/Song.wav", &pcm), ("b/Song.wav", &pcm), ("b/song.CDG", b"other")]);
        assert!(companion(Box::new(archive.clone()), "x.zip*1", "cdg").is_err());
        let mut file = companion(Box::new(archive), "x.zip*2", "cdg").unwrap();
        let mut data = [0; 5];
        file.read_at(0, &mut data).unwrap();
        assert_eq!(&data, b"other");
    }
    /// One long file and its sheet, whose name for it is an old one
    #[test]
    fn a_sheet_in_an_archive() {
        let sheet = b"PERFORMER \"Band\"\nTITLE \"Record\"\nFILE \"side.ape\" WAVE\nTRACK 01 AUDIO\nTITLE \"Uno\"\nINDEX 01 00:00:00\n\
            TRACK 02 AUDIO\nTITLE \"Due\"\nPERFORMER Guest\nINDEX 00 00:06:00\nINDEX 01 00:07:30\nTRACK 03 AUDIO\nINDEX 01 00:15:10\n";
        let (all, other) = (sound(4), wav(&sound(1)[..80_000]));
        let b = zip(&[("a/Side.wav", &wav(&all)), ("a/x.cue", sheet), ("b/z.wav", &other), ("b/x.cue", sheet)]);
        let info = crate::probe(&mut b.clone(), "x.zip").unwrap();
        let said: Vec<_> =
            info.details.iter().map(|i| (&i.title[..], &i.artist[..], &i.album[..], i.track, i.ms)).collect();
        assert_eq!(said[0], ("Uno", "Band", "Record", 1, 7_400));
        assert_eq!(said[1], ("Due", "Guest", "Record", 2, 7_733));
        assert_eq!(said[2], ("Track 3", "Band", "Record", 3, 18_140 - 15_133));
        assert_eq!((said[3].0, said[3].4, said.len()), ("z", 453, 4));
        let mut whole = Vec::new();
        for n in 1..=3 {
            let mut d = play(&b, &format!("x.zip*{n}")).unwrap();
            let (from, len) = (d.stream().start as u64, d.stream().frames.unwrap());
            whole.extend(heard(&mut *d, from, len as usize * 4));
            assert!((len * 10 / 441).abs_diff(info.details[n - 1].ms as u64) < 2, "{n}");
            assert!(
                heard(&mut *d, from + 100_000, 4_000) == whole[whole.len() - len as usize * 4 + 400_000..][..4_000]
            );
        }
        assert!(whole == all, "a gap or too much between the songs");
    }
    /// Of songs that were not looked into the others tell the album.
    #[test]
    fn songs_of_one_album() {
        let info = crate::probe(&mut file("tagged.7z"), "tagged.7z").unwrap();
        let said: Vec<_> = info
            .details
            .iter()
            .map(|i| (&i.title[..], &i.artist[..], &i.album[..], i.year, i.cover.kind, i.cover.len > 0))
            .collect();
        assert_eq!(said[0], ("First", "Band", "Record", 1999, Wrapping::Member, true));
        assert_eq!(said[1], ("Second one", "Band", "Record", 1999, Wrapping::Member, true));
        assert!(crate::at_place(Box::new(file("tagged.7z")), info.details[1].cover).unwrap().len() > 60);
    }
    /// A card may hold hundreds of such files: not all of their songs are looked into, and the others are not lost for that.
    #[test]
    fn a_second_for_each_file() {
        let info = crate::probe(&mut file("pictures.7z"), "pictures.7z").unwrap();
        let said: Vec<_> = info.details.iter().map(|i| (&i.artist[..], &i.album[..], i.year)).collect();
        assert_eq!(said, [("Band", "Record", 1999); 8]);
        let titles: Vec<_> = info.details.iter().map(|i| &i.title[..]).collect();
        assert_eq!(titles, ["Number 1", "Number 2", "Number 3", "Song", "Song", "Song", "Song", "Song"]);
        assert_eq!(info.pieces.iter().filter(|p| p.ms > 0).count(), 3);
    }
    /// Songs are there, but nobody can open them: the answer says why.
    #[test]
    fn refused() {
        for (name, why) in [("locked.7z", why::LOCKED), ("ppmd.7z", why::RARE)] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../pack/tests/archives").join(name);
            let b = Arc::new(std::fs::read(path).unwrap());
            assert_eq!(crate::probe(&mut b.clone(), name), Err(Error::Unsupported(why)));
            assert_eq!(play(&b, &format!("{name}*1")).err(), Some(Error::Unsupported(why)));
        }
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../pack/tests/archives/hidden.7z");
        assert_eq!(crate::probe(&mut Arc::new(std::fs::read(path).unwrap()), "hidden.7z"), Err(NOTHING));
    }
    #[test]
    fn files_beside_a_song() {
        let b = file("album.zip");
        let set = Set::read(&mut b.clone(), "album.zip").unwrap();
        let song = set.songs.iter().position(|s| s.name.ends_with("nsf")).unwrap();
        let w = Within { outer: Arc::new(Alone(b)), name: "album.zip".into(), song, set: Try::new(None) };
        let all = |name: &str| {
            let mut s = w.open(name)?;
            let mut v = alloc::vec![0; s.len() as usize];
            s.read_full(0, &mut v).map(|()| v)
        };
        assert_eq!(all("SONG.PSFLIB").unwrap(), b"library");
        assert_eq!(all("*0.psflib").unwrap(), b"library");
        assert!(all(render::SELF).unwrap().starts_with(b"NESM"));
        assert!(matches!(all("*0.m3u"), Err(Error::Missing)));
        assert!(matches!(all("read me.txt"), Err(Error::Missing)));
    }
    #[test]
    fn order_of_songs() {
        let all = [
            "1.mp3",
            "02 b.mp3",
            "2 c.mp3",
            "10.mp3",
            "100.mp3",
            "A/1.mp3",
            "a/b/009.mp3",
            "a/B/10.mp3",
            "a 1.mp3",
            "가.mp3",
        ];
        let mut other = all;
        other.reverse();
        other.sort_by_cached_key(|n| place(n));
        assert_eq!(other, all);
    }
    #[test]
    fn titles() {
        let all = ["01 - One.mp3", "a/2. Two.mp3", "99 Luftballons.mp3", "1979.mp3", "2001 A.ogg", "07.mp3", "3-4.mp3"];
        assert_eq!(all.map(title), ["One", "Two", "Luftballons", "1979", "2001 A", "07", "3-4"]);
    }
    /// Nothing that is broken stops the program, and nothing takes long.
    #[test]
    fn damaged() {
        let mut x = 7u32;
        let mut r = |n: usize| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 8) as usize % n
        };
        for name in ["album.zip", "album.7z"] {
            let whole = file(name);
            for i in 0..1_000 {
                let mut b = whole.to_vec();
                for _ in 0..1 + i % 4 {
                    // more often where the lists are
                    let n = b.len();
                    let at = if r(3) > 0 { n - 1 - r(n.min(700)) } else { r(n) };
                    b[at] = r(256) as u8;
                }
                if i % 9 == 0 {
                    b.truncate(r(b.len()));
                }
                let b = Arc::new(b);
                let _ = crate::probe(&mut b.clone(), name);
                if i % 4 == 0 {
                    if let Ok(mut d) = play(&b, &format!("{name}*{}", 1 + r(6))) {
                        let mut p = alloc::vec![0; d.stream().packet_bytes as usize];
                        let _ = d.seek(r(900_000) as u64);
                        (0..9).for_each(|_| _ = d.next(&mut p));
                    }
                }
            }
        }
    }
}
