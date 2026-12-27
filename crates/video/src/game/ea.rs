// SPDX-License-Identifier: MIT
//! Electronic Arts movies. One stream of tagged chunks, in either byte order.
use super::*;

#[derive(Clone, Copy)]
enum Sound {
    Sead,
    MuLaw,
    Ea,
    R1,
}
pub(super) struct Ea {
    big: bool,
    sound: Option<Sound>,
    channels: u32,
    fps: (u32, u32),
    video: Video,
}
fn chunk(w: &mut Input<impl Source>, p: u64, big: bool) -> Res<([u8; 4], u64)> {
    let h = w.get(p, 8)?;
    let size = if big { be(&h[4..]) } else { le(&h[4..]) as u64 };
    let tag = [h[0], h[1], h[2], h[3]];
    if size < 8 || size > MAX as u64 || p + size > w.end {
        return Err(Error::Short);
    }
    Ok((tag, size))
}
fn sch(h: &[u8]) -> Option<(Sound, u32, u32)> {
    let mut p = h.iter().position(|&b| b == 0xfd)? + 1;
    let (mut rate, mut ch, mut sound) = (22050, 1, None);
    while p + 2 <= h.len() {
        let (tag, n) = (h[p], h[p + 1] as usize);
        if tag == 255 || tag == 0x8a {
            break;
        }
        if n > 4 {
            return None;
        }
        let v = be(h.get(p + 2..p + 2 + n)?) as u32;
        match tag {
            0x80 if v == 1 => sound = Some(Sound::R1),
            0x83 if v == 7 => sound = Some(Sound::Ea),
            0x82 => ch = v,
            0x84 => rate = v,
            _ => {}
        }
        p += 2 + n;
    }
    Some((sound?, rate, ch))
}
impl Ea {
    pub(super) fn open(w: &mut Input<impl Source>, info: &mut Info, h: &[u8]) -> Res<(Self, (u32, u32), u32)> {
        let big = le(&h[4..8]) > MAX as u32;
        let (mut audio, mut picture, mut fps, mut p) = (None, None, (15, 1), 0);
        for _ in 0..64 {
            if p + 8 > w.end || picture.is_some() && audio.is_some() {
                break;
            }
            let (tag, n) = chunk(w, p, big)?;
            let d = w.get(p + 8, (n - 8).min(1024) as usize)?;
            let at = |i| le(&d[i..i + 2]) as u16;
            match &tag {
                b"1SNh" if d.len() >= 11 && &d[..4] == b"EACS" && d[10] == 1 => {
                    audio = Some((Sound::MuLaw, if big { be(&d[4..8]) as u32 } else { le(&d[4..8]) }, d[9] as u32));
                }
                b"SEAD" if d.len() >= 12 => audio = Some((Sound::Sead, le(&d[..4]), le(&d[8..12]))),
                b"SCHl" => audio = sch(d),
                b"MVIh" if d.len() >= 12 => {
                    fps = (at(10) as u32, 1);
                    picture = Some((Video::Cmv, at(4), at(6)));
                    break;
                }
                b"MADk" if d.len() >= 12 => {
                    fps = (1000, at(6) as u32);
                    picture = Some((Video::Mad, at(8), at(10)));
                }
                b"kVGT" | b"pQGT" | b"TGQs" | b"pIQT" if d.len() >= 4 => {
                    let v = match &tag {
                        b"kVGT" => Video::Tgv,
                        b"pIQT" => Video::Tqi,
                        _ => Video::Tgq,
                    };
                    let (x, y) =
                        if &tag == b"TGQs" { (be(&d[..2]) as u16, be(&d[2..4]) as u16) } else { (at(0), at(2)) };
                    picture = Some((v, x, y));
                }
                _ => {}
            }
            p += n;
        }
        let (video, x, y) = picture.ok_or(BAD)?;
        if fps.1 == 0 || fps.0 == 0 || fps.0 > 120 * fps.1 {
            return Err(BAD);
        }
        (info.width, info.height) = (x, y);
        info.add(Track::new(0, Kind::Picture(video)))?;
        let mut it = Self { big, video, sound: None, channels: 0, fps };
        let mut rate = 0;
        if let Some((s, hz, ch)) = audio.filter(|(_, hz, ch)| (1000..=192000).contains(hz) && matches!(ch, 1 | 2)) {
            match s {
                Sound::MuLaw => values(info, hz, ch, pcm::Kind::MuLaw, 1)?,
                _ => sounds(
                    info,
                    rare(
                        match s {
                            Sound::Ea => Rare::Ea,
                            Sound::R1 => Rare::EaR1,
                            _ => Rare::Sead,
                        },
                        hz,
                        ch,
                        4,
                        &[],
                    ),
                )?,
            }
            (it.sound, it.channels, rate) = (Some(s), ch, hz);
        }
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
            let (tag, n) = chunk(w, p, self.big)?;
            at.p += n;
            let (kind, key, skip) = match &tag {
                b"1SNd" | b"SNDC" | b"SCDl" => {
                    let Some(s) = self.sound else { continue };
                    if n <= 8 || n > 65544 {
                        return Err(BAD);
                    }
                    let frames = match s {
                        Sound::MuLaw => (n - 8) / self.channels as u64,
                        Sound::Sead => (n - 8) * 2 / self.channels as u64,
                        _ if n >= 12 => le(w.get(p + 8, 4)?) as u64,
                        _ => return Err(BAD),
                    };
                    let keep = w.wants(1);
                    take(w, out.filter(|_| keep), &[], p + 8, n - 8)?;
                    let mut packet = pc::sound(at, rate, frames)?;
                    if let Some(pkt) = packet.as_mut() {
                        pkt.key = pkt.pts == 0 || !matches!(s, Sound::Sead);
                    }
                    return Ok(packet);
                }
                b"MVIh" => {
                    let (next, size) = chunk(w, at.p, self.big)?;
                    if &next != b"MVIf" || n + size > MAX as u64 {
                        return Err(BAD);
                    }
                    at.p += size;
                    (Video::Cmv, true, 0)
                }
                b"MVIf" => (Video::Cmv, false, 0),
                b"MADk" | b"MADm" | b"MADe" => (Video::Mad, &tag == b"MADk", 0),
                b"kVGT" | b"fVGT" => (Video::Tgv, tag[0] == b'k', 0),
                b"TGQs" | b"pQGT" => (Video::Tgq, true, 0),
                b"pIQT" => (Video::Tqi, true, 8),
                _ => continue,
            };
            if kind != self.video || n <= skip {
                return Err(BAD);
            }
            let keep = w.wants(0);
            take(w, out.filter(|_| keep), &[], p + skip, at.p - p - skip)?;
            let time = |i: u64| us(i.saturating_mul(self.fps.1 as u64), self.fps.0);
            let pts = time(at.n);
            at.n += 1;
            return Ok(Some(Packet { track: 0, pts, dts: pts, duration: time(at.n) - pts, key }));
        }
        Ok(None)
    }
}
