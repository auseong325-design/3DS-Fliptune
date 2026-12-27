// SPDX-License-Identifier: MIT
//! What says where the tracks lie: the sheets and tables of several programs. Each gives the tracks of the disc in order.
use super::*;
use crate::cue::parse;
use ft_text::charset;

fn u32be(b: &[u8], at: usize) -> Res<u32> {
    Rd { data: b, at: at.min(b.len()) }.u32be()
}
fn u32le(b: &[u8], at: usize) -> Res<u32> {
    Rd { data: b, at: at.min(b.len()) }.u32le()
}
/// A file called like this one, with another ending
fn sibling(name: &str, ext: &str) -> String {
    format!("{}.{ext}", files::stem(name))
}
fn letters(b: &[u8]) -> String {
    match core::str::from_utf8(b) {
        Ok(s) => s.trim_start_matches('\u{feff}').into(),
        Err(_) => charset::decode(b, charset::guess(b)),
    }
}

pub(super) fn cue(b: &[u8]) -> Res<Disc> {
    let sheet = parse(b)?;
    let mut d = Disc { files: sheet.files, ..Disc::default() };
    let cuts = sheet.cuts.iter().map(|c| Cut {
        file: c.file,
        number: c.number,
        audio: c.audio,
        stride: c.stride,
        gap: c.gap,
        start: c.start,
        end: None,
    });
    d.cuts(&cuts.collect::<Vec<_>>());
    d.names(text::Names {
        title: sheet.title,
        artist: sheet.performer,
        genre: sheet.genre,
        tracks: sheet.tracks.into_iter().map(|t| (t.number, t.title, t.performer)).collect(),
    });
    Ok(d)
}

/// CloneCD: a list of entries as they lie in the lead-in, numbers in sectors
pub(super) fn ccd(b: &[u8], name: &str) -> Res<Disc> {
    let all = letters(b);
    let (mut section, mut number) = (String::new(), 0);
    // the tracks as the last part of the file has them, and as the entries of the disc have them
    let (mut cuts, mut points): (Vec<Cut>, Vec<(u32, u32, i64)>) = Default::default();
    let mut packs = Vec::new();
    let cut = |number, audio, start: i64| Cut {
        file: 0,
        number,
        audio,
        stride: SECTOR as u16,
        gap: None,
        start: start.max(0) as u64 * SECTOR,
        end: None,
    };
    let value = |v: &str| -> i64 {
        let v = v.trim();
        v.strip_prefix("0x").map_or_else(|| v.parse().ok(), |h| i64::from_str_radix(h, 16).ok()).unwrap_or(0)
    };
    for line in all.lines().map(str::trim) {
        if let Some(s) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = s.to_ascii_lowercase();
            if let Some(n) = section.strip_prefix("track ") {
                number = n.trim().parse().unwrap_or(0);
                if cuts.len() < MOST {
                    cuts.push(cut(number, false, 0));
                }
            } else if section.starts_with("entry") && points.len() < MOST {
                points.push((0, 0, 0));
            }
            continue;
        }
        let Some((key, v)) = line.split_once('=') else { continue };
        let key = key.trim().to_ascii_lowercase();
        match (&section[..], cuts.last_mut(), points.last_mut()) {
            ("cdtext", ..) if key.starts_with("entry ") && packs.len() < 1 << 16 => {
                let mut pack = [0; 16];
                let bytes = v.split_ascii_whitespace().map(|h| u8::from_str_radix(h, 16).unwrap_or(0));
                pack.iter_mut().zip(bytes).for_each(|(p, b)| *p = b);
                packs.extend_from_slice(&pack);
            }
            (s, Some(c), _) if s.starts_with("track") && c.number == number => match &key[..] {
                "mode" => c.audio = value(v) == 0,
                "index 0" => c.gap = Some(value(v).max(0) as u64 * SECTOR),
                "index 1" => c.start = value(v).max(0) as u64 * SECTOR,
                _ => {}
            },
            (s, _, Some(p)) if s.starts_with("entry") => match &key[..] {
                "point" => p.0 = value(v) as u32,
                "control" => p.1 = value(v) as u32,
                "plba" => p.2 = value(v),
                _ => {}
            },
            _ => {}
        }
    }
    if cuts.is_empty() {
        let tracks = points.iter().filter(|p| (1..100).contains(&p.0));
        cuts = tracks.map(|&(n, control, lba)| cut(n as u16, control & 4 == 0, lba)).collect();
    }
    let mut d = Disc { files: alloc::vec![sibling(name, "img")], ..Disc::default() };
    d.cuts(&cuts);
    d.names(text::read(&packs, 16));
    Ok(d)
}

/// Dreamcast: number, first sector, kind, bytes of a sector, file, place in it
pub(super) fn gdi(b: &[u8]) -> Res<Disc> {
    let all = letters(b);
    let mut d = Disc::default();
    let mut cuts = Vec::new();
    for line in all.lines().skip(1).filter(|l| !l.trim().is_empty()).take(100) {
        let mut rest = line.trim();
        let mut field = || {
            let (a, b) = match rest.strip_prefix('"') {
                Some(q) => q.split_once('"').unwrap_or((q, "")),
                None => rest.split_once(char::is_whitespace).unwrap_or((rest, "")),
            };
            rest = b.trim_start();
            a
        };
        let number = field().parse().map_err(|_| Error::Bad("GDI"))?;
        let (_, kind, stride) = (field(), field(), field());
        let stride = stride.parse().ok().filter(|s| (2048..=2448).contains(s)).ok_or(Error::Bad("GDI"))?;
        let (name, at) = (field(), field().parse().unwrap_or(0));
        let file = d.files.len() as u16;
        d.files.push(name.into());
        cuts.push(Cut { file, number, audio: kind == "0", stride, gap: None, start: at, end: None });
    }
    d.cuts(&cuts);
    Ok(d)
}

/// cdrdao. Its files have the higher byte first, as `swapped` finds out.
pub(super) fn toc(b: &[u8]) -> Res<Disc> {
    let all = letters(b);
    let mut d = Disc::default();
    let mut names = text::Names::default();
    let mut words = Words(&all);
    let (mut number, mut stride) = (0u16, SECTOR as u16);
    // braces that are open, and languages that this track or disc has names in: the first one is taken
    let (mut depth, mut tongues) = (0, 0);
    let mut song: Option<Track> = None;
    let mut files: Vec<String> = Vec::new();
    let (mut title, mut artist) = (String::new(), String::new());
    while let Some(w) = words.next() {
        match w {
            "TRACK" => {
                d.tracks.extend(song.take().filter(|t| !t.runs.is_empty()));
                if number > 0 {
                    names.tracks.push((number, core::mem::take(&mut title), core::mem::take(&mut artist)));
                } else {
                    (names.title, names.artist) = (core::mem::take(&mut title), core::mem::take(&mut artist));
                }
                (number, tongues) = (number + 1, 0);
                stride = SECTOR as u16;
                song = (words.next() == Some("AUDIO")).then(|| Track { number, ..Track::default() });
                d.data |= song.is_none();
                if number > 200 {
                    return Err(Error::TooBig);
                }
            }
            "RW" | "RW_RAW" => stride = 2448,
            "{" => depth += 1,
            "}" => depth -= 1,
            "LANGUAGE" => tongues += 1,
            "TITLE" | "PERFORMER" if depth > 0 => {
                let v = words.next().unwrap_or("").trim_matches('"');
                if tongues < 2 {
                    *if w == "TITLE" { &mut title } else { &mut artist } = unescaped(v);
                }
            }
            "FILE" | "AUDIOFILE" => {
                let name = unescaped(words.next().unwrap_or("").trim_matches('"'));
                let mut place = 0;
                let mut from = words.next().unwrap_or("0");
                if let Some(n) = from.strip_prefix('#') {
                    place = n.parse::<u64>().map_err(|_| Error::Bad("TOC"))?;
                    from = words.next().unwrap_or("0");
                }
                // in samples or in minutes, seconds and sectors
                let at = place + time(from)? * 4 / SECTOR * stride as u64;
                let len = match words.peek() {
                    Some(w) if w.starts_with(|c: char| c.is_ascii_digit()) => {
                        words.next();
                        time(w)? * 4 / SECTOR * stride as u64
                    }
                    _ => u64::MAX,
                };
                if let Some(t) = &mut song {
                    let file = files.iter().position(|f| *f == name).unwrap_or_else(|| {
                        files.push(name);
                        files.len() - 1
                    }) as u16;
                    if t.runs.len() < 100 {
                        t.runs.push(Run { file, at, len, stride });
                    }
                }
            }
            // so much of the track is its gap: it is played at the end of the one before
            "START" => {
                let gap = match words.peek() {
                    Some(w) if w.starts_with(|c: char| c.is_ascii_digit()) => {
                        words.next();
                        time(w)? * 4 / SECTOR
                    }
                    _ => 0,
                };
                if let Some(r) = song.as_mut().and_then(|t| t.runs.first_mut()) {
                    let gap = (gap * r.stride as u64).min(r.len);
                    let head = Run { len: gap, ..*r };
                    (r.at, r.len) = (r.at + gap, r.len - if r.len == u64::MAX { 0 } else { gap });
                    if let Some(t) = d.tracks.last_mut().filter(|t| gap > 0 && t.number + 1 == number) {
                        t.runs.push(head);
                    }
                }
            }
            _ => {}
        }
    }
    d.tracks.extend(song.filter(|t| !t.runs.is_empty()));
    names.tracks.push((number, title, artist));
    d.files = files;
    d.names(names);
    Ok(d)
}
/// In samples
fn time(s: &str) -> Res<u64> {
    let bad = |_| Error::Bad("TOC time");
    if !s.contains(':') {
        return s.parse::<u32>().map(u64::from).map_err(bad);
    }
    let mut n = [0; 3];
    for (n, s) in n.iter_mut().zip(s.split(':')) {
        *n = s.parse::<u16>().map_err(bad)? as u64;
    }
    Ok(((n[0] * 60 + n[1]) * 75 + n[2]) * SECTOR / 4)
}
/// `\"` and `\\`, and letters by their number: `\351`
fn unescaped(s: &str) -> String {
    if !s.contains('\\') {
        return s.into();
    }
    let (mut b, mut rest) = (Vec::new(), s.as_bytes());
    while let Some((&c, after)) = rest.split_first() {
        let number = after.get(..3).filter(|n| c == b'\\' && n.iter().all(|c| (b'0'..b'8').contains(c)));
        (rest, _) = match (c, number, after.first()) {
            (_, Some(n), _) => {
                (&after[3..], b.push(n.iter().fold(0u8, |v, c| v.wrapping_mul(8).wrapping_add(c - b'0'))))
            }
            (b'\\', _, Some(&c)) => (&after[1..], b.push(c)),
            _ => (after, b.push(c)),
        };
    }
    letters(&b)
}
/// Words, braces, and text in quotes, which keep one of them so that they are not taken for words
struct Words<'a>(&'a str);
impl<'a> Words<'a> {
    fn peek(&self) -> Option<&'a str> {
        Words(self.0).next()
    }
}
impl<'a> Iterator for Words<'a> {
    type Item = &'a str;
    fn next(&mut self) -> Option<&'a str> {
        loop {
            self.0 = self.0.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
            match self.0.strip_prefix("//") {
                Some(rest) => self.0 = rest.split_once('\n').map_or("", |r| r.1),
                None => break,
            }
        }
        let s = self.0;
        let len = match s.as_bytes().first()? {
            b'"' => {
                let mut quiet = false;
                let end = s.bytes().skip(1).position(|c| {
                    let end = c == b'"' && !quiet;
                    quiet = c == b'\\' && !quiet;
                    end
                });
                end.map_or(s.len(), |i| i + 2)
            }
            b'{' | b'}' => 1,
            _ => s.find(|c: char| c.is_whitespace() || matches!(c, '{' | '}' | '"')).unwrap_or(s.len()),
        };
        let (word, rest) = s.split_at(len.max(1));
        self.0 = rest;
        Some(word)
    }
}

/// Alcohol: a table of sessions, tracks and files
pub(super) fn mds(b: &[u8], name: &str) -> Res<Disc> {
    if b.get(16) != Some(&1) {
        return Err(Error::Unsupported("MDS version"));
    }
    let half = |at: usize| Rd { data: b, at: at.min(b.len()) }.u16le().map(usize::from);
    let (sessions, at) = (half(20)?, u32le(b, 80)? as usize);
    let mut d = Disc::default();
    let mut cuts = Vec::new();
    for s in 0..sessions.min(100) {
        let s = at.saturating_add(24 * s);
        let blocks = *b.get(s.saturating_add(10)).ok_or(Error::Short)? as usize;
        let first = u32le(b, s + 20)? as usize;
        for t in 0..blocks {
            let t = first.saturating_add(80 * t);
            let h = b.get(t..t.saturating_add(80)).ok_or(Error::Short)?;
            let number = h[4] as u16;
            if !(1..100).contains(&number) {
                continue;
            }
            let start = Rd::new(&h[40..]).u64le()?;
            let stride = Rd::new(&h[16..]).u16le()?;
            let extra = u32le(h, 12)? as usize;
            let len = u32le(b, extra.saturating_add(4)).unwrap_or(0) as u64;
            // the name of the file, most often only its ending
            let mut wanted = sibling(name, "mdf");
            let footer = u32le(h, 52)? as usize;
            if let (Ok(from @ 1..), Ok(wide)) = (u32le(b, footer), u32le(b, footer.saturating_add(4))) {
                let from = b.get(from as usize..).unwrap_or(&[]);
                let s = if wide != 0 {
                    let units = from.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]));
                    char::decode_utf16(units.take_while(|&c| c != 0).take(260)).map(|c| c.unwrap_or(' ')).collect()
                } else {
                    letters(from.split(|&c| c == 0).next().unwrap_or(&[]))
                };
                if !s.is_empty() && !s.starts_with('*') {
                    wanted = s;
                }
            }
            let file = d.files.iter().position(|f| *f == wanted).unwrap_or_else(|| {
                d.files.push(wanted);
                d.files.len() - 1
            }) as u16;
            let end = (len > 0).then(|| start.saturating_add(len * stride as u64));
            cuts.push(Cut { file, number, audio: h[0] & 7 == 1, stride: stride.max(1), gap: None, start, end });
        }
    }
    d.cuts(&cuts);
    Ok(d)
}

/// Nero: the table stands at the end, in chunks with four letters each. Numbers have the higher byte first.
pub(super) fn nrg(src: &mut dyn Source) -> Res<Disc> {
    let n = src.len();
    let mut tail = [0; 12];
    src.read_full(n.checked_sub(12).ok_or(Error::Short)?, &mut tail)?;
    let (mut at, wide) = match &tail {
        [b'N', b'E', b'R', b'5', rest @ ..] => (u64::from_be_bytes(*rest), true),
        [_, _, _, _, b'N', b'E', b'R', b'O', ..] => (u32be(&tail, 8)? as u64, false),
        _ => return Err(Error::Bad("NRG")),
    };
    let mut d = Disc::default();
    let (mut cuts, mut names) = (Vec::new(), text::Names::default());
    for _ in 0..1000 {
        let mut head = [0; 8];
        src.read_full(at, &mut head)?;
        let len = u32be(&head, 4)? as u64;
        at += 8;
        let mut body = || crate::second::bytes(src, at, len, LONGEST);
        match &head[..4] {
            b"END!" => break,
            // whole discs
            b"DAOI" | b"DAOX" => {
                let (b, size) = (body()?, if wide { 42 } else { 30 });
                let first = b.get(20).copied().unwrap_or(1);
                for (i, t) in b.get(22..).unwrap_or(&[]).chunks_exact(size).take(99).enumerate() {
                    let mut r = Rd::new(&t[12..]);
                    let (stride, mode) = (r.u16be()?, r.u8()?);
                    r.skip(3)?;
                    let mut place = || if wide { r.u64be() } else { r.u32be().map(u64::from) };
                    let (gap, start, end) = (place()?, place()?, place()?);
                    let audio = matches!(mode, 7 | 16);
                    let number = first as u16 + i as u16;
                    cuts.push(Cut { file: 0, number, audio, stride, gap: Some(gap), start, end: Some(end) });
                }
            }
            // track by track
            b"ETNF" | b"ETN2" => {
                for t in body()?.chunks_exact(if wide { 32 } else { 20 }).take(99) {
                    let mut r = Rd::new(t);
                    let mut place = || if wide { r.u64be() } else { r.u32be().map(u64::from) };
                    let (start, len) = (place()?, place()?);
                    let audio = r.u32be()? == 7;
                    let (number, end) = (cuts.len() as u16 + 1, start.checked_add(len));
                    cuts.push(Cut { file: 0, number, audio, stride: SECTOR as u16, gap: None, start, end });
                }
            }
            b"CDTX" => names = text::read(&body()?, 18),
            _ => {}
        }
        at = at.checked_add(len).ok_or(Error::Short)?;
        if cuts.len() > MOST {
            return Err(Error::TooBig);
        }
    }
    d.cuts(&cuts);
    d.names(names);
    Ok(d)
}

/// DiscJuggler. Nobody has published how these are made; this is what the free programs that read them agree on.
pub(super) fn cdi(src: &mut dyn Source) -> Res<Disc> {
    let n = src.len();
    let mut tail = [0; 8];
    src.read_full(n.checked_sub(8).ok_or(Error::Short)?, &mut tail)?;
    let (version, at) = (u32le(&tail, 0)?, u32le(&tail, 4)? as u64);
    let at = match version {
        0x8000_0004 | 0x8000_0005 => at,
        0x8000_0006 => n.checked_sub(at).ok_or(Error::Short)?,
        _ => return Err(Error::Bad("CDI")),
    };
    let b = crate::second::bytes(src, at, n - at.min(n), LONGEST)?;
    let mut r = Rd::new(&b);
    let mut cuts = Vec::new();
    let (mut place, mut number) = (0u64, 0);
    for _ in 0..r.u16le()?.min(100) {
        for _ in 0..r.u16le()?.min(100) {
            if r.u32le()? != 0 {
                r.skip(8)?;
            }
            const MARK: [u8; 10] = [0, 0, 1, 0, 0, 0, 255, 255, 255, 255];
            if r.take(10)? != MARK || r.take(10)? != MARK {
                return Err(Error::Bad("CDI track"));
            }
            r.skip(4)?;
            let name = r.u8()? as usize;
            r.skip(name + 19)?;
            if r.u32le()? == 0x8000_0000 {
                r.skip(8)?;
            }
            r.skip(2)?;
            let (gap, len) = (r.u32le()? as u64, r.u32le()? as u64);
            r.skip(6)?;
            let mode = r.u32le()?;
            r.skip(16)?;
            let total = r.u32le()? as u64;
            r.skip(16)?;
            let stride = match r.u32le()? {
                0 => 2048,
                1 => 2336,
                2 => 2352,
                3 => 2368,
                4 => 2448,
                _ => return Err(Error::Bad("CDI sector")),
            };
            r.skip(29)?;
            if version != 0x8000_0004 {
                r.skip(5)?;
                if r.u32le()? == u32::MAX {
                    r.skip(78)?;
                }
            }
            number += 1;
            let start = place + gap * stride as u64;
            let end = Some(start + len * stride as u64);
            cuts.push(Cut { file: 0, number, audio: mode == 0, stride, gap: Some(place), start, end });
            place += total * stride as u64;
        }
        r.skip(12 + (version != 0x8000_0004) as usize)?;
    }
    let mut d = Disc::default();
    d.cuts(&cuts);
    Ok(d)
}
