// SPDX-License-Identifier: MIT
use super::*;
#[derive(Clone, Copy, Default)]
struct Timing {
    scale: u32,
    rate: u32,
    unit: u32,
}
#[derive(Clone, Copy, Default)]
struct Pos {
    at: u64,
    end: u64,
    count: [u64; 12],
}
pub struct Reader {
    start: Pos,
    pos: Pos,
    time: [Timing; 12],
    keys: Vec<(i64, Pos)>,
    list: List,
}
/// `idx1`: where the chunks are. It is read as far as somebody has asked for.
#[derive(Clone, Copy, Default)]
enum List {
    #[default]
    Unread,
    /// The next entry, the end of them, what their places count from, and the chunks so far
    At(u64, u64, u64, [u64; 12]),
    Done,
}
fn chunk(w: &mut Input<impl Source>, p: u64, end: u64) -> Res<([u8; 4], u64, u64)> {
    let b = w.get(p, 8)?;
    let mut n = le(&b[4..]) as u64;
    if &b[..4] == b"LIST" && p + 8 + n > w.end && p + 12 <= w.end && w.get(p + 8, 4)? == b"movi" {
        // a copy that was broken off ends where the file ends
        n = w.end - p - 8;
    }
    let b = w.get(p, 8)?;
    if p + 8 + n > end {
        return Err(Error::Short);
    }
    Ok(([b[0], b[1], b[2], b[3]], p + 8, p + 8 + n))
}
fn stream(w: &mut Input<impl Source>, info: &mut Info, id: u64, mut p: u64, end: u64, r: &mut Reader) -> Res<()> {
    let mut timing = Timing::default();
    let mut video = false;
    let mut xan = false;
    let mut len = 0;
    while p + 8 <= end {
        let (tag, a, e) = chunk(w, p, end)?;
        p = e + (e & 1);
        match &tag {
            b"strh" if e - a >= 48 => {
                let b = w.get(a, 48)?;
                video = &b[..4] == b"vids";
                xan = &b[4..8] == b"Axan";
                if !video && &b[..4] != b"auds" {
                    break;
                }
                timing = Timing { scale: le(&b[20..24]), rate: le(&b[24..28]), unit: le(&b[44..48]) };
                len = le(&b[32..36]);
            }
            b"strf" if timing.rate > 0 && timing.scale > 0 => {
                let mut t = if video && e - a >= 40 {
                    let b = w.get(a, 40)?;
                    let Some(v) = Video::named([b[16], b[17], b[18], b[19]]) else { break };
                    let width = le(&b[4..8]).try_into().map_err(|_| BAD)?;
                    // upside down is said with a minus, and means nothing here
                    let height: u16 = (le(&b[8..12]) as i32).unsigned_abs().try_into().map_err(|_| BAD)?;
                    if info.video().is_some() {
                        // this console's own films with depth: the right eye has a stream for itself
                        let same = (width, height) == (info.width, info.height) && height.is_multiple_of(8);
                        if info.video() != Some(v) || !v.alone() || !same || info.other.is_some() {
                            break;
                        }
                        info.other = Some(info.tracks.len());
                    }
                    (info.width, info.height) = (width, height);
                    if (v, width, height) == (Video::Mjpeg, 480, 240) {
                        // as wide as the upper screen, but with more points
                        info.sar = (5, 6);
                    }
                    info.fps = (timing.rate, timing.scale);
                    info.duration = us(len as u64 * timing.scale as u64, timing.rate);
                    timing.unit = 0;
                    let mut t = Track::new(id, Kind::Picture(v));
                    t.bits = b[14];
                    t.letters([b[16], b[17], b[18], b[19]]);
                    t
                } else if !video && e - a >= 16 {
                    let all = w.get(a, (e - a).min(4096) as usize)?.to_vec();
                    let b = &all[..all.len().min(26)];
                    let mut t = Track::new(id, Kind::Mute);
                    t.channels = le(&b[2..4]) as u16;
                    t.rate = le(&b[4..8]);
                    let (block, bytes) = (le(&b[12..14]) as u16, le(&b[14..16]).div_ceil(8).min(9) as u8);
                    // the long form has the real number further behind
                    let form = match le(&b[..2]) {
                        0xfffe if b.len() == 26 => le(&b[24..]),
                        n => n,
                    };
                    match form {
                        // Wing Commander declares PCM in strf. Only the handler in strh tells the truth.
                        _ if xan => {
                            if let Ok(sound) =
                                ft_media::film::rare(ft_media::film::Rare::Xan, t.rate, t.channels as u32, 8, &[])
                            {
                                t.own(sound);
                            }
                        }
                        1 => t.plain(if bytes == 1 { pcm::Kind::Unsigned } else { pcm::Kind::Int }, bytes, false),
                        3 => t.plain(pcm::Kind::Float, bytes, false),
                        6 => t.plain(pcm::Kind::ALaw, 1, false),
                        7 => t.plain(pcm::Kind::MuLaw, 1, false),
                        2 | 0x11 if block > 0 && (1..=2).contains(&t.channels) => {
                            t.blocks = Some((form == 2, block));
                            t.plain(pcm::Kind::Int, 2, false)
                        }
                        0x55 | 0x50 => t.kind = Kind::Sound(Audio::Mp3),
                        0x2000 => t.kind = Kind::Sound(Audio::Ac3),
                        0xff if e - a > 18 && e - a <= 82 => {
                            t.kind = Kind::Sound(Audio::Aac);
                            w.copy(a + 18, e - a - 18, &mut t.extra)?
                        }
                        _ => {
                            // everything else that a decoder of songs knows
                            if let Ok(own) = ft_media::film::windows(&all) {
                                t.own(own)
                            }
                        }
                    }
                    t
                } else {
                    break;
                };
                if video && e - a > 40 && e - a <= 65576 {
                    w.copy(a + 40, e - a - 40, &mut t.extra)?
                }
                let index = info.add(t)?;
                r.time[index] = timing;
                break;
            }
            _ => (),
        }
    }
    Ok(())
}
pub fn open(w: &mut Input<impl Source>, info: &mut Info) -> Res<Reader> {
    if w.get(8, 4)? != b"AVI " {
        return Err(BAD);
    }
    let mut r = Reader {
        start: Pos::default(),
        pos: Pos::default(),
        time: Default::default(),
        keys: Vec::new(),
        list: List::Unread,
    };
    let mut p = 12;
    let mut id = 0;
    while p + 8 <= w.end {
        let (tag, a, e) = chunk(w, p, w.end)?;
        p = e + (e & 1);
        if &tag != b"LIST" || e - a < 4 {
            continue;
        }
        match w.get(a, 4)? {
            b"hdrl" => p = a + 4,
            b"strl" => {
                stream(w, info, id, a + 4, e, &mut r)?;
                id += 1
            }
            b"movi" => {
                r.start.at = a + 4;
                r.start.end = e;
                r.pos = r.start;
                if info.video() == Some(Video::TrueMotion1) {
                    // In 24-bit mode DUCK counts pairs of bytes. The header inside the first
                    // picture tells whether 288 in strf really means 144 dots.
                    for _ in 0..64 {
                        let Some((packet, pos)) = r.read(w, info, None)? else { break };
                        if matches!(info.tracks[packet.track].kind, Kind::Picture(Video::TrueMotion1)) {
                            let b = w.get(pos.at + 8, 9)?;
                            let dim = |k: usize| u16::from_le_bytes([b[k] ^ b[k + 1], b[k + 1] ^ b[k + 2]]);
                            let half = matches!(b[1] ^ b[2], 10 | 12 | 14 | 16);
                            let (width, height) = (dim(6) >> u8::from(half), dim(4));
                            if width > 0 && height > 0 {
                                (info.width, info.height) = (width, height);
                            }
                            break;
                        }
                    }
                    r.pos = r.start;
                }
                // Some CamStudio files mark a tick every 5 ms and leave most ticks empty.
                // Keep those ticks for timestamps, but count only pictures in the load estimate.
                if info.video() == Some(Video::Cscd) && info.fps.0 as u64 > 60 * info.fps.1 as u64 {
                    let start = e + (e & 1);
                    if let Some(fps) = screen_rate(w, info, start) {
                        info.fps = fps;
                    }
                }
                return Ok(r);
            }
            _ => (),
        }
    }
    Err(BAD)
}
fn screen_rate(w: &mut Input<impl Source>, info: &Info, at: u64) -> Option<(u32, u32)> {
    let id = info.tracks.iter().find(|t| matches!(t.kind, Kind::Picture(Video::Cscd)))?.id;
    let h = w.get(at, 8).ok()?;
    if &h[..4] != b"idx1" {
        return None;
    }
    let n = le(&h[4..]) as usize;
    if n > PAGE || !n.is_multiple_of(16) {
        return None;
    }
    let (mut ticks, mut pictures) = (0u64, 0u64);
    for row in w.get(at + 8, n).ok()?.as_chunks::<16>().0 {
        if row[..2].iter().all(u8::is_ascii_digit)
            && ((row[0] - 48) * 10 + row[1] - 48) as u64 == id
            && &row[2..4] != b"pc"
        {
            ticks += 1;
            pictures += u64::from(le(&row[12..]) != 0);
        }
    }
    if pictures == 0 || ticks < 10 {
        return None;
    }
    let rate = (info.fps.0 as u64 * pictures).div_ceil(info.fps.1 as u64 * ticks);
    Some((rate.try_into().ok()?, 1))
}

impl Reader {
    fn key(&mut self, info: &Info, pts: i64, pos: Pos) -> Res<()> {
        let apart = (info.duration / 1000).max(2_000_000);
        if self.keys.len() < 2048 && self.keys.last().is_none_or(|(v, _)| pts.saturating_sub(*v) >= apart) {
            self.keys.try_reserve(1).map_err(|_| Error::NoMemory)?;
            self.keys.push((pts, pos))
        }
        Ok(())
    }
    /// Reads the list of the chunks until it is behind this time.
    fn index(&mut self, w: &mut Input<impl Source>, info: &Info, to: i64) -> Res<()> {
        if let List::Unread = self.list {
            self.list = List::Done;
            let at = self.start.end + (self.start.end & 1);
            if at + 24 > w.end || w.get(at, 4)? != b"idx1" {
                return Ok(());
            }
            let b = w.get(at, 24)?;
            let (tag, off) = ([b[8], b[9], b[10], b[11]], le(&b[16..20]) as u64);
            let end = (at + 8 + le(&b[4..8]) as u64).min(w.end);
            // the places count from the list of the chunks, or from the beginning of the file
            for base in [self.start.at - 4, 0] {
                if base + off + 8 <= w.end && w.get(base + off, 4)? == tag {
                    self.list = List::At(at + 8, end, base, [0; 12]);
                    break;
                }
            }
        }
        let List::At(mut at, end, base, mut count) = self.list else { return Ok(()) };
        let mut buf = Vec::new();
        while at + 16 <= end && self.keys.last().is_none_or(|k| k.0 <= to) {
            let n = (end - at).min(16 << 10) & !15;
            w.copy(at, n, &mut buf)?;
            at += n;
            for e in buf.as_chunks::<16>().0 {
                let id = (e[0].wrapping_sub(48) as u64) * 10 + e[1].wrapping_sub(48) as u64;
                let Some(i) = info.tracks.iter().position(|t| t.id == id) else { continue };
                if &e[2..4] == b"pc" {
                    continue;
                }
                let (t, len) = (self.time[i], le(&e[12..]) as u64);
                let whole = e[4] & 16 != 0 || matches!(info.tracks[i].kind, Kind::Sound(_));
                if whole && len > 0 && info.leads(w.want, i) {
                    let pos = Pos { at: base + le(&e[8..12]) as u64, end: self.start.end, count };
                    let pts = us(count[i].saturating_mul(t.scale as u64), t.rate);
                    if pos.at >= self.start.at && pos.at < self.start.end {
                        self.key(info, pts, pos)?;
                    }
                }
                count[i] += if t.unit == 0 { 1 } else { len / t.unit as u64 };
            }
        }
        self.list = if at + 16 <= end { List::At(at, end, base, count) } else { List::Done };
        Ok(())
    }
    fn read(
        &mut self,
        w: &mut Input<impl Source>,
        info: &Info,
        mut out: Option<&mut Vec<u8>>,
    ) -> Res<Option<(Packet, Pos)>> {
        while self.pos.at + 8 <= w.end {
            let saved = self.pos;
            // A broken optional index after movi is not a broken video frame.
            if saved.at >= saved.end && w.get(saved.at, 4)? != b"RIFF" {
                let n = le(w.get(saved.at + 4, 4)?) as u64;
                if saved.at + 8 + n > w.end {
                    return Ok(None);
                }
            }
            let (tag, a, e) = chunk(w, saved.at, w.end)?;
            self.pos.at = e + (e & 1);
            if (&tag == b"RIFF" || &tag == b"LIST") && e - a >= 4 {
                match w.get(a, 4)? {
                    b"rec " | b"AVIX" => self.pos.at = a + 4,
                    b"movi" => {
                        self.pos.at = a + 4;
                        self.pos.end = e
                    }
                    _ => (),
                }
                continue;
            }
            // "dc", "db" and "wb" are usual, but old programs wrote what they liked; "pc" changes the colours
            if a > saved.end || !tag[..2].iter().all(u8::is_ascii_digit) || &tag[2..] == b"pc" {
                continue;
            }
            let id = ((tag[0] - 48) * 10 + tag[1] - 48) as u64;
            let Some(i) = info.tracks.iter().position(|t| t.id == id) else { continue };
            let t = self.time[i];
            let n = e - a;
            let stamp = |count: u64| us(count.saturating_mul(t.scale as u64), t.rate);
            let pts = stamp(saved.count[i]);
            self.pos.count[i] += if t.unit == 0 { 1 } else { n / t.unit as u64 };
            if n == 0 {
                continue;
            }
            let b = w.get(a, n.min(512) as usize)?;
            let key = match info.tracks[i].kind {
                Kind::Picture(Video::Mpeg4) => b.windows(5).any(|x| x[..4] == [0, 0, 1, 182] && x[4] < 64),
                Kind::Picture(Video::H264) => b.windows(4).any(|x| x[..3] == [0, 0, 1] && x[3] & 31 == 5),
                Kind::Picture(Video::Divx3 | Video::Msmpeg4v2 | Video::Wmv1) => b[0] & 192 == 0,
                Kind::Picture(Video::Msmpeg4v1) => b.get(4).is_some_and(|v| v >> 1 & 3 == 0),
                Kind::Picture(Video::Wmv2 | Video::Vp3 | Video::Vp4 | Video::Vp5 | Video::Vp6) => b[0] & 128 == 0,
                Kind::Picture(Video::Indeo5) => b[0] >> 5 == 0,
                Kind::Picture(Video::Indeo4) => b.get(2).is_some_and(|v| v >> 2 & 7 < 2),
                Kind::Picture(Video::H263) => b.get(4).is_some_and(|v| v & 2 == 0),
                Kind::Picture(Video::Zmbv | Video::Cscd) => b[0] & 1 != 0,
                Kind::Picture(Video::Vp7 | Video::Vp8) => b[0] & 1 == 0,
                Kind::Picture(Video::Flv1) => tags::spark(b).is_some_and(|s| s.2),
                // for the others the list at the end of the file knows it
                Kind::Picture(v) => v.alone() || saved.count[i] == 0,
                _ => false,
            };
            let begins = key || matches!(info.tracks[i].kind, Kind::Sound(_));
            if begins && info.leads(w.want, i) {
                self.key(info, pts, saved)?;
            }
            if let Some(buf) = out.take().filter(|_| w.wants(i)) {
                w.copy(a, n, buf)?
            }
            return Ok(Some((
                Packet { track: i, pts, dts: pts, duration: stamp(self.pos.count[i]) - pts, key },
                saved,
            )));
        }
        Ok(None)
    }
    pub fn next(&mut self, w: &mut Input<impl Source>, info: &Info, out: &mut Vec<u8>) -> Res<Option<Packet>> {
        Ok(self.read(w, info, Some(out))?.map(|x| x.0))
    }
    pub fn seek(&mut self, w: &mut Input<impl Source>, info: &Info, to: i64) -> Res<i64> {
        self.index(w, info, to)?;
        let mut best = self.keys.iter().rev().find(|x| x.0 <= to).copied().unwrap_or((0, self.start));
        self.pos = best.1;
        while let Some((p, saved)) = self.read(w, info, None)? {
            if info.leads(w.want, p.track) {
                if p.pts > to {
                    break;
                }
                if p.key || matches!(info.tracks[p.track].kind, Kind::Sound(_)) {
                    best = (p.pts, saved)
                }
            }
        }
        self.pos = best.1;
        Ok(best.0)
    }
}
