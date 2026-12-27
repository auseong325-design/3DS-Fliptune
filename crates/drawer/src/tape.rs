// SPDX-License-Identifier: MIT
//! M3U8. Keep per-track directives (including cues) with the path on reorder.
use super::*;
use store::Place;
use transaction::{leaf, recover, Tx};
const MAX: usize = 1 << 20;
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    #[default]
    C60,
    C90,
    Cd80,
}
impl Kind {
    pub fn seconds(self) -> u32 {
        match self {
            Self::C60 => 1800,
            Self::C90 => 2700,
            Self::Cd80 => 4800,
        }
    }
}
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Track {
    pub path: String,
    pub title: String,
    pub seconds: Option<u32>,
    pub directives: Vec<String>,
    pub attributes: String,
}
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Tape {
    pub kind: Kind,
    pub side_b: bool,
    pub color: u8,
    pub title: String,
    pub date: String,
    pub extra: Vec<String>,
    pub split: Option<usize>,
    pub tracks: Vec<Track>,
    pub tail: Vec<String>,
    pub bom: bool,
    pub crlf: bool,
}
pub fn list(fs: &dyn Files, p: Place) -> Res<Vec<String>> {
    super::names(fs, p, "Mixtapes", "m3u8", 159, 2048)
}
/// The folder of the tapes in the drawer
pub const DIR: &str = "Mixtapes";
/// The name of the tape that this file of the drawer is
pub(crate) fn file(path: &str) -> Option<&str> {
    path.strip_prefix(DIR)?.strip_prefix('/').filter(|n| self::path(n).is_ok())
}
/// A file for a tape with this name that is not taken yet
pub(crate) fn free(fs: &dyn Files, name: &str) -> Res<String> {
    let base = ft_base::files::stem(name);
    for i in 1..1000 {
        let s = if i == 1 { format!("{DIR}/{base}.m3u8") } else { format!("{DIR}/{base} {i}.m3u8") };
        match fs.size(&format!("{}/{s}", store::ROOT)) {
            Err(Error::Missing) => return Ok(s),
            Err(e) => return Err(e),
            Ok(_) => {}
        }
    }
    Err(Error::Full)
}
/// What a tape with this title is called on the card. An empty title: the day
fn called(title: &str, day: Date) -> String {
    let mut s = String::new();
    for c in title.chars() {
        // nobody can type these into a name, neither here nor on a PC
        let c = if c.is_control() || "\\/:*?\"<>|".contains(c) { ' ' } else { c };
        if s.len() + c.len_utf8() > 120 {
            break;
        }
        if !(c == ' ' && s.ends_with(' ')) {
            s.push(c)
        }
    }
    let s = s.trim_matches([' ', '.']);
    if s.is_empty() || !leaf(s) {
        format!("{:04}-{:02}-{:02}.m3u8", day.year, day.month, day.day)
    } else {
        format!("{s}.m3u8")
    }
}
fn path(name: &str) -> Res<String> {
    if !leaf(name) || name.len() >= 160 || ft_base::files::ext(name) != "m3u8" {
        return Err(BAD);
    }
    Ok(format!("Mixtapes/{name}"))
}
fn line(s: &str) -> Res<&str> {
    if s.contains(['\n', '\r', '\0']) {
        Err(BAD)
    } else {
        Ok(s)
    }
}
impl Tape {
    pub fn open(fs: &dyn Files, p: Place, name: &str) -> Res<Self> {
        recover(fs)?;
        Self::read(&fs.read(&format!("{}/{}", p.root(), path(name)?), MAX)?)
    }
    pub fn read(b: &[u8]) -> Res<Self> {
        if b.len() > MAX {
            return Err(Error::TooBig);
        }
        let s = core::str::from_utf8(b).map_err(|_| BAD)?;
        if s.contains('\0') {
            return Err(BAD);
        }
        let mut t = Self { bom: s.starts_with('\u{feff}'), crlf: s.contains("\r\n"), ..Self::default() };
        let mut song = Track::default();
        for raw in s.trim_start_matches('\u{feff}').lines() {
            let s = raw.trim();
            if s == "#EXTM3U" {
                continue;
            }
            if let Some(title) = s.strip_prefix("#PLAYLIST:") {
                t.title = title.into()
            } else if let Some(m) = s.strip_prefix("#DSI-TAPE:") {
                let (m, d) = m.split_once(",date=").unwrap_or((m, ""));
                t.date = d.into();
                for field in m.split(',') {
                    match field {
                        "kind=CD80" | "kind=CD" => t.kind = Kind::Cd80,
                        "kind=C90" => t.kind = Kind::C90,
                        "kind=C60" => t.kind = Kind::C60,
                        "side=B" | "side=b" => t.side_b = true,
                        "side=A" => t.side_b = false,
                        _ if field.starts_with("color=") => t.color = field[6..].parse::<u8>().unwrap_or(0) % 4,
                        _ => {
                            if t.extra.len() >= 100 {
                                return Err(Error::TooBig);
                            }
                            t.extra.push(field.into())
                        }
                    }
                }
            } else if s == "#DSI-SIDE:B" {
                t.split = Some(t.tracks.len())
            } else if let Some(info) = s.strip_prefix("#EXTINF:") {
                let (secs, title) = info.split_once(',').unwrap_or((info, ""));
                let at = secs.find(|c: char| !c.is_ascii_digit() && c != '.' && c != '-').unwrap_or(secs.len());
                let (number, rest) = secs.split_at(at);
                song.attributes = rest.into();
                let (whole, frac) = number.split_once('.').unwrap_or((number, ""));
                song.seconds = whole
                    .parse::<u32>()
                    .ok()
                    .map(|v| v.saturating_add(u32::from(frac.as_bytes().first().is_some_and(|&v| v >= b'5'))))
                    .filter(|&v| v > 0);
                song.title = title.into()
            } else if s.starts_with('#') || s.is_empty() {
                if song.directives.len() >= 4096 {
                    return Err(Error::TooBig);
                }
                song.directives.try_reserve(1).map_err(|_| Error::NoMemory)?;
                song.directives.push(raw.into())
            } else {
                if t.tracks.len() >= 65535 {
                    return Err(Error::TooBig);
                }
                t.tracks.try_reserve(1).map_err(|_| Error::NoMemory)?;
                song.path = s.into();
                t.tracks.push(core::mem::take(&mut song))
            }
        }
        t.tail = song.directives;
        Ok(t)
    }
    pub fn time(&self, b: bool) -> (u32, usize) {
        let at = if self.kind == Kind::Cd80 {
            self.tracks.len()
        } else {
            self.split.unwrap_or(self.tracks.len()).min(self.tracks.len())
        };
        let tracks = if b { &self.tracks[at..] } else { &self.tracks[..at] };
        tracks.iter().fold((0u32, 0), |(s, u), t| {
            (s.saturating_add(t.seconds.unwrap_or(0)), u + usize::from(t.seconds.is_none()))
        })
    }
    pub fn encode(&self) -> Res<String> {
        if self.tracks.len() > 65535 || self.split.is_some_and(|x| x > self.tracks.len()) {
            return Err(BAD);
        }
        let mut out = String::new();
        let mut add = |s: &str| -> Res<()> {
            if s.len() > MAX || out.len() + s.len() + 2 > MAX {
                return Err(Error::TooBig);
            }
            out.try_reserve(s.len() + 2).map_err(|_| Error::NoMemory)?;
            out.push_str(line(s)?);
            out.push_str(if self.crlf { "\r\n" } else { "\n" });
            Ok(())
        };
        add(if self.bom { "\u{feff}#EXTM3U" } else { "#EXTM3U" })?;
        if !self.title.is_empty() {
            add(&format!("#PLAYLIST:{}", self.title))?
        }
        let mut mark = format!(
            "#DSI-TAPE:kind={},side={},color={}",
            match self.kind {
                Kind::C60 => "C60",
                Kind::C90 => "C90",
                Kind::Cd80 => "CD80",
            },
            if self.side_b { "B" } else { "A" },
            self.color % 4
        );
        for x in &self.extra {
            mark.push(',');
            mark.push_str(x)
        }
        if !self.date.is_empty() {
            mark.push_str(",date=");
            mark.push_str(&self.date)
        }
        add(&mark)?;
        for (i, t) in self.tracks.iter().enumerate() {
            if self.split == Some(i) {
                add("#DSI-SIDE:B")?
            }
            if t.seconds.is_some() || !t.title.is_empty() || !t.attributes.is_empty() {
                add(&format!("#EXTINF:{}{},{}", t.seconds.map(i64::from).unwrap_or(-1), t.attributes, t.title))?
            }
            for l in &t.directives {
                add(l)?
            }
            if t.path.trim().is_empty() || t.path.trim().starts_with('#') {
                return Err(BAD);
            }
            add(&t.path)?
        }
        for l in &self.tail {
            add(l)?
        }
        Ok(out)
    }
    /// Writes a tape of this drawer under the name of its title. `old`: what it was called until now, `None` for a new one. Gives
    /// its name.
    pub fn keep(&self, fs: &dyn Files, old: Option<&str>, day: Date) -> Res<String> {
        let mut tx = Tx::begin(fs)?;
        let want = called(&self.title, day);
        // `a 2.m3u8` is a tape called `a`, too
        let numbered = |old: &str| {
            let n = old.strip_suffix(".m3u8")?.strip_prefix(want.strip_suffix(".m3u8")?)?;
            (n.is_empty() || n.strip_prefix(' ')?.parse::<u16>().is_ok()).then_some(())
        };
        let to = match old {
            Some(old) if self.title.is_empty() || numbered(old).is_some() => path(old)?,
            _ => free(fs, &want)?,
        };
        let b = self.encode()?;
        tx.write(&to, |s| s.put(b.as_bytes()))?;
        if let Some(old) = old.map(path).transpose()?.filter(|o| *o != to) {
            tx.delete(&old)?
        }
        tx.commit()?;
        Ok(file(&to).ok_or(BAD)?.into())
    }
    pub fn save(&self, fs: &dyn Files, name: &str) -> Res<()> {
        let mut tx = Tx::begin(fs)?;
        let b = self.encode()?;
        tx.write(&path(name)?, |s| s.put(b.as_bytes()))?;
        tx.commit()
    }
}
