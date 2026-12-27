// SPDX-License-Identifier: MIT
//! Huffman JPEG. Component blocks are reduced before colour conversion.
use super::*;

fn marker<S: Source>(i: &mut Input<S>) -> Res<u8> {
    if i.byte()? != 255 {
        return Err(BAD);
    }
    for _ in 0..1024 {
        let m = i.byte()?;
        if m != 255 {
            return Ok(m);
        }
    }
    Err(BAD)
}
fn length<S: Source>(i: &mut Input<S>) -> Res<usize> {
    Ok(i.be()?.checked_sub(2).ok_or(BAD)? as usize)
}
pub(super) fn size<S: Source>(i: &mut Input<S>) -> Res<(Kind, u32, u32)> {
    for _ in 0..1024 {
        let m = marker(i)?;
        let len = length(i)?;
        if m == 0xf7 && len >= 6 {
            i.skip(1)?;
            let h = i.be()?;
            return Ok((Kind::Raster, i.be()? as u32, h as u32));
        }
        if (0xc0..=0xcf).contains(&m) && !matches!(m, 0xc4 | 0xc8 | 0xcc) {
            if len < 6 {
                return Err(BAD);
            }
            // the others are what sensors saw, or as good as never written
            if m > 0xc2 {
                return Err(Error::Unsupported("kind of JPEG"));
            }
            i.skip(1)?;
            let h = i.be()?;
            return Ok((Kind::Jpeg, i.be()? as u32, h as u32));
        }
        if matches!(m, 0xda | 0xd9) {
            break;
        }
        i.skip(len)?;
    }
    Err(BAD)
}

const Z: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21,
    28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54,
    47, 55, 62, 63,
];
#[derive(Clone)]
struct Tree {
    fast: [u16; 512],
    end: [u32; 17],
    base: [i32; 17],
    sym: [u8; 256],
}
impl Tree {
    fn read(&mut self, i: &mut File, remain: usize) -> Res<usize> {
        if remain < 16 {
            return Err(BAD);
        }
        let mut counts = [0; 16];
        for c in &mut counts {
            *c = i.byte()? as usize
        }
        self.fast.fill(0);
        let (mut code, mut at) = (0, 0);
        for (l, n) in counts.into_iter().enumerate() {
            let len = l + 1;
            code *= 2;
            if code + n >= 1 << len || at + n > 256 || at + n + 16 > remain {
                return Err(BAD);
            }
            self.base[len] = at as i32 - code as i32;
            self.end[len] = (code + n) as u32;
            for _ in 0..n {
                let v = i.byte()?;
                self.sym[at] = v;
                if len <= 9 {
                    let shift = 9 - len;
                    self.fast[code << shift..(code + 1) << shift].fill((v as u16) << 8 | len as u16)
                }
                code += 1;
                at += 1;
            }
        }
        Ok(16 + at)
    }
}
#[derive(Default)]
struct Bits {
    word: u32,
    n: u32,
}
impl Bits {
    // Do not consume markers. A short last code can still be found with zero padding.
    #[inline]
    fn fill(&mut self, i: &mut File) {
        if self.n <= 8 && i.left() >= 4 {
            let p = i.pos;
            let d = u32::from_be_bytes(i.buf[p..p + 4].try_into().unwrap());
            if ((!d).wrapping_sub(0x01010101) & d & 0x80808080) == 0 {
                self.word |= (d & 0xffffff00) >> self.n;
                self.n += 24;
                i.pos += 3;
                return;
            }
        }
        while self.n <= 24 && i.pos < i.end {
            let v = i.buf[i.pos];
            if v == 255 {
                if i.left() < 2 || i.buf[i.pos + 1] != 0 {
                    break;
                }
                i.pos += 1
            }
            i.pos += 1;
            self.word |= (v as u32) << (24 - self.n);
            self.n += 8;
        }
    }
    #[inline]
    fn pop(&mut self, n: u32) -> Res<u32> {
        if n > self.n {
            return Err(Error::Short);
        }
        let d = self.word >> (32 - n);
        self.word <<= n;
        self.n -= n;
        Ok(d)
    }
    #[inline]
    fn get(&mut self, i: &mut File, n: u32) -> Res<u32> {
        if self.n < n {
            self.fill(i)
        }
        self.pop(n)
    }
    #[inline]
    fn signed(&mut self, i: &mut File, n: u32) -> Res<i32> {
        if n == 0 {
            return Ok(0);
        }
        let d = self.get(i, n)? as i32;
        Ok(if d < 1 << (n - 1) { d + 1 - (1 << n) } else { d })
    }
    #[inline(always)]
    fn symbol(&mut self, i: &mut File, t: &Tree) -> Res<u8> {
        if self.n < 9 {
            self.fill(i)
        }
        let e = t.fast[(self.word >> 23) as usize];
        if e != 0 {
            self.pop((e & 255) as u32)?;
            return Ok((e >> 8) as u8);
        }
        self.long_code(i, t)
    }
    #[inline(never)]
    fn long_code(&mut self, i: &mut File, t: &Tree) -> Res<u8> {
        if self.n < 16 {
            self.fill(i)
        }
        for n in 10..=16 {
            let d = self.word >> (32 - n);
            if d < t.end[n] {
                self.pop(n as u32)?;
                return Ok(t.sym[(d as i32 + t.base[n]) as usize]);
            }
        }
        Err(BAD)
    }
}

// Q9 basis averaged over each output cell. Mirrored cells share all multiplies.
const M2: [[i32; 2]; 1] = [[512, 464]];
const M4: [[i32; 4]; 2] = [[512, 656, 473, 230], [512, 272, -473, -556]];
const M8: [[i32; 8]; 4] = [
    [512, 710, 669, 602, 512, 402, 277, 141],
    [512, 602, 277, -141, -512, -710, -669, -402],
    [512, 402, -277, -710, -512, 141, 669, 602],
    [512, 141, -669, -402, 512, 602, -277, -710],
];
fn transform<const N: usize, const H: usize>(block: &[i32; 64], out: &mut [u8; 64], m: &[[i32; N]; H]) {
    let mut tmp = [[0; N]; N];
    for y in 0..N {
        let r = &block[8 * y..][..N];
        if r[1..].iter().all(|&v| v == 0) {
            tmp[y].fill(r[0] * 8);
            continue;
        }
        for (x, row) in m.iter().enumerate() {
            let (mut a, mut b) = (0, 0);
            for k in (0..N).step_by(2) {
                a += r[k] * row[k];
                b += r[k + 1] * row[k + 1]
            }
            tmp[y][x] = (a + b + 32) >> 6;
            tmp[y][N - 1 - x] = (a - b + 32) >> 6;
        }
    }
    for x in 0..N {
        for (y, row) in m.iter().enumerate() {
            let (mut a, mut b) = (0, 0);
            for k in (0..N).step_by(2) {
                a += tmp[k][x] * row[k];
                b += tmp[k + 1][x] * row[k + 1]
            }
            let pixel = |v: i32| ((v + (128 << 15) + 16384) >> 15).clamp(0, 255) as u8;
            out[y * N + x] = pixel(a + b);
            out[(N - 1 - y) * N + x] = pixel(a - b);
        }
    }
}
fn idct(n: usize, block: &[i32; 64], out: &mut [u8; 64]) {
    match n {
        8 => transform(block, out, &M8),
        4 => transform(block, out, &M4),
        2 => transform(block, out, &M2),
        _ => out[0] = ((block[0] + 1028) >> 3).clamp(0, 255) as u8,
    }
}
#[derive(Clone, Copy, Default)]
struct Comp {
    id: u8,
    h: usize,
    v: usize,
    qt: usize,
    dc: usize,
    ac: usize,
    pred: i32,
    offset: usize,
    base: usize,
    width: usize,
    height: usize,
    path_x: [u16; 32],
    path_y: [u16; 32],
}
/// Where rows of a JPEG begin in its file, and what the decoder knew there: a part of the picture can be read without all that
/// comes before it. An earlier pass over the same file writes it down (`Loader::mark`).
pub struct Marks {
    cols: usize,
    rows: usize,
    every: usize,
    at: Vec<Mark>,
}
#[derive(Clone, Copy)]
struct Mark {
    at: u32,
    word: u32,
    n: u8,
    rst: u8,
    pred: [i16; 4],
}
pub(super) struct Jpeg {
    tree: Vec<Tree>,
    qt: [[u16; 64]; 4],
    c: [Comp; 4],
    order: [usize; 4],
    count: usize,
    maxh: usize,
    maxv: usize,
    n: usize,
    cols: usize,
    x: usize,
    y: usize,
    render: usize,
    pixel: usize,
    damaged: bool,
    restart: usize,
    rst: u8,
    bits: Bits,
    adobe: Option<u8>,
    pub(super) direct_inks: bool,
    /// How the camera was held, 1 to 8 as in EXIF; 0 if the file does not say
    pub turn: u8,
    strip: Vec<Rgb>,
    first_x: usize,
    pitch: usize,
    scan: Scan,
    progress: bool,
    rows: usize,
    area: Option<[usize; 4]>,
    coeff: Vec<i16>,
    mask: Vec<u64>,
    reading: bool,
    icc: Vec<u8>,
    max_icc: usize,
    parts: u8,
    headers_left: usize,
    seen: bool,
    marks: Option<Marks>,
}
/// The orientation in a piece `Exif`
fn turn(b: &[u8]) -> Option<u8> {
    let t = b.strip_prefix(b"Exif\0\0")?;
    let little = t.starts_with(b"II");
    let short = |at: usize| {
        let v = t.get(at..at + 2)?.try_into().ok()?;
        Some(if little { u16::from_le_bytes(v) } else { u16::from_be_bytes(v) } as usize)
    };
    let list = if little { short(4) } else { short(6) }?;
    let mut all = (0..short(list)?).map(|k| list + 2 + 12 * k);
    let at = all.find(|&at| short(at).is_none_or(|tag| tag == 0x112))?;
    short(at + 8).filter(|v| (1..=8).contains(v)).map(|v| v as u8)
}
impl Jpeg {
    pub fn new(i: &mut File, s: &mut Scale, b: &mut Budget) -> Res<Self> {
        i.skip(2)?;
        let mut j = Self {
            tree: b.array(8, Tree { fast: [0; 512], end: [0; 17], base: [0; 17], sym: [0; 256] })?,
            qt: [[0; 64]; 4],
            c: [Comp::default(); 4],
            order: [0; 4],
            count: 0,
            maxh: 1,
            maxv: 1,
            n: 8,
            cols: 0,
            x: 0,
            y: 0,
            render: 0,
            pixel: 0,
            damaged: false,
            restart: 0,
            rst: 0,
            bits: Bits::default(),
            adobe: None,
            direct_inks: false,
            turn: 0,
            strip: Vec::new(),
            first_x: 0,
            pitch: 0,
            scan: Scan::default(),
            progress: false,
            rows: 0,
            area: None,
            coeff: Vec::new(),
            mask: Vec::new(),
            reading: false,
            icc: Vec::new(),
            max_icc: b.0.saturating_sub(16384).min(131072),
            parts: 0,
            headers_left: 1024,
            seen: false,
            marks: None,
        };
        while !j.header(i, s)? {}
        if j.parts == 255 && b.0 >= j.icc.len() + 16384 {
            s.map = colour::Map::icc(&j.icc);
            if s.map.is_some() {
                b.charge(16384)?
            }
        }
        j.icc = Vec::new();
        let mut blocks = 0;
        j.rows = s.h.div_ceil(j.maxv * 8);
        let per = j.c[..j.count].iter().map(|c| c.h * c.v).sum::<usize>();
        if let Some([x, y, end, bottom]) = s.region {
            let (dx, dy) = (8 * j.maxh, 8 * j.maxv);
            let area = [x / dx, y / dy, end.div_ceil(dx), bottom.div_ceil(dy)];
            let saved = (area[2] - area[0]) * (area[3] - area[1]) * per + 1;
            let total = j.cols * j.rows * per;
            if j.progress
                && j.n > 1
                && (total * 8 + saved * j.n * j.n * 2 + (area[2] - area[0]) * j.maxh * j.n * j.maxv * j.n * 3) > b.0
            {
                if x != 0 || y != 0 || end != s.w || bottom != s.h {
                    return Err(Error::TooBig);
                }
                j.n = 1;
            }
            j.area = Some(area);
        }
        for c in &mut j.c[..j.count] {
            c.base = blocks;
            c.width = (s.w * c.h).div_ceil(8 * j.maxh);
            c.height = (s.h * c.v).div_ceil(8 * j.maxv);
            blocks += j.cols * j.rows * c.h * c.v;
            // A component block is always stored with a pitch of 64 bytes.
            for x in 0..j.maxh * j.n {
                let u = x * c.h / j.maxh;
                c.path_x[x] = (u / j.n * 64 + u % j.n) as u16;
            }
            for y in 0..j.maxv * j.n {
                let v = y * c.v / j.maxv;
                c.path_y[y] = ((c.offset + v / j.n * c.h) * 64 + v % j.n * j.n) as u16;
            }
        }
        j.reading = j.progress || j.scan.count != j.count;
        if j.reading {
            let saved = j.area.map_or(blocks, |[x, y, r, b]| (r - x) * (b - y) * per + 1);
            j.coeff = b.array(saved.checked_mul(j.n * j.n).ok_or(Error::TooBig)?, 0)?;
            if j.progress && j.n > 1 {
                j.mask = b.array(blocks, 0)?
            }
        }
        let d = 8 / j.n;
        s.reduce(d);
        // Start on an MCU boundary so component sampling tables need no adjustment.
        let [left, _, right, _] = j.area.unwrap_or([0, 0, j.cols, j.rows]);
        j.first_x = left * j.maxh * j.n;
        j.pitch = (right * j.maxh * j.n).min(s.w) - j.first_x;
        j.strip = b.array(j.pitch * j.maxv * j.n, [128; 3])?;
        Ok(j)
    }
    fn header(&mut self, i: &mut File, s: &Scale) -> Res<bool> {
        self.headers_left = self.headers_left.checked_sub(1).ok_or(BAD)?;
        {
            let m = marker(i)?;
            if m == 0xd9 {
                return Err(Error::Short);
            }
            let mut len = length(i)?;
            if self.reading && matches!(m, 0xc4 | 0xdb | 0xda | 0xdd | 0xee) && len > 4096 {
                return Err(BAD);
            }
            match m {
                0xc0..=0xc2 => {
                    self.progress = m == 0xc2;
                    if self.count != 0 || i.byte()? != 8 || i.be()? as usize != s.h || i.be()? as usize != s.w {
                        return Err(BAD);
                    }
                    self.count = i.byte()? as usize;
                    if !matches!(self.count, 1 | 3 | 4) || len != 6 + 3 * self.count {
                        return Err(BAD);
                    }
                    let mut blocks = 0;
                    for c in &mut self.c[..self.count] {
                        c.id = i.byte()?;
                        let hv = i.byte()?;
                        c.h = (hv >> 4) as usize;
                        c.v = (hv & 15) as usize;
                        c.qt = i.byte()? as usize;
                        if !(1..=4).contains(&c.h) || !(1..=4).contains(&c.v) || c.qt > 3 {
                            return Err(BAD);
                        }
                        if self.count == 1 {
                            c.h = 1;
                            c.v = 1
                        }
                        c.offset = blocks;
                        blocks += c.h * c.v;
                        self.maxh = self.maxh.max(c.h);
                        self.maxv = self.maxv.max(c.v);
                    }
                    if blocks > 10 {
                        return Err(BAD);
                    }
                    self.cols = s.w.div_ceil(self.maxh * 8);
                    while self.n > 1 && s.cw > s.pic.w as usize * 16 / self.n && s.ch > s.pic.h as usize * 16 / self.n {
                        self.n /= 2
                    }
                }
                0xc4 => {
                    while len > 0 {
                        let t = i.byte()? as usize;
                        if t & !0x13 != 0 {
                            return Err(BAD);
                        }
                        len -= 1;
                        len -= self.tree[(t >> 4) * 4 + (t & 3)].read(i, len)?;
                    }
                }
                0xdb => {
                    while len > 0 {
                        let t = i.byte()? as usize;
                        if t & !0x13 != 0 {
                            return Err(BAD);
                        }
                        len = len.checked_sub(1 + 64 * (1 + (t >> 4))).ok_or(BAD)?;
                        for k in Z {
                            self.qt[t & 3][k] = if t < 16 { i.byte()? as u16 } else { i.be()? }
                        }
                    }
                }
                0xdd if len == 2 => self.restart = i.be()? as usize,
                0xe2 if !self.reading && len >= 14 && self.parts < 4 => {
                    let mut key = [0; 12];
                    for c in &mut key {
                        *c = i.byte()?
                    }
                    let (part, total) = (i.byte()?, i.byte()?);
                    if &key == b"ICC_PROFILE\0"
                        && part == self.parts + 1
                        && (part..=4).contains(&total)
                        && self.icc.len() + len <= self.max_icc
                    {
                        self.icc.try_reserve_exact(len - 14).map_err(|_| Error::NoMemory)?;
                        for _ in 14..len {
                            self.icc.push(i.byte()?);
                        }
                        self.parts = if part == total { 255 } else { part };
                    } else {
                        i.skip(len - 14)?
                    }
                }
                0xe1 if self.turn == 0 && len >= 64 => {
                    // the first list begins with the names of the camera, and then comes how it was held
                    let mut b = [0; 256];
                    let n = len.min(b.len());
                    for v in &mut b[..n] {
                        *v = i.byte()?;
                    }
                    self.turn = turn(&b[..n]).unwrap_or(0);
                    i.skip(len - n)?
                }
                0xee if len >= 12 => {
                    let magic = i.word()?;
                    let last = i.byte()?;
                    if magic == 0x41646f62 && last == 101 {
                        i.skip(6)?;
                        self.adobe = Some(i.byte()?);
                        i.skip(len - 12)?
                    } else {
                        i.skip(len - 5)?;
                    }
                }
                0xda => {
                    let count = i.byte()? as usize;
                    if count == 0 || count > self.count || len != 4 + count * 2 {
                        return Err(BAD);
                    }
                    for k in 0..count {
                        let id = i.byte()?;
                        let z = self.c[..self.count].iter().position(|c| c.id == id).ok_or(BAD)?;
                        if self.order[..k].contains(&z) {
                            return Err(BAD);
                        }
                        self.order[k] = z;
                        let t = i.byte()? as usize;
                        if t & !0x33 != 0 {
                            return Err(BAD);
                        }
                        self.c[z].dc = t >> 4;
                        self.c[z].ac = 4 + (t & 3);
                    }
                    let lo = i.byte()? as usize;
                    let hi = i.byte()? as usize;
                    let approx = i.byte()?;
                    let (ah, al) = (approx >> 4, approx & 15);
                    if self.progress {
                        if hi > 63
                            || hi < lo
                            || lo == 0 && hi != 0
                            || lo > 0 && count != 1
                            || al > 13
                            || ah != 0 && ah != al + 1
                        {
                            return Err(BAD);
                        }
                    } else if lo != 0 || hi != 63 || approx != 0 {
                        return Err(BAD);
                    }
                    self.scan = Scan { count, lo, hi, al, refine: ah != 0, ..Default::default() };
                    self.rst = 0;
                    self.bits = Bits::default();
                    for c in &mut self.c {
                        c.pred = 0
                    }
                    return Ok(true);
                }

                _ => i.skip(len)?,
            }
        }
        Ok(false)
    }
    /// Writes down where rows begin, 256 of them at most. One that comes in several scans has no such places.
    pub fn mark(&mut self) {
        let every = self.rows.div_ceil(256).max(1);
        let mut at = Vec::new();
        if !self.reading && self.y == 0 && at.try_reserve_exact(self.rows.div_ceil(every)).is_ok() {
            self.marks = Some(Marks { cols: self.cols, rows: self.rows, every, at });
        }
    }
    pub fn marks(&mut self) -> Option<Marks> {
        self.marks.take()
    }
    fn note(&mut self, i: &File) {
        let Some(m) = self.marks.as_mut().filter(|m| self.x == 0 && self.y == m.at.len() * m.every) else { return };
        let Ok(at) = u32::try_from(i.at()) else { return };
        if m.at.len() < m.at.capacity() {
            let pred = self.c.map(|c| c.pred as i16);
            m.at.push(Mark { at, word: self.bits.word, n: self.bits.n as u8, rst: self.rst, pred });
        }
    }
    /// Goes to the last place before the wanted part. Marks of another picture change nothing.
    pub fn jump(&mut self, i: &mut File, m: &Marks) {
        let Some([_, top, ..]) = self.area.filter(|_| !self.reading && (self.cols, self.rows) == (m.cols, m.rows))
        else {
            return;
        };
        let k = (top / m.every).min(m.at.len().saturating_sub(1));
        let Some(from) = m.at.get(k).filter(|_| k * m.every > self.y) else { return };
        if i.seek(from.at as u64).is_err() {
            return;
        }
        (self.x, self.y, self.rst) = (0, k * m.every, from.rst);
        self.bits = Bits { word: from.word, n: from.n as u32 };
        for (c, p) in self.c.iter_mut().zip(from.pred) {
            c.pred = p as i32;
        }
    }
    fn restart(&mut self, i: &mut File) -> Res<()> {
        self.bits = Bits::default();
        if marker(i)? != 0xd0 + self.rst {
            return Err(BAD);
        }
        self.rst = (self.rst + 1) & 7;
        self.scan.run = 0;
        for c in &mut self.c {
            c.pred = 0
        }
        Ok(())
    }
    fn unit(&mut self, i: &mut File) -> Res<()> {
        let n = self.n;
        let mut blocks = [[0; 64]; 10];
        let visible = !self.area.is_some_and(|[l, t, r, b]| self.x < l || self.x >= r || self.y < t || self.y >= b);
        for &z in &self.order[..self.count] {
            let c = &mut self.c[z];
            let q = &self.qt[c.qt];
            for out in &mut blocks[c.offset..c.offset + c.h * c.v] {
                let size = self.bits.symbol(i, &self.tree[c.dc])? as u32;
                if size > 11 {
                    return Err(BAD);
                }
                c.pred += self.bits.signed(i, size)?;
                if !(-32768..32768).contains(&c.pred) {
                    return Err(BAD);
                }
                let mut block = [0; 64];
                block[0] = (c.pred * q[0] as i32).clamp(-3072, 3071);
                let mut dc_only = true;
                let mut k = 1;
                while k < 64 {
                    let rs = self.bits.symbol(i, &self.tree[c.ac])?;
                    if rs == 0 {
                        break;
                    }
                    if rs == 240 {
                        k += 16;
                        continue;
                    }
                    k += (rs >> 4) as usize;
                    let size = (rs & 15) as u32;
                    if k >= 64 || !(1..=10).contains(&size) {
                        return Err(BAD);
                    }
                    let v = self.bits.signed(i, size)?;
                    let j = Z[k];
                    k += 1;
                    if j / 8 < n && j % 8 < n {
                        dc_only = false;
                        block[j] = (v * q[j] as i32).clamp(-3072, 3071)
                    }
                }
                if !visible {
                    continue;
                }
                if dc_only {
                    out[..n * n].fill(((block[0] + 1028) >> 3).clamp(0, 255) as u8)
                } else {
                    idct(n, &block, out)
                }
            }
        }
        if visible {
            self.paint(&blocks);
        }
        Ok(())
    }
    fn paint(&mut self, blocks: &[[u8; 64]; 10]) {
        let n = self.n;
        let start = self.x * self.maxh * n - self.first_x;
        let rgb = self.adobe == Some(0) || self.c[..3].iter().map(|c| c.id).eq(*b"RGB");
        let size = |z: usize| (self.c[z].h, self.c[z].v);
        let usual = size(0) == (self.maxh, self.maxv) && size(1) == (1, 1) && size(2) == (1, 1) && !rgb;
        if self.count == 1 || self.count == 3 && usual {
            return self.paint_usual(blocks, start);
        }
        for y in 0..self.maxv * n {
            let line =
                &mut self.strip[y * self.pitch + start..y * self.pitch + (start + self.maxh * n).min(self.pitch)];
            for (x, p) in line.iter_mut().enumerate() {
                let sample = |z: usize| {
                    let c = &self.c[z];
                    blocks.as_flattened()[(c.path_x[x] + c.path_y[y]) as usize]
                };
                let a = sample(0);
                if self.count == 1 {
                    *p = [a; 3];
                    continue;
                }
                let (b, c) = (sample(1), sample(2));
                *p = if rgb || self.count == 4 && self.adobe != Some(2) {
                    [a, b, c]
                } else {
                    let (u, v) = (b as i32 - 128, c as i32 - 128);
                    let q = |d: i32| (a as i32 + ((d + 32768) >> 16)).clamp(0, 255) as u8;
                    [q(v * 91881), q(-22554 * u - 46802 * v), q(116130 * u)]
                };
                if self.count == 4 {
                    let k = sample(3) as u16;
                    if self.direct_inks && self.adobe.is_none() {
                        *p = p.map(|v| (((255 - v as u16) * (255 - k) + 127) / 255) as u8);
                        continue;
                    }
                    *p = p.map(|d| {
                        let v = if self.adobe == Some(2) { 255 - d } else { d };
                        ((v as u16 * k + 127) / 255) as u8
                    })
                }
            }
        }
    }
    /// Brightness for every point, and colours that several points share: they are worked out once for all of them.
    fn paint_usual(&mut self, blocks: &[[u8; 64]; 10], start: usize) {
        fn clear(v: i32) -> u8 {
            v.clamp(0, 255) as u8
        }
        let (n, wide) = (self.n, (self.maxh * self.n).min(self.pitch - start));
        let mut tint = [[0; 3]; 32];
        for y in 0..self.maxv * n {
            if self.count == 3 && y % self.maxv == 0 {
                let row = |z: usize| &blocks[self.c[z].offset][y / self.maxv * n..][..n];
                for ((t, &u), &v) in tint.chunks_mut(self.maxh).zip(row(1)).zip(row(2)) {
                    let (u, v) = (u as i32 - 128, v as i32 - 128);
                    t.fill([v * 91881, -22554 * u - 46802 * v, u * 116130].map(|d| (d + 32768) >> 16));
                }
            }
            let line = &mut self.strip[y * self.pitch + start..][..wide];
            let light = &blocks[self.c[0].offset + y / n * self.maxh..][..self.maxh];
            for ((line, tint), light) in line.chunks_mut(n).zip(tint.chunks(n)).zip(light) {
                let light = &light[y % n * n..][..n];
                if self.count == 1 {
                    line.iter_mut().zip(light).for_each(|(p, &a)| *p = [a; 3]);
                    continue;
                }
                for ((p, t), &a) in line.iter_mut().zip(tint).zip(light) {
                    let a = a as i32;
                    *p = [clear(a + t[0]), clear(a + t[1]), clear(a + t[2])]
                }
            }
        }
    }
    pub fn step(&mut self, i: &mut File, s: &mut Scale) -> Res<bool> {
        if self.reading {
            match self.scan_step(i, s) {
                Err(Error::Short | Error::Bad(_)) if self.seen => self.reading = false,
                other => other?,
            }
            return Ok(false);
        }
        let rows = self.maxv * self.n;
        if let Some([l, t, r, b]) = self.area {
            if !self.coeff.is_empty() {
                self.y = self.y.max(t);
                self.x = self.x.max(l);
                if self.x >= r {
                    self.x = self.cols
                }
            }
            if self.y >= b {
                return Ok(true);
            }
            if self.x == self.cols && self.y < t && !self.damaged {
                self.y += 1;
                self.x = 0;
                return Ok(false);
            }
        }
        if self.x == self.cols || self.damaged {
            let mut fuel = 2048i32;
            while fuel > 0 {
                let y = self.y * rows + self.render;
                if self.pixel == 0 {
                    s.begin()
                }
                let line = &self.strip[self.render * self.pitch..][..self.pitch];
                let end = self.pitch.min(self.pixel + fuel as usize);
                let whole = if self.damaged { (self.x * self.n * self.maxh).saturating_sub(self.first_x) } else { end };
                let whole = whole.clamp(self.pixel, end);
                if let Some(map) = s.map.as_ref() {
                    let line = &mut self.strip[self.render * self.pitch..][self.pixel..whole];
                    for p in line.iter_mut() {
                        *p = map.rgb(*p)
                    }
                    s.put_all(self.first_x + self.pixel, line)
                } else {
                    s.put_all(self.first_x + self.pixel, &line[self.pixel..whole]);
                }
                (whole..end).for_each(|x| s.put(self.first_x + x, [128; 3]));
                fuel -= (end - self.pixel) as i32;
                self.pixel = end;
                if end < self.pitch {
                    break;
                }
                self.pixel = 0;
                s.end(y, 1, false, self.damaged && self.render + 1 == rows);
                fuel -= s.pic.w as i32 * 2;
                self.render += 1;
                if y + 1 == s.h {
                    return Ok(true);
                }
                if self.render == rows {
                    self.y += 1;
                    self.render = 0;
                    self.x = 0;
                    return Ok(self.damaged);
                }
                if s.pending() {
                    break;
                }
            }
            return Ok(false);
        }
        let mut fuel = if self.n == 8 { 24 } else { 100 };
        let cost = self.c[..self.count].iter().map(|c| c.h * c.v).sum::<usize>() as i32;
        while fuel > 0 {
            fuel -= cost;
            if !self.coeff.is_empty() {
                self.render_unit();
                self.x += 1;
                if self.x == self.cols {
                    break;
                }
                continue;
            }
            if !i.ready(6144)? {
                break;
            }
            self.note(i);
            let at = self.y * self.cols + self.x;
            if self.restart != 0 && at != 0 && at.is_multiple_of(self.restart) {
                self.restart(i)?
            }
            match self.unit(i) {
                Err(Error::Short | Error::Bad(_)) if self.x != 0 => {
                    self.damaged = true;
                    break;
                }
                other => other?,
            }
            self.x += 1;
            if self.x == self.cols {
                break;
            }
        }
        Ok(false)
    }
}

#[derive(Default)]
struct Scan {
    count: usize,
    lo: usize,
    hi: usize,
    al: u8,
    refine: bool,
    run: usize,
    at: usize,
}
impl Jpeg {
    fn scan_step(&mut self, i: &mut File, s: &Scale) -> Res<()> {
        if !i.ready(6144)? {
            return Ok(());
        }
        if self.scan.count == 0 {
            self.header(i, s)?;
            return Ok(());
        }
        // At one eighth, AC scans cannot affect the result, even through refinement.
        if self.n == 1 && self.scan.lo != 0 {
            for _ in 0..4096 {
                if i.left() < 2 {
                    if i.start + i.end as u64 == i.src.len() {
                        return Err(Error::Short);
                    }
                    break;
                }
                if i.buf[i.pos] == 255 {
                    match i.buf[i.pos + 1] {
                        0 | 0xd0..=0xd7 => i.pos += 1,
                        255 => (),
                        _ => {
                            self.scan.count = 0;
                            break;
                        }
                    }
                }
                i.pos += 1;
            }
            return Ok(());
        }
        let single = self.scan.count == 1;
        let first = self.c[self.order[0]];
        let (w, h) = if single { (first.width, first.height) } else { (self.cols, self.rows) };
        let mut left = 80i32;
        while left > 0 && i.ready(6144)? {
            let at = self.scan.at;
            if self.restart != 0 && at != 0 && at.is_multiple_of(self.restart) {
                self.restart(i)?
            }
            for j in 0..self.scan.count {
                let z = self.order[j];
                let c = self.c[z];
                let (nx, ny) = if single { (1, 1) } else { (c.h, c.v) };
                for dy in 0..ny {
                    for dx in 0..nx {
                        let index = c.base + (at / w * ny + dy) * self.cols * c.h + at % w * nx + dx;
                        self.read_block(i, z, index)?;
                        left -= 1;
                    }
                }
            }
            self.scan.at += 1;
            if self.scan.at == w * h {
                self.scan.count = 0;
                break;
            }
        }
        Ok(())
    }
    // Block zero is scratch for coefficients outside the window. Refinement
    // still needs a nonzero mask for every block in the entropy stream.
    fn retained(&self, c: Comp, index: usize) -> usize {
        let Some([l, t, r, b]) = self.area else { return index };
        let pitch = self.cols * c.h;
        let (x, y) = ((index - c.base) % pitch, (index - c.base) / pitch);
        if x < l * c.h || x >= r * c.h || y < t * c.v || y >= b * c.v {
            return 0;
        }
        1 + c.offset * (r - l) * (b - t) + (y - t * c.v) * (r - l) * c.h + x - l * c.h
    }
    fn read_block(&mut self, i: &mut File, z: usize, index: usize) -> Res<()> {
        let n = self.n;
        let base = self.retained(self.c[z], index) * n * n;
        let retain = self.area.is_none() || base != 0;
        let sc = &mut self.scan;
        let bits = &mut self.bits;
        let c = &mut self.c[z];
        if sc.lo == 0 {
            if sc.refine {
                self.coeff[base] |= (bits.get(i, 1)? as i16) << sc.al
            } else {
                let size = bits.symbol(i, &self.tree[c.dc])? as u32;
                if size > 11 {
                    return Err(BAD);
                }
                c.pred += bits.signed(i, size)?;
                if !(-32768..32768).contains(&c.pred) {
                    return Err(BAD);
                }
                self.coeff[base] = i16::try_from(c.pred << sc.al).map_err(|_| BAD)?;
                self.seen = true;
            }
            if sc.hi == 0 {
                return Ok(());
            }
        }
        let tree = &self.tree[c.ac];
        let mut k = sc.lo.max(1);
        let mut mask = self.mask.get(index).copied().unwrap_or(0);
        let slot = |k: usize| {
            let (x, y) = (Z[k] % 8, Z[k] / 8);
            (retain && x < n && y < n).then_some(base + y * n + x)
        };
        // Refinement consumes one bit for each nonzero, even outside the retained square.
        let step = 1i16 << sc.al;
        while k <= sc.hi {
            let (mut skip, mut new) = (0, None);
            if sc.run == 0 {
                let code = bits.symbol(i, tree)?;
                let size = (code & 15) as u32;
                skip = (code >> 4) as usize;
                if size != 0 {
                    if size > 10 || sc.refine && size != 1 {
                        return Err(BAD);
                    }
                    new = Some(i16::try_from(bits.signed(i, size)? << sc.al).map_err(|_| BAD)?);
                } else if skip == 15 {
                    skip = 16
                } else {
                    if !self.progress && skip != 0 {
                        return Err(BAD);
                    }
                    sc.run = 1 << skip;
                    if skip != 0 {
                        sc.run += bits.get(i, skip as u32)? as usize
                    }
                }
            }
            while k <= sc.hi {
                if sc.refine && (mask >> k) & 1 != 0 {
                    if bits.get(i, 1)? != 0 {
                        if let Some(p) = slot(k) {
                            let v = &mut self.coeff[p];
                            if *v & step == 0 {
                                *v = v.checked_add(if *v < 0 { -step } else { step }).ok_or(BAD)?
                            }
                        }
                    }
                } else if sc.run == 0 {
                    if skip == 0 {
                        break;
                    }
                    skip -= 1;
                    if skip == 0 && new.is_none() {
                        k += 1;
                        break;
                    }
                }
                k += 1
            }
            if sc.run != 0 {
                sc.run -= 1;
                break;
            }
            if skip != 0 {
                return Err(BAD);
            }
            if let Some(v) = new {
                if k > sc.hi {
                    return Err(BAD);
                }
                mask |= 1 << k;
                if let Some(p) = slot(k) {
                    self.coeff[p] = v
                }
                k += 1;
            }
        }
        if let Some(m) = self.mask.get_mut(index) {
            *m = mask
        }
        Ok(())
    }
    fn render_unit(&mut self) {
        if self.area.is_some_and(|[l, t, r, b]| self.x < l || self.x >= r || self.y < t || self.y >= b) {
            return;
        }
        let n = self.n;
        let mut blocks = [[0; 64]; 10];
        for c in &self.c[..self.count] {
            for y in 0..c.v {
                for x in 0..c.h {
                    let index = c.base + (self.y * c.v + y) * self.cols * c.h + self.x * c.h + x;
                    let src = &self.coeff[self.retained(*c, index) * n * n..];
                    let mut block = [0; 64];
                    for ky in 0..n {
                        for kx in 0..n {
                            let k = 8 * ky + kx;
                            block[k] = (src[ky * n + kx] as i32 * self.qt[c.qt][k] as i32).clamp(-3072, 3071);
                        }
                    }
                    idct(n, &block, &mut blocks[c.offset + y * c.h + x]);
                }
            }
        }
        self.paint(&blocks)
    }
}
