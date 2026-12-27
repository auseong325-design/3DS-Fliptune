// SPDX-License-Identifier: MIT
//! Westwood, one codebook changing throughout the reel. Its updates can stand before the sound.
use super::*;

pub(super) struct Vqa {
    tag: u8,
    channels: u32,
    bytes: u32,
    fps: u32,
}

fn chunk(w: &mut Input<impl Source>, at: &mut u64) -> Res<([u8; 4], u64, u64)> {
    let h = w.get(*at, 8)?;
    let tag = [h[0], h[1], h[2], h[3]];
    let n = be(&h[4..8]);
    let p = *at + 8;
    if p + n > w.end {
        return Err(Error::Short);
    }
    *at = p + n + (n & 1);
    Ok((tag, p, n))
}
impl Vqa {
    pub(super) fn open(w: &mut Input<impl Source>, info: &mut Info, at: &mut At) -> Res<(Self, u32, u32)> {
        let h = w.get(20, 42)?;
        let fps = h[12] as u32;
        if !(1..=30).contains(&fps) {
            return Err(BAD);
        }
        info.width = le(&h[6..8]) as u16;
        info.height = le(&h[8..10]) as u16;
        info.duration = us(le(&h[4..6]) as u64, fps);
        let mut t = Track::new(0, Kind::Picture(Video::Vqa));
        t.extra = h.to_vec();
        let version = [h[0], h[1]];
        let rate = match le(&h[24..26]) {
            0 => 22050,
            r => r,
        };
        let channels = h[26].max(1) as u32;
        let bytes = if h[27] == 16 { 2 } else { 1 };
        info.add(t)?;
        at.p = 62;
        let mut scan = at.p;
        let mut tag = 0;
        for _ in 0..128 {
            if scan + 8 > w.end {
                break;
            }
            let (kind, _, _) = chunk(w, &mut scan)?;
            if let [b'S', b'N', b'D', v @ b'0'..=b'2'] = kind {
                if channels > 2 {
                    break;
                }
                match v {
                    b'0' => values(
                        info,
                        rate,
                        channels,
                        if bytes == 1 { pcm::Kind::Unsigned } else { pcm::Kind::Int },
                        bytes as u8,
                    )?,
                    b'1' if channels == 1 => sounds(info, ft_media::film::snd1(rate))?,
                    b'2' => sounds(info, rare(Rare::Westwood, rate, channels, 4, &version))?,
                    _ => break,
                }
                tag = v;
                break;
            }
        }
        Ok((Self { tag, channels, bytes, fps }, fps, rate))
    }
    pub(super) fn step(
        &self,
        w: &mut Input<impl Source>,
        at: &mut At,
        out: Option<&mut Vec<u8>>,
        rate: u32,
    ) -> Res<Option<Packet>> {
        while at.p + 8 <= w.end {
            let (tag, p, n) = chunk(w, &mut at.p)?;
            if n == 0 {
                continue;
            }
            match &tag {
                b"VQFL" if n < MAX as u64 => {
                    at.end = p;
                    at.part = (n + (n & 1)) as u32;
                }
                b"VQFR" => {
                    let extra = core::mem::take(&mut at.part) as usize;
                    if n + extra as u64 > MAX as u64 {
                        return Err(Error::TooBig);
                    }
                    if let Some(buf) = out.filter(|_| w.wants(0)) {
                        w.copy(p, n, buf)?;
                        buf.try_reserve_exact(extra).map_err(|_| Error::NoMemory)?;
                        for i in (0..extra).step_by(PAGE) {
                            buf.extend_from_slice(w.get(at.end + i as u64, (extra - i).min(PAGE))?);
                        }
                    }
                    let pts = us(at.n, self.fps);
                    at.n += 1;
                    return Ok(Some(Packet {
                        track: 0,
                        pts,
                        dts: pts,
                        duration: us(at.n, self.fps) - pts,
                        key: at.n == 1,
                    }));
                }
                [b'S', b'N', b'D', v] if *v == self.tag && self.tag != 0 => {
                    if n > 65536 {
                        return Err(BAD);
                    }
                    let frames = match *v {
                        b'0' => n as u32 / self.channels / self.bytes,
                        b'1' if n >= 4 => le(w.get(p, 2)?),
                        b'2' => 2 * n as u32 / self.channels,
                        _ => return Err(BAD),
                    };
                    if frames == 0 || frames > 65536 {
                        return Err(BAD);
                    }
                    let keep = w.wants(1);
                    take(w, out.filter(|_| keep), &[], p, n)?;
                    let pts = us(at.heard, rate);
                    at.heard += frames as u64;
                    return Ok(Some(Packet { track: 1, pts, dts: pts, duration: us(at.heard, rate) - pts, key: true }));
                }
                _ => {}
            }
        }
        Ok(None)
    }
}
