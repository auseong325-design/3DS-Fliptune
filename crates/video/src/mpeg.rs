// SPDX-License-Identifier: MIT
//! Reassemble elementary streams across PES and card boundaries.
use super::*;
use ft_media::movie_audio_header as sound;
type Begins = fn(&[u8]) -> Option<usize>;
#[derive(Default)]
struct Stream {
    bytes: Vec<u8>,
    latest: i64,
    /// The time of the packet before, and the least time between two of them that a film can have
    last: Option<i64>,
    gap: Option<u64>,
    pts: Option<i64>,
    next: Option<(usize, i64)>,
    frames: u64,
    base: i64,
    scan: usize,
    seen: bool,
    key: bool,
    /// Read from the middle: everything is left out until something begins that has a time. Finds that beginning.
    late: Option<Begins>,
}
impl Stream {
    fn append(&mut self, mut b: &[u8], pts: Option<i64>) -> Res<()> {
        if let Some(begins) = self.late {
            let Some(at) = pts.and_then(|_| begins(b)) else { return Ok(()) };
            b = &b[at..];
            self.late = None;
        }
        if self.bytes.len() + b.len() > MAX {
            return Err(Error::TooBig);
        }
        if let Some(t) = pts {
            self.latest = self.latest.max(t);
            // Pictures that look ahead come in another order than they are seen: only some are neighbours.
            let gap = self.last.replace(t).map(|l| t.abs_diff(l)).filter(|g| (16_000..=100_000).contains(g));
            self.gap = self.gap.into_iter().chain(gap).min();
            if self.bytes.is_empty() {
                self.pts = Some(t)
            } else if self.next.is_none() {
                self.next = Some((self.bytes.len(), t))
            }
        }
        self.bytes.try_reserve(b.len()).map_err(|_| Error::NoMemory)?;
        self.bytes.extend_from_slice(b);
        Ok(())
    }
    fn take(&mut self, n: usize, out: &mut Vec<u8>, i: usize, num: u32, den: u32) -> Res<Packet> {
        fill(out, n)?;
        out.copy_from_slice(&self.bytes[..n]);
        self.bytes.drain(..n);
        if let Some(t) = self.pts.take() {
            self.frames = 0;
            self.base = t
        }
        if let Some((at, t)) = self.next.take() {
            if at <= n {
                self.pts = Some(t)
            } else {
                self.next = Some((at - n, t))
            }
        }
        let delta = us(self.frames.saturating_mul(den as u64), num);
        self.frames += 1;
        let pts = self.base.saturating_add(delta);
        let duration = us(self.frames.saturating_mul(den as u64), num) - delta;
        self.scan = 0;
        self.seen = false;
        Ok(Packet { track: i, pts, dts: pts, duration, key: core::mem::take(&mut self.key) })
    }
    fn video(&mut self, avc: bool, eof: bool) -> Option<usize> {
        let b = &self.bytes;
        while self.scan + 6 <= b.len() {
            let p = self.scan;
            self.scan += 1;
            if b[p..p + 3] != [0, 0, 1] {
                continue;
            }
            let k = b[p + 3];
            if avc {
                if k & 31 == 9 && self.seen {
                    self.scan = p;
                    return Some(p - usize::from(p > 0 && b[p - 1] == 0));
                }
                if matches!(k & 31, 1 | 5) {
                    self.seen = true;
                    self.key |= k & 31 == 5
                }
            } else {
                if self.seen && matches!(k, 0 | 0xb3 | 0xb8) {
                    self.scan = p;
                    return Some(p);
                }
                if k == 0 {
                    self.seen = true;
                    self.key = (b[p + 5] >> 3) & 7 == 1
                }
            }
        }
        if eof && self.seen {
            Some(b.len())
        } else {
            None
        }
    }
}
#[derive(Clone, Copy, Default)]
struct InputPos {
    p: u64,
    end: u64,
    stride: u64,
    a: u64,
    ae: u64,
    pids: [u16; 2],
}
#[derive(Default)]
pub struct Reader {
    start: InputPos,
    pos: InputPos,
    es: [Stream; 2],
    eof: bool,
    held: Option<(Packet, Vec<u8>)>,
    avc: bool,
}
fn clock(b: &[u8]) -> Res<i64> {
    if b.len() < 5 {
        return Err(BAD);
    }
    Ok((((b[0] as i64 & 14) << 29) | ((be(&b[1..3]) as i64 >> 1) << 15) | (be(&b[3..5]) as i64 >> 1)) * 100 / 9)
}
fn pes(b: &[u8]) -> Res<(usize, Option<i64>)> {
    let mut p = 6;
    if b.get(p).ok_or(BAD)? & 192 == 128 {
        if b.len() < 9 {
            return Err(BAD);
        }
        return Ok((9 + b[8] as usize, if b[7] & 128 != 0 { Some(clock(&b[9..])?) } else { None }));
    }
    while b.get(p) == Some(&255) {
        p += 1
    }
    if b.get(p).ok_or(BAD)? & 192 == 64 {
        p += 2
    }
    match b.get(p).ok_or(BAD)? >> 4 {
        2 => Ok((p + 5, Some(clock(&b[p..])?))),
        3 => Ok((p + 10, Some(clock(&b[p..])?))),
        _ => Ok((p + 1, None)),
    }
}
fn stream(id: u8) -> Option<usize> {
    match id {
        0xe0..=0xef => Some(0),
        0xc0..=0xdf => Some(1),
        _ => None,
    }
}
impl Reader {
    fn pump(&mut self, w: &mut Input<impl Source>) -> Res<()> {
        let pos = &mut self.pos;
        if pos.ae != 0 {
            let (at, end, i) = if pos.a < pos.ae && self.es[1].bytes.len() < 2048 {
                (&mut pos.a, pos.ae, 1)
            } else {
                (&mut pos.p, pos.end, 0)
            };
            let n = (end - *at).min(PAGE as u64) as usize;
            if n == 0 {
                self.eof = true;
                return Ok(());
            }
            self.es[i].append(w.get(*at, n)?, None)?;
            *at += n as u64;
            return Ok(());
        }
        if pos.p + 6 > pos.end {
            self.eof = true;
            return Ok(());
        }
        if pos.stride != 0 {
            if pos.p + 188 > pos.end {
                self.eof = true;
                return Ok(());
            }
            let b = w.get(pos.p, 188)?;
            pos.p += pos.stride;
            if b[0] != 71 {
                return Err(BAD);
            }
            if b[3] & 16 == 0 {
                return Ok(());
            }
            let pid = be(&b[1..3]) as u16 & 8191;
            let payload = b.get(if b[3] & 32 == 0 { 4 } else { 5 + b[4] as usize }..).ok_or(BAD)?;
            if b[1] & 64 != 0 {
                if !payload.starts_with(&[0, 0, 1]) || payload.len() < 6 {
                    return Ok(());
                }
                if let Some(i) = stream(payload[3]) {
                    if pos.pids[i] == 0 {
                        pos.pids[i] = pid
                    }
                    if pos.pids[i] == pid {
                        let (n, pts) = pes(payload)?;
                        self.es[i].append(payload.get(n..).ok_or(BAD)?, pts)?
                    }
                }
            } else if pid != 0 {
                if let Some(i) = pos.pids.iter().position(|&p| p == pid) {
                    self.es[i].append(payload, None)?
                }
            }
        } else {
            let b = w.get(pos.p, 6)?;
            if !b.starts_with(&[0, 0, 1]) || b[3] < 0xbb {
                pos.p += 1;
                return Ok(());
            }
            let n = be(&b[4..6]) + 6;
            let id = b[3];
            let p = pos.p;
            pos.p += n;
            if let Some(i) = stream(id) {
                let (head, pts) = pes(w.get(p, n.min(270) as usize)?)?;
                if head as u64 > n || pos.p > pos.end {
                    return Err(BAD);
                }
                let mut at = p + head as u64;
                while at < pos.p {
                    let m = (pos.p - at).min(PAGE as u64);
                    self.es[i].append(w.get(at, m as usize)?, if at == p + head as u64 { pts } else { None })?;
                    at += m
                }
            }
        }
        Ok(())
    }
    pub fn next(&mut self, w: &mut Input<impl Source>, info: &Info, out: &mut Vec<u8>) -> Res<Option<Packet>> {
        if let Some((p, b)) = self.held.take() {
            *out = b;
            return Ok(Some(p));
        }
        loop {
            if self.es[1].bytes.len() >= 8 {
                let Some((_, n, hz, _, frames)) = sound(&self.es[1].bytes) else {
                    // damaged, or begun in the middle: on with the next one
                    let a = &mut self.es[1];
                    let k = frame(&a.bytes[1..]).map_or(a.bytes.len() - 7, |k| k + 1);
                    a.bytes.drain(..k);
                    a.next = a.next.map(|(at, t)| (at.saturating_sub(k), t));
                    continue;
                };
                if n as usize <= self.es[1].bytes.len() && info.tracks.len() > 1 {
                    let a = &self.es[1];
                    let v = &self.es[0];
                    if self.pos.ae == 0
                        || v.bytes.is_empty() && self.eof
                        || us(a.frames * frames as u64, hz) <= us(v.frames * info.fps.1 as u64, info.fps.0)
                    {
                        return self.es[1].take(n as usize, out, 1, hz, frames).map(Some);
                    }
                }
            }
            if let Some(n) = self.es[0].video(self.avc, self.eof) {
                return self.es[0].take(n, out, 0, info.fps.0, info.fps.1).map(Some);
            }
            if self.eof {
                return Ok(None);
            }
            self.pump(w)?;
        }
    }
    pub fn seek(&mut self, w: &mut Input<impl Source>, info: &Info, to: i64) -> Res<i64> {
        if self.start.ae != 0 {
            if let Some(key) = self.listed(w, info, to) {
                return Ok(key);
            }
        } else {
            // a second before it, or as much earlier as it needs until a whole picture lies between
            for back in [1, 4, 16, 64] {
                let Some(at) = self.before(w, to - back * 1_000_000) else { break };
                if let Ok(key) = self.scan(w, info, at, to) {
                    return Ok(key);
                }
            }
        }
        self.scan(w, info, self.start.p, to)
    }
    /// Goes on from the last whole picture that is not after `to`. From the beginning of the film the first one is good as well.
    fn scan(&mut self, w: &mut Input<impl Source>, info: &Info, from: u64, to: i64) -> Res<i64> {
        let middle = from != self.start.p;
        let mut best = None;
        let mut b = Vec::new();
        for pass in 0..2 {
            self.begin(from);
            while let Some(p) = self.next(w, info, &mut b)? {
                if p.track == 0 && p.key {
                    if pass == 1 && Some(p.pts) == best {
                        self.held = Some((p, b));
                        return Ok(p.pts);
                    }
                    if pass == 1 {
                        continue;
                    }
                    if p.pts > to && (middle || best.is_some()) {
                        break;
                    }
                    best = Some(p.pts);
                    if p.pts >= to {
                        self.held = Some((p, b));
                        return Ok(p.pts);
                    }
                }
            }
            if best.is_none() {
                break;
            }
        }
        Err(BAD)
    }
    fn begin(&mut self, at: u64) {
        let pids = self.pos.pids;
        self.pos = InputPos { p: at, pids, ..self.start };
        self.es = Default::default();
        self.eof = false;
        self.held = None;
        if at != self.start.p && self.start.ae == 0 {
            self.es[0].late = Some(if self.avc { nal } else { picture });
            self.es[1].late = Some(frame);
        }
    }
    /// A place in the file whose pictures are not later than `t`, found by halving. `None`: the beginning is near enough.
    fn before(&self, w: &mut Input<impl Source>, t: i64) -> Option<u64> {
        let (first, step) = (self.start.p, self.start.stride.max(1));
        let (mut lo, mut hi) = (first, self.start.end);
        while hi.saturating_sub(lo) > 2 * PAGE as u64 {
            let mid = first + ((hi + lo) / 2 - first) / step * step;
            if self.stamp(w, mid).is_some_and(|s| s <= t) {
                lo = mid
            } else {
                hi = mid
            }
        }
        (lo > first).then_some(lo)
    }
    /// The first time that is written behind this place
    fn stamp(&self, w: &mut Input<impl Source>, at: u64) -> Option<i64> {
        let mut r = Reader { pos: self.pos, start: self.start, avc: self.avc, ..Default::default() };
        r.begin(at);
        while !r.eof && r.pos.p < at + 16 * PAGE as u64 {
            let p = r.pos.p;
            if r.pump(w).is_err() {
                // what looked like a head was something in the middle
                if r.start.stride != 0 {
                    return None;
                }
                r.pos.p = p + 1;
            }
            if r.es[0].late.is_none() {
                return r.es[0].pts;
            }
            r.es[1].bytes.clear();
        }
        None
    }
    /// DPG from the second edition on lists its whole pictures: number and place of each. Believed only if they are there.
    fn listed(&mut self, w: &mut Input<impl Source>, info: &Info, to: i64) -> Option<i64> {
        let head = w.get(20, 24).ok()?;
        let (first, at, long) = (le(&head[..4]), le(&head[16..20]) as u64, le(&head[20..]) as u64);
        let time = |n: u32| us(n as u64 * info.fps.1 as u64, info.fps.0);
        if first < 48 || long < 8 || long % 8 != 0 || at < 48 || at + long > w.end {
            return None;
        }
        let mut entry = |i: u64| w.get(at + 8 * i, 8).ok().map(|e| (le(&e[..4]), le(&e[4..])));
        let (mut lo, mut hi) = (0, long / 8);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if time(entry(mid)?.0) <= to {
                lo = mid
            } else {
                hi = mid
            }
        }
        let (n, place) = entry(lo)?;
        let p = self.start.p + place as u64;
        let b = w.get(p, 4).ok()?;
        if time(n) > to && n > 0 || p >= self.start.end || b[..3] != [0, 0, 1] || !matches!(b[3], 0xb3 | 0xb8) {
            return None;
        }
        // the sound has frames of one length, or of two that differ by one byte
        let mut sounds = None;
        if info.tracks.len() > 1 && self.start.ae > self.start.a + 8 {
            let (_, size, hz, _, each) = sound(w.get(self.start.a, 8).ok()?)?;
            const RATES: [u32; 19] =
                [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 192, 224, 256, 320, 384];
            let rate = RATES.into_iter().find(|r| (each / 8 * 1000 * r / hz.max(1)).abs_diff(size) < 2)? as u64;
            let count = time(n) as u64 * hz as u64 / (each.max(1) as u64 * 1_000_000);
            let near = self.start.a + count * (each as u64 / 8 * 1000 * rate) / hz.max(1) as u64;
            let near = near.saturating_sub(1).max(self.start.a);
            let some = (self.start.ae.saturating_sub(near)).min(4096) as usize;
            sounds = Some(match frame(w.get(near, some).ok()?) {
                Some(k) => (near + k as u64, count),
                None => (self.start.ae, count),
            });
        }
        self.begin(p);
        self.es[0].frames = n as u64;
        if let Some((a, count)) = sounds {
            (self.pos.a, self.es[1].frames) = (a, count);
        }
        Some(time(n))
    }
}
/// Where a picture begins in the middle of a stream: with the head of a row, of a group, or its own
fn picture(b: &[u8]) -> Option<usize> {
    b.windows(4).position(|x| x[..3] == [0, 0, 1] && matches!(x[3], 0 | 0xb3 | 0xb8))
}
fn nal(b: &[u8]) -> Option<usize> {
    b.windows(4).position(|x| x[..3] == [0, 0, 1] && matches!(x[3] & 31, 7 | 9))
}
/// Where a frame of sound begins: one that another one follows, as far as can be seen
fn frame(b: &[u8]) -> Option<usize> {
    (0..b.len()).find(|&i| {
        sound(&b[i..]).is_some_and(|h| {
            let next = b.get(i + h.1 as usize..).unwrap_or_default();
            if next.len() < 8 {
                i == 0
            } else {
                sound(next).is_some_and(|n| n.2 == h.2)
            }
        })
    })
}
pub fn open(w: &mut Input<impl Source>, info: &mut Info) -> Res<Reader> {
    let mut r = Reader::default();
    r.start.end = w.end;
    let h = w.get(0, 36)?;
    if h.starts_with(b"DPG") {
        let mut rate = le(&h[8..12]);
        if rate <= 60 {
            rate *= 256
        }
        if !(256..=15360).contains(&rate) {
            return Err(BAD);
        }
        info.fps = (rate, 256);
        info.duration = us(le(&h[4..8]) as u64 * 256, rate);
        r.start.a = le(&h[20..24]) as u64;
        r.start.ae = r.start.a + le(&h[24..28]) as u64;
        r.start.p = le(&h[28..32]) as u64;
        r.start.end = r.start.p + le(&h[32..36]) as u64;
        if r.start.ae == 0 {
            r.start.a = 1;
            r.start.ae = 1
        }
        if r.start.ae > w.end || r.start.end > w.end {
            return Err(BAD);
        }
    } else if h[0] == 71 {
        r.start.stride = 188
    } else if h[4] == 71 && !h.starts_with(&[0, 0, 1]) {
        r.start.p = 4;
        r.start.stride = 192
    }
    r.pos = r.start;
    for _ in 0..8192 {
        if r.eof || r.es[0].bytes.len() >= 65536 || r.es[0].bytes.len() >= 256 && r.es[1].bytes.len() >= 8 {
            break;
        }
        r.pump(w)?
    }
    let b = &r.es[0].bytes;
    let video = if let Some(p) = b.windows(4).position(|x| x == [0, 0, 1, 179]) {
        let a = b.get(p + 4..p + 8).ok_or(BAD)?;
        info.width = (be(&a[..2]) >> 4) as u16;
        info.height = (be(&a[1..3]) & 4095) as u16;
        if info.fps.0 == 0 {
            info.fps =
                *[(0, 1), (24000, 1001), (24, 1), (25, 1), (30000, 1001), (30, 1), (50, 1), (60000, 1001), (60, 1)]
                    .get((a[3] & 15) as usize)
                    .ok_or(BAD)?
        }
        if b.windows(5).any(|x| x[..4] == [0, 0, 1, 181] && x[4] >> 4 == 1) {
            Video::Mpeg2
        } else {
            Video::Mpeg1
        }
    } else {
        let p = b.windows(4).position(|x| x[..3] == [0, 0, 1] && x[3] & 31 == 7).ok_or(BAD)?;
        (info.width, info.height) = sps(&b[p + 4..])?;
        r.avc = true;
        info.fps = (25, 1);
        Video::H264
    };
    info.add(Track::new(0, Kind::Picture(video)))?;
    if let Some((codec, _, rate, channels, _)) = sound(&r.es[1].bytes) {
        let mut a = Track::new(1, Kind::Sound(codec));
        a.rate = rate;
        a.channels = channels as u16;
        info.add(a)?;
    }
    if r.start.ae == 0 {
        let first = r.es[0].pts.unwrap_or(0);
        let mut tail = Reader { pos: r.start, ..Default::default() };
        let skip = w.end.saturating_sub(256 * 1024);
        let stride = r.start.stride.max(1);
        tail.pos.p += skip / stride * stride;
        for _ in 0..8192 {
            if tail.eof {
                break;
            }
            if tail.pump(w).is_err() {
                break;
            }
        }
        if r.avc {
            if let Some(gap) = r.es[0].gap.into_iter().chain(tail.es[0].gap).min() {
                info.fps = (1_000_000, gap as u32)
            }
        }
        if tail.es[0].latest >= first {
            info.duration = tail.es[0].latest - first + us(info.fps.1 as u64, info.fps.0)
        }
    }
    Ok(r)
}
struct Bits<'a>(&'a [u8], usize);
impl Bits<'_> {
    fn get(&mut self, n: usize) -> Res<u32> {
        let mut x = 0;
        for _ in 0..n {
            x = x * 2 + ((*self.0.get(self.1 / 8).ok_or(BAD)? >> (7 - self.1 % 8)) & 1) as u32;
            self.1 += 1
        }
        Ok(x)
    }
    fn ue(&mut self) -> Res<u32> {
        let mut n = 0;
        while self.get(1)? == 0 {
            n += 1;
            if n > 16 {
                return Err(BAD);
            }
        }
        Ok((1 << n) - 1 + self.get(n)?)
    }
}
pub(super) fn sps(b: &[u8]) -> Res<(u16, u16)> {
    let mut data = [0; 256];
    let mut n = 0;
    for &x in b.iter().take(256) {
        if n >= 2 && data[n - 2..n] == [0, 0] && x == 3 {
            continue;
        }
        data[n] = x;
        n += 1
    }
    let mut r = Bits(&data[..n], 0);
    let profile = r.get(8)?;
    r.get(16)?;
    r.ue()?;
    if profile >= 100 && (r.ue()? != 1 || r.ue()? != 0 || r.ue()? != 0 || r.get(2)? & 1 != 0) {
        return Err(BAD);
    }
    r.ue()?;
    match r.ue()? {
        0 => {
            r.ue()?;
        }
        1 => {
            r.get(1)?;
            r.ue()?;
            r.ue()?;
            for _ in 0..r.ue()?.min(256) {
                r.ue()?;
            }
        }
        2 => (),
        _ => return Err(BAD),
    }
    r.ue()?;
    r.get(1)?;
    let mut w = (r.ue()? + 1) * 16;
    let mut h = (r.ue()? + 1) * 16;
    if r.get(1)? == 0 {
        return Err(Error::Unsupported("interlace"));
    }
    r.get(1)?;
    if r.get(1)? != 0 {
        w = w.checked_sub(2 * (r.ue()? + r.ue()?)).ok_or(BAD)?;
        h = h.checked_sub(2 * (r.ue()? + r.ue()?)).ok_or(BAD)?
    }
    Ok((w.try_into().map_err(|_| BAD)?, h.try_into().map_err(|_| BAD)?))
}
