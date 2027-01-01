// SPDX-License-Identifier: MIT
//! Embedded GM-compatible phone scores. Conversion is bounded and complete
//! before playback. The existing MIDI engine handles mixing, seeking and the
//! application's own instrument bank. No device, plugin or path is accessed.
use super::*;
use ft_text::charset::{decode, Charset};
mod mfi;
mod smaf;
#[cfg(test)]
mod tests;

const BAD: Error = Error::Bad("mobile score");
const LIMIT: u32 = 512 * 1024;
const RATE: u32 = 32728;
const MAX_FRAMES: u32 = RATE * 600;
const MAX_EVENTS: usize = 32768;
const UNSUPPORTED: Error = Error::Unsupported("mobile instrument or event");

/// Recorded MMF uses the independent ATR reader. Inspect just the outer
/// directory, not an arbitrary occurrence of MTR in recorded sample bytes.
pub(super) fn known(src: &mut dyn Source, name: &str) -> Res<bool> {
    let Some((_, ext)) = name.rsplit_once('.') else { return Ok(false) };
    let mld = ext.eq_ignore_ascii_case("mld") || ext.eq_ignore_ascii_case("mfi");
    if (!mld && !ext.eq_ignore_ascii_case("mmf")) || src.len() < 8 {
        return Ok(false);
    }
    let h = second::read::<8>(src, 0)?;
    if mld {
        return Ok(h.starts_with(b"melo"));
    }
    if !h.starts_with(b"MMMD") {
        return Ok(false);
    }
    let end = 8 + u64::from(u32::from_be_bytes(h[4..].try_into().unwrap()));
    if end > src.len() {
        return Err(Error::Short);
    }
    let mut at = 8;
    for _ in 0..64 {
        if end - at < 8 {
            return Ok(false);
        }
        let chunk = second::read::<8>(src, at)?;
        at += 8 + u64::from(u32::from_be_bytes(chunk[4..].try_into().unwrap()));
        if at > end {
            return Err(Error::Short);
        }
        if chunk.starts_with(b"MTR") {
            return Ok(true);
        }
    }
    Err(Error::TooBig)
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn bytes(&mut self, n: usize) -> Res<&'a [u8]> {
        let data = self.0.get(..n).ok_or(Error::Short)?;
        self.0 = &self.0[n..];
        Ok(data)
    }
    fn byte(&mut self) -> Res<u8> {
        Ok(self.bytes(1)?[0])
    }
    fn seven(&mut self) -> Res<u8> {
        let b = self.byte()?;
        if b > 127 {
            Err(BAD)
        } else {
            Ok(b)
        }
    }
    fn short(&mut self) -> Res<u16> {
        Ok(u16::from_be_bytes(self.bytes(2)?.try_into().unwrap()))
    }
    fn long(&mut self) -> Res<u32> {
        Ok(u32::from_be_bytes(self.bytes(4)?.try_into().unwrap()))
    }
    fn chunk(&mut self) -> Res<(&'a [u8], &'a [u8])> {
        let id = self.bytes(4)?;
        let n = self.long()?;
        Ok((id, self.bytes(n as usize)?))
    }
}

fn label(data: &[u8], encoding: Charset) -> Res<String> {
    if data.len() > 1024 {
        return Err(Error::TooBig);
    }
    Ok(decode(data.split(|&x| x == 0).next().unwrap_or_default(), encoding).trim().into())
}

#[derive(Clone, Copy)]
struct Event {
    at: u32,
    serial: u16,
    status: u8,
    key: u8,
    value: u8,
}

#[derive(Default)]
struct Score {
    title: String,
    artist: String,
    events: Vec<Event>,
    end: u32,
    notes: usize,
}
impl Score {
    fn push(&mut self, at: u32, status: u8, key: u8, value: u8) -> Res<()> {
        if self.events.len() >= MAX_EVENTS {
            return Err(Error::TooBig);
        }
        if key > 127 || value > 127 {
            return Err(BAD);
        }
        let serial = self.events.len() as u16;
        self.events.try_reserve(1).map_err(|_| Error::NoMemory)?;
        self.events.push(Event { at, serial, status, key, value });
        Ok(())
    }
    fn note(&mut self, at: u32, end: u32, ch: u8, key: u8, vel: u8) -> Res<()> {
        if end <= at || ch >= 16 || vel == 0 {
            return Err(BAD);
        }
        self.push(at, 0x90 | ch, key, vel)?;
        self.push(end, 0x80 | ch, key, 0)?;
        self.notes += 1;
        Ok(())
    }
    fn order(&mut self) {
        // Expiry precedes a new note with the same pitch on the same tick.
        self.events.sort_unstable_by_key(|e| (e.at, e.status & 0xf0 != 0x80, e.serial));
    }
    fn read(src: &mut dyn Source) -> Res<Self> {
        let n = src.len();
        let raw = second::bytes(src, 0, n, LIMIT)?;
        let mut r = Reader(&raw);
        let (tag, data) = r.chunk()?;
        if !r.0.is_empty() {
            return Err(BAD);
        }
        let mut song = Self::default();
        match tag {
            b"melo" => mfi::read(&mut song, data)?,
            b"MMMD" => smaf::read(&mut song, &raw, data)?,
            _ => return Err(BAD),
        }
        if song.notes == 0 {
            return Err(BAD);
        }
        song.order();
        let mut held = 0;
        let mut same_time = 0;
        let mut prev = 0;
        for ev in &song.events {
            if ev.at > MAX_FRAMES {
                return Err(Error::TooBig);
            }
            same_time = if prev == ev.at { same_time + 1 } else { 1 };
            if same_time > 512 {
                return Err(Error::TooHeavy);
            }
            match ev.status >> 4 {
                8 => held -= 1,
                9 => held += 1,
                _ => (),
            }
            if held > 64 {
                return Err(Error::TooHeavy);
            }
            if held < 0 {
                return Err(BAD);
            }
            prev = ev.at;
        }
        song.end = song.end.max(prev);
        if song.end > MAX_FRAMES {
            return Err(Error::TooBig);
        }
        if held != 0 || song.end == 0 {
            return Err(BAD);
        }
        Ok(song)
    }

    fn smf(&self) -> Res<Vec<u8>> {
        // Division RATE/2 at the SMF default 500000 us per quarter makes
        // one tick exactly one output frame. No clock drift between tracks.
        let mut out = Vec::new();
        out.try_reserve_exact(32 + self.events.len() * 7).map_err(|_| Error::NoMemory)?;
        out.extend_from_slice(b"MThd\0\0\0\x06\0\0\0\x01");
        out.extend_from_slice(&((RATE / 2) as u16).to_be_bytes());
        out.extend_from_slice(b"MTrk\0\0\0\0");
        let mut prev = 0;
        for ev in &self.events {
            vlq(&mut out, ev.at - prev);
            out.extend_from_slice(&[ev.status, ev.key]);
            if ev.status & 0xf0 != 0xc0 {
                out.push(ev.value);
            }
            prev = ev.at;
        }
        vlq(&mut out, self.end - prev);
        out.extend_from_slice(&[0xff, 0x2f, 0]);
        let bytes = (out.len() - 22) as u32;
        out[18..22].copy_from_slice(&bytes.to_be_bytes());
        Ok(out)
    }
}

fn vlq(out: &mut Vec<u8>, n: u32) {
    for shift in [21, 14, 7] {
        if n >> shift != 0 {
            out.push((n >> shift) as u8 | 128);
        }
    }
    out.push((n & 127) as u8);
}

pub(super) fn probe(src: &mut dyn Source, _name: &str) -> Res<Info> {
    let song = Score::read(src)?;
    Ok(Info {
        title: song.title,
        artist: song.artist,
        codec: Some(Codec::Render),
        rate: RATE,
        channels: 2,
        ms: ((u64::from(song.end) * 1000 + u64::from(RATE / 2)) / u64::from(RATE)) as u32,
        ..Info::default()
    })
}

pub(super) fn open(
    mut src: Box<dyn Source>,
    name: &str,
    beside: Option<Arc<dyn render::Beside>>,
) -> Res<Box<dyn Demux>> {
    let bytes = Score::read(&mut *src)?.smf()?;
    Ok(Box::new(render::RenderDemux::open(&mut bytes.as_slice(), (2, 0), name, beside)?))
}
