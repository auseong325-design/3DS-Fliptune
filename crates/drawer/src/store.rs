// SPDX-License-Identifier: MIT
use super::*;
use core::{
    fmt::Write,
    sync::atomic::{AtomicU32, Ordering::Relaxed},
};
use ft_base::files::{ext, stem};
pub use known::{known, learn, remember, Months};
pub use transaction::Sink;
use transaction::{exists, folder, leaf, recover, Tx};
mod known;

pub const ROOT: &str = "/3ds/Fliptune/Drawer";
pub const DSI: &str = "/Drawer";
const INI: usize = 256 * 1024;
/// A path on a card may have 255 letters of three bytes in its last part alone.
const VALUE: usize = 4096;
/// So many things of the drawer stay in the tin; what came from outside stays until somebody takes it out.
const TIN: usize = 30;
pub(crate) const TRASH: &str = "Trash";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Dsi,
    Ctr,
}
impl Place {
    pub fn root(self) -> &'static str {
        match self {
            Self::Dsi => DSI,
            Self::Ctr => ROOT,
        }
    }
}
macro_rules! words{
 ($t:ident,$($id:ident=>$s:literal),*)=>{
 #[derive(Debug,Clone,Copy,PartialEq,Eq)]
 pub enum $t{$($id,)*}
 impl $t{
 fn parse(s:&str,default:Self)->Self{$(if s.eq_ignore_ascii_case($s){return Self::$id})* default}
 fn name(self)->&'static str{match self{$(Self::$id=>$s,)*}}
 }
 }
}
words!(Kind,Memo=>"memo",Sticky=>"sticky",Paint=>"paint",Diary=>"diary",Flip=>"flip",Voice=>"voice",Photo=>"photo",File=>"file",Music=>"music");
words!(Pin,None=>"",Song=>"song",Page=>"page",Photo=>"photo",List=>"list",Home=>"home",Cover=>"cover");

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Song {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub seconds: u32,
}
/// Two spellings of the path of one file or folder
pub fn same(a: &str, b: &str) -> bool {
    !a.is_empty() && a.trim_matches('/').bytes().map(fold).eq(b.trim_matches('/').bytes().map(fold))
}
fn fold(c: u8) -> u8 {
    if c == b'\\' {
        b'/'
    } else {
        c.to_ascii_lowercase()
    }
}
impl Song {
    pub(crate) fn tag(&self, s: &Self) -> bool {
        !self.title.is_empty()
            && self.title.eq_ignore_ascii_case(&s.title)
            && self.artist.eq_ignore_ascii_case(&s.artist)
            && self.seconds == s.seconds
    }
}
pub fn pinned<'a>(notes: &'a [Note], s: &'a Song) -> impl Iterator<Item = &'a Note> {
    let rows = notes.iter().filter(|n| !n.trash() && !matches!(n.pin, Pin::None | Pin::Cover));
    let direct = rows.clone().any(|n| same(&s.path, &n.song.path));
    rows.filter(move |n| if direct { same(&s.path, &n.song.path) } else { n.pin == Pin::Song && s.tag(&n.song) })
        .take(8)
}
/// The cover that was drawn for this song alone, also when the file lies elsewhere now
pub fn cover_of_song<'a, N: AsRef<Note>>(notes: &'a [N], s: &Song) -> Option<&'a N> {
    let mut rows = notes.iter().filter(|n| is_cover(n.as_ref()) && !n.as_ref().song.path.ends_with('/'));
    rows.clone().find(|n| same(&s.path, &n.as_ref().song.path)).or_else(|| rows.find(|n| s.tag(&n.as_ref().song)))
}
/// That of an album with this name, if songs of it lie in the folder `there` is asked for. Another one may be in it, too.
pub fn cover_of_album<'a, N: AsRef<Note>>(notes: &'a [N], name: &str, there: &dyn Fn(&str) -> bool) -> Option<&'a N> {
    notes.iter().find(|n| {
        let (n, s) = (n.as_ref(), &n.as_ref().song);
        is_cover(n) && s.path.ends_with('/') && s.title.eq_ignore_ascii_case(name) && there(&s.path)
    })
}
fn is_cover(n: &Note) -> bool {
    n.pin == Pin::Cover && !n.trash()
}
/// Goes up when a drawing or a sticky note was written, thrown away or taken back: it may be the cover of something, or stick to
/// the song that plays.
pub fn drawings() -> u32 {
    DRAWINGS.load(Relaxed)
}
static DRAWINGS: AtomicU32 = AtomicU32::new(0);
fn drawn(n: &Note) {
    if matches!(n.kind, Kind::Paint | Kind::Sticky) {
        DRAWINGS.fetch_add(1, Relaxed);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub place: Place,
    pub file: String,
    pub kind: Kind,
    pub pin: Pin,
    pub color: u8,
    pub weather: u8,
    pub date: Date,
    pub deleted: Date,
    pub at: Option<u32>,
    pub song: Song,
    pub from: String,
    suffix: &'static str,
}
pub(crate) fn valid_date(d: Date) -> bool {
    (2005..=2199).contains(&d.year) && Date::from_seconds(d.seconds()) == d && d.sec < 60
}
fn month(m: &str) -> bool {
    matches!(m, "undated" | TRASH)
        || (m.len() == 7
            && m.as_bytes()[4] == b'-'
            && m.as_bytes()[..4].iter().all(u8::is_ascii_digit)
            && m[5..].parse::<u8>().is_ok_and(|i| (1..=12).contains(&i)))
}
fn parse_date(s: &str) -> Option<Date> {
    let d = Date {
        year: s.get(..4)?.parse().ok()?,
        month: s.get(5..7)?.parse().ok()?,
        day: s.get(8..10)?.parse().ok()?,
        hour: s.get(11..13)?.parse().ok()?,
        min: s.get(14..16)?.parse().ok()?,
        sec: 0,
    };
    valid_date(d).then_some(d)
}
fn named_date(file: &str) -> Option<Date> {
    if file.get(5..7)? != file.get(8..10)? || file.get(12..13) != Some("-") {
        return None;
    }
    parse_date(&format!("{}-{} {}:{} ", file.get(..7)?, file.get(10..12)?, file.get(13..15)?, file.get(15..17)?))
}
fn visible(name: &str) -> bool {
    let b = name.as_bytes();
    leaf(name)
        && !name.eq_ignore_ascii_case("month.ini")
        && !matches!(ext(name).as_str(), "dsnew" | "dsold")
        && !(b.len() >= 7
            && b[..4].iter().all(u8::is_ascii_digit)
            && b[4] == b'-'
            && b[5].is_ascii_digit()
            && b[6] == b'~')
}
pub(crate) fn split(file: &str) -> Res<(&str, &str)> {
    let (m, n) = file.split_once('/').ok_or(BAD)?;
    if !month(m) || !visible(n) || file.len() >= 80 {
        return Err(BAD);
    }
    Ok((m, n))
}
impl Note {
    pub fn new(place: Place, file: &str) -> Res<Self> {
        let (_, n) = split(file)?;
        let kind = match ext(n).as_str() {
            "txt" | "md" => Kind::Memo,
            "png" => Kind::Paint,
            "gif" => Kind::Flip,
            "wav" => Kind::Voice,
            "jpg" | "jpeg" => Kind::Photo,
            _ => Kind::File,
        };
        Ok(Self {
            place,
            file: file.into(),
            kind,
            pin: Pin::None,
            color: 0,
            weather: 0,
            date: named_date(file).unwrap_or_default(),
            deleted: Date::default(),
            at: None,
            song: Song::default(),
            from: String::new(),
            suffix: "",
        })
    }
    pub fn trash(&self) -> bool {
        self.file.starts_with("Trash/")
    }
    /// Something of the owner's from outside of the drawer: a song, a list (`tin`)
    pub fn outside(&self) -> bool {
        self.trash() && self.from.starts_with('/')
    }
    pub fn path(&self) -> String {
        format!("{}/{}{}", self.place.root(), self.file, self.suffix)
    }
    /// Whether `path` is that of this note, without spelling it out
    pub fn is_at(&self, path: &str) -> bool {
        let rest = path.strip_prefix(self.place.root()).and_then(|p| p.strip_prefix('/'));
        rest.and_then(|p| p.strip_prefix(self.file.as_str())) == Some(self.suffix)
    }
    pub fn second(&self) -> Option<String> {
        let end = match self.kind {
            Kind::Diary => ".txt",
            Kind::Flip => ".wav",
            Kind::Memo => "-p.jpg",
            Kind::Music => ".lrc",
            _ => return None,
        };
        Some(format!("{}{end}", stem(&self.file)))
    }
    fn field(&mut self, key: &str, v: &str) {
        if key.len() > 12 || v.len() > VALUE {
            return;
        }
        match key.to_ascii_lowercase().as_str() {
            "kind" => self.kind = Kind::parse(v, self.kind),
            "pin" => self.pin = Pin::parse(v, self.pin),
            "date" => self.date = parse_date(v).unwrap_or(self.date),
            "deleted" => self.deleted = parse_date(v).unwrap_or_default(),
            "color" => self.color = v.parse::<u8>().unwrap_or(0) % 8,
            "weather" => self.weather = v.parse::<u8>().unwrap_or(0) % 8,
            "at" => self.at = v.parse().ok().filter(|&x| x != u32::MAX),
            "len" => self.song.seconds = v.parse().unwrap_or(0),
            "song" => self.song.path = v.into(),
            "title" => self.song.title = v.into(),
            "artist" => self.song.artist = v.into(),
            "from" => self.from = v.into(),
            _ => {}
        }
    }
    fn section(&self) -> Res<String> {
        let (_, name) = split(&self.file)?;
        let mut s = format!("[{name}]\nkind={}\n", self.kind.name());
        for (k, d) in [("date", self.date), ("deleted", self.deleted)] {
            if valid_date(d) {
                let _ = writeln!(s, "{k}={:04}-{:02}-{:02} {:02}:{:02}", d.year, d.month, d.day, d.hour, d.min);
            }
        }
        for (k, v) in [
            ("pin", self.pin.name()),
            ("song", &self.song.path),
            ("title", &self.song.title),
            ("artist", &self.song.artist),
            ("from", &self.from),
        ] {
            if v.contains(['\n', '\r', '\0']) || v.len() > VALUE {
                return Err(BAD);
            }
            if !v.is_empty() {
                let _ = writeln!(s, "{k}={v}");
            }
        }
        if let Some(a) = self.at {
            let _ = writeln!(s, "at={a}");
        }
        for (k, v) in
            [("color", u32::from(self.color % 8)), ("weather", u32::from(self.weather % 8)), ("len", self.song.seconds)]
        {
            if v != 0 {
                let _ = writeln!(s, "{k}={v}");
            }
        }
        Ok(s)
    }
}
pub(crate) fn header(l: &str) -> Option<&str> {
    l.trim_start_matches('\u{feff}').trim().strip_prefix('[')?.strip_suffix(']')
}
// The DSi swaps a verified .dsnew for the old file. Reading must never
// complete that rename on its behalf.
fn source_path(fs: &dyn Files, path: &str) -> Res<String> {
    if path.starts_with("/Drawer/") && !exists(fs, path)? {
        for suffix in [".dsnew", ".dsold"] {
            let alt = format!("{path}{suffix}");
            match fs.size(&alt) {
                Ok(n) if n > 0 => return Ok(alt),
                Ok(_) | Err(Error::Missing) => {}
                Err(e) => return Err(e),
            }
        }
    }
    Ok(path.into())
}
pub(crate) fn ini(fs: &dyn Files, dir: &str) -> Res<String> {
    let path = source_path(fs, &format!("{dir}/month.ini"))?;
    match fs.read(&path, INI) {
        // A damaged letter costs a word about one page, not the month.
        Ok(v) => Ok(String::from_utf8(v).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into())),
        Err(Error::Missing | Error::TooBig) => Ok(String::new()),
        Err(e) => Err(e),
    }
}
// Rewrite complete lines into a small staging buffer. A long foreign line
// stops the save; the old index and every page are still in place.
pub(crate) fn edit(fs: &dyn Files, tx: &mut Tx, m: &str, drop: &[&str], add: Option<&Note>) -> Res<()> {
    edit_rows(fs, tx, m, drop, add.as_slice())
}
fn edit_rows(fs: &dyn Files, tx: &mut Tx, m: &str, drop: &[&str], add: &[&Note]) -> Res<()> {
    let path = format!("{m}/month.ini");
    let src = match fs.open(&format!("{ROOT}/{path}")) {
        Ok(f) if f.len() <= INI as u64 => Some(f),
        Ok(_) => return Err(Error::TooBig),
        Err(Error::Missing) => None,
        Err(e) => return Err(e),
    };
    tx.write(&path, |s| {
        let mut total = 0;
        if let Some(mut f) = src {
            let mut buf = array(8192, 0)?;
            let mut at = 0;
            let mut carry = 0;
            let mut skip = false;
            while at < f.len() {
                let n = (f.len() - at).min((buf.len() - carry) as u64) as usize;
                if n == 0 {
                    return Err(Error::TooBig);
                }
                f.read_full(at, &mut buf[carry..carry + n])?;
                at += n as u64;
                let used = carry + n;
                let end = if at == f.len() {
                    used
                } else {
                    buf[..used].iter().rposition(|&v| v == b'\n').map_or(0, |j| j + 1)
                };
                let (mut pos, mut kept) = (0, 0);
                while pos < end {
                    let next = buf[pos..end].iter().position(|&v| v == b'\n').map_or(end, |j| pos + j + 1);
                    if let Some(h) = core::str::from_utf8(&buf[pos..next]).ok().and_then(header) {
                        skip = drop.iter().any(|n| h.eq_ignore_ascii_case(ft_base::files::name(n)));
                    }
                    if !skip {
                        buf.copy_within(pos..next, kept);
                        kept += next - pos
                    }
                    pos = next
                }
                s.put(&buf[..kept])?;
                total += kept;
                buf.copy_within(end..used, 0);
                carry = used - end;
            }
        }
        let mut tail = String::from("\n");
        for n in add {
            let section = n.section()?;
            if total + tail.len() + section.len() > INI {
                return Err(Error::TooBig);
            }
            tail.try_reserve(section.len()).map_err(|_| Error::NoMemory)?;
            tail.push_str(&section);
        }
        s.put(tail.as_bytes())
    })
}
/// Finish an interrupted batch before listing the drawer over the PC link, and before a page looks at it beside the music.
pub fn settle(fs: &dyn Files) -> Res<()> {
    recover(fs)
}
/// Can there be an interrupted batch? Asks nobody.
pub fn may_be_torn() -> bool {
    transaction::may_be_torn()
}
/// This is another card, or the same one that was away.
pub fn doubt() {
    transaction::doubt()
}
/// Is there one?
pub fn is_torn(fs: &dyn Files) -> Res<bool> {
    transaction::is_torn(fs)
}
/// Index one month of pages already received, in a single transaction.
pub fn index_batch(fs: &dyn Files, notes: &[Note]) -> Res<()> {
    let Some(first) = notes.first() else { return Err(BAD) };
    let (m, _) = split(&first.file)?;
    let mut tx = Tx::begin(fs)?;
    let mut drop = Vec::new();
    for n in notes {
        if n.place != Place::Ctr
            || n.trash()
            || split(&n.file)?.0 != m
            || drop.iter().any(|s: &&str| s.eq_ignore_ascii_case(&n.file))
        {
            return Err(BAD);
        }
        fs.size(&n.path())?;
        drop.push(n.file.as_str());
    }
    edit_rows(fs, &mut tx, m, &drop, &notes.iter().collect::<Vec<_>>())?;
    tx.commit()
}

pub fn months(fs: &dyn Files) -> Res<Vec<String>> {
    recover(fs)?;
    let mut out = Vec::new();
    out.try_reserve(2402).map_err(|_| Error::NoMemory)?;
    for root in [DSI, ROOT] {
        let r = fs.list(root, &mut |e| {
            if e.dir && month(e.name) && !out.iter().any(|n| n == e.name) {
                out.push(e.name.to_string())
            }
            out.len() <= 2402
        });
        if out.len() > 2402 {
            return Err(Error::TooBig);
        }
        if r != Err(Error::Missing) {
            r?
        }
    }
    out.sort_unstable_by_key(|s| {
        core::cmp::Reverse(match s.as_str() {
            TRASH => 0,
            "undated" => 1,
            _ => {
                s.get(..4).and_then(|y| y.parse::<usize>().ok()).unwrap_or(0) * 12
                    + s[5..].parse::<usize>().unwrap_or(0)
                    + 2
            }
        })
    });
    Ok(out)
}
pub(crate) fn scan(fs: &dyn Files, p: Place, m: &str, out: &mut Vec<Note>) -> Res<()> {
    let dir = format!("{}/{m}", p.root());
    let start = out.len();
    let mut names = alloc::collections::BTreeMap::new();
    let mut too_many = false;
    let r = fs.list(&dir, &mut |e| {
        if e.dir || e.name.len() >= 86 {
            return true;
        }
        let (base, suffix) = match ext(e.name).as_str() {
            "dsnew" if p == Place::Dsi && e.size > 0 => (stem(e.name), ".dsnew"),
            "dsold" if p == Place::Dsi && e.size > 0 => (stem(e.name), ".dsold"),
            _ => (e.name, ""),
        };
        if !visible(base) || base.len() + m.len() + 1 >= 80 {
            return true;
        }
        let entry = names.entry(base.to_ascii_lowercase()).or_insert_with(|| (base.to_string(), suffix));
        if suffix < entry.1 {
            *entry = (base.to_string(), suffix)
        }
        too_many = names.len() > 4000;
        !too_many
    });
    if too_many {
        return Err(Error::TooBig);
    }
    if r == Err(Error::Missing) {
        return Ok(());
    }
    r?;
    out.try_reserve(names.len()).map_err(|_| Error::NoMemory)?;
    for (_, (base, suffix)) in names {
        let mut n = Note::new(p, &format!("{m}/{base}"))?;
        n.suffix = suffix;
        out.push(n);
    }
    let mut rows = alloc::collections::BTreeMap::new();
    for (i, n) in out.iter().enumerate().skip(start) {
        rows.insert(n.file.to_ascii_lowercase(), i);
    }
    let mut cur = None;
    for l in ini(fs, &dir)?.lines() {
        if let Some(h) = header(l) {
            cur = if h.len() < 80 { rows.get(&format!("{m}/{h}").to_ascii_lowercase()).copied() } else { None }
        } else if let (Some(i), Some((k, v))) = (cur, l.split_once('=')) {
            out[i].field(k.trim(), v.trim());
        }
    }
    let mut hide = array(out.len() - start, false)?;
    for n in &out[start..] {
        if let Some(i) = n.second().and_then(|s| rows.get(&s.to_ascii_lowercase())) {
            hide[*i - start] = true;
        }
    }
    let mut i = 0;
    out.retain(|_| {
        i += 1;
        i <= start || !hide[i - start - 1]
    });
    Ok(())
}
pub fn list(fs: &dyn Files, m: &str) -> Res<Vec<Note>> {
    if !month(m) {
        return Err(BAD);
    }
    recover(fs)?;
    let mut v = Vec::new();
    for p in [Place::Ctr, Place::Dsi] {
        scan(fs, p, m, &mut v)?
    }
    sort(&mut v);
    Ok(v)
}
pub fn sort(v: &mut [Note]) {
    v.sort_unstable_by(|a, b| {
        let key = |n: &Note| {
            (n.trash(), core::cmp::Reverse(if n.trash() { n.deleted } else { n.date }), n.place == Place::Dsi)
        };
        key(a).cmp(&key(b)).then_with(|| b.file.cmp(&a.file))
    })
}

fn free(fs: &dyn Files, m: &str, name: &str) -> Res<String> {
    if !month(m) || !visible(name) || name.len() > 79 {
        return Err(BAD);
    }
    let base = stem(name);
    for i in 1..=9999 {
        let mut s = if i == 1 { format!("{m}/{base}") } else { format!("{m}/{base}-{i}") };
        let mut used = false;
        for suffix in [".txt", ".md", ".png", ".gif", ".wav", ".jpg", "-p.jpg", &name[base.len()..]] {
            if exists(fs, &format!("{ROOT}/{s}{suffix}"))? {
                used = true;
                break;
            }
        }
        if !used {
            s.push_str(&name[base.len()..]);
            split(&s)?;
            return Ok(s);
        }
    }
    Err(Error::Full)
}
pub fn create(fs: &dyn Files, d: Date, ext: &str) -> Res<Note> {
    recover(fs)?;
    if ext.len() > 8 || ext.is_empty() || !ext.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(BAD);
    }
    let (m, n) = if valid_date(d) {
        (format!("{:04}-{:02}", d.year, d.month), format!("{:02}{:02}-{:02}{:02}.{ext}", d.month, d.day, d.hour, d.min))
    } else {
        ("undated".into(), format!("0001.{ext}"))
    };
    Note::new(Place::Ctr, &free(fs, &m, &n)?)
}
/// Update a streamed recording's entry without copying its audio through the transaction.
pub fn index_voice(fs: &dyn Files, n: &Note) -> Res<()> {
    let (m, name) = split(&n.file)?;
    if n.place != Place::Ctr || n.trash() || n.kind != Kind::Voice || ext(name) != "wav" {
        return Err(BAD);
    }
    let mut tx = Tx::begin(fs)?;
    fs.size(&n.path())?;
    edit(fs, &mut tx, m, &[&n.file], Some(n))?;
    tx.commit()
}
/// None preserves an existing attachment, including on a copy from the DSi drawer.
/// An empty one takes it away. A displaced memo photo becomes a loose photo.
pub fn save(fs: &dyn Files, n: &Note, attachment: Option<&[u8]>, emit: impl FnOnce(&mut Sink) -> Res<()>) -> Res<Note> {
    keep(fs, n, attachment, |tx, file| tx.write(file, emit))
}
/// The same with a file that lies on the card already, as `making` names them: it only gets its place.
pub fn save_made(fs: &dyn Files, n: &Note, attachment: Option<&[u8]>, made: &str) -> Res<Note> {
    keep(fs, n, attachment, |tx, file| tx.take(file, made))
}
/// Where somebody makes a file that takes a while, before it becomes one of the drawer
pub fn making(i: usize) -> String {
    format!("{ROOT}/.ft-made-{i}")
}
/// The first piece of such a file
pub fn begin(fs: &dyn Files, making: &str, piece: &[u8]) -> Res<()> {
    folder(fs)?;
    fs.write(making, piece)
}
fn keep(fs: &dyn Files, n: &Note, attachment: Option<&[u8]>, fill: impl FnOnce(&mut Tx, &str) -> Res<()>) -> Res<Note> {
    let (m, name) = split(&n.file)?;
    if n.trash() {
        return Err(BAD);
    }
    let mut tx = Tx::begin(fs)?;
    let mut dest = n.clone();
    if n.place == Place::Dsi {
        dest.file = free(fs, m, name)?;
        dest.place = Place::Ctr;
        dest.suffix = "";
    }
    let mut photo = None;
    if let Some(b) = attachment {
        // Detaching and attaching again can coalesce into one save. Stage the old
        // picture in the same plan as the note, unless this is the same picture.
        if n.kind == Kind::Memo {
            let src = source_path(fs, &format!("{}/{}", n.place.root(), n.second().ok_or(BAD)?))?;
            if exists(fs, &src)? && !same_photo(fs, &src, b)? {
                let base = if stem(name).to_ascii_lowercase().starts_with("photo") { "loose.jpg" } else { "photo.jpg" };
                let mut loose = Note::new(Place::Ctr, &free(fs, m, base)?)?;
                loose.date = n.date;
                tx.copy(&loose.file, &src)?;
                photo = Some(loose);
            }
        }
        let path = dest.second().ok_or(BAD)?;
        if path.eq_ignore_ascii_case(&dest.file) {
            return Err(BAD);
        }
        if b.is_empty() {
            tx.delete(&path)?;
        } else {
            tx.write(&path, |s| s.put(b))?;
        }
    } else if n.place == Place::Dsi {
        copy_second(fs, &mut tx, n, &dest, false)?
    }
    fill(&mut tx, &dest.file)?;
    if let Some(p) = photo {
        edit_rows(fs, &mut tx, m, &[&dest.file, &p.file], &[&dest, &p])?;
    } else {
        edit(fs, &mut tx, m, &[&dest.file], Some(&dest))?;
    }
    tx.commit()?;
    drawn(&dest);
    Ok(dest)
}
fn same_photo(fs: &dyn Files, path: &str, bytes: &[u8]) -> Res<bool> {
    let mut file = fs.open(path)?;
    if bytes.is_empty() || file.len() != bytes.len() as u64 {
        return Ok(false);
    }
    let mut buf = array(8192, 0)?;
    for (i, chunk) in bytes.chunks(8192).enumerate() {
        file.read_full((i * 8192) as u64, &mut buf[..chunk.len()])?;
        if &buf[..chunk.len()] != chunk {
            return Ok(false);
        }
    }
    Ok(true)
}
fn copy_second(fs: &dyn Files, tx: &mut Tx, old: &Note, new: &Note, remove: bool) -> Res<()> {
    if let (Some(a), Some(b)) = (old.second(), new.second()) {
        let src = source_path(fs, &format!("{}/{a}", old.place.root()))?;
        if exists(fs, &src)? {
            tx.copy(&b, &src)?;
            if remove {
                tx.delete(&a)?
            }
        }
    }
    Ok(())
}
fn discard(tx: &mut Tx, n: &Note) -> Res<()> {
    tx.delete(&n.file)?;
    if let Some(s) = n.second() {
        tx.delete(&s)?
    }
    Ok(())
}
pub fn erase(fs: &dyn Files, n: &Note) -> Res<()> {
    split(&n.file)?;
    if n.place != Place::Ctr || !n.trash() {
        return Err(BAD);
    }
    let mut tx = Tx::begin(fs)?;
    edit(fs, &mut tx, TRASH, &[&n.file], None)?;
    discard(&mut tx, n)?;
    tx.commit()
}
fn relocate(fs: &dyn Files, n: &Note, date: Option<Date>) -> Res<Note> {
    let (old, name) = split(&n.file)?;
    if n.trash() == date.is_some() || (date.is_some() && n.place == Place::Dsi) {
        return Err(BAD);
    }
    if date.is_none() && n.outside() {
        return tin::restore(fs, n);
    }
    let mut tx = Tx::begin(fs)?;
    let mut dest = n.clone();
    let mut trash = Vec::new();
    // a tape goes back to the tapes, a sticker to the stickers and a tune to the tunes, which have no list of the month
    let from = if date.is_none() { n.from.as_str() } else { "" };
    let home = match (tape::file(from), stamps::file(from), tunes::file(from)) {
        (Some(name), ..) => Some(tape::free(fs, name)?),
        (_, Some(name), _) => Some(stamps::free(fs, name)?),
        (.., Some(name)) => Some(tunes::free(fs, name)?),
        _ => None,
    };
    if let Some(home) = home {
        dest.file = home;
        (dest.place, dest.suffix, dest.deleted) = (Place::Ctr, "", Date::default());
        dest.from.clear();
        tx.copy(&dest.file, &n.path())?;
        edit(fs, &mut tx, old, &[&n.file], None)?;
        tx.delete(&n.file)?;
        tx.commit()?;
        return Ok(dest);
    }
    let (m, target) = if let Some(d) = date {
        scan(fs, Place::Ctr, TRASH, &mut trash)?;
        trash.retain(|n| !n.outside());
        sort(&mut trash);
        dest.deleted = d;
        dest.from = n.file.clone();
        // A vertical bar cannot occur in a filename. Retain the handwritten label
        // separately from the original path for the trip through the bin.
        if n.kind == Kind::Voice && n.from.starts_with("voice:") && n.from.len() <= 900 {
            dest.from.push('|');
            dest.from.push_str(&n.from);
        }
        (TRASH, name)
    } else {
        dest.deleted = Date::default();
        dest.from.clear();
        let from = match n.from.split_once('|') {
            Some((file, label)) if n.kind == Kind::Voice && label.starts_with("voice:") => {
                dest.from = label.into();
                file
            }
            _ => &n.from,
        };
        split(from).ok().filter(|(m, _)| *m != TRASH).unwrap_or(("undated", name))
    };
    dest.place = Place::Ctr;
    dest.suffix = "";
    dest.file = free(fs, m, target)?;
    let moving = n.place == Place::Ctr;
    let voice = moving && n.kind == Kind::Voice && ext(name) == "wav" && ext(&dest.file) == "wav";
    if voice {
        tx.move_voice(&n.file, &dest.file)?;
    } else {
        tx.copy(&dest.file, &n.path())?;
    }
    copy_second(fs, &mut tx, n, &dest, moving)?;
    let mut drop = alloc::vec![dest.file.as_str()];
    if trash.len() >= TIN {
        let expired = trash.last().ok_or(BAD)?;
        discard(&mut tx, expired)?;
        drop.push(&expired.file);
    }
    edit(fs, &mut tx, m, &drop, Some(&dest))?;
    if moving {
        edit(fs, &mut tx, old, &[&n.file], None)?;
        if !voice {
            tx.delete(&n.file)?;
        }
    }
    tx.commit()?;
    drawn(&dest);
    Ok(dest)
}
pub fn trash(fs: &dyn Files, n: &Note, now: Date) -> Res<Note> {
    relocate(fs, n, Some(now))
}
/// A mixtape goes into the tin. `restore` brings it back to the tapes.
pub fn trash_tape(fs: &dyn Files, name: &str, title: &str, now: Date) -> Res<Note> {
    trash_from(fs, tape::DIR, name, ("tape", Kind::File, title), now)
}
/// The same for a sticker of one's own
pub fn trash_sticker(fs: &dyn Files, name: &str, now: Date) -> Res<Note> {
    trash_from(fs, stamps::DIR, name, ("sticker", Kind::Paint, ""), now)
}
/// And for a tune of the music box, one of our own
pub fn trash_tune(fs: &dyn Files, name: &str, title: &str, now: Date) -> Res<Note> {
    trash_from(fs, tunes::DIR, name, ("tune", Kind::File, title), now)
}
/// So many things can still be thrown away before the oldest one leaves the tin for good.
pub fn room(fs: &dyn Files) -> Res<usize> {
    let mut old = Vec::new();
    scan(fs, Place::Ctr, TRASH, &mut old)?;
    Ok(TIN.saturating_sub(old.iter().filter(|n| !n.outside()).count()))
}
fn trash_from(
    fs: &dyn Files,
    dir: &str,
    name: &str,
    (called, kind, title): (&str, Kind, &str),
    now: Date,
) -> Res<Note> {
    let mut tx = Tx::begin(fs)?;
    let from = format!("{dir}/{name}");
    let ending = ext(name);
    let mut n = Note::new(Place::Ctr, &free(fs, TRASH, &format!("{called}.{ending}"))?)?;
    (n.kind, n.deleted, n.date) = (kind, now, now);
    n.song.title = title.into();
    n.from = from.clone();
    let mut old = Vec::new();
    scan(fs, Place::Ctr, TRASH, &mut old)?;
    old.retain(|n| !n.outside());
    sort(&mut old);
    tx.copy(&n.file, &format!("{ROOT}/{from}"))?;
    let mut drop = alloc::vec![n.file.as_str()];
    if old.len() >= TIN {
        let expired = old.last().ok_or(BAD)?;
        discard(&mut tx, expired)?;
        drop.push(&expired.file);
    }
    edit(fs, &mut tx, TRASH, &drop, Some(&n))?;
    tx.delete(&from)?;
    tx.commit()?;
    Ok(n)
}
pub fn restore(fs: &dyn Files, n: &Note) -> Res<Note> {
    relocate(fs, n, None)
}

#[cfg(test)]
mod pc_test {
    use super::*;
    use ft_base::{Mem, Mortal};
    #[test]
    fn one_index_for_a_batch() {
        let mut entries = ["one", "two"].map(|s| Note::new(Place::Ctr, &format!("2026-12/{s}.txt")).unwrap());
        for n in &mut entries {
            n.color = 3;
        }
        for cut in 0..200 {
            let card = Mem::new();
            card.put(&entries[0].path(), b"a".to_vec());
            assert!(index_batch(&card, &entries).is_err());
            card.put(&entries[1].path(), b"b".to_vec());
            let _ = index_batch(&Mortal::new(&card, cut), &entries);
            settle(&card).unwrap();
            let got = list(&card, "2026-12").unwrap();
            assert_eq!(got.len(), 2);
            assert!(got.iter().all(|n| n.color == 3) || got.iter().all(|n| n.color == 0));
        }
    }
}
