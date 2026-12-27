// SPDX-License-Identifier: MIT
//! Streaming Wuffs frames. A WebP ANMF payload is itself a set of still-image chunks.
use super::*;
const CHUNK: usize = 32768;
unsafe extern "C" {
    fn ft_photo_size(kind: u32) -> usize;
    fn ft_photo_decode(
        state: *mut u64,
        kind: u32,
        src: *mut u8,
        n: usize,
        closed: i32,
        info: *mut u32,
        dest: *mut u8,
        capacity: usize,
        work: *mut u8,
        len: usize,
    ) -> i32;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    More,
    Frame { delay_ms: u32 },
    End,
}
#[derive(Clone, Copy)]
enum Stage {
    Chunk,
    Decode,
    Backup,
    Composite,
    Ready,
    Dispose,
    End,
    Failed,
}
pub struct Animation {
    sequence: ft_image::Sequence,
    ani: Option<crate::ani::Ani>,
    src: Box<dyn Source>,
    kind: u32,
    state: Vec<u64>,
    input: Vec<u8>,
    canvas: Vec<u8>,
    work: Vec<u8>,
    extra: Vec<u8>,
    w: usize,
    h: usize,
    left: usize,
    at: u64,
    end: u64,
    read: usize,
    filled: usize,
    shown: usize,
    meta: [u32; 11],
    rect: [usize; 4],
    disposal: u32,
    delay: u32,
    loops: u32,
    web: bool,
    opaque: bool,
    riff: u64,
    next: u64,
    blend: bool,
    cursor: usize,
    stage: Stage,
}
fn le(b: &[u8]) -> usize {
    b.iter().rev().fold(0, |v, &x| (v << 8) | x as usize)
}
fn resize(v: &mut Vec<u8>, n: usize, left: &mut usize) -> Res<()> {
    if n > v.len() {
        *left = left.checked_sub(n - v.len()).ok_or(Error::TooBig)?;
        drop(core::mem::take(v));
        *v = bytes(n)?;
    }
    Ok(())
}
impl Animation {
    pub fn open(mut src: Box<dyn Source>, limit: usize) -> Res<Self> {
        let (k, w, h) = ft_image::look(&mut src)?;
        let kind = match k {
            Kind::Gif => 1,
            Kind::Png => 2,
            Kind::Webp => 3,
            Kind::Icon => 4,
            Kind::Modern(1) => 5,
            _ => return Err(BAD),
        };
        if w.max(h) > 16384 || src.len() > 1 << 30 {
            return Err(Error::TooBig);
        }
        let (w, h) = (w as usize, h as usize);
        // SAFETY: size depends only on the codec selector and includes the aligned C header.
        let words = if kind >= 4 { 0 } else { unsafe { ft_photo_size(kind) }.div_ceil(8) };
        let left = limit.checked_sub(size_of::<Self>() + words * 8 + CHUNK + w * h * 4).ok_or(Error::TooBig)?;
        let (ani, left) = if kind == 4 {
            (Some(crate::ani::Ani::open(&mut *src)?), left.checked_sub(32768).ok_or(Error::TooBig)?)
        } else {
            (None, left)
        };
        let n = if kind == 5 { src.len() as usize } else { CHUNK };
        let left = left.checked_sub(n.saturating_sub(CHUNK)).ok_or(Error::TooBig)?;
        let mut state = Vec::new();
        state.try_reserve_exact(words).map_err(|_| Error::NoMemory)?;
        state.resize(words, 0);
        let mut web = false;
        let mut opaque = false;
        let mut end = src.len();
        if kind == 3 {
            let mut b = [0; 21];
            src.read_full(0, &mut b)?;
            web = &b[12..16] == b"VP8X" && b[20] & 2 != 0;
            opaque = web && b[20] & 16 == 0;
            if web {
                end = le(&b[4..8]) as u64 + 8;
                if end > src.len() {
                    return Err(Error::Short);
                }
            }
        }
        let mut input = bytes(n)?;
        let (mut at, mut filled) = (0, 0);
        // Wuffs accepts bare VP8L but rejects some extended VP8X+ICCP+VP8L
        // files. The ICC table is already in the caller's Frame. Present the
        // single lossless chunk with a simple RIFF header, without copying it.
        if kind == 3 && !web && end >= 38 {
            let mut header = [0u8; 30];
            src.read_full(0, &mut header)?;
            if &header[12..16] == b"VP8X" && le(&header[16..20]) == 10 {
                let mut pos = 30;
                for _ in 0..16 {
                    if pos + 8 > end {
                        break;
                    }
                    let mut chunk = [0; 8];
                    src.read_full(pos, &mut chunk)?;
                    let count = le(&chunk[4..]) as u64;
                    let after = pos + 8 + count + (count & 1);
                    if after > end {
                        break;
                    }
                    if &chunk[..4] == b"VP8L" {
                        input[..12].copy_from_slice(b"RIFF....WEBP");
                        input[4..8].copy_from_slice(&((after - pos + 4) as u32).to_le_bytes());
                        (at, end, filled) = (pos, after, 12);
                        break;
                    }
                    if &chunk[..4] != b"ICCP" {
                        break;
                    }
                    pos = after;
                }
            }
        }
        let mut canvas = bytes(4 * w * h)?;
        if opaque {
            for p in canvas.as_chunks_mut::<4>().0 {
                p[3] = 255
            }
        }
        Ok(Self {
            ani,
            opaque,
            src,
            kind,
            state,
            input,
            sequence: ft_image::Sequence::default(),
            canvas,
            work: Vec::new(),
            extra: Vec::new(),
            w,
            h,
            left,
            at,
            end,
            read: 0,
            filled,
            shown: filled,
            meta: [0; 11],
            rect: [0; 4],
            disposal: 0,
            delay: 0,
            loops: if kind == 4 { 0 } else { 1 },
            web,
            riff: end,
            next: 12,
            blend: false,
            cursor: 0,
            stage: if web { Stage::Chunk } else { Stage::Decode },
        })
    }
    pub fn size(&self) -> [usize; 2] {
        [self.w, self.h]
    }
    /// Valid until the next step. Straight-alpha BGRA, top row first.
    pub fn frame(&self) -> Option<&[u8]> {
        matches!(self.stage, Stage::Ready).then_some(&self.canvas)
    }
    pub fn loops(&self) -> u32 {
        self.loops
    }
    pub fn step(&mut self) -> Res<Progress> {
        let r = self.advance();
        if r.is_err() {
            self.stage = Stage::Failed
        }
        r
    }
    fn chunk(&mut self) -> Res<Progress> {
        let end = self.riff;
        if self.next == end {
            self.stage = Stage::End;
            return Ok(Progress::End);
        }
        if self.next + 8 > end {
            return Err(BAD);
        }
        let mut head = [0; 8];
        self.src.read_full(self.next, &mut head)?;
        let n = le(&head[4..]) as u64;
        self.at = self.next + 8;
        self.end = self.at + n;
        self.next = self.end + (n & 1);
        if self.next > end {
            return Err(BAD);
        }
        if &head[..4] == b"ANIM" && n == 6 {
            let mut b = [0; 2];
            self.src.read_full(self.at + 4, &mut b)?;
            self.loops = le(&b) as u32;
        }
        if &head[..4] != b"ANMF" {
            return Ok(Progress::More);
        }
        if n < 24 {
            return Err(BAD);
        }
        let mut b = [0; 20];
        self.src.read_full(self.at, &mut b)?;
        self.at += 16;
        let (x, y, w, h) = (2 * le(&b[..3]), 2 * le(&b[3..6]), 1 + le(&b[6..9]), 1 + le(&b[9..12]));
        if x + w > self.w || y + h > self.h {
            return Err(BAD);
        }
        self.rect = [x, y, x + w, y + h];
        self.delay = le(&b[12..15]) as u32;
        self.blend = b[15] & 2 == 0;
        self.disposal = (b[15] & 1) as u32;
        let alpha = &b[16..] == b"ALPH";
        let header = if alpha { 30 } else { 12 };
        self.input[..12].copy_from_slice(b"RIFF....WEBP");
        self.input[4..8].copy_from_slice(&((n - 16 + header - 8) as u32).to_le_bytes());
        if alpha {
            self.input[12..24].copy_from_slice(b"VP8X\x0a\0\0\0\x10\0\0\0");
            self.input[24..30].copy_from_slice(&b[6..12])
        }
        self.filled = header as usize;
        self.read = 0;
        self.shown = self.filled;
        self.state.fill(0);
        self.meta = [0; 11];
        resize(&mut self.extra, w * h * 4, &mut self.left)?;
        self.stage = Stage::Decode;
        Ok(Progress::More)
    }
    fn advance(&mut self) -> Res<Progress> {
        if self.kind == 5 {
            if matches!(self.stage, Stage::Failed) {
                return Err(BAD);
            }
            if self.filled < self.input.len() {
                let end = self.input.len().min(self.filled + CHUNK);
                self.src.read_full(self.filled as u64, &mut self.input[self.filled..end])?;
                self.filled = end;
                return Ok(Progress::More);
            }
            if let Some((delay_ms, loops)) =
                self.sequence.frame(&self.input, [self.w, self.h], &mut self.canvas, self.left)?
            {
                self.loops = loops;
                self.stage = Stage::Ready;
                return Ok(Progress::Frame { delay_ms: delay_ms.max(10) });
            }
            self.stage = Stage::End;
            return Ok(Progress::End);
        }
        if let Some(ani) = &mut self.ani {
            if matches!(self.stage, Stage::Failed) {
                return Err(BAD);
            }
            let fit = Fit { w: self.w as u16, h: self.h as u16, fill: false };
            let p = ani.step(&mut *self.src, &mut self.canvas, fit, self.left)?;
            self.stage = match p {
                Progress::Frame { .. } => Stage::Ready,
                Progress::End => Stage::End,
                _ => Stage::Decode,
            };
            return Ok(p);
        }
        match self.stage {
            Stage::End => return Ok(Progress::End),
            Stage::Failed => return Err(BAD),
            Stage::Chunk => return self.chunk(),
            Stage::Ready => {
                self.stage = Stage::Dispose;
                self.cursor = 0;
                return Ok(Progress::More);
            }
            Stage::Dispose | Stage::Backup | Stage::Composite => return self.copy_step(),
            Stage::Decode => (),
        }
        if self.shown == self.filled && self.at < self.end {
            self.input.copy_within(self.read..self.filled, 0);
            self.filled -= self.read;
            self.read = 0;
            self.shown = self.filled;
            let n = (CHUNK - self.filled).min((self.end - self.at) as usize);
            if n == 0 {
                return Err(BAD);
            }
            self.src.read_full(self.at, &mut self.input[self.filled..self.filled + n])?;
            self.filled += n;
            self.at += n as u64;
        }
        self.shown = self.filled.min(self.shown + 256);
        let n = self.shown - self.read;
        let closed = self.shown == self.filled && self.at == self.end;
        let dst = if self.web { &mut self.extra } else { &mut self.canvas };
        // SAFETY: state is private, 8-byte aligned and sized by the same library. All slices
        // are disjoint and live for the call; C retains no pointers into input or pixel data.
        let code = unsafe {
            ft_photo_decode(
                self.state.as_mut_ptr(),
                self.kind,
                self.input[self.read..].as_mut_ptr(),
                n,
                closed as i32,
                self.meta.as_mut_ptr(),
                dst.as_mut_ptr(),
                dst.len(),
                self.work.as_mut_ptr(),
                self.work.len(),
            )
        };
        if self.meta[0] as usize > n {
            return Err(BAD);
        }
        self.read += self.meta[0] as usize;
        match code {
            0 => (),
            1 => {
                let [x, y, r, b] = self.rect;
                let dims = if self.web { (r - x, b - y) } else { (self.w, self.h) };
                if dims != (self.meta[1] as usize, self.meta[2] as usize) {
                    return Err(BAD);
                }
                resize(&mut self.work, (self.meta[3] as usize).max(1), &mut self.left)?;
            }
            2 => {
                if !self.web {
                    let [x, y, r, b] = [self.meta[4], self.meta[5], self.meta[6], self.meta[7]].map(|n| n as usize);
                    if x >= r || y >= b || r > self.w || b > self.h {
                        return Err(BAD);
                    }
                    self.rect = [x, y, r, b];
                    self.disposal = self.meta[8];
                    self.delay = self.meta[9];
                    self.loops = self.meta[10];
                    if self.disposal == 2 {
                        resize(&mut self.extra, (r - x) * (b - y) * 4, &mut self.left)?;
                        self.cursor = 0;
                        self.stage = Stage::Backup
                    }
                }
            }
            3 => {
                if !self.web {
                    return Ok(self.ready());
                }
                self.cursor = 0;
                self.stage = Stage::Composite;
            }
            4 if !self.web => {
                self.stage = Stage::End;
                return Ok(Progress::End);
            }
            _ => return Err(BAD),
        }
        Ok(Progress::More)
    }
    fn ready(&mut self) -> Progress {
        self.stage = Stage::Ready;
        Progress::Frame { delay_ms: self.delay.max(10) }
    }
    fn copy_step(&mut self) -> Res<Progress> {
        let [x, y, r, b] = self.rect;
        let width = r - x;
        let count = width * (b - y);
        let mut fuel = 1024;
        if matches!(self.stage, Stage::Dispose) && self.disposal == 0 {
            self.cursor = count
        }
        while fuel > 0 && self.cursor < count {
            let col = self.cursor % width;
            let num = (width - col).min(fuel);
            let start = 4 * ((y + self.cursor / width) * self.w + x + col);
            let dst = &mut self.canvas[start..start + 4 * num];
            let at = self.cursor * 4;
            match self.stage {
                Stage::Backup => self.extra[at..at + dst.len()].copy_from_slice(dst),
                Stage::Dispose if self.disposal == 1 => {
                    dst.fill(0);
                    if self.opaque {
                        for p in dst.as_chunks_mut::<4>().0 {
                            p[3] = 255
                        }
                    }
                }
                Stage::Dispose if self.disposal == 2 => dst.copy_from_slice(&self.extra[at..at + dst.len()]),
                Stage::Composite => {
                    for (d, s) in dst.as_chunks_mut::<4>().0.iter_mut().zip(self.extra[at..].as_chunks::<4>().0.iter())
                    {
                        if !self.blend || s[3] == 255 || d[3] == 0 {
                            d.copy_from_slice(s)
                        } else if s[3] != 0 {
                            let a = s[3] as u32 * 255;
                            let old = (255 - s[3] as u32) * d[3] as u32;
                            for c in 0..3 {
                                d[c] = ((s[c] as u32 * a + d[c] as u32 * old) / (a + old)) as u8
                            }
                            d[3] = ((a + old + 127) / 255) as u8
                        }
                    }
                }
                _ => return Err(BAD),
            }
            self.cursor += num;
            fuel -= num;
        }
        if self.cursor == count {
            if matches!(self.stage, Stage::Composite) {
                return Ok(self.ready());
            }
            self.stage = if self.web { Stage::Chunk } else { Stage::Decode }
        }
        Ok(Progress::More)
    }
}
