// SPDX-License-Identifier: MIT
//! Films that are nothing but a row of packets: FLV, and IVF, which has only pictures.
use super::*;

const PICTURES: u8 = 9;
const SOUND: u8 = 8;
const NOTES: u8 = 18;

#[derive(Default)]
pub struct Reader {
    /// IVF: units of time in a second, and how many of them are one step
    step: Option<(u32, u32)>,
    start: u64,
    at: u64,
    span: i64,
    keys: Vec<(i64, u64)>,
}
struct Tag {
    kind: u8,
    time: i64,
    at: u64,
    end: u64,
}
/// A packet of FLV: what it is, its length, its time, and the length once more behind it
fn tag(b: &[u8], at: u64, end: u64) -> Option<Tag> {
    let n = be(&b[1..4]);
    let known = matches!(b[0], PICTURES | SOUND | NOTES) && b[8..11] == [0; 3] && at + 11 + n <= end;
    let ms = (b[7] as u64) << 24 | be(&b[4..7]);
    known.then(|| Tag { kind: b[0], time: ms as i32 as i64 * 1000, at: at + 11, end: at + 11 + n })
}
/// The packets that can be played: what stands before the data, by how much a picture is shown later, and whether it is whole
struct Part {
    kind: u8,
    skip: u64,
    pts: i64,
    dts: i64,
    key: bool,
    at: u64,
    end: u64,
}
impl Reader {
    /// The packet at this place, and where the next one is. `None` for one that carries neither pictures nor sound.
    fn part(&self, w: &mut Input<impl Source>, p: u64) -> Res<(Option<Part>, u64)> {
        if let Some((rate, scale)) = self.step {
            let b = w.get(p, 12)?;
            let (n, time) = (le(&b[..4]) as u64, le(&b[4..8]) as u64);
            let (at, pts) = (p + 12, us(time.saturating_mul(scale as u64), rate));
            if n == 0 || at + n > w.end {
                return Err(BAD);
            }
            let key = w.get(at, 1)?[0] & 1 == 0;
            return Ok((Some(Part { kind: PICTURES, skip: 0, pts, dts: pts, key, at, end: at + n }), at + n));
        }
        let end = w.end;
        let t = tag(w.get(p, 11)?, p, end).ok_or(BAD)?;
        let mut b = [0; 5];
        let n = (t.end - t.at).min(5) as usize;
        b[..n].copy_from_slice(w.get(t.at, n)?);
        // H.264 and AAC tell in a second byte whether it is their setup or a packet
        let (skip, late) = match (t.kind, b[0] & 15, b[0] >> 4) {
            (PICTURES, 7, _) if b[1] == 1 => (5, (be(&b[2..5]) << 40) as i64 >> 40),
            (PICTURES, 2 | 3, _) => (1, 0),
            // FlashSV2 needs the key flag on every packet to retain its DEFLATE dictionary.
            (PICTURES, 6, _) => (0, 0),
            // the second byte says how much of the edge is not shown
            (PICTURES, 4 | 5, _) => (2, 0),
            (SOUND, _, 10) if b[1] == 1 => (2, 0),
            (SOUND, _, 0..=6 | 14) => (1, 0),
            _ => return Ok((None, t.end + 4)),
        };
        let (pts, key) = (t.time + late * 1000, t.kind == PICTURES && b[0] >> 4 == 1);
        let part = Part { kind: t.kind, skip, pts, dts: t.time, key, at: t.at, end: t.end };
        Ok((Some(part).filter(|p| p.at + skip < p.end), t.end + 4))
    }
    pub fn next(&mut self, w: &mut Input<impl Source>, info: &Info, out: &mut Vec<u8>) -> Res<Option<Packet>> {
        while self.at < w.end {
            let here = self.at;
            let (part, next) = self.part(w, here)?;
            self.at = next;
            let Some(p) = part else { continue };
            let Some(track) = info.tracks.iter().position(|t| t.id == p.kind as u64) else { continue };
            if p.key {
                self.key(p.pts, here)?;
            }
            if w.wants(track) {
                w.copy(p.at + p.skip, p.end - p.at - p.skip, out)?;
            }
            let duration = if p.kind == PICTURES { self.span } else { 0 };
            return Ok(Some(Packet { track, pts: p.pts, dts: p.dts, duration, key: p.key }));
        }
        Ok(None)
    }
    fn key(&mut self, pts: i64, at: u64) -> Res<()> {
        if self.keys.len() < 4096 && self.keys.last().is_none_or(|k| pts - k.0 > 1_000_000 && at > k.1) {
            self.keys.try_reserve(1).map_err(|_| Error::NoMemory)?;
            self.keys.push((pts, at));
        }
        Ok(())
    }
    pub fn seek(&mut self, w: &mut Input<impl Source>, info: &Info, to: i64) -> Res<i64> {
        let lead = if info.leads(w.want, 0) { PICTURES } else { SOUND };
        let known = self.keys.iter().rev().find(|k| k.0 <= to).map_or(self.start, |k| k.1);
        if self.step.is_none() {
            // a second before it, or as much earlier as it needs until a whole picture lies between
            for back in [1, 4, 16, 64] {
                let at = self.before(w, known, to - back * 1_000_000);
                if at == known {
                    break;
                }
                if let Some(key) = self.scan(w, lead, at, to)? {
                    return Ok(key);
                }
            }
        }
        if let Some(key) = self.scan(w, lead, known, to)? {
            return Ok(key);
        }
        self.at = self.start;
        Ok(0)
    }
    /// Goes on from the last whole picture between this place and the time, or from the last packet of sound.
    fn scan(&mut self, w: &mut Input<impl Source>, lead: u8, from: u64, to: i64) -> Res<Option<i64>> {
        let (mut p, mut best) = (from, None);
        while p < w.end {
            // where the file is torn it ends
            let Ok((part, next)) = self.part(w, p) else { break };
            if let Some(part) = part.filter(|t| t.kind == lead) {
                if part.dts > to {
                    break;
                }
                if (part.key || lead == SOUND) && part.pts <= to {
                    best = Some((part.pts, p));
                }
            }
            p = next;
        }
        self.at = best.map_or(self.at, |b| b.1);
        Ok(best.map(|b| b.0))
    }
    /// A packet that is not later than this, found by halving
    fn before(&self, w: &mut Input<impl Source>, first: u64, t: i64) -> u64 {
        let (mut lo, mut hi) = (first, w.end);
        while hi - lo > 2 * PAGE as u64 {
            let mid = (lo + hi) / 2;
            match find(w, mid, hi) {
                Some((at, time)) if time <= t => lo = at,
                _ => hi = mid,
            }
        }
        lo
    }
}
/// The first packet of FLV behind a place in the middle: one that has its length on both sides
fn find(w: &mut Input<impl Source>, from: u64, to: u64) -> Option<(u64, i64)> {
    let mut b = Vec::new();
    let end = w.end;
    let mut p = from;
    while p + 11 < to {
        let n = (end - p).min(PAGE as u64);
        w.copy(p, n, &mut b).ok()?;
        for (i, head) in b.windows(11).enumerate() {
            let at = p + i as u64;
            let Some(t) = tag(head, at, end) else { continue };
            if w.num(t.end, 4).is_ok_and(|n| n == t.end - at) {
                return Some((at, t.time));
            }
        }
        p += n.max(11) - 10;
    }
    None
}
/// A number among the notes at the beginning of FLV
fn note(b: &[u8], name: &[u8]) -> Option<f64> {
    let at = b.windows(name.len() + 1).position(|x| x[..name.len()] == *name && x[name.len()] == 0)?;
    let v = b.get(at + name.len() + 1..at + name.len() + 9)?;
    Some(f64::from_bits(be(v))).filter(|v| v.is_finite() && *v > 0.0)
}
/// Size of a picture of Sorenson's H.263, and whether it is a whole one
pub fn spark(b: &[u8]) -> Option<(u16, u16, bool)> {
    let bits = |at: usize, n: usize| Some((be(b.get(at / 8..at / 8 + 4)?) << (32 + at % 8) >> (64 - n)) as u16);
    let (w, h, kind) = match bits(30, 3)? {
        0 => (bits(33, 8)?, bits(41, 8)?, 49),
        1 => (bits(33, 16)?, bits(49, 16)?, 65),
        2 => (352, 288, 33),
        3 => (176, 144, 33),
        4 => (128, 96, 33),
        5 => (320, 240, 33),
        6 => (160, 120, 33),
        _ => return None,
    };
    Some((w, h, bits(kind, 2)? == 0))
}
/// Size of a whole picture of VP6; `edge` is what of the last blocks is not shown
pub fn vp6(b: &[u8], edge: u8) -> Option<(u16, u16)> {
    let two = b[0] & 1 != 0 || b.get(1)? & 6 == 0;
    let b = b.get(if two { 4 } else { 2 }..)?;
    let side = |n: u8, edge: u8| (n as u16 * 16).checked_sub(edge as u16);
    Some((side(*b.get(1)?, edge >> 4)?, side(*b.first()?, edge & 15)?))
}
pub fn open(w: &mut Input<impl Source>, info: &mut Info) -> Res<Reader> {
    let mut r = Reader { span: 40_000, ..Reader::default() };
    let b = w.get(0, 32)?;
    if b.starts_with(b"DKIF") {
        if &b[8..12] != b"VP80" {
            return Err(Error::Unsupported("video"));
        }
        (info.width, info.height) = (le(&b[12..14]) as u16, le(&b[14..16]) as u16);
        let (rate, scale, count) = (le(&b[16..20]), le(&b[20..24]), le(&b[24..28]));
        if rate == 0 || scale == 0 {
            return Err(BAD);
        }
        // some write how fine their times are, not how many pictures there are
        if rate / scale <= 120 {
            info.fps = (rate, scale);
            info.duration = us(count as u64 * scale as u64, rate);
            r.span = us(scale as u64, rate);
        }
        (r.start, r.step) = (le(&b[6..8]).max(32) as u64, Some((rate, scale)));
        r.at = r.start;
        info.add(Track::new(PICTURES as u64, Kind::Picture(Video::Vp8)))?;
        return Ok(r);
    }
    let both = b[4] & 4 != 0;
    r.start = be(&b[5..9]).max(9) + 4;
    let (mut p, mut pictures, mut sound) = (r.start, None, None);
    let mut size = None;
    for _ in 0..400 {
        if p + 11 > w.end || pictures.is_some() && (sound.is_some() || !both) {
            break;
        }
        let end = w.end;
        let t = tag(w.get(p, 11)?, p, end).ok_or(BAD)?;
        p = t.end + 4;
        let mut b = Vec::new();
        w.copy(t.at, (t.end - t.at).min(PAGE as u64), &mut b)?;
        match t.kind {
            NOTES => {
                info.duration = note(&b, b"duration").map_or(0, |s| (s * 1e6) as i64);
                if let Some(fps) = note(&b, b"framerate").filter(|f| (1.0..=240.0).contains(f)) {
                    info.fps = ((fps * 1000.0) as u32, 1000);
                    r.span = (1e6 / fps) as i64;
                }
                size = note(&b, b"width").zip(note(&b, b"height")).map(|(w, h)| (w as u16, h as u16));
            }
            PICTURES if pictures.is_none() && b.len() > 9 => {
                let (video, from) = match b[0] & 15 {
                    7 if b[1] == 0 => (Video::H264, 5),
                    2 => (Video::Flv1, 1),
                    3 => (Video::FlashSv, 1),
                    6 => (Video::FlashSv2, 1),
                    4 => (Video::Vp6f, 2),
                    5 => (Video::Vp6a, 5),
                    _ => return Err(Error::Unsupported("video")),
                };
                let mut t = Track::new(PICTURES as u64, Kind::Picture(video));
                let own = match video {
                    Video::H264 => {
                        t.extra.extend_from_slice(&b[from..]);
                        b.get(from + 9..).and_then(|b| mpeg::sps(b).ok())
                    }
                    Video::FlashSv | Video::FlashSv2 => {
                        Some(((be(&b[1..3]) & 4095) as u16, (be(&b[3..5]) & 4095) as u16))
                    }
                    Video::Flv1 => spark(&b[from..]).map(|s| (s.0, s.1)),
                    _ => {
                        t.extra.push(b[1]);
                        vp6(&b[from..], b[1])
                    }
                };
                (info.width, info.height) = own.or(size).ok_or(BAD)?;
                pictures = Some(t);
            }
            SOUND if sound.is_none() && b.len() > 2 => {
                let f = b[0];
                let mut t = Track::new(SOUND as u64, Kind::Mute);
                (t.rate, t.channels) = (5512 << (f >> 2 & 3), 1 + (f & 1) as u16);
                match f >> 4 {
                    10 if b[1] == 0 && b.len() > 3 => {
                        if let Some(setup) = ft_media::aac(&b[2..]) {
                            t.kind = Kind::Sound(Audio::Aac);
                            (t.rate, t.channels) = setup;
                            t.extra.extend_from_slice(&b[2..]);
                        }
                    }
                    10 => continue,
                    2 | 14 => {
                        t.kind = Kind::Sound(Audio::Mp3);
                        if let Some((_, _, rate, channels, _)) = ft_media::movie_audio_header(&b[1..]) {
                            (t.rate, t.channels) = (rate, channels as u16);
                        }
                    }
                    0 | 3 => {
                        t.plain(if f & 2 == 0 { pcm::Kind::Unsigned } else { pcm::Kind::Int }, 1 + (f >> 1 & 1), false)
                    }
                    kind => {
                        if let Ok(s) = ft_media::film::flash(kind, t.channels == 2, t.rate) {
                            t.own(s)
                        }
                    }
                }
                sound = Some(t);
            }
            _ => {}
        }
    }
    info.add(pictures.ok_or(Error::Unsupported("video"))?)?;
    if let Some(t) = sound {
        info.add(t)?;
    }
    if info.duration == 0 && w.end > 15 {
        // the last packet tells how long it is
        let n = w.num(w.end - 4, 4)?;
        if let Some(p) = (w.end - 4).checked_sub(n).filter(|p| p + 11 <= w.end) {
            let end = w.end;
            info.duration = tag(w.get(p, 11)?, p, end).map_or(0, |t| t.time + r.span);
        }
    }
    r.at = r.start;
    Ok(r)
}
