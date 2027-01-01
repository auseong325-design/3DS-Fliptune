// SPDX-License-Identifier: MIT
//! One access unit per variable-size record. Both readers share exact seeks,
//! a bounded sparse index and an independent, incremental pass to find the end.
use super::*;
use ft_base::{Pane, Window};

const READ: usize = 24 << 10;
const MARKS: usize = 2048;
const STEP: u64 = 64;

pub(super) trait Layout: Send {
    /// Bytes sufficient to decide even the largest record.
    const MAX: usize;
    fn record(&self, bytes: &[u8]) -> Res<Record>;
}

#[derive(Debug)]
pub(super) struct Record {
    pub skip_bits: usize,
    pub bytes: usize,
    pub size: usize,
}

impl Record {
    /// LATM payloads need not start at a byte boundary.
    pub fn copy(&self, src: &[u8], out: &mut [u8]) -> Res<usize> {
        let out = out.get_mut(..self.bytes).ok_or(Error::Short)?;
        let (start, rem) = (self.skip_bits / 8, self.skip_bits % 8);
        let through = start + self.bytes + (rem != 0) as usize;
        let body = src.get(start..through).ok_or(Error::Short)?;
        if rem == 0 {
            out.copy_from_slice(body);
        } else {
            for (byte, pair) in out.iter_mut().zip(body.windows(2)) {
                *byte = pair[0] << rem | pair[1] >> (8 - rem);
            }
        }
        Ok(self.bytes)
    }
}

#[derive(Clone, Copy)]
struct Mark {
    unit: u64,
    at: u64,
}

struct Framed<L> {
    input: Window<Box<dyn Source>>,
    other: Pane,
    stream: Stream,
    layout: L,
    pos: Mark,
    scanned: Mark,
    end: u64,
    step: u64,
    marks: Vec<u64>,
    warm: u64,
    target: u64,
    beside: Option<Arc<dyn render::Beside>>,
}

pub(super) fn open<L: Layout + 'static>(
    src: Box<dyn Source>,
    layout: L,
    stream: Stream,
    first: u64,
    end: u64,
    warm: u32,
    beside: Option<Arc<dyn render::Beside>>,
) -> Res<Box<dyn Demux>> {
    if end > src.len() || first >= end || stream.packet_frames == 0 || L::MAX > READ {
        return Err(Error::Bad("frame limits"));
    }
    let pos = Mark { unit: 0, at: first };
    let mut marks = Vec::new();
    marks.try_reserve_exact(MARKS).map_err(|_| Error::NoMemory)?;
    marks.push(first);
    Ok(Box::new(Framed {
        input: Window::new(src, READ),
        other: Pane::default(),
        stream,
        layout,
        pos,
        scanned: pos,
        end,
        step: STEP,
        marks,
        warm: warm as u64,
        target: 0,
        beside,
    }))
}

impl<L: Layout> Framed<L> {
    fn one(&mut self, mark: Mark, out: Option<&mut [u8]>) -> Res<(Mark, usize)> {
        let look = (self.end - mark.at).min(L::MAX as u64) as usize;
        let data = self.input.get(mark.at, look)?;
        let r = self.layout.record(data)?;
        if r.size > data.len() || r.size == 0 || r.bytes == 0 || r.bytes > self.stream.packet_bytes as usize {
            return Err(Error::Bad("frame bounds"));
        }
        if let Some(buf) = out {
            r.copy(&data[..r.size], buf)?;
        }
        let next = Mark { unit: mark.unit + 1, at: mark.at + r.size as u64 };
        if mark.unit == self.scanned.unit {
            self.scanned = next;
            if next.unit % self.step == 0 {
                if self.marks.len() == MARKS {
                    for n in 0..MARKS / 2 {
                        self.marks[n] = self.marks[n * 2];
                    }
                    self.marks.truncate(MARKS / 2);
                    self.step *= 2;
                }
                self.marks.push(next.at);
            }
        }
        Ok((next, r.bytes))
    }

    fn index(&mut self) -> Res<Study> {
        let from = self.scanned.at;
        // Also cap CPU for pathological files of tiny records.
        for _ in 0..256 {
            if self.scanned.at >= self.end || self.scanned.at - from >= (READ - L::MAX) as u64 {
                break;
            }
            self.one(self.scanned, None)?;
        }
        if self.scanned.at == self.end {
            let length = self.scanned.unit * self.stream.packet_frames as u64;
            self.stream.frames = Some(length.saturating_sub(self.stream.start as u64));
            Ok(Study { length: self.stream.frames, ..Study::default() })
        } else {
            Ok(Study { more: true, ..Study::default() })
        }
    }
}

impl<L: Layout> Demux for Framed<L> {
    fn stream(&self) -> &Stream {
        &self.stream
    }

    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        if self.pos.at == self.end {
            return Ok(None);
        }
        let frames = self.stream.packet_frames;
        let at = self.pos.unit * frames as u64;
        let (next, len) = self.one(self.pos, Some(out))?;
        self.pos = next;
        Ok(Some(Packet { len, at, frames, warm_up: at + frames as u64 <= self.target }))
    }

    fn seek(&mut self, to: u64) -> Res<u64> {
        let every = self.stream.packet_frames as u64;
        let unit = to.saturating_sub(self.warm) / every;
        let index = (unit / self.step).min(self.marks.len() as u64 - 1);
        let mut p = Mark { at: self.marks[index as usize], unit: index * self.step };
        if self.scanned.unit <= unit && self.scanned.unit > p.unit {
            p = self.scanned;
        }
        let mut last = p.at;
        while p.unit < unit && p.at < self.end {
            p = self.one(p, None)?.0;
            if p.at - last >= 65536 {
                if let Some(b) = self.beside.as_deref() {
                    b.rest(p.at, self.end)?;
                }
                last = p.at;
            }
        }
        self.pos = p;
        self.target = to;
        Ok(p.unit * every)
    }

    fn study(&mut self) -> Res<Study> {
        if self.stream.frames.is_some() {
            return Ok(Study::default());
        }
        self.input.exchange(&mut self.other);
        let result = self.index();
        self.input.exchange(&mut self.other);
        result
    }
}
