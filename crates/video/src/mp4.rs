// SPDX-License-Identifier: MIT
use super::*;
#[derive(Clone, Copy, Default)]
struct Atom {
    at: u64,
    end: u64,
}
impl Atom {
    fn children<S: Source>(
        self,
        w: &mut Input<S>,
        mut each: impl FnMut(&mut Input<S>, [u8; 4], Self) -> Res<()>,
    ) -> Res<()> {
        let mut p = self.at;
        for _ in 0..65536 {
            if p + 8 > self.end {
                return Ok(());
            }
            let b = w.get(p, 8)?;
            let tag = [b[4], b[5], b[6], b[7]];
            let (head, len) = match be(&b[..4]) {
                0 => (8, self.end - p),
                1 => (16, w.num(p + 8, 8)?),
                n => (8, n),
            };
            if len > self.end - p && &tag == b"mdat" {
                // a copy that was broken off ends where the file ends
                return Ok(());
            }
            if len < head || len > self.end - p {
                return Err(BAD);
            }
            each(w, tag, Self { at: p + head, end: p + len })?;
            p += len;
        }
        Err(Error::TooBig)
    }
    fn find(self, w: &mut Input<impl Source>, tag: &[u8; 4]) -> Res<Self> {
        let mut found = Self::default();
        self.children(w, |_, k, a| {
            if &k == tag {
                found = a
            }
            Ok(())
        })?;
        Ok(found)
    }
    fn num(self, w: &mut Input<impl Source>, off: u64, n: usize) -> Res<u64> {
        if self.at + off + n as u64 > self.end {
            return Err(Error::Short);
        }
        w.num(self.at + off, n)
    }
    fn table(self, w: &mut Input<impl Source>, wide: u64) -> Res<Table> {
        if self.at == 0 {
            return Ok(Table::default());
        }
        let count = self.num(w, 4, 4)?;
        if wide > 0 && count > 4_000_000 || self.at + 8 + count * wide > self.end {
            return Err(BAD);
        }
        Ok(Table { at: self.at + 8, wide, count })
    }
}
#[derive(Default)]
struct Table {
    at: u64,
    wide: u64,
    count: u64,
}
impl Table {
    fn read(&self, w: &mut Input<impl Source>, i: u64) -> Res<u64> {
        if i >= self.count {
            return Err(BAD);
        }
        w.num(self.at + self.wide * i, self.wide as usize)
    }
}
/// How many pictures a film shows in a second. Those of phones and of screens that were filmed do not come in even steps, and the
/// first one often stands for longer: the mean of what is told first.
fn pace(w: &mut Input<impl Source>, times: &Table, scale: u32) -> Res<(u32, u32)> {
    if times.count < 2 {
        return Ok((scale, times.read(w, 0)? as u32));
    }
    let (mut n, mut ticks) = (0u64, 0u64);
    for i in 0..times.count.min(64) {
        let row = times.read(w, i)?;
        n += row >> 32;
        ticks = ticks.saturating_add((row >> 32) * (row & 0xFFFF_FFFF));
    }
    Ok(if ticks == 0 { (0, 0) } else { ((scale as f64 * n as f64 / ticks as f64 * 1000.0) as u32, 1000) })
}
/// So many values of sound at once
const VALUES: u64 = 4096;
/// Entries of a table that are looked at in one go: half a page
const ROWS: u64 = PAGE as u64 / 2 / 12;
/// The sums before every `ROWS`th entry of a table of runs, as far as somebody has walked: samples, and something else
type Marks = Vec<(u64, u64)>;
/// Walks a table whose entries stand for several samples each: two hours are hundreds of thousands of samples, but few steps.
/// `row` tells what an entry stands for, `goal` whether the sums behind it are beyond the place that is looked for. Returns
/// that entry and the sums before it; the number of entries if there is none.
fn walk(
    w: &mut Input<impl Source>,
    t: &Table,
    marks: &mut Marks,
    row: impl Fn(&[u8], Option<&[u8]>) -> (u64, u64),
    goal: impl Fn(u64, u64) -> bool,
) -> Res<(u64, u64, u64)> {
    if marks.is_empty() {
        marks.push((0, 0));
    }
    let known = marks.partition_point(|m| !goal(m.0, m.1)).max(1) - 1;
    let (mut n, mut sum) = marks[known];
    let mut i = known as u64 * ROWS;
    while i < t.count {
        if i / ROWS == marks.len() as u64 {
            marks.try_reserve(1).map_err(|_| Error::NoMemory)?;
            marks.push((n, sum));
        }
        let (wide, many) = (t.wide as usize, (t.count - i).min(ROWS));
        // one more is seen, so that an entry knows where the next one begins
        let b = w.get(t.at + i * t.wide, wide * (t.count - i).min(ROWS + 1) as usize)?;
        for k in 0..many as usize {
            let (a, c) = row(&b[k * wide..][..wide], b.get((k + 1) * wide..(k + 2) * wide));
            let next = (n.saturating_add(a), sum.saturating_add(c));
            if goal(next.0, next.1) {
                return Ok((i + k as u64, n, sum));
            }
            (n, sum) = next;
        }
        i += many;
    }
    Ok((t.count, n, sum))
}
fn half(b: &[u8], i: usize) -> u64 {
    be(&b[i * 4..][..4])
}
#[derive(Default, Clone, Copy)]
struct Cursor {
    i: u64,
    chunk: u64,
    sc: u64,
    left: u64,
    at: u64,
    clock: u64,
    st: u64,
    until: u64,
    delta: u64,
    ct: u64,
    ct_end: u64,
    offset: i64,
    key: u64,
}
struct TrackIndex {
    id: usize,
    video: bool,
    scale: u32,
    start: i64,
    size: u64,
    sizes: Table,
    chunks: Table,
    sc: Table,
    times: Table,
    ct: Table,
    signed: bool,
    /// Plain values: each of them is a sample, and many are taken at once.
    values: bool,
    keys: Table,
    c: Cursor,
    /// Of `times`, `ct` and `sc`
    marks: [Marks; 3],
}
impl TrackIndex {
    /// The sample that is shown at this time by the decoder's clock
    fn sample(&mut self, w: &mut Input<impl Source>, time: i64) -> Res<u64> {
        // times were rounded down
        let time = time.saturating_add(self.start).saturating_add(1).max(0);
        let ticks = time as u128 * self.scale as u128 / 1_000_000;
        let ticks = ticks.min(u64::MAX as u128 / 2) as u64;
        let row = |b: &[u8], _: Option<&[u8]>| (half(b, 0), half(b, 0) * half(b, 1));
        let (i, first, sum) = walk(w, &self.times, &mut self.marks[0], row, |_, t| t > ticks)?;
        if i >= self.times.count {
            return Ok(self.sizes.count);
        }
        let long = (self.times.read(w, i)? as u32).max(1) as u64;
        Ok((first + (ticks - sum) / long).min(self.sizes.count))
    }
    /// Goes to a sample without reading those before it.
    fn jump(&mut self, w: &mut Input<impl Source>, i: u64) -> Res<()> {
        self.c = Cursor { i, ..Cursor::default() };
        if i >= self.sizes.count {
            return Ok(());
        }
        let c = &mut self.c;
        let row = |b: &[u8], _: Option<&[u8]>| (half(b, 0), half(b, 0) * half(b, 1));
        let (st, first, sum) = walk(w, &self.times, &mut self.marks[0], row, |n, _| n > i)?;
        let r = self.times.read(w, st)?;
        (c.st, c.until, c.delta) = (st + 1, first + (r >> 32), r as u32 as u64);
        c.clock = sum.saturating_add((i - first) * c.delta);
        if self.ct.count > 0 {
            let (ct, first, _) = walk(w, &self.ct, &mut self.marks[1], |b, _| (half(b, 0), 0), |n, _| n > i)?;
            let r = self.ct.read(w, ct.min(self.ct.count - 1))?;
            (c.ct, c.ct_end) = (ct + 1, first + if ct < self.ct.count { r >> 32 } else { 0 });
            c.offset = if self.signed { r as i32 as i64 } else { r as u32 as i64 };
        }
        let all = self.chunks.count + 1;
        let row = |b: &[u8], next: Option<&[u8]>| {
            let many = next.map_or(all, |b| half(b, 0)).saturating_sub(half(b, 0));
            (many * half(b, 1), many)
        };
        let (sc, first, before) = walk(w, &self.sc, &mut self.marks[2], row, |n, _| n > i)?;
        if sc >= self.sc.count {
            return Err(BAD);
        }
        let each = w.num(self.sc.at + sc * 12 + 4, 4)?.max(1);
        let (chunk, within) = (before + (i - first) / each, (i - first) % each);
        (c.sc, c.chunk, c.left) = (sc, chunk + 1, each - within);
        c.at = self.chunks.read(w, chunk)?;
        if self.size > 0 {
            c.at = c.at.saturating_add(within * self.size);
        } else {
            let mut k = i - within;
            while k < i {
                let many = (i - k).min(ROWS);
                let b = w.get(self.sizes.at + k * 4, many as usize * 4)?;
                c.at = c.at.saturating_add((0..many as usize).map(|k| half(b, k)).sum());
                k += many;
            }
        }
        self.c.key = self.key(w, i)?;
        Ok(())
    }
    /// Whole pictures before this sample
    fn key(&self, w: &mut Input<impl Source>, i: u64) -> Res<u64> {
        let (mut a, mut b) = (0, self.keys.count);
        while a < b {
            let k = (a + b) / 2;
            if self.keys.read(w, k)? <= i {
                a = k + 1;
            } else {
                b = k;
            }
        }
        Ok(a)
    }
    fn advance(&mut self, w: &mut Input<impl Source>) -> Res<Option<(Packet, u64, u64)>> {
        let c = &mut self.c;
        if c.i >= self.sizes.count {
            return Ok(None);
        }
        if c.left == 0 {
            c.at = self.chunks.read(w, c.chunk)?;
            c.chunk += 1;
            while c.sc + 1 < self.sc.count && w.num(self.sc.at + (c.sc + 1) * 12, 4)? <= c.chunk {
                c.sc += 1
            }
            if c.sc >= self.sc.count {
                return Err(BAD);
            }
            c.left = w.num(self.sc.at + c.sc * 12 + 4, 4)?;
            if c.left == 0 {
                return Err(BAD);
            }
        }
        if c.i >= c.until {
            let r = self.times.read(w, c.st)?;
            c.st += 1;
            c.until += r >> 32;
            c.delta = r as u32 as u64;
            if c.until <= c.i {
                return Err(BAD);
            }
        }
        if c.i >= c.ct_end && c.ct < self.ct.count {
            let r = self.ct.read(w, c.ct)?;
            c.ct += 1;
            c.ct_end += r >> 32;
            c.offset = if self.signed { r as i32 as i64 } else { r as u32 as i64 };
        }
        let key = self.keys.count == 0 || (c.key < self.keys.count && self.keys.read(w, c.key)? == c.i + 1);
        if key {
            c.key += 1
        }
        let many = if self.values { c.left.min(c.until - c.i).min(self.sizes.count - c.i).min(VALUES) } else { 1 };
        let n = if self.size == 0 { self.sizes.read(w, c.i)? } else { self.size * many };
        let at = c.at;
        if n > MAX as u64 || at > w.end || n > w.end - at {
            return Err(BAD);
        }
        let dts = us(c.clock, self.scale).saturating_sub(self.start);
        let pts = dts.saturating_add(c.offset * 1_000_000 / self.scale as i64);
        let next = c.clock.saturating_add(c.delta * many);
        let duration = us(next, self.scale) - us(c.clock, self.scale);
        c.i += many;
        c.at += n;
        c.left -= many;
        c.clock = next;
        Ok(Some((Packet { track: self.id, pts, dts, duration, key }, at, n)))
    }
}
pub struct Reader(Vec<TrackIndex>);
impl Reader {
    pub fn next(&mut self, w: &mut Input<impl Source>, out: &mut Vec<u8>) -> Res<Option<Packet>> {
        let mut best = None;
        for (i, t) in self.0.iter().enumerate() {
            if t.c.i < t.sizes.count && w.wants(t.id) {
                let time = us(t.c.clock, t.scale).saturating_sub(t.start);
                if best.is_none_or(|(v, _)| time < v) {
                    best = Some((time, i))
                }
            }
        }
        let Some((_, i)) = best else { return Ok(None) };
        let (p, at, n) = self.0[i].advance(w)?.ok_or(BAD)?;
        w.copy(at, n, out)?;
        Ok(Some(p))
    }
    pub fn seek(&mut self, w: &mut Input<impl Source>, to: i64) -> Res<i64> {
        let mut target = 0;
        for t in self.0.iter_mut().filter(|t| t.video) {
            let i = t.sample(w, to)?.min(t.sizes.count - 1);
            // the whole picture at or before it; what is shown later than it is decoded may lie behind the place
            let mut k = t.key(w, i + 1)?;
            for n in 0..64 {
                let key = match (t.keys.count, k.checked_sub(1)) {
                    (0, _) => i.saturating_sub(n),
                    (_, Some(k)) => t.keys.read(w, k)?.max(1) - 1,
                    _ => 0,
                };
                t.jump(w, key)?;
                let before = t.c;
                let pts = t.advance(w)?.map_or(0, |p| p.0.pts);
                t.c = before;
                target = pts;
                if pts <= to || key == 0 {
                    break;
                }
                k = k.saturating_sub(1);
            }
        }
        for t in self.0.iter_mut().filter(|t| !t.video) {
            let i = t.sample(w, target)?;
            t.jump(w, i)?;
        }
        Ok(target)
    }
}
// ES descriptor, decoder configuration, then decoder-specific bytes.
fn esds(b: &[u8]) -> Res<(u8, core::ops::Range<usize>)> {
    let mut id = 0;
    let mut at = 4;
    for _ in 0..4 {
        let tag = *b.get(at).ok_or(BAD)?;
        at += 1;
        let mut len = 0;
        for _ in 0..4 {
            let n = *b.get(at).ok_or(BAD)?;
            at += 1;
            len = len * 128 + (n & 127) as usize;
            if n < 128 {
                break;
            }
        }
        let body = b.get(at..at + len).ok_or(BAD)?;
        match tag {
            3 => {
                let flags = *body.get(2).ok_or(BAD)?;
                at += 3;
                if flags & 128 != 0 {
                    at += 2
                }
                if flags & 64 != 0 {
                    at += 1 + *b.get(at).ok_or(BAD)? as usize
                }
                if flags & 32 != 0 {
                    at += 2
                }
            }
            4 => {
                id = *body.first().ok_or(BAD)?;
                at += 13;
                if len == 13 {
                    break;
                }
            }
            5 => return Ok((id, at..at + len)),
            _ => break,
        }
    }
    Ok((id, 0..0))
}
/// What stands behind the first lines of a description
fn detail(w: &mut Input<impl Source>, k: &[u8; 4], a: Atom, track: &mut Track, info: &mut Info) -> Res<()> {
    match k {
        b"avcC" | b"esds" => {
            if a.end - a.at > 65536 {
                return Err(Error::TooBig);
            }
            w.copy(a.at, a.end - a.at, &mut track.extra)?;
            if k == b"esds" {
                let (id, b) = esds(&track.extra)?;
                let n = b.len();
                track.extra.copy_within(b, 0);
                track.extra.truncate(n);
                track.kind = match id {
                    0x69 | 0x6b => Kind::Sound(Audio::Mp3),
                    0xa5 => Kind::Sound(Audio::Ac3),
                    0xa6 => Kind::Sound(Audio::Eac3),
                    0x60..=0x65 => Kind::Picture(Video::Mpeg2),
                    0x6a => Kind::Picture(Video::Mpeg1),
                    0x6c => Kind::Picture(Video::Mjpeg),
                    _ => track.kind,
                }
            }
        }
        // the order of the bytes of plain values
        b"enda" => {
            if let Some(f) = &mut track.pcm {
                f.big_endian = a.num(w, 0, 2)? == 0
            }
        }
        b"pasp" => {
            let x = a.num(w, 0, 4)? as u32;
            let y = a.num(w, 4, 4)? as u32;
            if x > 0 && y > 0 {
                info.sar = (x, y)
            }
        }
        b"st3d" => {
            info.stereo = match a.num(w, 4, 1)? {
                1 => Stereo::Stack(false),
                2 => Stereo::Side(false),
                _ => Stereo::Flat,
            }
        }
        _ => (),
    }
    Ok(())
}
/// The colours that stand in the description of pictures with so few bits, or those that every Macintosh had. Returns their bytes.
fn colours(w: &mut Input<impl Source>, entry: Atom, track: &mut Track) -> Res<u64> {
    let (Ok(depth), Ok(own)) = (entry.num(w, 82, 2), entry.num(w, 84, 2)) else { return Ok(0) };
    track.bits = depth.min(255) as u8;
    let grey = depth & 32 != 0;
    let depth = depth & 31;
    if !matches!(depth, 1 | 2 | 4 | 8) || grey && track.kind == Kind::Picture(Video::Cinepak) {
        return Ok(0);
    }
    track.bits = depth as u8;
    let mut size = 0;
    let mut list = alloc::vec![0; 1024];
    let mut set = |i: usize, c: [u8; 3]| {
        if let Some(to) = list.get_mut(4 * i..4 * i + 3) {
            to.copy_from_slice(&[c[2], c[1], c[0]]);
        }
    };
    let n = 1usize << depth;
    if own == 0 {
        let count = entry.num(w, 92, 2)? + 1;
        size = 8 + 8 * count;
        for i in 0..count.min(256) {
            let b = w.get(entry.at + 94 + 8 * i, 8)?;
            set(if b[0] == 0 { b[1] as usize } else { i as usize }, [b[2], b[4], b[6]]);
        }
    } else if grey && depth > 1 || depth < 4 {
        for i in 0..n {
            set(i, [255 - (255 * i / (n - 1)) as u8; 3]);
        }
    } else if depth == 4 {
        const FEW: [u32; 16] = [
            0xffffff, 0xfcf305, 0xff6402, 0xdd0806, 0xf20884, 0x4600a5, 0x0000d4, 0x02abea, 0x1fb714, 0x006411,
            0x562c05, 0x90713a, 0xc0c0c0, 0x808080, 0x404040, 0,
        ];
        FEW.iter().enumerate().for_each(|(i, c)| set(i, [(c >> 16) as u8, (c >> 8) as u8, *c as u8]));
    } else {
        // six steps of each, then ten more of red, green, blue and grey, and black
        for i in 0..215 {
            set(i, [i / 36, i / 6 % 6, i % 6].map(|k| 255 - 51 * k as u8));
        }
        for (i, k) in (1..16u8).rev().filter(|k| k % 3 != 0).enumerate() {
            let on = |c: u8, all: u8| if c == all || all == 3 { 17 * k } else { 0 };
            (0..4).for_each(|all| set(215 + 10 * all as usize + i, [on(0, all), on(1, all), on(2, all)]));
        }
    }
    track.extra = list;
    Ok(size)
}
pub fn open(w: &mut Input<impl Source>, info: &mut Info) -> Res<Reader> {
    let root = Atom { at: 0, end: w.end };
    let mut moov = root.find(w, b"moov")?;
    let packed = moov.find(w, b"cmov")?.find(w, b"cmvd")?;
    if packed.at != 0 {
        // QuickTime of 1999 to 2003 packed all but the pictures: it goes on behind the end of the file, unpacked
        let mut b = Vec::new();
        w.copy(packed.at + 4, packed.end - packed.at - 4, &mut b)?;
        w.tail = ft_image::zlib(&b, MAX)?;
        let at = w.end;
        w.end += w.tail.len() as u64;
        moov = Atom { at, end: w.end }.find(w, b"moov")?;
    }
    let mut list = Vec::new();
    let mv = moov.find(w, b"mvhd")?;
    let movie_scale = if mv.at != 0 {
        let v = mv.num(w, 0, 1)?;
        mv.num(w, if v == 1 { 20 } else { 12 }, 4)? as u32
    } else {
        1000
    };
    moov.children(w, |w, tag, tr| {
        if &tag != b"trak" {
            return Ok(());
        }
        let md = tr.find(w, b"mdia")?;
        let mh = md.find(w, b"mdhd")?;
        let st = md.find(w, b"minf")?.find(w, b"stbl")?;
        let sd = st.find(w, b"stsd")?;
        if sd.at == 0 {
            return Ok(());
        }
        let at = sd.at + 8;
        let entry = Atom { at, end: sd.end.min(at + w.num(at, 4)?) };
        let sounds = md.find(w, b"hdlr")?.num(w, 8, 4).is_ok_and(|n| n == be(b"soun"));
        let mut four = [0; 4];
        four.copy_from_slice(w.get(at + 4, 4)?);
        let lent =
            [b"QDM2", b"QDMC", b"ima4", b"MAC3", b"MAC6", b"alac", b"Qclp", b"agsm", b"ms\0\x02", b"ms\0\x11", b"dtsc"];
        let kind = match &four {
            b"avc1" | b"avc3" => Kind::Picture(Video::H264),
            b"mp4v" => Kind::Picture(Video::Mpeg4),
            b"s263" | b"h263" => Kind::Picture(Video::H263),
            b"mp4a" => Kind::Sound(Audio::Aac),
            b"ac-3" => Kind::Sound(Audio::Ac3),
            b"ec-3" => Kind::Sound(Audio::Eac3),
            b".mp3" => Kind::Sound(Audio::Mp3),
            b"samr" => Kind::Sound(Audio::AmrNb),
            b"sawb" => Kind::Sound(Audio::AmrWb),
            b"sowt" | b"twos" | b"raw " | b"in24" | b"in32" | b"fl32" | b"fl64" | b"ulaw" | b"alaw" | b"lpcm" => {
                Kind::Sound(Audio::Pcm)
            }
            b"tx3g" | b"text" => Kind::Words(Subtitle::Tx3g),
            b"wvtt" => Kind::Words(Subtitle::Vtt),
            _ if sounds && lent.contains(&&four) && info.sounds().next().is_none() => Kind::Sound(Audio::Adpcm),
            _ if sounds => Kind::Mute,
            _ => match Video::named(four) {
                Some(v) => Kind::Picture(v),
                None => return Ok(()),
            },
        };
        let video = matches!(kind, Kind::Picture(_));
        if video && info.video().is_some() {
            return Ok(());
        }
        let mut track = Track::new(list.len() as u64, kind);
        let v = mh.num(w, 0, 1)?;
        let off = if v == 1 { 20 } else { 12 };
        let scale = mh.num(w, off, 4)? as u32;
        if scale == 0 {
            return Err(BAD);
        }
        let lang = mh.num(w, off + if v == 1 { 12 } else { 8 }, 2).unwrap_or(0);
        for i in [10, 5, 0] {
            let c = ((lang >> i) & 31) as u8;
            if (1..=26).contains(&c) {
                track.language.push((96 + c) as char)
            }
        }
        let edits = tr.find(w, b"edts")?.find(w, b"elst")?;
        let mut start = 0i64;
        if edits.at != 0 {
            let n = if edits.num(w, 0, 1)? == 1 { 8 } else { 4 };
            for i in 0..edits.num(w, 4, 4)?.min(2) {
                let p = 8 + i * (2 * n + 4);
                let pos = edits.num(w, p + n, n as usize)?;
                let value = if n == 4 { pos as i32 as i64 } else { pos as i64 };
                if value >= 0 {
                    start = start.saturating_add(us(value as u64, scale));
                    break;
                }
                start = start.saturating_sub(us(edits.num(w, p, n as usize)?, movie_scale));
            }
        }
        let child = match kind {
            Kind::Picture(_) => {
                info.width = entry.num(w, 32, 2)? as u16;
                info.height = entry.num(w, 34, 2)? as u16;
                if kind == Kind::Picture(Video::Svq3) {
                    // the decoder looks for its own piece in there
                    w.copy(at + 86, (entry.end - at).saturating_sub(86).min(4096), &mut track.extra)?;
                }
                86 + colours(w, entry, &mut track)?
            }
            Kind::Sound(codec) => {
                track.rate = entry.num(w, 32, 2)? as u32;
                track.channels = entry.num(w, 24, 2)? as u16;
                if codec == Audio::Adpcm {
                    track.lend(codec);
                }
                let version = entry.num(w, 16, 2)?;
                let bytes = entry.num(w, 26, 2)?.div_ceil(8).min(9) as u8;
                match (codec, &four) {
                    // what phones record: one channel, whatever else is written there
                    (Audio::AmrNb, _) => (track.rate, track.channels) = (8000, 1),
                    (Audio::AmrWb, _) => (track.rate, track.channels) = (16000, 1),
                    (_, b"raw ") if bytes == 1 => track.plain(pcm::Kind::Unsigned, 1, false),
                    (_, b"raw " | b"twos") => track.plain(pcm::Kind::Int, bytes, true),
                    (_, b"in24") => track.plain(pcm::Kind::Int, 3, true),
                    (_, b"in32") => track.plain(pcm::Kind::Int, 4, true),
                    (_, b"fl32") => track.plain(pcm::Kind::Float, 4, true),
                    (_, b"fl64") => track.plain(pcm::Kind::Float, 8, true),
                    (_, b"sowt") => track.plain(pcm::Kind::Int, bytes, false),
                    (_, b"ulaw") => track.plain(pcm::Kind::MuLaw, 1, false),
                    (_, b"alaw") => track.plain(pcm::Kind::ALaw, 1, false),
                    (_, b"lpcm") if version == 2 => {
                        // the long description: the rate as a fraction, and flags for fractions and for the order of bytes
                        track.rate = f64::from_bits(entry.num(w, 40, 8)?) as u32;
                        track.channels = entry.num(w, 48, 4)?.min(9) as u16;
                        let (bytes, flags) = (entry.num(w, 56, 4)?.div_ceil(8).min(9) as u8, entry.num(w, 60, 4)?);
                        let kind = if flags & 1 != 0 { pcm::Kind::Float } else { pcm::Kind::Int };
                        track.plain(kind, bytes, flags & 2 != 0)
                    }
                    (_, b"lpcm") => track.kind = Kind::Mute,
                    _ => {}
                }
                match version {
                    1 => 52,
                    2 => 72,
                    _ => 36,
                }
            }
            _ => 0,
        };
        if child != 0 {
            Atom { at: at + child, end: entry.end }.children(w, |w, k, a| match &k {
                // QuickTime puts what describes the sound into one more box
                b"wave" => a.children(w, |w, k, a| detail(w, &k, a, &mut track, info)),
                _ => detail(w, &k, a, &mut track, info),
            })?;
        }
        if track.kind == Kind::Mute || track.lent {
            return info.add(track).map(|_| ());
        }
        let sz = st.find(w, b"stsz")?;
        let mut size = sz.num(w, 4, 4)?;
        let values = track.pcm.is_some();
        if let Some(f) = track.pcm {
            // old files say 1 there, whatever a value is
            size = f.bytes as u64 * f.channels as u64;
        }
        let sizes = Atom { at: sz.at + 4, end: sz.end }.table(w, if size == 0 { 4 } else { 0 })?;
        if sizes.count == 0 {
            return Err(Error::Unsupported("fragmented MP4"));
        }
        let co = st.find(w, b"co64")?;
        let chunks = if co.at != 0 { co.table(w, 8)? } else { st.find(w, b"stco")?.table(w, 4)? };
        let times = st.find(w, b"stts")?.table(w, 8)?;
        let ct = st.find(w, b"ctts")?;
        if video {
            let span = mh.num(w, off + 4, if v == 1 { 8 } else { 4 })?;
            let tk = tr.find(w, b"tkhd")?;
            info.duration = if tk.at != 0 && movie_scale > 0 {
                let long = tk.num(w, 0, 1)? == 1;
                us(tk.num(w, if long { 28 } else { 20 }, if long { 8 } else { 4 })?, movie_scale)
            } else {
                us(span, scale)
            };
            info.fps = pace(w, &times, scale)?;
        }
        let id = info.add(track)?;
        list.try_reserve(1).map_err(|_| Error::NoMemory)?;
        list.push(TrackIndex {
            id,
            video,
            scale,
            start,
            size,
            sizes,
            chunks,
            sc: st.find(w, b"stsc")?.table(w, 12)?,
            times,
            ct: ct.table(w, 8)?,
            values,
            signed: ct.at != 0 && ct.num(w, 0, 1)? == 1,
            keys: st.find(w, b"stss")?.table(w, 4)?,
            c: Cursor::default(),
            marks: Default::default(),
        });
        Ok(())
    })?;
    Ok(Reader(list))
}
