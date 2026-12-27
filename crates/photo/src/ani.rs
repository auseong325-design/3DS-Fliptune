// SPDX-License-Identifier: MIT
//! Animated Windows cursors. Timing and order belong to steps, not stored icons.
use super::*;
use alloc::sync::Arc;
type Icon = (u64, usize, u32);
pub(super) struct Ani {
    steps: Vec<Icon>,
    at: usize,
    loader: Option<Loader>,
}
fn word(v: &[u8], i: usize) -> Res<u32> {
    Ok(u32::from_le_bytes(v.get(i..i + 4).ok_or(BAD)?.try_into().map_err(|_| BAD)?))
}
impl Ani {
    pub fn open(src: &mut dyn Source) -> Res<Self> {
        let mut b = [0; 12];
        src.read_full(0, &mut b)?;
        if &b[..4] != b"RIFF" || &b[8..] != b"ACON" {
            return Err(BAD);
        }
        let mut end = word(&b, 4)? as u64 + 8;
        if end > src.len() {
            return Err(BAD);
        }
        let mut frames = Vec::new();
        frames.try_reserve_exact(256).map_err(|_| Error::NoMemory)?;
        let mut pos = 12;
        let mut back = None;
        let mut anih = [0; 36];
        let (mut sequence, mut rates) = (Vec::new(), Vec::new());
        for _ in 0..512 {
            if pos == end {
                if let Some((next, outer)) = back.take() {
                    pos = next;
                    end = outer;
                    continue;
                }
                break;
            }
            if pos + 8 > end {
                return Err(BAD);
            }
            src.read_full(pos, &mut b[..8])?;
            let n = word(&b, 4)? as usize;
            pos += 8;
            let next = pos + n as u64 + (n & 1) as u64;
            if next > end {
                return Err(BAD);
            }
            match &b[..4] {
                b"anih" if n >= 36 => src.read_full(pos, &mut anih)?,
                b"rate" | b"seq " if n <= 4096 => {
                    let v = if &b[..4] == b"rate" { &mut rates } else { &mut sequence };
                    *v = bytes(n)?;
                    src.read_full(pos, v)?;
                }
                b"LIST" if n >= 4 && back.is_none() => {
                    src.read_full(pos, &mut b[..4])?;
                    if &b[..4] == b"fram" {
                        back = Some((next, end));
                        end = pos + n as u64;
                        pos += 4;
                        continue;
                    }
                }
                b"icon" if back.is_some() && frames.len() < 256 => frames.push((pos, n)),
                _ => {}
            }
            pos = next
        }
        let count = word(&anih, 8)? as usize;
        let flags = word(&anih, 32)?;
        if frames.len() != word(&anih, 4)? as usize || !(2..=1024).contains(&count) || flags & 1 == 0 {
            return Err(BAD);
        }
        let mut steps = Vec::new();
        steps.try_reserve_exact(count).map_err(|_| Error::NoMemory)?;
        for j in 0..count {
            let k = if flags & 2 == 0 { j } else { word(&sequence, 4 * j)? as usize };
            let (pos, n) = *frames.get(k).ok_or(BAD)?;
            let rate = if rates.is_empty() { word(&anih, 28)? } else { word(&rates, 4 * j)? };
            steps.push((pos, n, ((rate as u64 * 1000 + 30) / 60).clamp(1, 600000) as u32))
        }
        Ok(Self { steps, at: 0, loader: None })
    }
    pub fn step(&mut self, src: &mut dyn Source, canvas: &mut [u8], fit: Fit, room: usize) -> Res<Progress> {
        let Some(&(at, n, delay_ms)) = self.steps.get(self.at) else { return Ok(Progress::End) };
        if let Some(l) = &mut self.loader {
            if !l.step()? {
                return Ok(Progress::More);
            }
            let p = self.loader.take().ok_or(BAD)?.take()?;
            if (p.w, p.h) != (fit.w, fit.h) {
                return Err(BAD);
            }
            for (dest, &[r, g, b]) in canvas.as_chunks_mut::<4>().0.iter_mut().zip(p.rgb.as_chunks::<3>().0) {
                *dest = [b, g, r, 255]
            }
            self.at += 1;
            return Ok(Progress::Frame { delay_ms });
        }
        let left = room.checked_sub(n).ok_or(Error::TooBig)?;
        if n > 262144 {
            return Err(Error::TooBig);
        }
        let mut data = bytes(n)?;
        for (j, part) in data.chunks_mut(32768).enumerate() {
            src.read_full(at + 32768 * j as u64, part)?
        }
        if !matches!(data.get(..4), Some([0, 0, 1 | 2, 0])) {
            return Err(BAD);
        }
        let mut loader = Loader::open(Box::new(Arc::new(data)), fit, left)?;
        loader.ground(PAPER);
        self.loader = Some(loader);
        Ok(Progress::More)
    }
}
