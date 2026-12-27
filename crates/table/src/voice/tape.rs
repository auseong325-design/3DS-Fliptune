// SPDX-License-Identifier: GPL-3.0-only
//! WAV windows. The operator sees source frame numbers, even while playing in reverse.
use super::*;
use ft_base::{Files, Source};
use ft_drawer::voice::Layout;
use ft_view::words::{Pair, Words};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) enum Effect {
    #[default]
    Plain,
    Slow,
    Fast,
    Back,
    Robot,
}
impl Effect {
    pub fn speed(self) -> usize {
        match self {
            Self::Fast => 384,
            Self::Slow => 184,
            _ => 256,
        }
    }
    pub fn name(self, w: &Words) -> &'static str {
        w.say(match self {
            Self::Plain => Pair("효과 없음", "No effect"),
            Self::Slow => Pair("느리게", "Slow"),
            Self::Fast => Pair("빠르게", "Fast"),
            // tr: effect: played backwards
            Self::Back => Pair("거꾸로", "Reverse"),
            Self::Robot => Pair("로봇", "Robot"),
        })
    }
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) struct Cut {
    pub first: usize,
    pub last: usize,
    pub fx: Effect,
}
impl Cut {
    pub fn frames(self) -> usize {
        ((self.last - self.first) as u64 * 256 / self.fx.speed() as u64) as usize
    }
    pub fn position(self, n: usize) -> usize {
        let p = (n as u64 * self.fx.speed() as u64 / 256) as usize;
        if self.fx == Effect::Back {
            self.last.saturating_sub(p).max(self.first)
        } else {
            (self.first + p).min(self.last)
        }
    }
}
pub(super) const COLUMNS: usize = 320;
#[derive(Default, Clone)]
pub(super) struct Strip {
    pub levels: Vec<u16>,
    pub peak: u16,
    pub frames: usize,
}
impl Strip {
    pub fn push(&mut self, v: &[i16], width: usize) {
        let width = width.max(1);
        for block in v.chunks(width) {
            let high = peak(block);
            self.peak = self.peak.max(high);
            if self.levels.len() == COLUMNS {
                self.levels.remove(0);
            }
            self.levels.push(high);
            self.frames += block.len();
        }
    }
}
pub(super) fn peak(v: &[i16]) -> u16 {
    v.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0)
}
pub(super) struct File {
    pub layout: Layout,
    pub strip: Strip,
    pub repair: bool,
}
pub(super) struct Reader {
    src: Box<dyn Source>,
    pub layout: Layout,
    data: Vec<u8>,
    repair: bool,
}
impl Reader {
    pub fn open(card: &dyn Files, n: &Note) -> Res<Self> {
        let mut src = card.open(&n.path())?;
        let mut data = vec![0; 8192];
        let bytes = src.len().min(8192) as usize;
        src.read_full(0, &mut data[..bytes])?;
        let repair = n.place == Place::Ctr && !n.trash() && write::unseal(&mut data[..bytes]);
        let layout = Layout::read(&data[..bytes], src.len())?;
        if layout.frames == 0 {
            return Err(Error::Short);
        }
        Ok(Self { src, layout, data, repair })
    }
    pub fn get(&mut self, at: usize, v: &mut [i16]) -> Res<()> {
        let l = self.layout;
        let start = at / l.per * l.block;
        let skip = at % l.per;
        let bytes = (skip + v.len()).div_ceil(l.per) * l.block;
        let size = bytes.min(l.bytes.saturating_sub(start));
        self.data.resize(size, 0);
        self.src.read_full((l.start + start) as u64, &mut self.data)?;
        if l.samples(&self.data, skip, v) != v.len() {
            return Err(Error::Short);
        }
        Ok(())
    }
}
/// Read all of a short note. For long notes take a slice at every column, in order.
pub(super) fn inspect(n: Note, out: &mut Vec<Intent>) -> Asked<Res<File>> {
    let mut reader: Option<Reader> = None;
    let mut strip = Strip::default();
    let mut v = Vec::new();
    work::steps(out, move |card| {
        let Some(r) = &mut reader else {
            reader = Some(Reader::open(card, &n)?);
            return Ok(None);
        };
        let l = r.layout;
        let width = l.frames.div_ceil(COLUMNS);
        let start = strip.levels.len() * width;
        let cols = (2020 / width).max(1);
        v.resize((l.frames - start).min(cols * width).min(2020), 0);
        r.get(start, &mut v)?;
        strip.push(&v, width);
        let end = (strip.levels.len() * width).min(l.frames);
        strip.frames = end;
        Ok((end == l.frames).then(|| File { layout: l, repair: r.repair, strip: core::mem::take(&mut strip) }))
    })
}

/// Output cursor and effect history survive the joins of the card buffers.
pub(super) struct Reel {
    pub cut: Cut,
    pub done: usize,
    gain: i32,
    comb: [i16; 128],
    raw: Vec<i16>,
}
impl Reel {
    pub fn new(cut: Cut, peak: u16) -> Self {
        Self {
            cut,
            done: 0,
            gain: (26000 * 256 / i32::from(peak.max(1))).clamp(256, 1536),
            comb: [0; 128],
            raw: Vec::new(),
        }
    }
    pub fn pull(&mut self, r: &mut Reader, into: &mut Vec<i16>, max: usize) -> Res<()> {
        let count = (self.cut.frames() - self.done).min(max);
        if count == 0 {
            return Ok(());
        }
        let back = self.cut.fx == Effect::Back;
        let step = self.cut.fx.speed();
        let phase = self.done.wrapping_mul(step) & 255;
        let from = self.cut.position(self.done);
        let start = if back { from - count } else { from };
        let end = if back { from } else { (start + ((count - 1) * step + phase) / 256 + 2).min(self.cut.last) };
        self.raw.resize(end - start, 0);
        r.get(start, &mut self.raw)?;
        for j in 0..count {
            let pos = phase + j * step;
            let k = if back { count - 1 - j } else { pos >> 8 };
            let a = self.raw[k] as i32;
            let b = self.raw.get(k + 1).copied().unwrap_or(self.raw[k]) as i32;
            let mut y = a + (((b - a) * (pos & 255) as i32) >> 8);
            if self.cut.fx == Effect::Robot {
                let old = &mut self.comb[(self.done + j) & 127];
                y = (y * 90 + *old as i32 * 166) >> 8;
                *old = y as i16;
                let triangle = ((self.done + j) & 255) as i32 - 128;
                y = (y * (24 + triangle.abs() * 3)) >> 7;
            }
            into.push(((y * self.gain) >> 8).clamp(-32768, 32767) as i16);
        }
        self.done += count;
        Ok(())
    }
}
