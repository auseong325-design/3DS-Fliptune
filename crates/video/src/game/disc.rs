// SPDX-License-Identifier: MIT
//! Interleaved CD sectors and the Saturn's sample table. Only packet positions survive a seek.
use super::*;

pub(super) struct Saturn {
    base: u64,
    entries: u64,
    clock: u32,
    channels: u32,
    bytes: u32,
}
impl Saturn {
    pub(super) fn open(
        w: &mut Input<impl Source>,
        info: &mut Info,
        at: &mut At,
        h: &[u8],
    ) -> Res<(Self, (u32, u32), u32)> {
        if &h[16..20] != b"FDSC" || &h[24..28] != b"cvid" {
            return Err(Error::Unsupported("FILM video"));
        }
        info.width = be(&h[32..36]).try_into().map_err(|_| BAD)?;
        info.height = be(&h[28..32]).try_into().map_err(|_| BAD)?;
        info.add(Track::new(0, Kind::Picture(Video::Cinepak)))?;
        let early = h[8..12] == [0; 4];
        let (channels, bytes, rate) = if early {
            (1, 1, 22050)
        } else if h[39] != 2 && matches!(h[38], 8 | 16) && matches!(h[37], 1 | 2) {
            (h[37] as u32, h[38] as u32 / 8, be(&h[40..42]) as u32)
        } else {
            (0, 0, 0)
        };
        if channels > 0 && rate > 0 {
            let mut sound = Track::new(1, Kind::Mute);
            sound.channels = channels as u16;
            sound.rate = rate;
            sound.plain(pcm::Kind::Int, bytes as u8, true);
            info.add(sound)?;
        }
        at.p = if early { 36 } else { 48 };
        let table = w.get(at.p, 16)?;
        if &table[..4] != b"STAB" {
            return Err(BAD);
        }
        let clock = be(&table[8..12]) as u32;
        let entries = be(&table[12..16]);
        let base = be(&h[4..8]);
        at.p += 16;
        if clock == 0 || entries == 0 || entries > 1_000_000 || base < at.p + entries * 16 || base > w.end {
            return Err(BAD);
        }
        let mut step = None;
        for i in 0..entries.min(64) {
            let row = w.get(at.p + 16 * i, 16)?;
            if row[8..12] != [255; 4] {
                let span = be(&row[12..16]) as u32;
                if span > 0 {
                    step = Some(step.map_or(span, |old: u32| old.min(span)));
                }
            }
        }
        for i in (entries.saturating_sub(64)..entries).rev() {
            let row = w.get(at.p + 16 * i, 16)?;
            if row[8..12] != [255; 4] {
                info.duration = us((be(&row[8..12]) & 0x7fffffff) + be(&row[12..16]), clock);
                break;
            }
        }
        Ok((Self { base, entries, clock, channels, bytes }, (clock, step.unwrap_or(1)), rate))
    }
    pub(super) fn step(
        &self,
        w: &mut Input<impl Source>,
        at: &mut At,
        out: Option<&mut Vec<u8>>,
        rate: u32,
    ) -> Res<Option<Packet>> {
        while at.n < self.entries {
            let row = w.get(at.p, 16)?;
            let (p, n, time, span) = (self.base + be(&row[..4]), be(&row[4..8]), be(&row[8..12]), be(&row[12..16]));
            at.p += 16;
            at.n += 1;
            if n == 0 {
                continue;
            }
            if n > MAX as u64 || p + n > w.end {
                return Err(BAD);
            }
            if time != u32::MAX as u64 {
                let pts = us(time & 0x7fff_ffff, self.clock);
                let keep = w.wants(0);
                take(w, out.filter(|_| keep), &[], p, n)?;
                return Ok(Some(Packet {
                    track: 0,
                    pts,
                    dts: pts,
                    duration: us(span, self.clock),
                    key: time >> 31 == 0,
                }));
            }
            if self.channels == 0 || rate == 0 {
                continue;
            }
            let block = (self.channels * self.bytes) as u64;
            if !n.is_multiple_of(block) {
                return Err(BAD);
            }
            if let Some(dst) = out.filter(|_| w.wants(1)) {
                if self.channels == 1 {
                    w.copy(p, n, dst)?;
                } else {
                    fill(dst, n as usize)?;
                    let width = self.bytes as usize;
                    // Read the channels a page at a time. No second packet buffer.
                    for channel in 0..2 {
                        let mut read = 0;
                        while read < n / 2 {
                            let size = (n / 2 - read).min(PAGE as u64);
                            let plane = w.get(p + channel * n / 2 + read, size as usize)?;
                            let start = 2 * read as usize;
                            for (pair, sample) in
                                dst[start..].chunks_exact_mut(2 * width).zip(plane.chunks_exact(width))
                            {
                                let i = channel as usize * width;
                                pair[i..i + width].copy_from_slice(sample);
                            }
                            read += size;
                        }
                    }
                }
            }
            let pts = us(at.heard, rate);
            at.heard += n / block;
            return Ok(Some(Packet { track: 1, pts, dts: pts, duration: us(at.heard, rate) - pts, key: true }));
        }
        Ok(None)
    }
}

pub(super) struct Str {
    step: u64,
    channel: u8,
    audio: Option<[u8; 3]>,
    per: u32,
    pub(super) fps: u32,
}
fn picture(h: &[u8]) -> bool {
    matches!(h[2] & 14, 2 | 8) && h[1] < 32 && h[8..12] == [0x60, 1, 1, 0x80]
}
impl Str {
    pub(super) fn open(w: &mut Input<impl Source>, info: &mut Info, at: &mut At, h: &[u8]) -> Res<(Self, u32)> {
        let base = if h.starts_with(b"RIFF") { 44 } else { 0 };
        let raw = w.get(base, 12)? == [0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0];
        let step = if raw { 2352 } else { 2336 };
        let first = if raw { 16 } else { 0 };
        at.p = base + first;
        let mut channel = None;
        let mut audio = None;
        // No frame rate in the sector header. Measure against XA on both single- and double-speed discs.
        let (mut pics, mut packets) = (0u32, 0u32);
        for i in 0..((w.end - base) / step).min(256) {
            let h = w.get(at.p + i * step, 32)?;
            if picture(h) && h[12..14] == [0; 2] && channel.is_none() {
                channel = Some(h[1]);
                info.width = le(&h[24..26]) as u16;
                info.height = le(&h[26..28]) as u16;
            }
            if h[2] & 14 == 4 && h[1] < 32 && h[3] & 0x3a == 0 && audio.is_none() {
                audio = Some([h[0], h[1], h[3]]);
            }
            if picture(h) && h[12..14] == [0; 2] && Some(h[1]) == channel {
                pics += 1;
            }
            if h[2] & 14 == 4 && audio == Some([h[0], h[1], h[3]]) {
                packets += 1;
            }
        }
        let channel = channel.ok_or(BAD)?;
        info.add(Track::new(0, Kind::Picture(Video::Mdec)))?;
        let (mut rate, mut per) = (0, 0);
        if let Some([_, _, fmt]) = audio {
            let ch = 1 + (fmt & 1) as u32;
            rate = if fmt & 4 != 0 { 18900 } else { 37800 };
            per = 4032 / ch;
            sounds(info, rare(Rare::Xa, rate, ch, 4, &[]))?;
        }
        let fps = if packets >= 4 && pics >= 4 {
            [15, 12, 10, 20, 24, 25, 30]
                .into_iter()
                .min_by_key(|f| (f * packets * per).abs_diff(pics * rate))
                .unwrap_or(15)
        } else {
            15
        };
        Ok((Self { step, channel, audio, per, fps }, rate))
    }
    pub(super) fn step(
        &self,
        w: &mut Input<impl Source>,
        at: &mut At,
        out: Option<&mut Vec<u8>>,
        rate: u32,
    ) -> Res<Option<Packet>> {
        // Look ahead only to gather one picture. Sound sectors in between still get their own turn.
        while at.p + 2336 <= w.end {
            let pos = at.p;
            at.p += self.step;
            let h = w.get(pos, 32)?;
            if h[2] & 14 == 4 && self.audio == Some([h[0], h[1], h[3]]) {
                let keep = w.wants(1);
                take(w, out.filter(|_| keep), &[], pos + 8, 2304)?;
                let pts = us(at.heard, rate);
                at.heard += self.per as u64;
                return Ok(Some(Packet { track: 1, pts, dts: pts, duration: us(at.heard, rate) - pts, key: true }));
            }
            if !picture(h) || h[1] != self.channel || h[12..14] != [0, 0] {
                continue;
            }
            let total = le(&h[14..16]) as usize;
            let id = le(&h[16..20]);
            let size = le(&h[20..24]) as usize;
            if total == 0 || total > 512 || size < 8 || size > 2016 * total {
                return Err(BAD);
            }
            // A short capture often ends between sectors. Do not count a picture we cannot assemble.
            if pos + (size as u64 - 1) / 2016 * self.step + 2336 > w.end {
                return Ok(None);
            }
            if let Some(dst) = out.filter(|_| w.wants(0)) {
                fill(dst, size)?;
                let mut part = 0;
                let mut copied = 0;
                for i in 0..total + 128 {
                    let sector = w.get(pos + i as u64 * self.step, 2056)?;
                    if !picture(sector) || sector[1] != self.channel {
                        continue;
                    }
                    if le(&sector[12..14]) as usize != part
                        || le(&sector[14..16]) as usize != total
                        || le(&sector[16..20]) != id
                    {
                        return Err(BAD);
                    }
                    let offset = 2016 * part;
                    let n = (size - offset).min(2016);
                    dst[offset..offset + n].copy_from_slice(&sector[40..40 + n]);
                    copied += n;
                    if copied == size {
                        break;
                    }
                    part += 1;
                }
                if copied != size {
                    return Err(BAD);
                }
            }
            let pts = us(at.n, self.fps);
            at.n += 1;
            return Ok(Some(Packet { track: 0, pts, dts: pts, duration: us(at.n, self.fps) - pts, key: true }));
        }
        Ok(None)
    }
}
