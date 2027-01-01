// SPDX-License-Identifier: MIT
//! The backing decoder always sees original frame numbers, even in the fade.
use super::*;

pub(super) fn wrap(mut t: Stream, inner: Box<dyn Reader>) -> Track {
    let Some((from, to)) = t.loop_points() else { return (t, inner) };
    let original = t.length();
    let period = to - from;
    let fade = to + period;
    t.frames = Some(fade + 8 * t.rate as u64);
    (t, Box::new(Repeat { inner, original, period, to, at: 0, source: 0, fade }))
}
struct Repeat {
    inner: Box<dyn Reader>,
    original: u64,
    period: u64,
    to: u64,
    at: u64,
    source: u64,
    fade: u64,
}
impl Reader for Repeat {
    fn single_pass(&mut self, t: &mut Stream) -> Res<()> {
        if self.at != 0 || self.source != 0 {
            return Err(Error::Bad("single pass after first read"));
        }
        t.frames = Some(self.original);
        t.extra[4..12].fill(0); // GAME loop points. Leave the track count intact.
                                // Keep the alignment adapter for inner readers that seek to an earlier block.
                                // Neither the repeat nor the fade is reachable at the exclusive end.
        self.to = self.original;
        self.fade = self.original;
        Ok(())
    }
    fn seek(&mut self, _: File, t: &Stream, to: u64) -> Res<u64> {
        self.at = to.min(t.length());
        self.source = u64::MAX;
        Ok(self.at)
    }
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        let end = t.length();
        if self.at >= end {
            return Ok(None);
        }
        let from = self.to - self.period;
        let raw = if self.at < self.to { self.at } else { from + (self.at - self.to) % self.period };
        if self.source != raw {
            self.inner.seek(s, t, raw)?;
        }
        let p = self.inner.next(s, t, out)?.ok_or(Error::Short)?;
        self.source = p.at + p.frames as u64;
        if raw < p.at || raw >= self.source {
            return Err(Error::Short);
        }
        let n = (self.source - raw).min(self.to - raw).min(end - self.at) as usize;
        let stride = t.channels as usize * 2;
        let skip = (raw - p.at) as usize * stride;
        let len = n * stride;
        if skip != 0 {
            out.copy_within(skip..skip + len, 0)
        }
        if self.at >= self.fade {
            let span = end - self.fade;
            let step = (1u64 << 47).div_ceil(span);
            let mut gain = (end - self.at) * step;
            for pair in out[..len].chunks_exact_mut(stride) {
                for v in pair.as_chunks_mut::<2>().0 {
                    let a = i16::from_le_bytes([v[0], v[1]]) as i32;
                    v.copy_from_slice(&(((a * (gain >> 32) as i32) >> 15) as i16).to_le_bytes());
                }
                gain = gain.saturating_sub(step);
            }
        }
        let at = self.at;
        self.at += n as u64;
        packet(len, at, n as u32)
    }
}
#[cfg(test)]
#[test]
fn two_passes_then_fade() {
    let mut b = alloc::vec![0;44];
    b[..4].copy_from_slice(b"SWAV");
    b[16..20].copy_from_slice(b"DATA");
    b[24..28].copy_from_slice(&[1, 1, 128, 62]);
    b[30] = 1;
    b[32] = 1;
    b[36..].copy_from_slice(&[1, 0, 2, 0, 0, 64, 0, 32]);
    let mut d = crate::open(Box::new(alloc::sync::Arc::new(b)), "").unwrap();
    assert_eq!(d.stream().length(), 128006);
    let mut out = [0; 8];
    assert_eq!(d.next(&mut out).unwrap().unwrap().frames, 4);
    assert_eq!(d.next(&mut out).unwrap().unwrap().at, 4);
    assert_eq!(out[..4], [0, 64, 0, 32]);
    d.seek(64006).unwrap();
    d.next(&mut out).unwrap();
    assert_eq!(out[..4], [0, 32, 255, 15]);
    d.seek(128006).unwrap();
    assert!(d.next(&mut out).unwrap().is_none())
}
