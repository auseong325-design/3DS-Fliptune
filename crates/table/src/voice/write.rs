// SPDX-License-Identifier: GPL-3.0-only
//! The display sends whole groups of four ADPCM blocks. A stalled card cannot hold the pen.
use super::*;
use core::sync::atomic::{
    AtomicBool, AtomicU32,
    Ordering::{Acquire, Release},
};
use ft_base::{
    sync::{fifo, Rx, Tx},
    Date, Files,
};
use ft_drawer::voice::{self, Format};
use tape::{Reader, Reel};
use work::{Bench, Go, Job, Watch, Work};

const GROUP: usize = 4 * 505;
pub(super) const LIMIT: usize = 120_000_000;

// Leave a sector for the header and room to update the month index.
pub(super) fn capacity(bytes: u64, pcm: bool) -> usize {
    let data = bytes.saturating_sub(512 + 16384);
    let frames = if pcm { data / 2 } else { (data / 256).saturating_mul(505) };
    frames.min(LIMIT as u64) as usize
}
pub(super) const SIGN: &[u8] = b"FTrec1";
const OFFSET: usize = 472;
enum InputSide {
    Mic(Rx<Vec<i16>>),
    Edit { note: Box<Note>, src: Option<Reader>, reel: Box<Reel> },
}
pub(super) struct Writing {
    pub capturing: bool,
    pub percent: u32,
    progress: Arc<AtomicU32>,
    pending: Vec<i16>,
    tx: Tx<Vec<i16>>,
    end: Arc<AtomicBool>,
    answer: Rx<Res<Note>>,
    work: Watch,
}
impl Writing {
    pub fn start(out: &mut Vec<Intent>, date: Date, format: Format, song: Song, edit: Option<(Note, Reel)>) -> Self {
        let (tx, rx) = fifo(64);
        let (give, answer) = fifo(1);
        let end = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicU32::new(0));
        let capturing = edit.is_none();
        let source = match edit {
            Some((note, reel)) => InputSide::Edit { note: Box::new(note), src: None, reel: Box::new(reel) },
            None => InputSide::Mic(rx),
        };
        let writer = Writer {
            date,
            song,
            format,
            source,
            end: end.clone(),
            progress: progress.clone(),
            give,
            rate: EAR_RATE,
            note: None,
            data: Vec::with_capacity(16384),
            frames: 0,
            place: 512,
            done: false,
            sealed: false,
            stage: 0,
        };
        let work = Work::new(writer);
        let watch = work.send(out);
        Self { capturing, percent: 0, progress, pending: Vec::with_capacity(GROUP), tx, end, answer, work: watch }
    }
    pub fn advanced(&mut self) -> bool {
        let new = self.progress.load(Acquire);
        core::mem::replace(&mut self.percent, new) != new
    }
    pub fn push(&mut self, mut v: &[i16]) -> Res<()> {
        while !v.is_empty() {
            let n = v.len().min(GROUP - self.pending.len());
            self.pending.extend_from_slice(&v[..n]);
            v = &v[n..];
            if self.pending.len() == GROUP {
                self.tx
                    .put(core::mem::replace(&mut self.pending, Vec::with_capacity(GROUP)))
                    .map_err(|_| Error::Io(-1))?;
            }
        }
        Ok(())
    }
    pub fn finish(&mut self) -> bool {
        if !core::mem::take(&mut self.capturing) {
            return true;
        }
        let ok = self.pending.is_empty() || self.tx.put(core::mem::take(&mut self.pending)).is_ok();
        self.end.store(true, Release);
        ok
    }
    pub fn cancel_copy(&self) {
        if !self.capturing {
            self.end.store(true, Release);
        }
    }
    pub fn take(&mut self) -> Option<Res<Note>> {
        self.answer.take().or_else(|| self.work.is_over().then(|| self.answer.take().unwrap_or(Err(Error::Stopped))))
    }
}
impl Drop for Writing {
    fn drop(&mut self) {
        self.finish();
    }
}

struct Writer {
    date: Date,
    song: Song,
    format: Format,
    source: InputSide,
    end: Arc<AtomicBool>,
    progress: Arc<AtomicU32>,
    give: Tx<Res<Note>>,
    rate: u32,
    note: Option<Note>,
    data: Vec<u8>,
    frames: usize,
    place: u64,
    done: bool,
    sealed: bool,
    stage: usize,
}
impl Job for Writer {
    fn step(&mut self, b: &Bench) -> Go {
        match self.advance(b) {
            Ok(g) if g != Go::Over => g,
            result => {
                let answer = result.and_then(|_| self.note.take().ok_or(Error::Short));
                let _ = self.give.put(answer);
                Go::Over
            }
        }
    }
}
impl Writer {
    fn advance(&mut self, b: &Bench) -> Res<Go> {
        let wait = Go::Wait(50);
        let closed = self.end.load(Acquire);
        if matches!(self.source, InputSide::Edit { .. }) && closed && !self.sealed {
            if let Some(note) = self.note.as_ref().filter(|_| self.stage >= 5) {
                let Some(card) = b.writing().filter(|_| b.still()) else { return Ok(wait) };
                card.remove(&note.path())?;
            }
            return Err(Error::Stopped);
        }
        // A partial last block is encoded only after the producer has handed in its tail.
        if !self.done && (self.frames < self.rate as usize / 2 || self.data.len() < 8192) {
            let mut block = Vec::new();
            match &mut self.source {
                InputSide::Mic(rx) => match rx.take() {
                    Some(v) => block = v,
                    None if closed || b.hurry => self.done = true,
                    None => return Ok(wait),
                },
                InputSide::Edit { note, src, reel } => {
                    let Some(card) = b.reading() else { return Ok(wait) };
                    let Some(r) = src else {
                        let r = Reader::open(card, note)?;
                        self.rate = r.layout.rate;
                        if reel.cut.frames() > LIMIT {
                            return Err(Error::TooBig);
                        }
                        *src = Some(r);
                        return Ok(Go::On);
                    };
                    reel.pull(r, &mut block, GROUP)?;
                    self.done = reel.done == reel.cut.frames();
                    self.progress
                        .store(((100 * reel.done as u64 / reel.cut.frames().max(1) as u64).min(99)) as u32, Release);
                }
            }
            if !block.is_empty() {
                self.frames += block.len();
                if self.frames > LIMIT {
                    return Err(Error::TooBig);
                }
                let mut head = true;
                voice::write(self.rate, self.format, &block, |p| {
                    if !head {
                        self.data.extend_from_slice(p)
                    }
                    head = false;
                    Ok(())
                })?;
            }
            return Ok(Go::On);
        }
        if self.done && self.frames < self.rate as usize / 2 {
            return Err(Error::Short);
        }
        let Some(card) = b.writing().filter(|_| b.still()) else { return Ok(wait) };
        if self.stage < 3 {
            card.make_dir(["/3ds", "/3ds/Fliptune", store::ROOT][self.stage])?;
            self.stage += 1;
        } else if self.note.is_none() {
            let mut note = store::create(card, self.date, "wav")?;
            note.song = core::mem::take(&mut self.song);
            if let InputSide::Edit { note: old, .. } = &self.source {
                note.pin = old.pin;
                note.at = old.at;
                note.from = old.from.clone();
            }
            self.note = Some(note);
        } else if let Some(n) = &self.note {
            let path = n.path();
            if self.stage == 3 {
                card.make_dir(ft_base::files::folder(&path))?;
                self.stage += 1;
            } else if self.stage == 4 {
                // Keep the length open until stop. Both editions already read zero as “to EOF”.
                let mut chunk = marked_header(self.rate, self.format, 0)?;
                let first = self.data.len().min(16384 - 512);
                chunk.extend_from_slice(&self.data[..first]);
                // The name was chosen in an earlier turn. Another take may own it now.
                match card.size(&path) {
                    Ok(_) => {
                        if let Some(old) = self.note.take() {
                            self.song = old.song;
                        }
                        return Ok(Go::On);
                    }
                    Err(Error::Missing) => {}
                    Err(e) => return Err(e),
                }
                if !b.still() {
                    return Ok(wait);
                }
                card.write(&path, &chunk)?;
                self.place += first as u64;
                self.data.drain(..first);
                self.stage += 1;
            } else if !self.data.is_empty() {
                let n = self.data.len().min(16384);
                card.write_at(&path, self.place, &self.data[..n])?;
                self.place += n as u64;
                self.data.drain(..n);
            } else if !self.sealed {
                card.write_at(&path, 0, &marked_header(self.rate, self.format, self.frames)?)?;
                self.sealed = true;
            } else if self.stage == 5 {
                card.write_at(&path, OFFSET as u64, &[0; 6])?;
                self.stage += 1;
            } else if b.guarded(|c| store::index_voice(c, n)).transpose()?.is_some() {
                return Ok(Go::Over);
            } else {
                return Ok(wait);
            }
        }
        Ok(Go::On)
    }
}
fn marked_header(rate: u32, format: Format, frames: usize) -> Res<Vec<u8>> {
    let mut h = voice::header(rate, format, frames)?;
    h[OFFSET..OFFSET + SIGN.len()].copy_from_slice(SIGN);
    Ok(h)
}
// A torn final sector can contain just the low bytes of either counter.
pub(super) fn unseal(h: &mut [u8]) -> bool {
    if h.len() < 512 || h.get(OFFSET..OFFSET + SIGN.len()) != Some(SIGN) || &h[504..508] != b"data" {
        return false;
    }
    h[508..512].fill(0);
    if &h[40..44] == b"fact" {
        h[48..52].fill(0);
    }
    true
}
pub(super) fn repair(card: &dyn Files, n: &Note) -> Res<()> {
    if n.place != Place::Ctr || n.trash() {
        return Ok(());
    }
    let mut src = card.open(&n.path())?;
    if src.len() <= 512 {
        return Ok(());
    }
    let mut h = [0; 512];
    src.read_full(0, &mut h)?;
    if !unseal(&mut h) {
        return Ok(());
    }
    let layout = ft_drawer::voice::Layout::read(&h, src.len())?;
    if layout.start != 512 || layout.block != if layout.format == Format::Pcm { 2 } else { 256 } {
        return Ok(());
    }
    let mut original = marked_header(layout.rate, layout.format, 0)?;
    original[4..8].copy_from_slice(&h[4..8]);
    if original != h {
        return Ok(());
    }
    let frames = ((src.len() as usize - 512) / layout.block * layout.per).min(LIMIT);
    if frames == 0 {
        return Err(Error::Short);
    }
    drop(src);
    card.write_at(&n.path(), 0, &voice::header(layout.rate, layout.format, frames)?)
}
