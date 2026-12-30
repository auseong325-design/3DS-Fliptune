// SPDX-License-Identifier: MIT
//! RealAudio, alone (.ra) or in RealMedia (.rm, .rmvb). Most of its sound lies in tables of a few seconds, written down in
//! another order than read, so that a lost packet was only a crackle.
use crate::even::Kind;
use crate::second::*;

#[derive(Clone, Copy, PartialEq)]
enum Order {
    /// As it comes
    Plain,
    /// 28.8
    Four,
    /// Cook and ATRAC: rows of small blocks
    General,
    /// Sipr swaps halves of bytes.
    Sipr,
    /// AAC: every packet begins with the sizes of what is in it.
    Sizes,
    /// RALF: a packet for the decoder, which alone knows how long it is
    Packet,
    /// Dolby's, with the bytes of each word turned around
    Turned,
}
struct Head {
    kind: Kind,
    rate: u32,
    ch: u32,
    order: Order,
    /// Rows of a table, bytes of a row, and of the pieces in it
    rows: u32,
    wide: u32,
    piece: u32,
}
fn short(r: &mut Rd<'_>) -> Res<Vec<u8>> {
    let n = r.u8()? as usize;
    Ok(r.take(n)?.to_vec())
}
type Words = [Vec<u8>; 4];
fn four(r: &mut Rd<'_>) -> Res<Words> {
    Ok([short(r)?, short(r)?, short(r)?, short(r)?])
}
fn into(i: Option<&mut Info>, w: &Words) {
    if let Some(i) = i {
        words(i, &[("title", &w[0]), ("artist", &w[1])]);
    }
}
/// The description of a sound, behind its sign. `alone`: in .ra it also has the names in it. Returns where it ends, too.
fn head(b: &[u8], alone: bool, i: Option<&mut Info>) -> Res<(Head, usize)> {
    let mut r = Rd::new(b);
    let version = r.u16be()?;
    if version == 3 {
        let size = r.u16be()? as usize;
        r.skip(14)?;
        if let Ok(w) = four(&mut r) {
            into(i, &w);
        }
        let kind = Kind::new(Codec::Ra144, 20, 160).packed(1600).warm(100);
        return Ok((Head { kind, rate: 8000, ch: 1, order: Order::Plain, rows: 1, wide: 20, piece: 20 }, 4 + size));
    }
    if !(4..=5).contains(&version) {
        return Err(Error::Unsupported("this RealAudio"));
    }
    r.skip(2 + 4 + 4 + 2 + 4)?;
    let flavor = r.u16be()?;
    let coded = r.u32be()?;
    r.skip(12)?;
    let (rows, wide, piece) = (r.u16be()? as u32, r.u16be()? as u32, r.u16be()? as u32);
    r.skip(if version == 5 { 8 } else { 2 })?;
    let rate = r.u16be()? as u32;
    r.skip(4)?;
    let ch = r.u16be()? as u32;
    let (order, name) =
        if version == 5 { (r.take(4)?.to_vec(), r.take(4)?.to_vec()) } else { (short(&mut r)?, short(&mut r)?) };
    let mut setup = Vec::new();
    if matches!(&name[..], b"cook" | b"atrc" | b"raac" | b"racp") {
        r.skip(if version == 5 { 4 } else { 3 })?;
        let mut n = r.u32be()?;
        if n > 4096 {
            return Err(Error::TooBig);
        }
        if name[0] == b'r' {
            r.skip(1)?;
            n = n.checked_sub(1).ok_or(Error::Short)?;
        }
        setup = r.take(n as usize)?.to_vec();
    } else if alone {
        r.skip(3)?;
        if let Ok(w) = four(&mut r) {
            into(i, &w);
        }
    }
    let mut head = Head {
        kind: Kind::new(Codec::Ra144, 20, 160).packed(1600).warm(100),
        rate,
        ch,
        order: match &order[..] {
            b"Int4" => Order::Four,
            b"genr" => Order::General,
            b"sipr" => Order::Sipr,
            b"vbrs" | b"vbrf" => Order::Sizes,
            _ => Order::Plain,
        },
        rows,
        wide,
        piece,
    };
    let blocks = |codec, block, per: u32, warm| Kind::new(codec, block, per).packed(1024).warm(warm).extra(&setup);
    match &name[..] {
        b"lpcJ" | b"14_4" => {
            if head.order == Order::Plain && head.wide == 0 {
                head.wide = 20;
            }
        }
        b"dnet" => {
            head.kind = Kind::new(Codec::Ac3, 1, 1536).warm(3);
            head.order = Order::Turned;
        }
        b"28_8" => (head.kind, head.piece) = (blocks(Codec::Ra288, coded, 160, 300), coded),
        b"cook" => {
            let all = setup.get(4..6).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]) as u32);
            head.kind = blocks(Codec::Cook, piece, all / ch.max(1), 3);
        }
        b"atrc" => head.kind = blocks(Codec::Atrac3, piece, 1024, 2),
        b"sipr" => {
            let (block, per) = match flavor {
                0 => (29, 288),
                1 => (19, 144),
                2 => (37, 480),
                3 => (20, 160),
                _ => return Err(Error::Unsupported("this kind of Sipr")),
            };
            head.kind = blocks(Codec::Sipr, block, per, 40);
        }
        b"raac" | b"racp" => {
            let a = crate::mp4::Aac::read(&setup)?;
            (head.rate, head.ch) = (a.rate, a.channels as u32);
            head.kind =
                Kind { extra: setup, ..Kind::new(Codec::Aac, 1, a.frame << (a.sbr && crate::EXTENDED_AUDIO) as u32) }
                    .warm(if a.sbr { 12 } else { 1 });
            head.order = Order::Sizes;
        }
        _ => return Err(Error::Unsupported("this kind of RealAudio")),
    }
    let (kind, h) = (&head.kind, &head);
    let table = h.rows.checked_mul(h.wide).unwrap_or(0);
    let fits = match h.order {
        Order::Sizes | Order::Turned => true,
        Order::Four => h.piece as u64 * (h.rows as u64 / 2) == h.wide as u64,
        Order::General => h.piece > 0 && h.wide.is_multiple_of(h.piece),
        _ => h.wide > 0,
    };
    let whole =
        matches!(h.order, Order::Sizes | Order::Turned) || kind.block > 0 && table >= kind.block && table <= 1 << 20;
    if !fits || !whole || kind.per == 0 {
        return Err(Error::Bad("RealAudio table"));
    }
    Ok((head, r.at))
}
/// The lossless one describes itself in another way.
fn ralf(b: &[u8]) -> Res<Head> {
    let mut r = Rd::new(b.get(4..b.len().min(64)).ok_or(Error::Short)?);
    if r.u16be()? != 0x103 {
        return Err(Error::Unsupported("this RealAudio Lossless"));
    }
    r.skip(2)?;
    let ch = r.u16be()? as u32;
    r.skip(2)?;
    let rate = r.u32be()?;
    let most = r.u32be()?.clamp(4096, 1 << 16);
    let kind = Kind::new(Codec::Ralf, 1, most).extra(b);
    Ok(Head { kind, rate, ch, order: Order::Packet, rows: 1, wide: 1, piece: 1 })
}

/// Places of the halves of bytes that change places in 96 parts of a table
const SWAPS: [(u8, u8); 38] = [
    (0, 63),
    (1, 22),
    (2, 44),
    (3, 90),
    (5, 81),
    (7, 31),
    (8, 86),
    (9, 58),
    (10, 36),
    (12, 68),
    (13, 39),
    (14, 73),
    (15, 53),
    (16, 69),
    (17, 57),
    (19, 88),
    (20, 34),
    (21, 71),
    (24, 46),
    (25, 94),
    (26, 54),
    (28, 75),
    (29, 50),
    (32, 70),
    (33, 92),
    (35, 74),
    (38, 85),
    (40, 56),
    (42, 87),
    (43, 65),
    (45, 59),
    (48, 79),
    (49, 93),
    (51, 89),
    (55, 95),
    (61, 76),
    (67, 83),
    (77, 80),
];
fn swap(b: &mut [u8]) {
    let part = b.len() * 2 / 96;
    let get = |b: &[u8], i: usize| b[i / 2] >> (4 * (i % 2)) & 15;
    fn put(b: &mut [u8], i: usize, v: u8) {
        let by = 4 * (i % 2);
        b[i / 2] = b[i / 2] & !(15 << by) | v << by;
    }
    for (x, y) in SWAPS {
        for k in 0..part {
            let (x, y) = (x as usize * part + k, y as usize * part + k);
            let (a, c) = (get(b, x), get(b, y));
            put(b, x, c);
            put(b, y, a);
        }
    }
}

struct Real {
    h: Head,
    /// Of RealMedia: number of the stream, and which of several speeds of it
    stream: Option<(u16, u8)>,
    data: u64,
    end: u64,
    /// The next packet, or in .ra the next table
    pos: u64,
    /// The table that is being given out, how much of it is gone, and the time of the next block
    table: Vec<u8>,
    used: usize,
    at: u64,
    /// Sizes of what is in the packet, for AAC
    sizes: Vec<u16>,
    /// The time of the first packet
    zero: u32,
    /// So much of the beginning of the next table is not wanted.
    skip: usize,
    /// Tables and their places, on the way
    marks: Vec<(u64, u64)>,
}
/// place, bytes, time and flags of the sound in a packet
type Part = (u64, u32, u32, u8);

impl Real {
    /// The next packet of any stream; `ours` tells if it is of this one.
    fn step(&mut self, s: File) -> Res<Option<(Part, bool)>> {
        if self.pos + 12 > self.end {
            return Ok(None);
        }
        let h = read::<13>(s, self.pos).or_else(|_| {
            read::<12>(s, self.pos).map(|h| {
                let mut b = [0; 13];
                b[..12].copy_from_slice(&h);
                b
            })
        })?;
        let version = u16::from_be_bytes([h[0], h[1]]);
        let len = u16::from_be_bytes([h[2], h[3]]) as u32;
        let id = u16::from_be_bytes([h[4], h[5]]);
        let time = u32::from_be_bytes([h[6], h[7], h[8], h[9]]);
        let front = 12 + (version == 1) as u32;
        if version > 1 || len < front {
            return Ok(None);
        }
        let place = self.pos + front as u64;
        self.pos += len as u64;
        if self.pos > self.end {
            return Ok(None);
        }
        let group = (h[10] >> 1).saturating_sub(1);
        Ok(Some(((place, len - front, time, h[11]), self.stream == Some((id, group)))))
    }
    fn part(&mut self, s: File) -> Res<Option<Part>> {
        loop {
            match self.step(s)? {
                None => return Ok(None),
                Some((p, true)) if p.1 > 0 => return Ok(Some(p)),
                _ => {}
            }
        }
    }
    /// Reads the row `y` to where its pieces belong.
    fn row(&mut self, s: File, place: u64, y: u32) -> Res<()> {
        let (h, w, sps) = (self.h.rows, self.h.wide, self.h.piece);
        let mut one = |to: u32, from: u32, len: u32| {
            let to = to as usize..(to + len) as usize;
            s.read_full(place + from as u64, self.table.get_mut(to).ok_or(Error::Bad("RealAudio table"))?)
        };
        match self.h.order {
            Order::Four => (0..h / 2).try_for_each(|x| one(x * 2 * w + y * sps, x * sps, sps)),
            Order::General => {
                (0..w / sps).try_for_each(|x| one(sps * (h * x + h.div_ceil(2) * (y & 1) + (y >> 1)), x * sps, sps))
            }
            _ => one(y * w, 0, w),
        }
    }
    /// The next table. False at the end.
    fn load(&mut self, s: File) -> Res<bool> {
        (self.used, self.sizes) = (0, Vec::new());
        let Head { rows, wide, order, .. } = self.h;
        let whole = (rows * wide) as usize;
        if matches!(order, Order::Sizes | Order::Packet | Order::Turned)
            || order == Order::Plain && self.stream.is_some()
        {
            let Some((place, len, _, _)) = self.part(s)? else { return Ok(false) };
            self.table = bytes(s, place, len as u64, 1 << 16)?;
            if order == Order::Turned {
                self.table.chunks_exact_mut(2).for_each(|b| b.swap(0, 1));
            }
            if order == Order::Sizes {
                let n = (*self.table.get(1).ok_or(Error::Short)? >> 4) as usize;
                let list = self.table.get(2..2 + 2 * n).ok_or(Error::Short)?;
                self.sizes = list.chunks(2).rev().map(|b| u16::from_be_bytes([b[0], b[1]])).collect();
                self.used = 2 + 2 * n;
            }
            return Ok(true);
        }
        self.table.clear();
        self.table.try_reserve_exact(whole).map_err(|_| Error::NoMemory)?;
        self.table.resize(whole, 0);
        let mut y = 0;
        while y < rows {
            let place = if self.stream.is_some() {
                let Some((place, len, _, flags)) = self.part(s)? else { return Ok(false) };
                if flags & 2 != 0 {
                    // Here a table begins, whether the last one was complete or not.
                    y = 0;
                }
                if len < wide {
                    return Err(Error::Bad("RealMedia packet"));
                }
                place
            } else {
                let place = self.pos;
                if place + wide as u64 > self.end {
                    return Ok(false);
                }
                self.pos += wide as u64;
                place
            };
            self.row(s, place, y)?;
            y += 1;
        }
        if order == Order::Sipr {
            swap(&mut self.table);
        }
        Ok(true)
    }
    /// Blocks of a table
    fn blocks(&self) -> u64 {
        match self.h.order {
            Order::Sizes | Order::Packet | Order::Turned => 1,
            Order::Plain if self.stream.is_some() => 1,
            _ => ((self.h.rows * self.h.wide) / self.h.kind.block) as u64,
        }
    }
    /// If all packets are as long as the first and carry this sound, a table can be found by counting.
    fn count_to(&mut self, s: File, table: u64) -> Res<bool> {
        if matches!(self.h.order, Order::Sizes | Order::Packet | Order::Turned) {
            return Ok(false);
        }
        let Some(_) = self.stream else {
            self.pos = self.data + table * (self.h.rows * self.h.wide) as u64;
            return Ok(true);
        };
        if self.h.order == Order::Plain {
            return Ok(false);
        }
        let long = self.h.wide as u64 + 12;
        let to = self.data + table * self.h.rows as u64 * long;
        // Two more places in between have to fit too.
        for n in [0, table / 3, table / 2, table] {
            self.pos = self.data + n * self.h.rows as u64 * long;
            match self.step(s)? {
                Some(((_, len, _, flags), true)) if len == self.h.wide && (flags & 2 != 0 || self.h.rows == 1) => {}
                _ => return Ok(false),
            }
        }
        self.pos = to;
        Ok(true)
    }
    /// Counts tables (or what is in the packets) from the last known place on. Returns where it stopped.
    fn walk_to(&mut self, s: File, n: u64) -> Res<u64> {
        let near = self.marks.partition_point(|m| m.0 <= n).saturating_sub(1);
        let (mut t, start) = self.marks.get(near).copied().unwrap_or((0, self.data));
        self.pos = start;
        let (mut y, mut begin) = (0, start);
        loop {
            let here = self.pos;
            let Some((place, len, _, flags)) = self.part(s)? else { break };
            let plain = self.h.order == Order::Plain;
            if y == 0 || flags & 2 != 0 && !plain {
                (y, begin) = (0, here);
                if self.marks.last().is_some_and(|m| t >= m.0 + 64) && self.marks.try_reserve(1).is_ok() {
                    self.marks.push((t, here));
                }
            }
            let some = match self.h.order {
                Order::Sizes => (read::<2>(s, place)?[1] >> 4) as u64,
                Order::Plain => (len / self.h.kind.block) as u64,
                _ => 1,
            };
            if t + some > n {
                self.pos = begin;
                return Ok(t);
            }
            y += 1;
            if y >= self.h.rows || plain || self.h.order == Order::Sizes {
                (t, y) = (t + some, 0);
            }
        }
        self.pos = self.end;
        Ok(t)
    }
    /// A place where three packets follow each other, not before `from`
    fn sync(&mut self, s: File, from: u64) -> Res<Option<(u64, u32)>> {
        let mut buf = [0; 512];
        let mut at = from;
        while at < self.end.min(from + (1 << 17)) {
            let n = s.read_at(at, &mut buf)?;
            if n < 12 {
                return Ok(None);
            }
            for k in 0..n - 11 {
                if buf[k] != 0 || buf[k + 1] > 1 || buf[k + 4] != 0 || buf[k + 5] > 31 {
                    continue;
                }
                self.pos = at + k as u64;
                let mut last = None;
                let mut good = 0;
                while good < 3 {
                    match self.step(s)? {
                        Some(((_, _, time, _), _)) if last.is_none_or(|t: (u32, u32)| time.abs_diff(t.1) < 10_000) => {
                            last = Some((last.map_or(time, |t: (u32, u32)| t.0), time));
                            good += 1;
                        }
                        _ => break,
                    }
                }
                if let (3, Some((time, _))) = (good, last) {
                    return Ok(Some((at + k as u64, time)));
                }
            }
            at += n as u64 - 11;
        }
        Ok(None)
    }
    /// To the last beginning of a table that is not behind this time
    fn time_to(&mut self, s: File, rate: u32, to: u64) -> Res<()> {
        let ms = (to * 1000 / rate as u64).min(u32::MAX as u64) as u32;
        let ms = ms.saturating_add(self.zero);
        let (mut lo, mut hi) = (self.data, self.end);
        while hi - lo > 1 << 16 {
            let mid = lo + (hi - lo) / 2;
            match self.sync(s, mid)? {
                Some((at, time)) if at < hi && time <= ms => lo = at,
                _ => hi = mid,
            }
        }
        // Pictures and sound do not lie exactly beside each other.
        let mut best = None;
        for back in [1 << 16, 1 << 19, self.end] {
            self.pos = match lo.saturating_sub(back).max(self.data) {
                p if p == self.data => p,
                p => self.sync(s, p)?.map_or(self.data, |x| x.0),
            };
            loop {
                let here = self.pos;
                match self.step(s)? {
                    None => break,
                    Some(((_, _, time, flags), true)) => {
                        if time > ms {
                            break;
                        }
                        // A long packet of RALF comes in two halves at the same time.
                        let again = best.is_some_and(|b: (u64, u32)| b.1 == time);
                        if again {
                            continue;
                        }
                        if flags & 2 != 0 || self.h.rows == 1 || best.is_none() && here == self.data {
                            best = Some((here, time));
                        }
                    }
                    _ => {}
                }
            }
            if best.is_some() {
                break;
            }
        }
        let (pos, time) = best.unwrap_or((self.data, self.zero));
        (self.pos, self.at) = (pos, (time.saturating_sub(self.zero)) as u64 * rate as u64 / 1000);
        Ok(())
    }
}
impl Reader for Real {
    fn next(&mut self, s: File, _: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        let (block, per, group) = (self.h.kind.block as usize, self.h.kind.per, self.h.kind.group);
        loop {
            let left = self.table.len().saturating_sub(self.used);
            let (len, frames) = match self.h.order {
                Order::Sizes => (self.sizes.pop().map_or(0, |n| n as usize), per),
                Order::Packet => (left, 0),
                Order::Turned => (left, per),
                _ => {
                    let n = (left / block).min(group as usize);
                    (n * block, n as u32 * per)
                }
            };
            if len == 0 || len > left {
                if !self.load(s)? {
                    // load reset the cursor. Never return stale or partially filled rows on another read.
                    self.table.clear();
                    return Ok(None);
                }
                self.used += core::mem::take(&mut self.skip);
                continue;
            }
            out.get_mut(..len)
                .ok_or(Error::Bad("packet limits"))?
                .copy_from_slice(&self.table[self.used..self.used + len]);
            let at = self.at;
            self.used += len;
            self.at += frames.max(1) as u64;
            return packet(len, at, frames);
        }
    }
    fn seek(&mut self, s: File, t: &Stream, to: u64) -> Res<u64> {
        (self.table, self.used, self.skip, self.sizes) = (Vec::new(), 0, 0, Vec::new());
        let per = self.h.kind.per as u64;
        let first = (to.min(t.length()) / per).saturating_sub(self.h.kind.warm as u64);
        if first == 0 {
            (self.pos, self.at) = (self.data, 0);
        } else if self.count_to(s, first / self.blocks())? {
            self.skip = (first % self.blocks()) as usize * self.h.kind.block as usize;
            self.at = first * per;
        } else if self.h.order != Order::Packet && self.end - self.data < 16 << 20 {
            let n = self.blocks();
            let table = self.walk_to(s, first / n)?;
            self.at = table * n * per;
            if self.h.order == Order::Plain || table == first / n && n > 1 {
                self.skip = first.saturating_sub(table * n) as usize * self.h.kind.block as usize;
                self.at = first.max(table * n) * per;
            }
        } else {
            self.time_to(s, t.rate, first * per)?;
        }
        Ok(self.at)
    }
}

/// The sounds in RealMedia: chunks with a name, a size and a version
fn media(s: File, mut i: Option<&mut Info>) -> Res<Track> {
    let mut p = 0;
    let mut found: Option<(Head, u16, u8)> = None;
    let (mut long, mut wrong) = (0, None);
    for _ in 0..256 {
        let c = read::<10>(s, p)?;
        let size = u32::from_be_bytes([c[4], c[5], c[6], c[7]]) as u64;
        let inside = p + 10;
        match &c[..4] {
            b"CONT" => {
                if let Some(i) = i.as_deref_mut() {
                    let b = bytes(s, inside, size.saturating_sub(10).min(4096), 4096)?;
                    let mut r = Rd::new(&b);
                    let mut one = || {
                        let n = r.u16be()? as usize;
                        r.take(n)
                    };
                    if let (Ok(title), Ok(artist)) = (one(), one()) {
                        words(i, &[("title", title), ("artist", artist)]);
                    }
                }
            }
            b"MDPR" => {
                let b = bytes(s, inside, size.saturating_sub(10).min(16384), 16384)?;
                if let Some(i) = i.as_deref_mut() {
                    i.film |= b.windows(4).any(|w| w == b"VIDO");
                }
                match sound(&b) {
                    _ if found.is_some() => {}
                    Ok(Some((head, id, group, ms))) => (found, long) = (Some((head, id, group)), ms),
                    Ok(None) => {}
                    Err(e) => wrong = Some(e),
                }
            }
            b"DATA" => {
                let (h, id, group) = found.ok_or(wrong.unwrap_or(Error::Unsupported("no sound in RealMedia")))?;
                let data = inside + if u16::from_be_bytes([c[8], c[9]]) == 2 { 20 } else { 8 };
                // Its size is wrong in many files. Behind the last packet stands the name of another chunk.
                let end = s.len();
                return track(s, h, Some((id, group)), data, end, long);
            }
            _ => {}
        }
        // The first one is said to be of the wrong size sometimes.
        p += if p == 0 && size == 8 { 16 } else { size.max(10) };
    }
    Err(Error::Bad("RealMedia"))
}
/// The sound that a stream of RealMedia describes: number, group and milliseconds with it
fn sound(b: &[u8]) -> Res<Option<(Head, u16, u8, u32)>> {
    let mut r = Rd::new(b);
    let id = r.u16be()?;
    r.skip(24)?;
    let ms = r.u32be()?;
    short(&mut r)?;
    short(&mut r)?;
    let n = r.u32be()? as usize;
    let b = &b[r.at..];
    let one = |b: &[u8]| match b {
        [b'.', b'r', b'a', 0xFD, rest @ ..] => head(rest, false, None).map(|h| Some(h.0)),
        [b'L', b'S', b'D', b':', ..] => ralf(b).map(Some),
        _ => Ok(None),
    };
    let b = &b[..n.min(b.len())];
    if !b.starts_with(b"MLTI") {
        return Ok(one(b)?.map(|h| (h, id, 0, ms)));
    }
    let mut r = Rd::new(&b[4..]);
    let n = r.u16be()? as usize;
    r.skip(2 * n)?;
    let n = r.u16be()?;
    for group in 0..n.min(64) {
        let size = r.u32be()? as usize;
        if let Some(h) = one(r.take(size)?)? {
            return Ok(Some((h, id, group as u8, ms)));
        }
    }
    Ok(None)
}
fn track(s: File, h: Head, stream: Option<(u16, u8)>, data: u64, end: u64, ms: u32) -> Res<Track> {
    let (kind, rate) = (&h.kind, h.rate);
    let table = (h.rows * h.wide) as u64;
    let (pf, pb) = match h.order {
        Order::Sizes | Order::Packet | Order::Turned => (kind.per, 1 << 16),
        _ => (
            kind.per.checked_mul(kind.group).ok_or(Error::TooBig)?,
            kind.block.checked_mul(kind.group).ok_or(Error::TooBig)?,
        ),
    };
    let mut t = crate::second::stream(kind.codec, rate, h.ch, 0, None, pf, pb)?;
    t.guess = if stream.is_none() {
        end.saturating_sub(data) / table * (table / kind.block as u64) * kind.per as u64
    } else {
        ms as u64 * rate as u64 / 1000
    }
    .max(1);
    t.start = if kind.codec == Codec::Cook { 2 * kind.per } else { 0 };
    t.extra = if matches!(kind.codec, Codec::Aac | Codec::Ac3) { kind.extra.clone() } else { kind.setup(rate) };
    let mut r = Real {
        h,
        stream,
        data,
        end,
        pos: data,
        table: Vec::new(),
        used: 0,
        at: 0,
        sizes: Vec::new(),
        zero: 0,
        skip: 0,
        marks: alloc::vec![(0, data)],
    };
    if stream.is_some() {
        r.zero = r.part(s)?.ok_or(Error::Bad("no sound in RealMedia"))?.2;
        r.pos = data;
    }
    Ok((t, Box::new(r)))
}
pub(crate) fn parse(s: File, i: Option<&mut Info>) -> Res<Track> {
    if &read::<4>(s, 0)? == b".RMF" {
        return media(s, i);
    }
    let n = s.len().min(4096).saturating_sub(4);
    let b = bytes(s, 4, n, 4096)?;
    let (h, n) = head(&b, true, i)?;
    if h.order == Order::Sizes {
        return Err(Error::Unsupported("this RealAudio"));
    }
    let end = s.len();
    track(s, h, None, 4 + n as u64, end, 0)
}

#[test]
fn real_audio_stays_at_the_end_until_a_seek() {
    // Version 3, no names, two RA144 packets.
    let data = [&b".ra\xfd\0\x03\0\x12"[..], &[0; 18], &[1; 20], &[2; 20]].concat();
    let mut song = crate::made::Counted::new(data).open().unwrap();
    let mut buf = [0; 200];
    for _ in 0..2 {
        for (n, first) in [(1, 0), (2, 160)] {
            let p = song.next(&mut buf).unwrap().unwrap();
            assert_eq!((p.at, p.frames, p.len), (first, 160, 20));
            assert_eq!(buf[..p.len], [n; 20]);
        }
        for _ in 0..3 {
            assert!(song.next(&mut buf).unwrap().is_none());
        }
        assert_eq!(song.seek(0).unwrap(), 0);
    }
}
