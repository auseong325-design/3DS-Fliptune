// SPDX-License-Identifier: MIT
//! GIF89a with an editable DSiDRAW1 application extension.
use super::*;
use ft_base::{crc32, Rd};
const PLANE: usize = 6144;
const PAG: &[u8] = b"\x21\xff\x0bDSiDRAW1PAG";
const END: &[u8] = b"\x21\xff\x0bDSiDRAW1END\x04";
pub const SPEEDS: [u16; 11] = [5, 10, 20, 40, 60, 80, 120, 150, 200, 240, 300];
#[derive(Debug, PartialEq, Eq)]
pub struct Frame {
    /// Front, rear (two bits each); bit 4 selects dark paper.
    pub look: u8,
    /// Two 256x192 bit planes, least significant bit first.
    pub bits: Vec<u8>,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Book {
    pub looping: bool,
    pub speed: u16,
    pub frames: Vec<Frame>,
}
/// A leaf as it lies in the file: how a book of 300 is kept in memory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    pub look: u8,
    data: alloc::boxed::Box<[u8]>,
}
impl Packed {
    pub fn of(f: &Frame) -> Res<Packed> {
        Ok(Packed { look: f.look, data: pack(f)?.into_boxed_slice() })
    }
    /// The same for something that is no leaf, such as the difference between two of them.
    pub fn open(&self) -> Res<Frame> {
        unpack(self.look, &self.data)
    }
    /// Nothing is drawn on it.
    pub fn is_blank(&self) -> bool {
        self.data.first().is_none_or(|&modes| modes == 0)
    }
    /// Bytes it takes
    pub fn size(&self) -> usize {
        self.data.len()
    }
}
/// A book that was read
pub struct Album {
    pub looping: bool,
    pub speed: u16,
    pub leaves: Vec<Packed>,
    /// It was drawn leaf by leaf by one of the editions. Any other moving picture was only turned into leaves: something may be
    /// lost, so its file is not to be written over.
    pub own: bool,
}
fn valid(c: u8) -> bool {
    c < 32 && c & 3 < 3 && c & 12 < 12
}
fn unpack(look: u8, b: &[u8]) -> Res<Frame> {
    let mut bits = array(2 * PLANE, 0)?;
    let mut r = Rd::new(b);
    let modes = r.u8()?;
    for (i, p) in bits.chunks_mut(PLANE).enumerate() {
        let mode = (modes >> (4 * i)) & 15;
        match mode {
            0 => continue,
            1 => p.copy_from_slice(r.take(PLANE)?),
            2..=5 => {
                let back = [0, 32, 64, 128][(mode - 2) as usize];
                let flags = r.take(96)?;
                for group in 0..768 {
                    // eight at a time: this is done for every leaf that flies
                    let at = group * 8;
                    if back != 0 && at >= back {
                        p.copy_within(at - back..at - back + 8, at);
                    }
                    if flags[group / 8] & (1 << (group % 8)) == 0 {
                        continue;
                    }
                    let mut mask = r.u8()?;
                    while mask != 0 {
                        p[at + mask.trailing_zeros() as usize] ^= r.u8()?;
                        mask &= mask - 1;
                    }
                }
            }
            _ => return Err(BAD),
        }
    }
    if r.left() != 0 {
        return Err(BAD);
    }
    Ok(Frame { look, bits })
}
/// A plane as what is not like the rows so many bytes before: which eights, which bytes of them, and these
fn above(v: &mut Vec<u8>, plane: &[u8], back: usize) {
    let start = v.len();
    v.resize(start + 96, 0);
    let words = plane.as_chunks::<8>().0;
    let distance = back / 8;
    for (i, &word) in words.iter().enumerate() {
        let prior = if distance == 0 || i < distance { 0 } else { u64::from_le_bytes(words[i - distance]) };
        let diff = u64::from_le_bytes(word) ^ prior;
        if diff == 0 {
            continue;
        }
        v[start + i / 8] |= 1 << (i % 8);
        let mask = v.len();
        v.push(0);
        for (j, b) in diff.to_le_bytes().into_iter().enumerate().filter(|(_, b)| *b != 0) {
            v[mask] |= 1 << j;
            v.push(b);
        }
    }
}
fn pack(frame: &Frame) -> Res<Vec<u8>> {
    if !valid(frame.look) || frame.bits.len() != 2 * PLANE {
        return Err(BAD);
    }
    // Only the first byte and the flags need clearing. A stroke often changes just one group.
    let mut v = Vec::new();
    v.try_reserve_exact(21500).map_err(|_| Error::NoMemory)?;
    v.push(0);
    for (k, plane) in frame.bits.chunks(PLANE).enumerate() {
        if plane.as_chunks::<8>().0.iter().all(|b| *b == [0; 8]) {
            continue;
        }
        let start = v.len();
        let mut mode = 3;
        above(&mut v, plane, 32);
        // a pattern comes again after two rows or after four
        for (other, back) in [(4, 64), (5, 128)] {
            let end = v.len();
            if end - start > 1500 {
                above(&mut v, plane, back);
                if v.len() - end < end - start {
                    v.drain(start..end);
                    mode = other;
                } else {
                    v.truncate(end);
                }
            }
        }
        if v.len() - start >= PLANE {
            v.truncate(start);
            v.extend(plane);
            mode = 1;
        }
        v[0] |= mode << (4 * k);
    }
    Ok(v)
}
fn nearest(n: u16) -> u16 {
    SPEEDS.into_iter().min_by_key(|s| s.abs_diff(n)).unwrap_or(80)
}
const COLORS: [[[u8; 3]; 4]; 2] = [
    [[252, 250, 246], [28, 28, 34], [214, 40, 50], [40, 90, 210]],
    [[38, 36, 44], [246, 244, 236], [244, 88, 88], [108, 164, 250]],
];
impl Book {
    /// The callback may send each block straight to store::Sink.
    pub fn write(&self, mut put: impl FnMut(&[u8]) -> Res<()>) -> Res<()> {
        let leaves = self.frames.iter().map(Packed::of).collect::<Res<Vec<_>>>()?;
        write(leaves.len(), |i| &leaves[i], self.speed, self.looping, &mut put)
    }
}
/// The file of `n` leaves. `put` gets a block at a time.
pub fn write<'a>(
    n: usize,
    leaf: impl Fn(usize) -> &'a Packed,
    speed: u16,
    looping: bool,
    mut put: impl FnMut(&[u8]) -> Res<()>,
) -> Res<()> {
    let mut m = Making::new(n, speed, looping)?;
    while m.step(&leaf, &mut put)? {}
    Ok(())
}
/// The file of a book, leaf by leaf: first all of them as they are drawn, then the picture of each.
pub struct Making {
    n: usize,
    speed: u16,
    looping: bool,
    /// Steps that are done: one for the beginning, and two for each leaf
    done: usize,
    crc: u32,
    /// Hundredths of a second until the end of the last picture
    shown: usize,
    // for all leaves the same room: making it anew three hundred times takes longer than what is done in it
    press: Press,
    buf: Vec<u8>,
}
impl Making {
    pub fn new(n: usize, speed: u16, looping: bool) -> Res<Making> {
        if !(1..=300).contains(&n) || !SPEEDS.contains(&speed) {
            return Err(BAD);
        }
        Ok(Making { n, speed, looping, done: 0, crc: 0, shown: 0, press: Press::new()?, buf: array(90000, 0)? })
    }
    /// Is the next step a picture? Such a one takes an old console about ten milliseconds, the others next to nothing.
    pub fn draws(&self) -> bool {
        self.done > self.n
    }
    /// The next leaf. False after the last piece of the file.
    pub fn step<'a>(&mut self, leaf: impl Fn(usize) -> &'a Packed, mut put: impl FnMut(&[u8]) -> Res<()>) -> Res<bool> {
        let n = self.n;
        self.buf.clear();
        match self.done {
            0 => {
                self.buf.extend(b"GIF89a\x00\x01\xc0\x00\x70\x00\x00");
                if self.looping {
                    self.buf.extend(b"\x21\xff\x0bNETSCAPE2.0\x03\x01\x00\x00\x00")
                }
                self.buf.extend(PAG);
                let size = (0..n).map(|i| 4 + leaf(i).data.len()).sum::<usize>();
                let mut head = ft_base::Wr::new();
                head.u8(10).u8(1).u8(self.looping as u8).u16(n as u16).u16(self.speed).u32(size as u32);
                self.buf.extend(head.data);
            }
            k if k <= n => {
                let f = leaf(k - 1);
                self.buf.extend([4, f.look, 0]);
                self.buf.extend((f.data.len() as u16).to_le_bytes());
                blocks(&mut self.buf, &f.data);
                if k == n {
                    self.buf.push(0);
                }
            }
            k if k <= 2 * n => {
                let i = k - n - 1;
                let f = &leaf(i).open()?;
                let speed = self.speed as usize;
                let end = ((i + 1) * 1000 + speed / 2) / speed;
                let long = (end - self.shown) as u8;
                self.shown = end;
                self.buf.extend([0x21, 0xf9, 4, 4, long, 0, 0, 0, 0x2c, 0, 0, 0, 0, 0, 1, 192, 0, 0x81]);
                let palette = COLORS[(f.look >> 4) as usize];
                for c in [0, (f.look & 3) + 1, ((f.look >> 2) & 3) + 1, 0] {
                    self.buf.extend(palette[c as usize])
                }
                self.buf.push(2);
                blocks(&mut self.buf, self.press.compress(f)?);
                self.buf.push(0);
            }
            _ => return Ok(false),
        }
        self.crc = crc32(self.crc, &self.buf);
        self.done += 1;
        let last = self.done > 2 * n;
        if last {
            self.buf.extend(END);
            self.buf.extend(self.crc.to_le_bytes());
            self.buf.extend([0, 59]);
        }
        put(&self.buf)?;
        Ok(!last)
    }
}
fn blocks(out: &mut Vec<u8>, data: &[u8]) {
    for part in data.chunks(255) {
        out.push(part.len() as u8);
        out.extend(part)
    }
}
/// Makes the pictures small, one after the other
struct Press {
    table: Vec<[u16; 3]>,
    /// Which string eight points of bare paper make out of this one, as soon as that is known
    bare: Vec<u16>,
    out: Vec<u8>,
}
impl Press {
    fn new() -> Res<Press> {
        Ok(Press { table: array(4096, [0; 3])?, bare: array(4096, 0)?, out: array(80000, 0)? })
    }
    fn compress(&mut self, f: &Frame) -> Res<&[u8]> {
        let Press { table, bare, out: b } = self;
        table.fill([0; 3]);
        bare.fill(0);
        b.clear();
        let (mut word, mut have) = (0u32, 0);
        let mut push = |v: u16, width: usize| {
            word |= (v as u32) << have;
            have += width;
            while have >= 8 {
                b.push(word as u8);
                word >>= 8;
                have -= 8
            }
        };
        let (mut width, mut next) = (3, 6);
        push(4, width);
        // until the table is full it only grows, so bare paper leads from the same string to the same one again
        let mut prev = None;
        for at in 0..PLANE {
            let (front, back) = (f.bits[at] as usize, f.bits[PLANE + at] as usize);
            let from = prev;
            if let Some(c) = prev.filter(|_| front | back == 0) {
                let far = bare[c as usize];
                if far != 0 {
                    prev = Some(far);
                    continue;
                }
            }
            let mut whole = front | back == 0;
            for bit in 0..8 {
                let pixel = if front >> bit & 1 != 0 { 1 } else { (back >> bit & 1) * 2 };
                if let Some(c) = prev {
                    let slot = &mut table[c as usize][pixel];
                    if *slot != 0 {
                        prev = Some(*slot);
                        continue;
                    }
                    whole = false;
                    push(c, width);
                    if next == 1 << width && width < 12 {
                        width += 1
                    }
                    if next == 4096 {
                        push(4, width);
                        width = 3;
                        next = 6;
                        table.fill([0; 3]);
                        bare.fill(0)
                    } else {
                        *slot = next;
                        next += 1
                    }
                }
                prev = Some(pixel as u16);
            }
            if let (true, Some(c), Some(far)) = (whole, from, prev) {
                bare[c as usize] = far
            }
        }
        push(prev.ok_or(BAD)?, width);
        if next == 1 << width && width < 12 {
            width += 1
        }
        push(5, width);
        push(0, 7);
        Ok(b)
    }
}
fn expand(b: &[u8], min: u8, n: usize) -> Res<Vec<u8>> {
    if !(2..=8).contains(&min) {
        return Err(BAD);
    }
    let clear = 1usize << min;
    let mut width = min + 1;
    let mut next = clear + 2;
    let mut prefix = array(4096, 0usize)?;
    let mut suffix = array(4096, 0u8)?;
    let mut stack = array(4097, 0u8)?;
    let mut out = array(n, 0)?;
    out.clear();
    let mut last = None;
    let mut at = 0usize;
    let mut first = 0;
    loop {
        let mut code = 0usize;
        for bit in 0..width {
            code |= ((b.get(at >> 3).ok_or(BAD)? >> (at & 7)) as usize & 1) << bit;
            at += 1;
        }
        if code == clear {
            last = None;
            next = clear + 2;
            width = min + 1;
            continue;
        }
        if code == clear + 1 {
            break;
        }
        if code > next {
            return Err(BAD);
        }
        let mut p = code;
        let mut used = 0;
        if code == next {
            p = last.ok_or(BAD)?;
            stack[0] = first;
            used = 1
        }
        while p >= clear {
            if p >= next || used >= 4096 {
                return Err(BAD);
            }
            stack[used] = suffix[p];
            used += 1;
            p = prefix[p]
        }
        first = p as u8;
        if out.len() + used >= n {
            return Err(BAD);
        }
        out.push(first);
        out.extend(stack[..used].iter().rev());
        if let Some(old) = last.filter(|_| next < 4096) {
            prefix[next] = old;
            suffix[next] = first;
            next += 1;
            if next == 1 << width && width < 12 {
                width += 1
            }
        }
        last = Some(code);
    }
    if out.len() != n {
        return Err(BAD);
    }
    Ok(out)
}
fn parts(r: &mut Rd, cap: usize) -> Res<Vec<u8>> {
    let mut v = Vec::new();
    loop {
        let n = r.u8()? as usize;
        if n == 0 {
            return Ok(v);
        }
        if v.len() + n > cap {
            return Err(Error::TooBig);
        }
        v.try_reserve(n).map_err(|_| Error::NoMemory)?;
        v.extend(r.take(n)?)
    }
}
fn page(rgb: &[[u8; 3]], w: usize, h: usize) -> Res<Frame> {
    let dark = rgb.iter().filter(|c| c[1] < 128).count() > rgb.len() / 2;
    let mut frame = Frame { bits: array(12288, 0)?, look: (dark as u8) << 4 };
    let palette = COLORS[dark as usize];
    let mut count = [0; 4];
    let mut indices = array(w * h, 0usize)?;
    for (c, idx) in rgb.iter().zip(&mut indices) {
        *idx = (0..4)
            .min_by_key(|&j| {
                let d = |i: usize| (c[i] as i32 - palette[j][i] as i32).pow(2);
                d(0) + d(1) + d(2)
            })
            .ok_or(BAD)?;
        count[*idx] += 1;
    }
    let front = if count[1] == 0 && count[2] > 0 && count[3] > 0 { 2 } else { 1 };
    let rear = if front == 2 || count[3] > count[2] { 3 } else { 2 };
    frame.look |= (front - 1) | ((rear - 1) << 2);
    for y in 0..h {
        for x in 0..w {
            let ink = indices[y * w + x];
            if ink == 0 {
                continue;
            }
            let p = (y + (192 - h) / 2) * 256 + x + (256 - w) / 2;
            let plane = if ink == front as usize { 0 } else { PLANE };
            frame.bits[plane + p / 8] |= 1 << (p & 7)
        }
    }
    Ok(frame)
}
/// The whole book at once
pub fn read(data: &[u8]) -> Res<Book> {
    if data.len() > 16 << 20 {
        return Err(Error::TooBig);
    }
    let mut copy = array(data.len(), 0)?;
    copy.copy_from_slice(data);
    let mut o = Opening::new(copy)?;
    let a = loop {
        if let Some(a) = o.step()? {
            break a;
        }
    };
    let frames = a.leaves.iter().map(Packed::open).collect::<Res<Vec<_>>>()?;
    Ok(Book { looping: a.looping, speed: a.speed, frames })
}
/// Bytes that are looked at in one step for the sum of the file
const SUMMED: usize = 32 << 10;
/// Opens a book in short steps: one picture of a strange file, or some leaves of our own, at a time.
pub struct Opening {
    data: Vec<u8>,
    at: usize,
    /// Bytes that are summed up; `None`: it is not one of ours, or no longer read as such
    sum: Option<(usize, u32)>,
    /// Our own leaves: where the next one begins in `own`
    own: Option<(Vec<u8>, usize)>,
    size: (usize, usize),
    colors: (usize, usize),
    /// How the last picture goes, how long it is seen, its clear colour
    control: (u8, u16, Option<u8>),
    looping: bool,
    time: u32,
    speed: u16,
    canvas: Vec<[u8; 3]>,
    saved: Vec<[u8; 3]>,
    leaves: Vec<Packed>,
}
impl Opening {
    pub fn new(data: Vec<u8>) -> Res<Opening> {
        let mut r = Rd::new(&data);
        if !matches!(r.take(6)?, b"GIF87a" | b"GIF89a") {
            return Err(BAD);
        }
        let (w, h) = (r.u16le()? as usize, r.u16le()? as usize);
        if !(1..=256).contains(&w) || !(1..=192).contains(&h) {
            return Err(BAD);
        }
        let attr = r.u8()?;
        r.skip(2)?;
        let long = data.len();
        let at = long - r.left();
        let colors = colors(at, attr);
        r.skip(colors.1 - colors.0)?;
        let ours = long.checked_sub(21).is_some_and(|i| data[i..].starts_with(END) && data[long - 2..] == [0, 59]);
        let mut leaves = Vec::new();
        leaves.try_reserve(300).map_err(|_| Error::NoMemory)?;
        Ok(Opening {
            sum: (ours && (w, h) == (256, 192)).then_some((0, 0)),
            own: None,
            at: colors.1,
            size: (w, h),
            colors,
            control: (0, 10, None),
            looping: false,
            time: 0,
            speed: 0,
            canvas: Vec::new(),
            saved: Vec::new(),
            leaves,
            data,
        })
    }
    /// The next bit of it. `Some`: that was all.
    pub fn step(&mut self) -> Res<Option<Album>> {
        if let Some((at, crc)) = &mut self.sum {
            let end = self.data.len() - 21;
            if *at < end {
                let to = (*at + SUMMED).min(end);
                (*at, *crc) = (to, crc32(*crc, &self.data[*at..to]));
                return Ok(None);
            }
            // a file that is not as we wrote it is read like any other
            if self.data[end + 15..end + 19] != crc.to_le_bytes() {
                self.sum = None;
            }
        }
        if self.own.is_some() {
            return self.leaves_of_ours();
        }
        let mut r = Rd::new(&self.data[self.at..]);
        let long = r.left();
        match r.u8()? {
            59 => {
                if self.leaves.is_empty() {
                    return Err(BAD);
                }
                let speed = nearest((self.leaves.len() as u32 * 1000 / self.time.max(1)).min(9999) as u16);
                return Ok(Some(self.over(speed, false)));
            }
            33 => {
                let label = r.u8()?;
                if label == 255 {
                    let len = r.u8()? as usize;
                    let id = r.take(len)?;
                    let ours = id == b"DSiDRAW1PAG" && self.sum.is_some();
                    let looping = id == b"NETSCAPE2.0";
                    let b = parts(&mut r, 4 << 20)?;
                    self.at += long - r.left();
                    self.looping |= looping;
                    if ours {
                        match self.head_of_ours(&b) {
                            Ok(at) => self.own = Some((b, at)),
                            Err(_) => self.sum = None,
                        }
                    }
                } else if label == 249 {
                    if r.u8()? != 4 {
                        return Err(BAD);
                    }
                    let info = r.u8()?;
                    let delay = r.u16le()?;
                    let index = r.u8()?;
                    r.skip(1)?;
                    self.at += long - r.left();
                    self.control = ((info >> 2) & 7, delay, (info & 1 != 0).then_some(index));
                } else {
                    parts(&mut r, 1 << 20)?;
                    self.at += long - r.left();
                }
            }
            44 => self.at += self.picture()?,
            _ => return Err(BAD),
        }
        Ok(None)
    }
    fn over(&mut self, speed: u16, own: bool) -> Album {
        Album { looping: self.looping, speed, leaves: core::mem::take(&mut self.leaves), own }
    }
    /// Where our leaves begin
    fn head_of_ours(&mut self, b: &[u8]) -> Res<usize> {
        let mut r = Rd::new(b);
        if r.u8()? != 1 {
            return Err(BAD);
        }
        let looping = r.u8()? & 1 != 0;
        let n = r.u16le()? as usize;
        let speed = r.u16le()?;
        if !(1..=300).contains(&n) || r.u32le()? as usize != r.left() {
            return Err(BAD);
        }
        (self.looping, self.speed, self.time) = (looping, nearest(speed), n as u32);
        self.leaves.clear();
        Ok(b.len() - r.left())
    }
    fn leaves_of_ours(&mut self) -> Res<Option<Album>> {
        match self.next_of_ours() {
            Ok(false) => Ok(None),
            Ok(true) => {
                let speed = self.speed;
                Ok(Some(self.over(speed, true)))
            }
            Err(Error::NoMemory) => Err(Error::NoMemory),
            // what the leaves of the file say cannot be used: its pictures are still there
            Err(_) => {
                (self.own, self.sum) = (None, None);
                self.leaves.clear();
                Ok(None)
            }
        }
    }
    fn next_of_ours(&mut self) -> Res<bool> {
        let Some((b, at)) = &mut self.own else { return Err(BAD) };
        let mut r = Rd::new(&b[*at..]);
        for _ in 0..4 {
            if self.leaves.len() == self.time as usize {
                return if r.left() == 0 { Ok(true) } else { Err(BAD) };
            }
            let look = r.u8()?;
            let duplicate = r.u8()?;
            let len = r.u16le()? as usize;
            if !valid(look) {
                return Err(BAD);
            }
            let data = match duplicate {
                0 if len <= 12289 => {
                    let part = r.take(len)?;
                    unpack(look, part)?;
                    part
                }
                1 => &self.leaves.get(len).ok_or(BAD)?.data,
                _ => return Err(BAD),
            };
            let mut own = array(data.len(), 0)?;
            own.copy_from_slice(data);
            self.leaves.push(Packed { look, data: own.into_boxed_slice() });
        }
        *at = b.len() - r.left();
        Ok(false)
    }
    /// One picture of a strange file. The bytes it took, with the one before it
    fn picture(&mut self) -> Res<usize> {
        let (w, h) = self.size;
        let (disposal, delay, transparent) = core::mem::replace(&mut self.control, (0, 10, None));
        if self.leaves.len() >= 300 {
            return Err(Error::TooBig);
        }
        if self.canvas.is_empty() {
            (self.canvas, self.saved) = (array(w * h, [255; 3])?, array(w * h, [255; 3])?);
        }
        let from = &self.data[self.at..];
        let mut r = Rd::new(&from[1..]);
        let (x, y) = (r.u16le()? as usize, r.u16le()? as usize);
        let (a, b) = (r.u16le()? as usize, r.u16le()? as usize);
        if a == 0 || b == 0 || x + a > w || y + b > h {
            return Err(BAD);
        }
        let info = r.u8()?;
        let local = colors(0, info);
        let local = r.take(local.1)?;
        let colors = if local.is_empty() { &self.data[self.colors.0..self.colors.1] } else { local };
        let min = r.u8()?;
        let px = expand(&parts(&mut r, 1 << 20)?, min, a * b)?;
        let canvas = &mut self.canvas;
        if disposal == 3 {
            self.saved.copy_from_slice(canvas)
        }
        let passes: &[(usize, usize)] = if info & 64 != 0 { &[(0, 8), (4, 8), (2, 4), (1, 2)] } else { &[(0, 1)] };
        let mut i = 0;
        for &(first, step) in passes {
            for j in (first..b).step_by(step) {
                for c in &mut canvas[(y + j) * w + x..(y + j) * w + x + a] {
                    let n = px[i];
                    i += 1;
                    if Some(n) != transparent {
                        let k = n as usize * 3;
                        c.copy_from_slice(colors.get(k..k + 3).ok_or(BAD)?)
                    }
                }
            }
        }
        self.leaves.push(Packed::of(&page(canvas, w, h)?)?);
        if disposal == 2 {
            for j in y..y + b {
                canvas[j * w + x..j * w + x + a].fill([255; 3])
            }
        }
        if disposal == 3 {
            canvas.copy_from_slice(&self.saved)
        }
        self.time += if delay < 2 { 10 } else { u32::from(delay) };
        Ok(from.len() - r.left())
    }
}
/// Where the colours lie that follow at a place
fn colors(at: usize, attr: u8) -> (usize, usize) {
    (at, at + if attr & 128 == 0 { 0 } else { 6 << (attr & 7) })
}
