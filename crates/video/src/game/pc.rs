// SPDX-License-Identifier: MIT
//! Sierra stores frame descriptions in a directory at the end. 4X uses a RIFF list for each time.
use super::*;

pub(super) fn sound(at: &mut At, rate: u32, frames: u64) -> Res<Option<Packet>> {
    if frames == 0 || frames > 65536 || rate == 0 {
        return Err(BAD);
    }
    let pts = us(at.heard, rate);
    at.heard += frames;
    Ok(Some(Packet { track: 1, pts, dts: pts, duration: us(at.heard, rate) - pts, key: true }))
}
pub(super) struct Vmd {
    table: u64,
    rows: u64,
    per: u64,
    frames: u32,
    bytes: u64,
    fps: (u32, u32),
}
impl Vmd {
    pub(super) fn open(w: &mut Input<impl Source>, info: &mut Info, at: &mut At) -> Res<(Self, (u32, u32), u32)> {
        let end = w.end;
        let h = w.get(0, 816)?;
        if &h[24..27] == b"iv3" {
            return Err(Error::Unsupported("VMD Indeo"));
        }
        let short = |i| le(&h[i..i + 2]);
        let table = le(&h[812..816]) as u64;
        let rows = short(6) as u64;
        let per = short(18) as u64;
        if rows == 0 || per == 0 || rows * per > 1_000_000 || table < 816 || table + rows * (6 + 16 * per) > end {
            return Err(BAD);
        }
        info.width = short(12) as u16;
        info.height = short(14) as u16;
        let mut track = Track::new(0, Kind::Picture(Video::Vmd));
        track.extra = h.to_vec();
        info.add(track)?;
        let rate = short(804);
        let channels = 1 + u32::from(h[811] & 0x82 != 0);
        let block = short(806) as i16;
        let align = block.unsigned_abs() as u32 * if h[811] & 0x82 == 2 { 2 } else { 1 };
        let frames = align / channels;
        let bytes = (align + channels * u32::from(block < 0)) as u64;
        let fps = if rate == 0 {
            (10, 1)
        } else {
            if frames == 0 || align > 65535 || !align.is_multiple_of(channels) {
                return Err(BAD);
            }
            sounds(info, ft_media::film::vmd(rate, channels, if block < 0 { 16 } else { 8 }, align))?;
            (rate, frames)
        };
        at.p = table + 6 * rows;
        info.duration = us(rows * fps.1 as u64, fps.0);
        Ok((Self { table, rows, per, frames, bytes, fps }, fps, rate))
    }
    pub(super) fn step(
        &self,
        w: &mut Input<impl Source>,
        at: &mut At,
        out: Option<&mut Vec<u8>>,
        rate: u32,
    ) -> Res<Option<Packet>> {
        while at.n < self.rows * self.per {
            let row = at.n / self.per;
            if at.n.is_multiple_of(self.per) {
                at.end = le(w.get(self.table + row * 6 + 2, 4)?) as u64;
            }
            let mut header = [0; 16];
            header.copy_from_slice(w.get(at.p, 16)?);
            let n = le(&header[2..6]) as u64;
            let p = at.end;
            at.end += n;
            at.p += 16;
            at.n += 1;
            if at.end > w.end {
                return Err(Error::Short);
            }
            let audio = header[0] == 1;
            if (audio && rate == 0) || (!audio && (header[0] != 2 || n == 0)) {
                continue;
            }
            if n > MAX as u64 - 16 || audio && n > 65520 {
                return Err(BAD);
            }
            let keep = w.wants(usize::from(audio));
            take(w, out.filter(|_| keep), &header, p, n)?;
            if audio {
                let chunks = match header[6] {
                    1 => n / self.bytes,
                    2 if n >= 4 => w.num(p, 4)?.count_ones() as u64 + (n - 4) / self.bytes,
                    3 => 1,
                    _ => return Err(BAD),
                };
                return sound(at, rate, chunks * self.frames as u64);
            }
            let pts = us(row * self.fps.1 as u64, self.fps.0);
            return Ok(Some(Packet {
                track: 0,
                pts,
                dts: pts,
                duration: us(self.fps.1 as u64, self.fps.0),
                key: row == 0,
            }));
        }
        Ok(None)
    }
}

pub(super) struct Four {
    fps: u32,
    channels: u64,
    bytes: u64,
}
impl Four {
    pub(super) fn open(w: &mut Input<impl Source>, info: &mut Info, at: &mut At) -> Res<(Self, u32, u32)> {
        let h = w.get(12, 12)?;
        let n = le(&h[4..8]) as usize;
        if &h[..4] != b"LIST" || &h[8..] != b"HEAD" || !(4..=PAGE).contains(&n) {
            return Err(BAD);
        }
        let h = w.get(20, n)?;
        let field = |tag: &[u8; 4], size: usize| h.windows(4).position(|k| k == tag).and_then(|i| h.get(i..i + size));
        let fps = f32::from_bits(le(&field(b"std_", 16).ok_or(BAD)?[12..]));
        if !(1.0..=60.0).contains(&fps) {
            return Err(BAD);
        }
        let fps = (fps * 1000. + 0.5) as u32;
        let v = field(b"vtrk", 44).ok_or(BAD)?;
        info.width = le(&v[36..40]).try_into().map_err(|_| BAD)?;
        info.height = le(&v[40..44]).try_into().map_err(|_| BAD)?;
        let mut track = Track::new(0, Kind::Picture(Video::FourXm));
        track.extra = v[16..20].to_vec();
        info.add(track)?;
        let (mut rate, mut bytes, mut channels) = (0, 0, 0);
        if let Some(a) = field(b"strk", 48).filter(|a| a[8..12] == [0; 4]) {
            let ch = le(&a[36..40]);
            let hz = le(&a[40..44]);
            let bits = le(&a[44..]);
            if matches!(ch, 1 | 2) && (1000..=192000).contains(&hz) && matches!(bits, 8 | 16) {
                rate = hz;
                channels = ch as u64;
                if le(&a[12..16]) != 0 {
                    sounds(info, rare(Rare::FourXm, rate, ch, 4, &[]))?;
                } else {
                    bytes = (bits / 8) as u64;
                    values(info, rate, ch, if bytes == 1 { pcm::Kind::Unsigned } else { pcm::Kind::Int }, bytes as u8)?;
                }
            }
        }
        at.p = 20 + n as u64;
        let mov = w.get(at.p, 12)?;
        if &mov[..4] != b"LIST" || &mov[8..] != b"MOVI" {
            return Err(BAD);
        }
        at.p += 12;
        let mut it = Self { fps, channels, bytes };
        // Some second-generation movies have a time base for pairs of pictures.
        // Compare complete frame lists against their sound, ignoring the initial prebuffer.
        if rate != 0 && fps <= 30000 {
            let mut probe = *at;
            let mut first = None;
            for _ in 0..128 {
                let Ok(Some(packet)) = it.step(w, &mut probe, None, rate) else { break };
                if packet.track != 0 || probe.n < 2 {
                    continue;
                }
                let (frames, before) = *first.get_or_insert((probe.n, probe.heard));
                let count = probe.n - frames;
                if count >= 16 {
                    let actual = (probe.heard - before) * fps as u64 * 2;
                    let expected = count * 1000 * rate as u64;
                    if actual.abs_diff(expected) <= expected / 20 {
                        it.fps *= 2;
                    }
                    break;
                }
            }
        }
        let fps = it.fps;
        Ok((it, fps, rate))
    }
    pub(super) fn step(
        &self,
        w: &mut Input<impl Source>,
        at: &mut At,
        out: Option<&mut Vec<u8>>,
        rate: u32,
    ) -> Res<Option<Packet>> {
        while at.p + 8 <= w.end {
            let p = at.p;
            let end = w.end;
            let h = w.get(p, 8)?;
            let n = le(&h[4..8]) as u64;
            if &h[..4] == b"LIST" {
                at.n += 1;
                at.p += 12;
                continue;
            }
            at.p += 8 + n;
            if at.p > end {
                return Err(Error::Short);
            }
            match &h[..4] {
                b"ifr2" | b"ifrm" | b"pfr2" | b"pfrm" | b"cfr2" | b"cfrm" => {
                    let key = h[0] == b'i';
                    let keep = w.wants(0);
                    take(w, out.filter(|_| keep), &[], p, n + 8)?;
                    let time = |i: u64| us(i.saturating_mul(1000), self.fps);
                    let pts = time(at.n.saturating_sub(1));
                    return Ok(Some(Packet { track: 0, pts, dts: pts, duration: time(1), key }));
                }
                b"snd_" if self.channels > 0 && n > 8 => {
                    if w.num(p + 8, 4)? != 0 {
                        continue;
                    }
                    let keep = w.wants(1);
                    take(w, out.filter(|_| keep), &[], p + 16, n - 8)?;
                    let unit = (n - 8) / self.channels;
                    return sound(at, rate, unit.checked_div(self.bytes).unwrap_or_else(|| unit.saturating_sub(4) * 2));
                }
                _ => {}
            }
        }
        Ok(None)
    }
}
