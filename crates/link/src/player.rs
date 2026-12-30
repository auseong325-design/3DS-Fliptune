// SPDX-License-Identifier: MIT
use super::{path, word, Reply, Status};
use core::str::from_utf8;

#[derive(Default)]
pub struct Now<'a> {
    pub state: u8,
    pub repeat: u8,
    pub shuffle: bool,
    pub db: i8,
    pub ms: u32,
    pub length_ms: u32,
    /// Path relative to the link root. Empty if there is no track.
    pub path: &'a str,
    pub title: &'a str,
    pub artist: &'a str,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Toggle,
    Previous,
    Next,
    Back10,
    Ahead10,
    Quieter,
    Louder,
    Mute,
    Repeat,
    Shuffle,
    Seek(u32),
    Volume(i8),
}
#[derive(Default)]
pub struct CardInfo {
    pub counts: bool,
    pub id: u32,
    pub minutes: u32,
}
#[derive(Debug, Default)]
pub struct Resume<'a> {
    pub when: u32,
    pub at: u32,
    pub seconds: u32,
    pub done: bool,
    pub song: &'a str,
    pub title: &'a str,
    pub artist: &'a str,
}
#[derive(Clone, Copy)]
pub struct Note<'a> {
    pub kind: u8,
    pub pin: u8,
    pub color: u8,
    pub weather: u8,
    pub date: u32,
    pub at: u32,
    pub seconds: u32,
    pub file: &'a str,
    pub song: &'a str,
    pub title: &'a str,
    pub artist: &'a str,
}
pub enum Record<'a> {
    Resume(Resume<'a>),
    /// One month, including the header. Merge by origin, never replace the month.
    Heard(&'a str),
    /// Atomic batch. Check that the referenced pages exist before committing.
    Notes(Notes<'a>),
    Owners(&'a str),
    /// Move the page, its companion and its list entry together.
    TrashPage(&'a str),
    RecoverDrawer(&'a str),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Receipt {
    Saved,
    Shown,
    Refused,
}
pub enum Pc<'a> {
    Hello {
        name: &'a str,
        counts: bool,
    },
    State {
        state: u8,
        controls: u8,
        /// 0: legacy, 1..101: volume + 1, bit 7: muted, 127: no player mixer.
        output: u8,
        serial: u8,
        ms: u32,
        length_ms: u32,
        local_seconds: u32,
    },
    Song {
        serial: u8,
        title: &'a str,
        artist: &'a str,
        album: &'a str,
        player: &'a str,
    },
    /// Empty clears it. Otherwise 96 x 96 little-endian BGR555.
    Cover(&'a [u8]),
    Lyrics(Lines<'a>),
    Note {
        color: u8,
        text: &'a str,
    },
    Bye,
}
#[derive(Clone, Copy)]
pub struct Lines<'a>(pub(super) &'a [u8]);
impl<'a> Iterator for Lines<'a> {
    type Item = (u32, &'a str);
    fn next(&mut self) -> Option<Self::Item> {
        let n = *self.0.get(4)? as usize;
        let line = (word(self.0), from_utf8(self.0.get(5..5 + n)?).ok()?);
        self.0 = &self.0[5 + n..];
        Some(line)
    }
}
pub enum Key {
    Seek(u32),
    Pause,
    Play,
    Next,
    Previous,
    Volume(i8),
    Mute,
    WantSong,
    WantCover,
    WantLyrics,
}

/// Callbacks run on the link worker. Use snapshots and queues, never wait for the UI.
/// Record callbacks may return Busy before making changes and will be polled again.
pub trait Player {
    /// Take a fresh snapshot before answering this request.
    fn refresh(&mut self) {}
    fn now(&self) -> Now<'_>;
    fn control(&mut self, c: Control) -> Reply<()>;
    fn track(&mut self, path: &str, play: bool) -> Reply<()>;
    fn theme(&mut self, set: Option<&str>) -> Reply<&str>;
    fn info(&self) -> CardInfo;
    /// The model from the app's startup snapshot. No service call on this thread.
    fn is_new(&self) -> bool {
        false
    }
    fn record(&mut self, r: Record<'_>) -> Reply<()>;
    fn owners(&self) -> &str;
    /// Only the receipt for a note is used.
    fn pc(&mut self, msg: Pc<'_>) -> Receipt;
    fn keeps_notes(&self) -> bool;
    fn key(&mut self) -> Option<Key>;
    /// The app may also stop playback for transfers.
    fn safe_to_write(&self) -> bool;
    /// Cached local seconds since 1970, or zero if unavailable. No I/O.
    fn modified(&self, _path: &str) -> u32 {
        0
    }
    fn changed(&mut self, _path: &str) {}
}

fn text(p: &[u8]) -> Reply<&str> {
    from_utf8(p).ok().filter(|s| !s.contains('\0')).ok_or(Status::Rejected)
}
fn clean(s: &str) -> bool {
    !s.chars().any(char::is_control)
}
fn theme(s: &str) -> bool {
    s.len() <= 31
        && s.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}
fn leave(p: &[u8]) -> Reply<Resume<'_>> {
    if p.len() > 640 {
        return Err(Status::Rejected);
    }
    let mut r = Resume::default();
    let mut version = false;
    for line in text(p)?.lines() {
        if !clean(line) {
            return Err(Status::Rejected);
        }
        let Some((key, val)) = line.split_once('=') else { continue };
        let number = || val.parse::<u32>().map_err(|_| Status::Rejected);
        match key {
            "resume" => version = number()? == 1,
            "when" => r.when = number()?,
            "len" => r.seconds = number()?,
            "at" => r.at = number()?,
            "done" => r.done = number()? != 0,
            "song" => r.song = val,
            "title" => r.title = val,
            "artist" => r.artist = val,
            _ => {}
        }
    }
    if !version
        || r.song.len() >= 256
        || r.title.len() >= 96
        || r.artist.len() >= 64
        || (!r.song.is_empty() && !r.song.split('/').all(path::name))
        || (r.song.is_empty() && r.title.is_empty())
    {
        return Err(Status::Rejected);
    }
    Ok(r)
}
fn heard(p: &[u8]) -> Reply<&str> {
    let s = text(p)?;
    let mut lines = s.lines();
    let ym = lines.next().and_then(|v| v.strip_prefix("#heard 1 ")).ok_or(Status::Rejected)?;
    if !path::month(ym) || !ym.starts_with("20") || !("01"..="12").contains(&&ym[5..]) {
        return Err(Status::Rejected);
    }
    for line in lines {
        let mut fields = line.split('\t');
        let id = fields.next().unwrap_or("");
        let val = fields.next().ok_or(Status::Rejected)?;
        let hex = |v: &str| u32::from_str_radix(v, 16).ok().is_some_and(|n| n != 0);
        if id == "gone" && hex(val) && fields.next().is_none() {
            continue;
        }
        if !hex(id)
            || !matches!(val.parse::<u16>(), Ok(1..))
            || u32::from_str_radix(fields.next().unwrap_or(""), 16).is_err()
            || (0..3).any(|_| fields.next().unwrap_or("").parse::<u32>().is_err())
        {
            return Err(Status::Rejected);
        }
        for limit in [256, 96, 64] {
            if !fields.next().is_some_and(|v| v.len() < limit && clean(v)) {
                return Err(Status::Rejected);
            }
        }
        if fields.next().is_some() {
            return Err(Status::Rejected);
        }
    }
    Ok(s)
}
fn owners(p: &[u8]) -> Reply<&str> {
    let s = text(p)?;
    let rest = s.strip_prefix("#sync 1\n").ok_or(Status::Rejected)?;
    for line in rest.lines() {
        let (id, name) = line.split_once('\t').ok_or(Status::Rejected)?;
        if !matches!(u32::from_str_radix(id, 16), Ok(1..)) || !path::name(name) {
            return Err(Status::Rejected);
        }
    }
    Ok(s)
}
#[derive(Clone, Copy)]
pub struct Notes<'a>(&'a [u8]);
impl<'a> Iterator for Notes<'a> {
    type Item = Note<'a>;
    fn next(&mut self) -> Option<Self::Item> {
        let p = self.0.get(..16)?;
        let mut left = &self.0[16..];
        let mut take = |cap| {
            let n = left.iter().position(|&b| b == 0)?;
            let s = from_utf8(&left[..n]).ok()?;
            left = &left[n + 1..];
            (n < cap && clean(s)).then_some(s)
        };
        let note = Note {
            kind: p[0],
            pin: p[1],
            color: p[2],
            weather: p[3],
            date: word(&p[4..]),
            at: word(&p[8..]),
            seconds: word(&p[12..]),
            file: take(80)?,
            song: take(256)?,
            title: take(96)?,
            artist: take(64)?,
        };
        self.0 = left;
        Some(note)
    }
}
fn notes(p: &[u8]) -> Reply<Notes<'_>> {
    let mut it = Notes(p);
    let mut first = None;
    while !it.0.is_empty() {
        let n = it.next().ok_or(Status::Rejected)?;
        let (month, file) = n.file.split_once('/').ok_or(Status::Rejected)?;
        if n.kind >= 8
            || n.pin >= 7
            || (!path::month(month) && month != "undated")
            || !path::name(file)
            || file.eq_ignore_ascii_case("month.ini")
            || file
                .rsplit_once('.')
                .is_some_and(|(_, e)| e.eq_ignore_ascii_case("dsnew") || e.eq_ignore_ascii_case("dsold"))
            || *first.get_or_insert(month) != month
        {
            return Err(Status::Rejected);
        }
    }
    Ok(Notes(p))
}

fn control(p: &[u8]) -> Reply<Control> {
    use Control::*;
    match p {
        [n @ 1..=10] => {
            Ok([Toggle, Previous, Next, Back10, Ahead10, Quieter, Louder, Mute, Repeat, Shuffle][*n as usize - 1])
        }
        [11, rest @ ..] if rest.len() == 4 && word(rest) <= 86400000 => Ok(Seek(word(rest))),
        [12, rest @ ..] if rest.len() == 4 && (-41..=0).contains(&(word(rest) as i32)) => Ok(Volume(word(rest) as i8)),
        _ => Err(Status::Invalid),
    }
}
fn info(now: Now<'_>, resume: bool, out: &mut [u8]) -> Reply<usize> {
    let mut i = if resume {
        if now.path.is_empty() || now.path.len() > 511 {
            return Err(Status::Empty);
        }
        out[..4].copy_from_slice(&now.ms.to_le_bytes());
        out[4..8].copy_from_slice(&(now.length_ms / 1000).to_le_bytes());
        8
    } else {
        out[..4].copy_from_slice(&[now.state, now.repeat, now.shuffle as u8, now.db as u8]);
        out[4..8].copy_from_slice(&now.ms.to_le_bytes());
        out[8..12].copy_from_slice(&now.length_ms.to_le_bytes());
        12
    };
    for s in [now.path, now.title, now.artist].iter().skip(usize::from(!resume)) {
        if i + s.len() >= out.len() || s.contains('\0') {
            return Err(Status::Rejected);
        }
        out[i..i + s.len()].copy_from_slice(s.as_bytes());
        i += s.len();
        out[i] = 0;
        i += 1
    }
    Ok(i - 1)
}
pub(super) fn message(player: &mut dyn Player, op: u8, p: &[u8], out: &mut [u8]) -> Reply<usize> {
    match op {
        1 if p.is_empty() => return info(player.now(), false, out),
        4 => player.control(control(p)?)?,
        14 => {
            let s = text(p)?;
            if !s.is_empty() && !theme(s) {
                return Err(Status::Rejected);
            }
            let actual = player.theme((!s.is_empty()).then_some(s))?;
            if !theme(actual) || (!s.is_empty() && s != actual) {
                return Err(Status::Rejected);
            }
            out[..actual.len()].copy_from_slice(actual.as_bytes());
            return Ok(actual.len());
        }
        20 if p.is_empty() => return info(player.now(), true, out),
        20 => player.record(Record::Resume(leave(p)?))?,
        21 if !p.is_empty() => player.record(Record::Heard(heard(p)?))?,
        22 if !p.is_empty() => player.record(Record::Notes(notes(p)?))?,
        24 if p.is_empty() => {
            let s = player.owners();
            if s.len() > out.len() {
                return Err(Status::Disk);
            }
            if !s.is_empty() {
                owners(s.as_bytes())?;
            }
            out[..s.len()].copy_from_slice(s.as_bytes());
            return Ok(s.len());
        }
        24 => player.record(Record::Owners(owners(p)?))?,
        _ => return Err(Status::Invalid),
    }
    Ok(0)
}
