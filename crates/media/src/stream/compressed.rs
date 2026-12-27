// SPDX-License-Identifier: MIT
//! Only the decoder can cut a packet in the middle. The first 9 bytes say how much to keep,
//! whether to reset before decoding and how many frames of fade are left.
use super::*;
const PREFIX: &[u8] = b"ft.loop\0";

pub(crate) fn mark(t: &mut Stream, from: u32, to: u32) {
    if from >= to || to as u64 > t.length() || to - from < t.rate / 100 || t.packet_frames > 65535 {
        return;
    }
    if t.extra.try_reserve(16).is_err() {
        return;
    }
    let n = t.extra.len();
    t.extra.resize(n + 16, 0);
    t.extra.copy_within(..n, 16);
    t.extra[..8].copy_from_slice(PREFIX);
    t.extra[8..12].copy_from_slice(&from.to_le_bytes());
    t.extra[12..16].copy_from_slice(&to.to_le_bytes());
    t.frames = Some(to as u64 * 2 - from as u64 + t.rate as u64 * 8);
    t.packet_bytes += 9;
}

pub(crate) fn apply(inner: Box<dyn Demux>) -> Box<dyn Demux> {
    let t = inner.stream();
    if !matches!(t.codec, Codec::Opus | Codec::Vorbis | Codec::Hca)
        || t.extra.len() < 16
        || !t.extra.starts_with(PREFIX)
    {
        return inner;
    }
    let mut r = Rd::new(&t.extra[8..]);
    let (Ok(from), Ok(to)) = (r.u32le(), r.u32le()) else { return inner };
    if from >= to {
        return inner;
    }
    let period = (to - from) as u64;
    let to = to as u64 + t.start as u64;
    Box::new(Loop { inner, at: 0, period, stop: to, raw: 0, reset: false })
}
struct Loop {
    inner: Box<dyn Demux>,
    at: u64,
    period: u64,
    stop: u64,
    raw: u64,
    reset: bool,
}
impl Loop {
    fn jump(&mut self) -> Res<()> {
        self.raw =
            if self.at < self.stop { self.at } else { self.stop - self.period + (self.at - self.stop) % self.period };
        // The Opus predictor needs history even before the normal 80 ms seek margin.
        let extra = if self.stream().codec == Codec::Opus { self.period.min(24000) } else { 0 };
        self.inner.seek(self.raw.saturating_sub(extra))?;
        self.reset = true;
        Ok(())
    }
}
impl Demux for Loop {
    fn stream(&self) -> &Stream {
        self.inner.stream()
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        self.at = to.min(self.stream().length() + self.stream().start as u64);
        self.jump()?;
        Ok(self.at)
    }
    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        let end = self.stream().length() + self.stream().start as u64;
        if self.at >= end {
            return Ok(None);
        }
        if self.raw >= self.stop {
            self.jump()?
        }
        let Some(p) = self.inner.next(out.get_mut(9..).ok_or(Error::Short)?)? else { return Ok(None) };
        let skip = self.raw.saturating_sub(p.at).min(p.frames as u64);
        let n = (p.frames as u64 - skip).min(self.stop - self.raw).min(end - self.at);
        if p.at > self.raw && n != 0 {
            return Err(Error::Bad("loop packet time"));
        }
        let remaining = if self.at >= self.stop + self.period { (end - self.at) as u32 } else { 0 };
        out[..2].copy_from_slice(&(skip as u16).to_le_bytes());
        out[2..4].copy_from_slice(&(n as u16).to_le_bytes());
        out[4..8].copy_from_slice(&remaining.to_le_bytes());
        out[8] = core::mem::take(&mut self.reset) as u8;
        let at = self.at;
        self.at += n;
        self.raw += n;
        Ok(Some(Packet { len: p.len + 9, frames: n as u32, at, warm_up: n == 0 }))
    }
}
