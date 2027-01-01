// SPDX-License-Identifier: MIT
//! Resolve only explicitly linked internal SAR members. Raw wave and stream
//! numbers stay first, as in earlier releases.
use super::*;

#[derive(Clone, Copy)]
struct Location {
    at: u64,
    len: u64,
    body: u64,
    bytes: u64,
}
impl Location {
    fn part(self, src: File) -> Part<File> {
        Part { src, at: self.at, len: self.len }
    }
}
struct Catalog {
    info: Data,
    start: u64,
    end: u64,
    rev_files: Vec<(u32, u32, Location)>,
}
struct Entry {
    location: Location,
    volume: u8,
    start: u32,
    table: Option<usize>,
    title: Option<u32>,
}

impl Catalog {
    fn new(info: Data, start: u64, end: u64) -> Res<Self> {
        let mut rev_files = Vec::new();
        if info.family == b'R' {
            let groups = info.link(0, 32)?;
            let mut left = LIMIT as usize;
            for i in 0..info.count(groups, 8)?.min(LIMIT as usize) {
                let group = info.link(0, groups + 4 + 8 * i)?;
                let header = info.word(group + 16)? as u64;
                let audio = info.word(group + 24)? as u64;
                let files = info.link(0, group + 32)?;
                let n = info.count(files, 8)?;
                left = left.checked_sub(n).ok_or(Error::TooBig)?;
                rev_files.try_reserve(n).map_err(|_| Error::NoMemory)?;
                for j in 0..n {
                    let item = info.link(0, files + 4 + 8 * j)?;
                    let id = info.word(item)?;
                    let at = header + info.word(item + 4)? as u64;
                    let len = info.word(item + 8)? as u64;
                    let body = audio + info.word(item + 12)? as u64;
                    let bytes = info.word(item + 16)? as u64;
                    if at >= start
                        && len >= 32
                        && at + len <= end
                        && (bytes == 0 || body >= start && body + bytes <= end)
                    {
                        rev_files.push((id, rev_files.len() as u32, Location { at, len, body, bytes }));
                    }
                }
            }
            // Keep the first group when groups share a header but have distinct wave bodies.
            rev_files.sort_unstable_by_key(|r| (r.0, r.2.at, r.1));
        }
        Ok(Self { info, start, end, rev_files })
    }
    fn table(&self, tag: u16) -> Res<usize> {
        let d = &self.info;
        if d.family == b'R' {
            return match tag {
                0x2100 => d.link(0, 0),
                0x2101 => d.link(0, 8),
                _ => Err(Error::Missing),
            };
        }
        for p in (0..64).step_by(8) {
            if d.short(p)? == tag {
                return d.link(0, p);
            }
        }
        Err(Error::Missing)
    }
    fn row(&self, group: u16, i: u32) -> Res<usize> {
        let table = self.table(group)?;
        let d = &self.info;
        if i as usize >= d.count(table, 8)? {
            return Err(Error::Missing);
        }
        let base = if d.family == b'R' { 0 } else { table };
        d.link(base, table + 4 + i as usize * 8)
    }
    fn file(&self, id: u32) -> Res<Location> {
        let d = &self.info;
        if d.family == b'R' {
            let idx = self.rev_files.partition_point(|r| r.0 < id);
            return self.rev_files.get(idx).filter(|r| r.0 == id).map(|r| r.2).ok_or(Error::Missing);
        }
        let row = self.row(0x2106, id)?;
        if d.short(row)? != 0x220c {
            return Err(Error::Missing);
        }
        let item = d.link(row, row)?;
        let at = self.start + d.word(item + 4)? as u64;
        let len = d.word(item + 8)? as u64;
        if len < 32 || at + len > self.end {
            return Err(Error::Missing);
        }
        Ok(Location { at, len, body: 0, bytes: 0 })
    }
    fn sound(&self, i: u32) -> Res<Entry> {
        let d = &self.info;
        let p = self.row(0x2100, i)?;
        if d.family == b'R' {
            if d.byte(p + 22)? != 1 {
                return Err(Error::Missing);
            }
            let detail = d.link(0, p + 24)?;
            let location = self.file(d.word(p + 4)?)?;
            let volume = d.byte(p + 20)?;
            if volume > 127 {
                return Err(MALFORMED);
            }
            return Ok(Entry {
                location,
                volume,
                start: d.word(detail)?,
                table: Some(detail + 4),
                title: Some(d.word(p)?),
            });
        }
        let kind = d.short(p + 12)?;
        if !(kind == 0x2203 || kind == 0x2202 && d.family == b'C') {
            return Err(Error::Missing);
        }
        let detail = d.link(p, p + 12)?;
        let location = self.file(d.word(p)?)?;
        let volume = d.byte(p + 8)?;
        if volume > 127 {
            return Err(MALFORMED);
        }
        let title = d.flag(p + 20, 1)?;
        let (table, start) = if kind == 0x2202 {
            (None, d.word(detail)?)
        } else {
            let table = d.link(detail, detail)?;
            if !(1..=4).contains(&d.count(table, 4)?) {
                return Err(MALFORMED);
            }
            (Some(table), d.flag(detail + 12, 1)?.unwrap_or(0))
        };
        Ok(Entry { location, volume, start, table, title })
    }
    fn bank(&self, table: usize, slot: u8) -> Res<Location> {
        let d = &self.info;
        let id = if d.family == b'R' {
            if slot != 0 {
                return Err(Error::Missing);
            }
            d.word(table)?
        } else {
            if slot as usize >= d.count(table, 4)? {
                return Err(Error::Missing);
            }
            d.word(table + 4 + slot as usize * 4)? & 0xff_ffff
        };
        let p = self.row(0x2101, id)?;
        self.file(d.word(p + if d.family == b'R' { 4 } else { 0 })?)
    }
    fn war(&self, slot: u32) -> Res<Location> {
        self.file(self.info.word(self.row(0x2103, slot)?)?)
    }
}

fn name(h: &mut Head, strings: u64, index: Option<u32>, rev: bool) -> Res<String> {
    let Some(index) = index else {
        return Ok(String::new());
    };
    if strings == 0 {
        return Ok(String::new());
    }
    let table = strings + h.off(strings + if rev { 0 } else { 4 })?;
    if index as u64 >= h.count(table)? {
        return Err(MALFORMED);
    }
    let (off, size) = if rev {
        (strings + h.off(table + 4 + index as u64 * 4)?, 128)
    } else {
        let p = table + 4 + index as u64 * 12;
        (table + h.off(p + 4)?, h.off(p + 8)?)
    };
    h.label(off, size.min(h.w.len().saturating_sub(off)))
}

pub(in crate::stream::bank) fn append(
    h: &mut Head,
    l: &mut List,
    dir: u64,
    strings: u64,
    data: u64,
    end: u64,
    family: u8,
) -> Res<()> {
    if l.want != 0 && l.first.is_some() {
        return Ok(());
    }
    let n = h.off(dir - 4)?;
    if n < 16 || n > LIMIT_BYTES as u64 || dir + n - 8 > h.w.len() {
        return Ok(());
    }
    let mut b = ft_base::room::zeros(n as usize - 8)?;
    h.w.copy(dir, &mut b)?;
    let cat = Catalog::new(Data { b, big: h.big, family }, data + 8, end)?;
    let sounds = cat.table(0x2100)?;
    let count = cat.info.count(sounds, 8)?.min(LIMIT as usize);
    let mut entries = 0;
    for i in 0..count as u32 {
        let Ok(song) = cat.sound(i) else { continue };
        let f = song.location;
        let is_seq = song.table.is_some();
        if let Some(t) = song.table {
            if cat.bank(t, 0).is_err() && (family == b'R' || cat.info.count(t, 4)? <= 1) {
                continue;
            }
        }
        if entries >= 1024 || l.count >= LIMIT as usize {
            break;
        }
        entries += 1;
        let sig = h.id(f.at)?;
        if (is_seq && sig != [family, b'S', b'E', b'Q']) || (!is_seq && &sig != b"CWSD") {
            continue;
        }
        let title =
            if l.want == 0 { name(h, strings, song.title, family == b'R').unwrap_or_default() } else { String::new() };
        l.add(h, Item { sound: Sound::Ware(i), at: f.at, len: f.len, rate: RATE, ch: 2, ..Default::default() }, title)?;
        if l.want != 0 && l.first.is_some() {
            break;
        }
    }
    Ok(())
}

pub(in crate::stream::bank) fn open(src: File, i: u32, beside: Option<&dyn Beside>) -> Res<Track> {
    prepare(src, i, beside, Mode::Play)?.playback()
}
pub(in crate::stream::bank) fn inspect(src: File, i: u32, beside: Option<&dyn Beside>) -> Res<Stream> {
    Ok(prepare(src, i, beside, Mode::Inspect)?.stream)
}
fn prepare(src: File, i: u32, beside: Option<&dyn Beside>, mode: Mode) -> Res<voices::Plan> {
    let f = read::<4>(src, 0)?[0];
    let info = Data::read(src, f, b"SAR", b"INFO")?;
    let members = section(src, f, b"SAR", b"FILE")?;
    let cat = Catalog::new(info, members.start, members.start + members.len)?;
    let song = cat.sound(i)?;
    let mut rev_bank = None;
    let score = if let Some(table) = song.table {
        let data = Data::read(&mut song.location.part(src), f, b"SEQ", b"DATA")?;
        let mut banks: Vec<(u8, Data)> = Vec::new();
        events::sequence(&data, song.start, song.volume, beside, |slot, prg, key, velocity| {
            let k = if let Some(k) = banks.iter().position(|v| v.0 == slot) {
                k
            } else {
                let loc = cat.bank(table, slot)?;
                let d = instruments::bank(&mut loc.part(src), f)?;
                if f == b'R' {
                    rev_bank = Some(loc);
                }
                banks.try_reserve(1).map_err(|_| Error::NoMemory)?;
                banks.push((slot, d));
                banks.len() - 1
            };
            instruments::region(&banks[k].1, prg, key, velocity)
        })?
    } else {
        let data = Data::read(&mut song.location.part(src), f, b"WSD", b"INFO")?;
        let mut score = instruments::wsd(&data, song.start as usize)?;
        for note in &mut score.notes {
            note.gain *= song.volume as f32 / 127.;
        }
        score
    };
    if let Some(loc) = rev_bank {
        if loc.bytes == 0 {
            return Err(Error::Missing);
        }
        let mut payload = Part { src, at: loc.body, len: loc.bytes };
        if &read::<4>(&mut payload, 0)? == b"RWAR" {
            let war = voices::War::open(&mut payload, f)?;
            return voices::build(score, mode, beside, |id, left| war.load(&mut payload, id.1, left, mode));
        }
        let d = Data::read(&mut loc.part(&mut *payload.src), f, b"BNK", b"WAVE")?;
        return voices::build(score, mode, beside, |id, left| voices::group_sample(&mut payload, &d, id.1, left, mode));
    }
    let mut current: Option<(u32, Location, voices::War)> = None;
    voices::build(score, mode, beside, |id, left| {
        if current.as_ref().is_none_or(|v| v.0 != id.0) {
            let loc = cat.war(id.0)?;
            let dir = voices::War::open(&mut loc.part(src), f)?;
            current = Some((id.0, loc, dir));
        }
        let (_, loc, dir) = current.as_ref().ok_or(Error::Missing)?;
        dir.load(&mut loc.part(src), id.1, left, mode)
    })
}

#[test]
fn identical_headers_keep_the_first_wave_body() {
    let mut b = alloc::vec![0; 1600];
    let mut word = |p: usize, x: u32| b[p..p + 4].copy_from_slice(&x.to_be_bytes());
    for (p, x) in [(36, 64), (64, 1), (72, 96), (112, 2048), (120, 8192), (132, 160), (160, 36)] {
        word(p, x);
    }
    for i in 0..36 {
        let p = 480 + i * 24;
        word(168 + i * 8, p as u32);
        word(p, 42);
        word(p + 8, 64);
        word(p + 12, 1024 - i as u32 * 8);
        word(p + 16, 8);
    }
    let c = Catalog::new(Data { b, big: true, family: b'R' }, 2048, 12288).unwrap();
    assert_eq!(c.file(42).unwrap().body, 9216);
}
