// SPDX-License-Identifier: MIT
//! What was heard in a month. The DSi edition counts in `/_dsimusic/heard/2026-12.dat`, one row for each song and side; that file
//! is only read. This edition has its own one, `Heard/2026-12.txt` in the drawer: a row for every time a song was heard, put
//! behind the others, so that counting costs one short write. A long file is added up now and then.
//!
//! ```text
//! count  days  last  seconds  cue  path  title  artist  .
//! ```
//!
//! between tabs. days: bit 0 is the 1st, in hex. last: minutes since 2000. cue: where a part of a file begins, in 1/75 s. The dot
//! says that the row was written to its end.
use super::*;
use store::{valid_date, ROOT};
use transaction::Tx;

pub mod link;
const DSI: &str = "/_dsimusic/heard";
/// From this length on the file is added up, and longer ones are not read
const LONG: u64 = 64 << 10;
const MOST: usize = 1 << 20;
/// Songs of one month
const SONGS: usize = 1000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Heard {
    /// From the root of the card, without a slash in front
    pub path: String,
    pub title: String,
    pub artist: String,
    pub count: u32,
    pub days: u32,
    pub last: u32,
    pub seconds: u32,
    pub cue: u32,
}
/// One field of a row, at most `most` bytes long
fn field(s: &str, most: usize) -> String {
    let mut end = s.len().min(most);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].replace(['\t', '\n', '\r', '\0'], " ")
}
fn minutes(d: Date) -> u32 {
    (d.seconds() / 60).clamp(0, u32::MAX as i64) as u32
}
impl Heard {
    pub fn new(path: &str, title: &str, artist: &str, seconds: u32, cue: u32, when: Date) -> Heard {
        let mut h = Heard {
            path: field(path.trim_start_matches('/'), 1000),
            title: field(title, 200),
            artist: field(artist, 200),
            count: 1,
            seconds,
            cue,
            ..Heard::default()
        };
        h.at(when);
        h
    }
    /// It was heard at this time.
    pub fn at(&mut self, when: Date) {
        (self.days, self.last) = (1 << (when.day.clamp(1, 31) - 1), minutes(when));
    }
    fn row(&self) -> String {
        let Heard { path, title, artist, count, days, last, seconds, cue } = self;
        format!("{count}\t{days:x}\t{last}\t{seconds}\t{cue}\t{path}\t{title}\t{artist}\t.\n")
    }
    /// `dsi`: a row of the DSi edition, which begins with who has counted and does not end with a dot
    fn read(row: &[u8], dsi: bool) -> Option<Heard> {
        let mut f = core::str::from_utf8(row).ok()?.trim_end_matches('\r').split('\t');
        if dsi {
            f.next().filter(|me| me.len() == 8)?;
        }
        let count = f.next()?.parse().ok().filter(|&n| n > 0)?;
        let days = u32::from_str_radix(f.next()?, 16).ok()? & 0x7FFF_FFFF;
        let mut number = || f.next()?.parse::<u32>().ok();
        let (last, seconds, cue) = (number()?, number()?, number()?);
        let mut text = || f.next().map(|s| field(s, 1000));
        let h = Heard { path: text()?, title: text()?, artist: text()?, count, days, last, seconds, cue };
        let whole = if dsi { f.next().is_none() } else { f.next() == Some(".") };
        (whole && !(h.path.is_empty() && h.title.is_empty())).then_some(h)
    }
    fn same(&self, o: &Heard) -> bool {
        let path = !self.path.is_empty() && self.path.eq_ignore_ascii_case(&o.path) && self.cue == o.cue;
        path || (!self.title.is_empty() && self.title == o.title && self.artist == o.artist)
    }
    fn add(&mut self, o: Heard) {
        self.count = self.count.saturating_add(o.count);
        self.days |= o.days;
        // where it was heard last is where it lies, if somebody has moved the file
        if self.path.is_empty() || o.last > self.last && !o.path.is_empty() {
            (self.path, self.cue) = (o.path, o.cue);
        }
        self.last = self.last.max(o.last);
    }
    /// On how many days
    pub fn on_days(&self) -> u32 {
        self.days.count_ones()
    }
}
/// Adds rows up. A row finds its song by a number made of its path or title, so that a long month is not compared with itself.
#[derive(Default)]
struct Sum {
    rows: Vec<Heard>,
    known: alloc::collections::BTreeMap<u32, usize>,
}
fn sign(h: &Heard) -> [Option<u32>; 2] {
    let path = ft_base::crc32(h.cue, h.path.to_ascii_lowercase().as_bytes());
    let name = ft_base::crc32(ft_base::crc32(!7, h.title.as_bytes()), h.artist.as_bytes());
    [(!h.path.is_empty()).then_some(path), (!h.title.is_empty()).then_some(name)]
}
impl Sum {
    fn put(&mut self, h: Heard) {
        let signs = sign(&h);
        let old = signs.iter().flatten().find_map(|s| self.known.get(s).copied()).filter(|&i| self.rows[i].same(&h));
        let at = match old {
            Some(i) => {
                self.rows[i].add(h);
                i
            }
            None if self.rows.len() < SONGS => {
                self.rows.push(h);
                self.rows.len() - 1
            }
            None => return,
        };
        signs.into_iter().flatten().for_each(|s| {
            self.known.entry(s).or_insert(at);
        });
    }
    fn take(&mut self, text: &[u8], dsi: bool) {
        let whole = text.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
        text[..whole].split(|&b| b == b'\n').filter_map(|l| Heard::read(l, dsi)).for_each(|h| self.put(h));
    }
    /// The one heard most first; of two the one heard last
    fn sorted(mut self) -> Vec<Heard> {
        self.rows.sort_by_key(|h| core::cmp::Reverse((h.count, h.last)));
        self.rows
    }
}
fn own(year: u16, month: u8) -> String {
    format!("Heard/{year:04}-{month:02}.txt")
}
fn text(fs: &dyn Files, path: &str) -> Res<Vec<u8>> {
    match fs.read(path, MOST) {
        Err(Error::Missing) => Ok(Vec::new()),
        r => r,
    }
}
/// A song was heard at this time.
pub fn heard(fs: &dyn Files, h: &Heard, when: Date) -> Res<()> {
    if !valid_date(when) {
        return Ok(()); // a clock that was never set would fill the wrong month
    }
    let name = own(when.year, when.month);
    let path = format!("{ROOT}/{name}");
    let long = match fs.size(&path) {
        Ok(n) => n,
        Err(Error::Missing) => {
            ["/3ds", "/3ds/Fliptune", ROOT, &format!("{ROOT}/Heard")].iter().try_for_each(|d| fs.make_dir(d))?;
            0
        }
        Err(e) => return Err(e),
    };
    if long < LONG {
        // the line break in front ends a row that a power cut has left
        return fs.append(&path, format!("\n{}", h.row()).as_bytes());
    }
    let mut sum = Sum::default();
    sum.take(&text(fs, &path)?, false);
    sum.put(h.clone());
    let mut out = String::new();
    for h in sum.sorted() {
        let row = h.row();
        if out.len() + row.len() > LONG as usize / 2 {
            break;
        }
        out.push_str(&row);
    }
    let mut tx = Tx::begin(fs)?;
    tx.write(&name, |s| s.put(out.as_bytes()))?;
    tx.commit()
}
/// All songs heard in a month, on this console and on a DSi with the same card, the one heard most first.
pub fn month(fs: &dyn Files, year: u16, month: u8) -> Res<Vec<Heard>> {
    let mut sum = Sum::default();
    sum.take(&text(fs, &format!("{ROOT}/{}", own(year, month)))?, false);
    sum.take(&text(fs, &format!("{ROOT}/Heard/{year:04}-{month:02}.pc"))?, true);
    let dsi = format!("{DSI}/{year:04}-{month:02}.dat");
    let mut old = text(fs, &dsi)?;
    if old.is_empty() {
        old = text(fs, &format!("{dsi}.bak"))?;
    }
    sum.take(&old, true);
    Ok(sum.sorted())
}
/// Months in which something was counted, the oldest first
pub fn months(fs: &dyn Files) -> Res<Vec<(u16, u8)>> {
    let mut all = Vec::new();
    for dir in [&format!("{ROOT}/Heard"), DSI] {
        let r = fs.list(dir, &mut |e| {
            all.extend(year_month(e.name));
            all.len() < 4096
        });
        r.or_else(|e| if e == Error::Missing { Ok(()) } else { Err(e) })?;
    }
    all.sort_unstable();
    all.dedup();
    Ok(all)
}
/// `2026-12`, and what follows after a dot
pub fn year_month(name: &str) -> Option<(u16, u8)> {
    let (year, month) = name.split('.').next()?.split_once('-')?;
    let digits = |s: &str, n| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    let at = (year.parse().ok()?, month.parse().ok()?);
    (digits(year, 4) && digits(month, 2) && (1..=12).contains(&at.1)).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::Mem;

    fn day(d: u8, min: u8) -> Date {
        Date { year: 2026, month: 12, day: d, hour: 21, min, sec: 0 }
    }
    fn song(n: u32, d: Date) -> Heard {
        Heard::new(&format!("/음악/{n}.mp3"), &format!("노래 {n}"), "누구", 200, 0, d)
    }
    #[test]
    fn counts() {
        let fs = Mem::new();
        for (n, d) in [(1, 1), (2, 1), (1, 2), (1, 2), (2, 9), (3, 9)] {
            heard(&fs, &song(n, day(d, n as u8)), day(d, n as u8)).unwrap();
        }
        // a DSi with the same card: another path for the third song, and a damaged row
        let dsi =
            "#DSM1 1 2\n#heard 1 2026-12\n0badcafe\t4\t30\t99\t200\t0\tMusic/3.mp3\t노래 3\t누구\n0badcafe\tx\t30\n";
        fs.put("/_dsimusic/heard/2026-12.dat", dsi.as_bytes());
        let m = month(&fs, 2026, 12).unwrap();
        let of = |h: &Heard| (h.title.clone(), h.count, h.on_days());
        assert_eq!(
            m.iter().map(of).collect::<Vec<_>>(),
            [("노래 3".into(), 5, 3), ("노래 1".into(), 3, 2), ("노래 2".into(), 2, 2)]
        );
        assert_eq!(m[1].path, "음악/1.mp3");
        assert_eq!(month(&fs, 2026, 11).unwrap(), []);
        // no clock, no count
        heard(&fs, &song(1, day(1, 1)), Date { year: 2000, ..day(1, 1) }).unwrap();
        assert!(fs.size(&format!("{ROOT}/Heard/2000-12.txt")).is_err());
    }
    #[test]
    fn a_moved_file_is_still_the_same_song() {
        let fs = Mem::new();
        for (path, n) in [("Old/1.mp3", 1), ("New/1.mp3", 2), ("", 3)] {
            let d = day(n, 1);
            heard(&fs, &Heard { path: path.into(), ..song(1, d) }, d).unwrap();
        }
        let m = month(&fs, 2026, 12).unwrap();
        assert_eq!((m.len(), m[0].count, m[0].path.as_str()), (1, 3, "New/1.mp3"));
    }
    #[test]
    fn a_cut_costs_one_song_at_most() {
        let fs = Mem::new();
        heard(&fs, &song(1, day(1, 1)), day(1, 1)).unwrap();
        let path = format!("{ROOT}/Heard/2026-12.txt");
        let one = fs.read(&path, MOST).unwrap();
        for cut in one.len() + 1..2 * one.len() {
            heard(&fs, &song(2, day(2, 1)), day(2, 1)).unwrap();
            let short = fs.read(&path, MOST).unwrap()[..cut].to_vec();
            fs.write(&path, &short).unwrap();
            heard(&fs, &song(3, day(3, 1)), day(3, 1)).unwrap();
            let m = month(&fs, 2026, 12).unwrap();
            assert!(m.iter().any(|h| h.title == "노래 1") && m.iter().any(|h| h.title == "노래 3"));
            assert!(m.iter().all(|h| h.count == 1), "{m:?}");
            fs.write(&path, &one).unwrap();
        }
    }
    #[test]
    fn a_long_month_is_added_up() {
        let fs = Mem::new();
        for i in 0..2500u32 {
            let d = day((i / 90) as u8 % 28 + 1, (i % 60) as u8);
            heard(&fs, &song(i % 40, d), d).unwrap();
        }
        let m = month(&fs, 2026, 12).unwrap();
        assert_eq!((m.len(), m.iter().map(|h| h.count).sum::<u32>()), (40, 2500));
        assert!(fs.size(&format!("{ROOT}/Heard/2026-12.txt")).unwrap() < LONG + 200);
    }
}
