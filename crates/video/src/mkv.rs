// SPDX-License-Identifier: MIT
use super::*;
#[derive(Default, Copy, Clone)]
struct Node {
    tag: u64,
    p: u64,
    end: u64,
}
fn vint(w: &mut Input<impl Source>, p: &mut u64, id: bool) -> Res<u64> {
    let n = w.get(*p, 1)?[0].leading_zeros() + 1;
    if n > 8 || id && n > 4 {
        return Err(BAD);
    }
    let x = w.num(*p, n as usize)?;
    *p += n as u64;
    Ok(if id { x } else { x & ((1u64 << (7 * n)) - 1) })
}
fn node(w: &mut Input<impl Source>, p: &mut u64, end: u64) -> Res<Node> {
    let tag = vint(w, p, true)?;
    let start = *p;
    let size = vint(w, p, false)?;
    let n = if size == (1u64 << (7 * (*p - start))) - 1 { end } else { *p + size };
    if n > end || n < *p {
        return Err(BAD);
    }
    let a = Node { tag, p: *p, end: n };
    *p = n;
    Ok(a)
}
impl Node {
    fn num(self, w: &mut Input<impl Source>) -> Res<u64> {
        if self.end - self.p > 8 {
            return Err(BAD);
        }
        w.num(self.p, (self.end - self.p) as usize)
    }
    fn real(self, w: &mut Input<impl Source>) -> Res<f64> {
        let bits = self.num(w)?;
        match self.end - self.p {
            4 => Ok(f32::from_bits(bits as u32) as f64),
            8 => Ok(f64::from_bits(bits)),
            _ => Err(BAD),
        }
    }
    fn find(self, w: &mut Input<impl Source>, k: u64) -> Res<Self> {
        let mut p = self.p;
        for _ in 0..4096 {
            if p >= self.end {
                return Ok(Self::default());
            }
            let a = node(w, &mut p, self.end)?;
            if a.tag == k {
                return Ok(a);
            }
        }
        Err(Error::TooBig)
    }
    fn value(self, w: &mut Input<impl Source>, k: u64) -> Res<u64> {
        self.find(w, k)?.num(w)
    }
}
/// How the packets of a track were made smaller
#[derive(Default)]
enum Packed {
    #[default]
    No,
    /// All of them begin with this, and it is left out.
    Front(Vec<u8>),
    Zlib,
}
impl Packed {
    fn read(w: &mut Input<impl Source>, all: Node) -> Res<Self> {
        let mut packed = Self::No;
        let mut p = all.p;
        while p < all.end {
            let one = node(w, &mut p, all.end)?;
            let scope = one.find(w, 0x5032)?;
            if one.tag != 0x6240 || scope.p != 0 && scope.num(w)? & 1 == 0 {
                continue;
            }
            let how = one.find(w, 0x5034)?;
            let front = how.find(w, 0x4255)?;
            packed = match (how.p, how.value(w, 0x4254)?) {
                (1.., 3) => {
                    let mut b = Vec::new();
                    w.copy(front.p, (front.end - front.p).min(256), &mut b)?;
                    Self::Front(b)
                }
                (1.., 0) => Self::Zlib,
                _ => return Err(Error::Unsupported("packed Matroska")),
            };
        }
        Ok(packed)
    }
    fn open(&self, b: &mut Vec<u8>) -> Res<()> {
        match self {
            Self::No => {}
            Self::Front(front) => {
                b.try_reserve(front.len()).map_err(|_| Error::NoMemory)?;
                b.splice(0..0, front.iter().copied());
            }
            // a packet that is damaged is lost, not the film
            Self::Zlib => *b = ft_image::zlib(b, MAX).unwrap_or_default(),
        }
        Ok(())
    }
}
fn track(w: &mut Input<impl Source>, t: Node, info: &mut Info, r: &mut Reader) -> Res<()> {
    let id = t.value(w, 0xd7)?;
    let sounds = t.value(w, 0x83)? == 2;
    let a = t.find(w, 0x86)?;
    let mut name = [0; 64];
    let n = (a.end - a.p).min(64) as usize;
    name[..n].copy_from_slice(w.get(a.p, n)?);
    let name = &name[..n];
    let lent = [&b"A_DTS"[..], b"A_TRUEHD", b"A_MLP", b"A_ALAC", b"A_TTA1", b"A_WAVPACK4"];
    let kind = match name {
        b"V_MPEG4/ISO/AVC" => Kind::Picture(Video::H264),
        b"V_MPEG4/ISO/ASP" | b"V_MPEG4/ISO/SP" | b"V_MPEG4/ISO/AP" => Kind::Picture(Video::Mpeg4),
        b"V_MPEG4/MS/V3" => Kind::Picture(Video::Divx3),
        b"V_MPEG1" => Kind::Picture(Video::Mpeg1),
        b"V_MPEG2" => Kind::Picture(Video::Mpeg2),
        b"V_MJPEG" => Kind::Picture(Video::Mjpeg),
        b"V_VP8" => Kind::Picture(Video::Vp8),
        b"V_THEORA" => Kind::Picture(Video::Theora),
        b"V_REAL/RV10" => Kind::Picture(Video::Rv10),
        b"V_REAL/RV20" => Kind::Picture(Video::Rv20),
        b"V_REAL/RV30" => Kind::Picture(Video::Rv30),
        b"V_REAL/RV40" => Kind::Picture(Video::Rv40),
        // out of an AVI, with its description
        b"V_MS/VFW/FOURCC" => {
            let a = t.find(w, 0x63a2)?;
            let four = if a.end - a.p >= 40 { w.get(a.p + 16, 4)? } else { &[0; 4] };
            match Video::named([four[0], four[1], four[2], four[3]]) {
                Some(v) => Kind::Picture(v),
                None => return Ok(()),
            }
        }
        b"A_AC3" | b"A_AC3/BSID9" | b"A_AC3/BSID10" => Kind::Sound(Audio::Ac3),
        b"A_EAC3" => Kind::Sound(Audio::Eac3),
        b"A_FLAC" => Kind::Sound(Audio::Flac),
        b"A_MPEG/L1" | b"A_MPEG/L2" => Kind::Sound(Audio::Mp3),
        b"A_PCM/INT/LIT" | b"A_PCM/INT/BIG" | b"A_PCM/FLOAT/IEEE" => Kind::Sound(Audio::Pcm),
        _ if name.starts_with(b"A_AAC/") => Kind::Sound(Audio::Aac),
        b"A_AAC" => Kind::Sound(Audio::Aac),
        b"A_MS/ACM" => Kind::Sound(Audio::Adpcm),
        b"A_OPUS" => Kind::Sound(Audio::Opus),
        b"A_VORBIS" => Kind::Sound(Audio::Vorbis),
        b"A_MPEG/L3" => Kind::Sound(Audio::Mp3),
        b"S_TEXT/UTF8" => Kind::Words(Subtitle::Text),
        b"S_TEXT/ASS" | b"S_TEXT/SSA" => Kind::Words(Subtitle::Ass),
        b"S_TEXT/WEBVTT" => Kind::Words(Subtitle::Vtt),
        _ if lent.iter().any(|n| name.starts_with(n)) && info.sounds().next().is_none() => Kind::Sound(Audio::Dts),
        _ if sounds => Kind::Mute,
        _ => return Ok(()),
    };
    let packed = match t.find(w, 0x6d80)? {
        a if a.p == 0 => Packed::No,
        a => match Packed::read(w, a) {
            Ok(p) => p,
            // words that cannot be read are no reason not to see the film
            Err(Error::Unsupported(_)) if matches!(kind, Kind::Words(_)) => return Ok(()),
            Err(e) => return Err(e),
        },
    };
    let mut tr = Track::new(id, kind);
    let a = t.find(w, 0x22b59c)?;
    if a.end - a.p <= 32 {
        tr.language.push_str(core::str::from_utf8(w.get(a.p, (a.end - a.p) as usize)?).unwrap_or(""))
    }
    let a = t.find(w, 0x63a2)?;
    if a.end - a.p > 65536 {
        return Err(Error::TooBig);
    }
    w.copy(a.p, a.end - a.p, &mut tr.extra)?;
    if kind == Kind::Sound(Audio::Vorbis) {
        let mut rest = tr.extra.strip_prefix(&[2]).ok_or(BAD)?;
        let mut sizes = [0; 2];
        for n in &mut sizes {
            loop {
                let (&x, b) = rest.split_first().ok_or(BAD)?;
                rest = b;
                *n += x as usize;
                if x < 255 {
                    break;
                }
            }
        }
        let mut data = Vec::new();
        data.try_reserve_exact(rest.len() + 12).map_err(|_| Error::NoMemory)?;
        for n in sizes.into_iter().chain([usize::MAX]) {
            let n = if n == usize::MAX { rest.len() } else { n };
            data.extend_from_slice(&(n as u32).to_le_bytes());
            data.extend_from_slice(rest.get(..n).ok_or(BAD)?);
            rest = &rest[n..]
        }
        tr.extra = data;
    }
    match kind {
        Kind::Picture(Video::Theora) => tr.extra = ogg::heads(&tr.extra)?,
        // what stands before it says once more how large the picture is
        Kind::Picture(Video::Rv10 | Video::Rv20 | Video::Rv30 | Video::Rv40) => {
            tr.extra.drain(..tr.extra.len().min(26));
        }
        _ => {}
    }
    let dur = t.value(w, 0x23e383)?.min(u32::MAX as u64) as u32;
    match kind {
        Kind::Picture(_) => {
            let v = t.find(w, 0xe0)?;
            info.width = v.value(w, 0xb0)?.try_into().map_err(|_| BAD)?;
            info.height = v.value(w, 0xba)?.try_into().map_err(|_| BAD)?;
            let dx = v.value(w, 0x54b0)?;
            let dy = v.value(w, 0x54ba)?;
            if (1..65536).contains(&dx) && (1..65536).contains(&dy) {
                info.sar = (dx as u32 * info.height as u32, dy as u32 * info.width as u32)
            }
            if dur != 0 {
                info.fps = (1_000_000_000, dur)
            }
            info.stereo = match v.value(w, 0x53b8)? {
                1 => Stereo::Side(false),
                11 => Stereo::Side(true),
                2 => Stereo::Stack(true),
                3 => Stereo::Stack(false),
                _ => info.stereo,
            };
        }
        Kind::Sound(_) => {
            let s = t.find(w, 0xe1)?;
            tr.rate = s.find(w, 0xb5)?.real(w)? as u32;
            tr.channels = s.value(w, 0x9f)?.max(1).try_into().map_err(|_| BAD)?;
            if kind == Kind::Sound(Audio::Dts) {
                tr.lend(Audio::Dts);
            }
            if name == b"A_MS/ACM" {
                match ft_media::film::windows(&tr.extra) {
                    Ok(own) => tr.own(own),
                    Err(_) => tr.kind = Kind::Mute,
                }
            }
            let name = core::str::from_utf8(name).unwrap_or("");
            if kind == Kind::Sound(Audio::Pcm) {
                let bits = s.value(w, 0x6264)?;
                let kind = match bits {
                    _ if name.contains("FLOAT") => pcm::Kind::Float,
                    8 => pcm::Kind::Unsigned,
                    _ => pcm::Kind::Int,
                };
                tr.plain(kind, bits.div_ceil(8).min(9) as u8, name.ends_with("BIG"));
            }
            if kind == Kind::Sound(Audio::Aac) && tr.extra.is_empty() {
                // files from before 2006 have it in the name
                tr.extra = ft_media::old_aac(name, tr.rate, tr.channels as u64);
            }
        }
        _ => (),
    }
    if let (Kind::Picture(_), b"V_MS/VFW/FOURCC") = (kind, name) {
        tr.bits = tr.extra[14];
        tr.letters([tr.extra[16], tr.extra[17], tr.extra[18], tr.extra[19]]);
        tr.extra.drain(..40);
    }
    let i = info.add(tr)?;
    r.packed[i] = packed;
    r.span[i] = dur as i64 / 1000;
    r.delay[i] =
        r.stamp((t.value(w, 0x56aa)?.saturating_add(r.scale as u64 / 2) / r.scale as u64).min(i64::MAX as u64) as i64);
    Ok(())
}
#[derive(Default, Copy, Clone)]
struct Pos {
    at: u64,
    time: i64,
    end: u64,
}
#[derive(Default)]
pub struct Reader {
    lace: Lace,
    start: u64,
    end: u64,
    pos: Pos,
    scale: i64,
    span: [i64; 12],
    delay: [i64; 12],
    packed: [Packed; 12],
    keys: Vec<(i64, Pos)>,
}
pub fn open(w: &mut Input<impl Source>, info: &mut Info) -> Res<Reader> {
    let seg = Node { p: 0, tag: 0, end: w.end }.find(w, 0x18538067)?;
    let meta = seg.find(w, 0x1549a966)?;
    let scale = match meta.value(w, 0x2ad7b1)? {
        0 => 1000000,
        v if v <= 1_000_000_000 => v as i64,
        _ => return Err(BAD),
    };
    let len = meta.find(w, 0x4489)?;
    if len.p != 0 {
        info.duration = (len.real(w)? * scale as f64 / 1000.) as i64
    }
    let mut r = Reader { start: seg.p, end: seg.end, scale, ..Reader::default() };
    r.pos.at = r.start;
    let tracks = seg.find(w, 0x1654ae6b)?;
    let mut p = tracks.p;
    while p < tracks.end {
        let t = node(w, &mut p, tracks.end)?;
        if t.tag == 0xae {
            track(w, t, info, &mut r)?
        }
    }
    Ok(r)
}
impl Reader {
    fn stamp(&self, t: i64) -> i64 {
        t.saturating_mul(self.scale) / 1000
    }
    fn read(
        &mut self,
        w: &mut Input<impl Source>,
        info: &Info,
        mut out: Option<&mut Vec<u8>>,
    ) -> Res<Option<(Packet, Pos)>> {
        while self.pos.at < self.end {
            if self.pos.at >= self.pos.end {
                let a = node(w, &mut self.pos.at, self.end)?;
                if a.tag == 0x1f43b675 {
                    self.pos = Pos { at: a.p, time: 0, end: a.end }
                }
                continue;
            }
            let before = self.pos;
            let a = node(w, &mut self.pos.at, self.pos.end)?;
            let (b, d, key) = match a.tag {
                0xe7 => {
                    self.pos.time = a.num(w)?.try_into().map_err(|_| BAD)?;
                    continue;
                }
                0xa3 => (a, 0, false),
                0xa0 => (a.find(w, 0xa1)?, a.value(w, 0x9b)?, a.find(w, 0xfb)?.p == 0),
                _ => continue,
            };
            let mut at = b.p;
            let id = vint(w, &mut at, false)?;
            let Some(i) = info.tracks.iter().position(|t| t.id == id) else { continue };
            if at + 3 > b.end {
                return Err(BAD);
            }
            let h = w.get(at, 3)?;
            at += 3;
            let mode = (h[2] >> 1) & 3;
            let key = key || a.tag == 0xa3 && h[2] & 128 != 0;
            let time = self.pos.time.saturating_add(i16::from_be_bytes([h[0], h[1]]) as i64);
            let pts = self.stamp(time).saturating_sub(self.delay[i]);
            let duration = if d == 0 { self.span[i] } else { self.stamp(d.min(i64::MAX as u64) as i64) };
            if key
                && info.leads(w.want, i)
                && self.keys.len() < 4096
                && self.keys.last().is_none_or(|k| pts.saturating_sub(k.0) > 1_000_000)
            {
                self.keys.try_reserve(1).map_err(|_| Error::NoMemory)?;
                self.keys.push((pts, before))
            }
            if let Some(buf) = out.take().filter(|_| w.wants(i)) {
                if mode != 0 {
                    self.lace.start(w, mode, at, b.end, Packet { track: i, pts, dts: pts, duration, key }, d != 0)?;
                    return Ok(self.lace.take(w, buf)?.map(|p| (p, before)));
                }
                w.copy(at, b.end - at, buf)?
            }
            return Ok(Some((Packet { track: i, pts, dts: pts, duration, key }, before)));
        }
        Ok(None)
    }
    pub fn next(&mut self, w: &mut Input<impl Source>, info: &Info, out: &mut Vec<u8>) -> Res<Option<Packet>> {
        let next = match self.lace.take(w, out)? {
            Some(p) => Some(p),
            None => self.read(w, info, Some(out))?.map(|x| x.0),
        };
        if let Some(p) = next.filter(|p| w.wants(p.track)) {
            self.packed[p.track].open(out)?;
        }
        Ok(next)
    }
    pub fn seek(&mut self, w: &mut Input<impl Source>, info: &Info, to: i64) -> Res<i64> {
        self.lace.sizes.clear();
        let mut best = self
            .keys
            .iter()
            .rev()
            .find(|x| x.0 <= to)
            .copied()
            .unwrap_or((0, Pos { at: self.start, ..Pos::default() }));
        self.pos = best.1;
        while let Some((p, s)) = self.read(w, info, None)? {
            if p.key && info.leads(w.want, p.track) {
                if p.pts > to {
                    break;
                }
                best = (p.pts, s)
            }
        }
        self.pos = best.1;
        Ok(best.0)
    }
}
#[derive(Default)]
struct Lace {
    sizes: Vec<u32>,
    at: u64,
    index: usize,
    packet: Packet,
}
impl Lace {
    fn start(
        &mut self,
        w: &mut Input<impl Source>,
        mode: u8,
        mut p: u64,
        end: u64,
        mut packet: Packet,
        group_time: bool,
    ) -> Res<()> {
        let count = w.num(p, 1)? as usize + 1;
        p += 1;
        if p > end || count < 2 {
            return Err(BAD);
        }
        self.sizes.clear();
        self.sizes.try_reserve_exact(count).map_err(|_| Error::NoMemory)?;
        let mut total = 0;
        for i in 0..count - 1 {
            let n = match mode {
                1 => {
                    let mut v = 0;
                    loop {
                        if p >= end {
                            return Err(BAD);
                        }
                        let x = w.num(p, 1)?;
                        p += 1;
                        v += x;
                        if v > MAX as u64 {
                            return Err(Error::TooBig);
                        }
                        if x < 255 {
                            break v;
                        }
                    }
                }
                2 => (end - p) / count as u64,
                _ => {
                    let old = p;
                    let val = vint(w, &mut p, false)?;
                    if i == 0 {
                        val
                    } else {
                        let bias = (1i64 << (7 * (p - old) - 1)) - 1;
                        (self.sizes[i - 1] as i64 + val as i64 - bias).try_into().map_err(|_| BAD)?
                    }
                }
            };
            if n == 0 || n > MAX as u64 || p + total + n > end {
                return Err(BAD);
            }
            total += n;
            self.sizes.push(n as u32)
        }
        let last = end - p - total;
        if last > MAX as u64 || last == 0 || mode == 2 && last != self.sizes[0] as u64 {
            return Err(BAD);
        }
        self.sizes.push(last as u32);
        if group_time {
            packet.duration /= count as i64
        }
        self.packet = packet;
        self.at = p;
        self.index = 0;
        Ok(())
    }
    fn take(&mut self, w: &mut Input<impl Source>, out: &mut Vec<u8>) -> Res<Option<Packet>> {
        let Some(&n) = self.sizes.get(self.index) else { return Ok(None) };
        w.copy(self.at, n as u64, out)?;
        self.at += n as u64;
        let mut p = self.packet;
        p.pts = p.pts.saturating_add(p.duration.saturating_mul(self.index as i64));
        p.dts = p.pts;
        self.index += 1;
        Ok(Some(p))
    }
}
#[test]
fn three_laces() {
    for (mode, data) in [(1, &b"\x02\x02\x02abcdef"[..]), (2, b"\x02abcdef"), (3, b"\x02\x82\xbfabcdef")] {
        let mut w = Input {
            src: data,
            end: data.len() as u64,
            pages: Default::default(),
            clock: 0,
            tail: Vec::new(),
            want: !0,
        };
        let mut lace = Lace::default();
        lace.start(&mut w, mode, 0, data.len() as u64, Packet { duration: 300, ..Packet::default() }, true).unwrap();
        let mut out = Vec::new();
        for (i, b) in [b"ab", b"cd", b"ef"].iter().enumerate() {
            let p = lace.take(&mut w, &mut out).unwrap().unwrap();
            assert_eq!(p.pts, i as i64 * 100);
            assert_eq!(out.as_slice(), *b)
        }
        assert!(lace.take(&mut w, &mut out).unwrap().is_none());
    }
}
