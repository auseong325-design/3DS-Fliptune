// SPDX-License-Identifier: MIT
//! Interplay video. The decoding and skip maps stand separately in the same chunk as the picture.
use super::*;

pub(super) struct Mve {
    channels: u32,
    width: u32, // bytes of one channel, zero for Interplay DPCM
    micros: u32,
    palette: [u8; 768],
    initial: Vec<u8>,
}
#[derive(Default, Clone, Copy)]
struct Span {
    p: u64,
    n: u16,
}
#[derive(Default)]
struct Pieces {
    send: u8,
    kind: u8,
    video: [Span; 3],
    audio: Span,
}
fn chunk(w: &mut Input<impl Source>, start: u64, mut read: impl FnMut(u8, u8, Span, &[u8]) -> Res<()>) -> Res<u64> {
    let b = w.get(start, 4)?;
    let mut p = start + 4;
    let end = p + le(&b[..2]) as u64;
    if le(&b[2..]) > 5 || end > w.end {
        return Err(Error::Short);
    }
    while p + 4 <= end {
        let b = w.get(p, 4)?;
        let (n, op, v) = (le(&b[..2]) as u16, b[2], b[3]);
        p += 4;
        if p + n as u64 > end {
            return Err(BAD);
        }
        let data = w.get(p, (n as usize).min(772))?;
        read(op, v, Span { p, n }, data)?;
        p += n as u64;
        if op <= 1 {
            break;
        }
    }
    Ok(end)
}

impl Mve {
    fn paint(&mut self, d: &[u8]) -> Res<()> {
        let base = le(&d[..2]) as usize * 3;
        let n = le(&d[2..4]) as usize * 3;
        let colors = self.palette.get_mut(base..base + n).ok_or(BAD)?;
        for (c, &v) in colors.iter_mut().zip(d.get(4..4 + n).ok_or(BAD)?) {
            *c = (v << 2) | ((v & 63) >> 4);
        }
        Ok(())
    }
    pub(super) fn open(w: &mut Input<impl Source>, info: &mut Info, at: &mut At) -> Res<(Self, u32, u32)> {
        let mut m = Self { channels: 0, width: 0, micros: 0, palette: [0; 768], initial: Vec::new() };
        at.p = 26;
        let (mut rate, mut bits, mut p) = (0, 8, at.p);
        for _ in 0..128 {
            p = chunk(w, p, |op, v, _, d| {
                match op {
                    12 if d.len() >= 4 => m.paint(d)?,
                    2 if d.len() == 6 => m.micros = le(&d[..4]).checked_mul(le(&d[4..])).ok_or(BAD)?,
                    3 if d.len() >= 6 => {
                        m.channels = 1 + (d[2] & 1) as u32;
                        m.width = if v == 1 && d[2] & 4 != 0 { 0 } else { 1 + ((d[2] >> 1) & 1) as u32 };
                        rate = le(&d[4..6]);
                    }
                    5 if d.len() >= 4 => {
                        let dim = |b: &[u8]| (le(b) as u16).checked_mul(8).ok_or(BAD);
                        info.width = dim(&d[..2])?;
                        info.height = dim(&d[2..4])?;
                        if v >= 2 && d.get(6..8).is_some_and(|b| le(b) != 0) {
                            bits = 16;
                        }
                    }
                    _ => {}
                }
                Ok(())
            })?;
            if m.micros > 0 || p + 4 > w.end {
                break;
            }
        }
        if !(1000..=2_000_000).contains(&m.micros) {
            return Err(BAD);
        }
        let mut pic = Track::new(0, Kind::Picture(Video::Interplay));
        pic.bits = bits;
        info.add(pic)?;
        if rate > 0 {
            match m.width {
                0 => sounds(info, rare(Rare::Interplay, rate, m.channels, 8, &[]))?,
                1 => values(info, rate, m.channels, pcm::Kind::Unsigned, 1)?,
                _ => values(info, rate, m.channels, pcm::Kind::Int, 2)?,
            }
        }
        // A jump lands at the first video block, past the setup palette and the audio preroll.
        m.initial.try_reserve_exact(768).map_err(|_| Error::NoMemory)?;
        m.initial.extend_from_slice(&m.palette);
        let time = m.micros;
        Ok((m, time, rate))
    }
    pub(super) fn step(
        &mut self,
        w: &mut Input<impl Source>,
        at: &mut At,
        out: Option<&mut Vec<u8>>,
        rate: u32,
    ) -> Res<Option<Packet>> {
        while at.p + 4 <= w.end {
            let draw = out.is_some() && w.wants(0);
            if draw && at.n == 0 {
                self.palette.copy_from_slice(&self.initial);
            }
            let mut pieces = Pieces::default();
            let end = chunk(w, at.p, |op, _, span, d| {
                match op {
                    6 | 16 | 17 => {
                        pieces.kind = op;
                        pieces.video[0] = span;
                    }
                    7 => pieces.send = 1,
                    8 if d.len() >= 6 && d[2] & 1 != 0 => pieces.audio = span,
                    12 if draw && d.len() >= 4 => {
                        self.paint(d)?;
                    }
                    14 => pieces.video[2] = span,
                    15 => pieces.video[1] = span,
                    _ => {}
                }
                Ok(())
            })?;
            let Span { p, n } = pieces.audio;
            if rate > 0 && n > 6 && at.part == 0 {
                if pieces.kind == 0 {
                    at.p = end;
                } else {
                    at.part = 1;
                }
                let unit = (n as u32 - 6) / self.channels;
                let (skip, frames) = match unit.checked_div(self.width) {
                    Some(frames) => (6, frames),
                    None => (0, unit.checked_sub(1).ok_or(BAD)?),
                };
                if frames == 0 {
                    return Err(BAD);
                }
                let keep = w.wants(1);
                take(w, out.filter(|_| keep), &[], p + skip, n as u64 - skip)?;
                let pts = us(at.heard, rate);
                at.heard += frames as u64;
                return Ok(Some(Packet { track: 1, pts, dts: pts, duration: us(at.heard, rate) - pts, key: true }));
            }
            at.p = end;
            at.part = 0;
            if pieces.kind == 0 {
                continue;
            }
            if let Some(buf) = out.filter(|_| draw) {
                let size: usize = pieces.video.iter().map(|b| b.n as usize).sum();
                fill(buf, 777 + size)?;
                buf[0] = 1;
                buf[1..769].copy_from_slice(&self.palette);
                buf[769..771].copy_from_slice(&[pieces.kind, pieces.send]);
                let mut at = 777;
                for (i, Span { p, n }) in pieces.video.into_iter().enumerate() {
                    buf[771 + 2 * i..773 + 2 * i].copy_from_slice(&n.to_le_bytes());
                    for (k, b) in buf[at..at + n as usize].chunks_mut(PAGE).enumerate() {
                        b.copy_from_slice(w.get(p + (k * PAGE) as u64, b.len())?);
                    }
                    at += n as usize;
                }
            }
            let pts = (at.n as i64).saturating_mul(self.micros as i64);
            at.n += 1;
            return Ok(Some(Packet { track: 0, pts, dts: pts, duration: self.micros as i64, key: at.n == 1 }));
        }
        Ok(None)
    }
}
