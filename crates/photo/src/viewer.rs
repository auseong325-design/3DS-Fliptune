// SPDX-License-Identifier: MIT
use super::*;
use alloc::string::String;
use core::cmp::Ordering;
use ft_image::{Marks, Picture};
type Point = [f32; 2];

#[derive(Debug)]
pub struct Photo {
    pub path: String,
    pub bytes: u64,
    pub date: Option<Date>,
}
impl Photo {
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or_default()
    }
}
fn digits(s: &[u8]) -> (&[u8], &[u8]) {
    let n = s.iter().take_while(|c| c.is_ascii_digit()).count();
    let head = &s[..n];
    (&head[head.iter().take_while(|&&x| x == b'0').count()..], &s[n..])
}
pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.as_bytes(), b.as_bytes());
    while !x.is_empty() && !y.is_empty() {
        let cmp = if x[0].is_ascii_digit() && y[0].is_ascii_digit() {
            let (m, xx) = digits(x);
            let (n, yy) = digits(y);
            (x, y) = (xx, yy);
            m.len().cmp(&n.len()).then(m.cmp(n))
        } else {
            let c = x[0].to_ascii_lowercase().cmp(&y[0].to_ascii_lowercase());
            (x, y) = (&x[1..], &y[1..]);
            c
        };
        if cmp != Ordering::Equal {
            return cmp;
        }
    }
    x.len().cmp(&y.len()).then(a.cmp(b))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Header,
    Thumbnail,
    Preview,
    /// This part of the picture; so many points of it, each way, are one
    Tile([u16; 4], u8),
    /// A 256×256 tile on the 800-column screen. Encoded area, half the vertical span, axes exchanged.
    Detail([u16; 4], u16, bool),
}
impl Layer {
    fn tile(self) -> Option<u8> {
        match self {
            Layer::Tile(_, by) => Some(by),
            Layer::Detail(..) => Some(0),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub index: usize,
    pub right: bool,
    pub layer: Layer,
}
#[derive(Clone, Copy, Debug)]
pub struct Request {
    pub key: Key,
    pub limit: usize,
    serial: u64,
    info: Option<Info>,
    jps: bool,
}
pub enum Answer {
    Header(Info),
    Pixels(Picture),
    /// The same, and the worker has made what the picture chip wants of it: `rgb` holds RGB565 in tiles, both sides filled up to
    /// whole tiles. `Piece::pixels` gives it back like this.
    Tiles(Picture),
}
#[allow(clippy::large_enum_variant)]
pub enum Job {
    Header(Info),
    Read(Loader),
    Web(Animation, ft_image::Frame),
}
impl Job {
    pub fn paper(mut self) -> Self {
        match &mut self {
            Self::Read(l) => l.ground(PAPER),
            Self::Web(_, f) => f.ground(PAPER),
            Self::Header(_) => {}
        }
        self
    }
    /// Before the first step: goes to where `marks` say that a part begins; without them they are written down.
    pub fn mark(&mut self, marks: Option<&Marks>) {
        match (self, marks) {
            (Self::Read(l), Some(m)) => l.jump(m),
            (Self::Read(l), None) => l.mark(),
            _ => {}
        }
    }
    pub fn marks(&mut self) -> Option<Marks> {
        if let Self::Read(l) = self {
            l.marks()
        } else {
            None
        }
    }
    pub fn step(&mut self) -> Res<bool> {
        match self {
            Self::Header(_) => Ok(true),
            Self::Read(l) => l.step(),
            Self::Web(anim, p) => {
                if anim.frame().is_none() {
                    if anim.step()? == Progress::End {
                        return Err(Error::Short);
                    }
                    return Ok(false);
                }
                p.step(anim.frame().ok_or(BAD)?)
            }
        }
    }
    pub fn finish(self) -> Res<Answer> {
        match self {
            Self::Header(i) => Ok(Answer::Header(i)),
            Self::Read(l) => l.take().map(Answer::Pixels),
            Self::Web(_, p) => p.take().map(Answer::Pixels),
        }
    }
}
impl Request {
    /// What is known of the file already
    pub fn info(&self) -> Option<Info> {
        self.info
    }
    /// Worker only. Check the music reader and cancellation before each subsequent step.
    pub fn open(self, mut file: Box<dyn Source>) -> Res<Job> {
        let Some(i) = self.info else { return inspect(&mut file, self.jps).map(Job::Header) };
        let right = self.key.right;
        let mut rect = [0, 0, i.w, i.h];
        let [w, h] = i.size();
        let mut fit = Fit { w: w.min(800), h: h.min(480), fill: false };
        match self.key.layer {
            Layer::Header => return Err(BAD),
            Layer::Thumbnail if i.thumbnail.is_none() => {
                // The JPEG decoder picks DC only when both sides are strictly below one eighth.
                fit.w = ((w - 1) / 8).clamp(1, 800);
                fit.h = ((h - 1) / 8).clamp(1, 480);
            }
            Layer::Thumbnail => {
                return Loader::open(
                    i.thumbnail.ok_or(BAD)?.source(file)?,
                    Fit { w: 160, h: 120, fill: false },
                    self.limit,
                )
                .map(Job::Read)
                .map(Job::paper)
            }
            Layer::Detail(r, side, _) => {
                rect = r;
                let side = u32::from(side.max(256));
                let samples = |n| (u32::from(n) * 256).div_ceil(side) as u16;
                let [x, y] = [samples(r[2]), samples(r[3])];
                (fit.w, fit.h) = if i.orientation >= 5 { (y, x) } else { (x, y) };
            }
            Layer::Tile(r, by) => {
                rect = r;
                let (w, h) = if i.orientation >= 5 { (r[3], r[2]) } else { (r[2], r[3]) };
                (fit.w, fit.h) = (w.div_ceil(by.max(1) as u16), h.div_ceil(by.max(1) as u16));
            }
            Layer::Preview => {
                if i.stereo() || i.progressive {
                    fit.w = w.min(400);
                    fit.h = h.min(240)
                }
            }
        }
        if matches!(i.kind, Format::Webp) {
            return web(file, i, fit, self.limit).map(Job::paper);
        }
        i.open(file, right, rect, fit, self.limit).map(Job::Read).map(Job::paper)
    }
}
fn web(mut file: Box<dyn Source>, i: Info, fit: Fit, limit: usize) -> Res<Job> {
    let (mut p, left) = ft_image::Frame::new(i.w, i.h, fit, limit)?;
    let left = p.webp(&mut file, left)?;
    let a = Animation::open(file, left)?;
    if a.size() != [i.w as usize, i.h as usize] {
        return Err(BAD);
    }
    Ok(Job::Web(a, p))
}

/// First eye or still frame for the reader and covers. No thumbnail substitution.
pub fn still(mut file: Box<dyn Source>, fit: Fit, limit: usize) -> Res<(u8, Job)> {
    if limit < 128 << 10 {
        return Err(Error::TooBig);
    }
    let i = inspect(&mut file, false)?;
    let job = if matches!(i.kind, Format::Webp) {
        web(file, i, fit, limit)?
    } else {
        Job::Read(i.open(file, false, [0, 0, i.w, i.h], fit, limit)?)
    };
    Ok((i.orientation, job))
}
/// A picture of a file small, for those who look at many: at most `fit`, except for the kinds that are only decoded whole.
/// `Info` says how it was held. `quick`: the small picture in its head is good enough.
pub fn small(file: Box<dyn Source>, jps: bool, quick: bool, fit: Fit, limit: usize) -> Res<(Info, Layer, Job)> {
    // Leave room for the part of the file that stays with the job after inspection.
    let cache = file.len().min(info::MOST as u64) as usize + 64;
    let limit = limit.checked_sub(cache).filter(|&n| n >= 128 << 10).ok_or(Error::TooBig)?;
    let mut file = kept(file);
    let i = inspect(&mut file, jps)?;
    if matches!(i.kind, Format::Webp) {
        return Ok((i, Layer::Preview, web(file, i, fit, limit)?.paper()));
    }
    if let Some(t) = i.thumbnail.filter(|_| quick) {
        return Ok((i, Layer::Thumbnail, Job::Read(Loader::open(t.source(file)?, fit, limit)?).paper()));
    }
    let job = i.open(file, false, [0, 0, i.w, i.h], fit, limit)?;
    Ok((i, Layer::Preview, Job::Read(job).paper()))
}
struct Slot {
    key: Key,
    pixels: Picture,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    fn overlap(self) -> bool {
        self.x < 400. && self.y < 240. && self.x + self.w > 0. && self.y + self.h > 0.
    }
}
pub struct Piece<'a> {
    pub key: Key,
    pub pixels: &'a Picture,
    /// Encoded corners TL, TR, BR, BL in screen pixels. Clip at screen edges.
    pub corners: [Point; 4],
}
#[derive(Clone, Copy, Default)]
struct Touch {
    start: Point,
    last: Point,
    moved: bool,
    down: u64,
    up: Option<u64>,
}
pub struct Viewer {
    photos: Vec<Photo>,
    info: Vec<Option<Info>>,
    cache: Vec<Slot>,
    failed: Vec<(Key, Error)>,
    limit: usize,
    base: usize,
    index: usize,
    direction: i32,
    serial: u64,
    waiting: Option<Request>,
    scale: f32,
    pan: Point,
    rotation: u8,
    shift: f32,
    stereo: bool,
    wide: bool,
    dirty: bool,
    touch: Option<Touch>,
    tap: Option<(u64, Point)>,
    slide_ms: u32,
    elapsed: u64,
    below: Rect,
}
const CENTRE: Point = [200., 120.];
const SLOTS: usize = 16;
impl Viewer {
    /// Build on the worker. The limit includes the folder, resident pictures and one active request.
    pub fn new(mut photos: Vec<Photo>, selected: usize, limit: usize) -> Res<Self> {
        if selected >= photos.len() {
            return Err(Error::Missing);
        }
        let base = photos
            .iter()
            .try_fold(
                size_of::<Self>()
                    .saturating_add(photos.capacity() * size_of::<Photo>())
                    .saturating_add(photos.len() * size_of::<Option<Info>>())
                    .saturating_add(SLOTS * (size_of::<Slot>() + size_of::<(Key, Error)>())),
                |n, p| n.checked_add(p.path.capacity()),
            )
            .ok_or(Error::TooBig)?;
        if limit.saturating_sub(base) < 131072 {
            return Err(Error::TooBig);
        }
        let ptr = photos[selected].path.as_ptr();
        photos.sort_unstable_by(|a, b| natural(&a.path, &b.path));
        let index = photos.iter().position(|p| p.path.as_ptr() == ptr).ok_or(BAD)?;
        let mut info = Vec::new();
        info.try_reserve_exact(photos.len()).map_err(|_| Error::NoMemory)?;
        info.resize(photos.len(), None);
        let mut cache = Vec::new();
        let mut failed = Vec::new();
        cache.try_reserve_exact(SLOTS).map_err(|_| Error::NoMemory)?;
        failed.try_reserve_exact(SLOTS).map_err(|_| Error::NoMemory)?;
        Ok(Self {
            photos,
            info,
            cache,
            failed,
            limit,
            base,
            index,
            direction: 1,
            serial: 0,
            waiting: None,
            scale: 1.,
            pan: [0.; 2],
            rotation: 0,
            shift: 0.,
            stereo: false,
            wide: false,
            dirty: true,
            touch: None,
            tap: None,
            slide_ms: 0,
            elapsed: 0,
            below: Rect { x: 0., y: 0., w: 320., h: 240. },
        })
    }
    pub fn photos(&self) -> &[Photo] {
        &self.photos
    }
    pub fn index(&self) -> usize {
        self.index
    }
    pub fn current(&self) -> &Photo {
        &self.photos[self.index]
    }
    pub fn info(&self) -> Option<Info> {
        self.info[self.index]
    }
    /// What the header of a picture said that is not looked at
    pub fn info_of(&self, index: usize) -> Option<Info> {
        *self.info.get(index)?
    }
    pub fn scale(&self) -> f32 {
        self.scale
    }
    pub fn rotation(&self) -> u8 {
        self.rotation
    }
    pub fn changed(&mut self) -> bool {
        core::mem::take(&mut self.dirty)
    }
    pub fn error(&self) -> Option<Error> {
        self.failed
            .iter()
            .find(|(k, _)| k.index == self.index && !k.right && matches!(k.layer, Layer::Header | Layer::Preview))
            .map(|p| p.1)
    }
    pub fn used(&self) -> usize {
        self.base
            + self.cache.iter().map(|s| s.pixels.rgb.capacity()).sum::<usize>()
            + self.waiting.map_or(0, |r| r.limit)
    }
    fn adjacent(&self, direction: i32) -> usize {
        (self.index as i64 + direction as i64).rem_euclid(self.photos.len() as i64) as usize
    }
    pub fn advance(&mut self, delta: i32) {
        let next = self.adjacent(delta);
        if next == self.index {
            return;
        }
        self.direction = delta.signum();
        self.index = next;
        self.touch = None;
        self.tap = None;
        self.elapsed = 0;
        self.rotation = 0;
        self.shift = 0.;
        self.reset();
        self.failed.retain(|(k, _)| k.index == next);
    }
    fn size(&self) -> Point {
        let [w, h] = self.info().map_or([400, 240], |i| i.size());
        if self.rotation.is_multiple_of(2) {
            [w as f32, h as f32]
        } else {
            [h as f32, w as f32]
        }
    }
    fn fit(&self) -> f32 {
        let [w, h] = self.size();
        (400. / w).min(240. / h).min(4.)
    }
    /// The neighbour on this side is read before the other one.
    pub fn face(&mut self, direction: i32) {
        self.direction = if direction < 0 { -1 } else { 1 }
    }
    pub fn facing(&self) -> i32 {
        self.direction
    }
    pub fn reset(&mut self) {
        self.pan = [0.; 2];
        self.scale = self.fit();
        self.dirty = true
    }
    pub fn rotate(&mut self, quarters: i8) {
        let n = quarters.rem_euclid(4) as u8;
        let fit = self.scale == self.fit();
        self.rotation = (self.rotation + n) % 4;
        if fit {
            self.reset()
        } else {
            for _ in 0..n {
                self.pan = [-self.pan[1], self.pan[0]]
            }
            self.zoom(self.scale, CENTRE);
        }
        self.dirty |= n != 0;
    }
    fn clamp(&mut self, soft: bool) {
        let dims = self.size();
        for (axis, pan) in self.pan.iter_mut().enumerate() {
            let end = (dims[axis] * self.scale * 0.5 - CENTRE[axis]).max(0.);
            let stop = pan.clamp(-end, end);
            let over = *pan - stop;
            *pan = if soft && end > 0. { stop + over * 0.65 / (1. + over.abs() * 0.025) } else { stop }
        }
    }
    pub fn zoom(&mut self, value: f32, p: Point) {
        if !value.is_finite() || !p.iter().all(|v| v.is_finite()) {
            return;
        }
        let old = (self.pan, self.scale);
        let scale = value.clamp(self.fit(), 4.);
        for a in 0..2 {
            let offset = p[a].clamp(0., CENTRE[a] * 2.) - CENTRE[a];
            self.pan[a] = offset + (self.pan[a] - offset) * (scale / self.scale);
        }
        self.scale = scale;
        self.clamp(false);
        self.dirty |= old != (self.pan, self.scale);
    }
    pub fn drag(&mut self, delta: Point) {
        let old = self.pan;
        for (v, d) in self.pan.iter_mut().zip(delta) {
            if d.is_finite() {
                *v += d.clamp(-32., 32.)
            }
        }
        self.clamp(true);
        self.dirty |= old != self.pan
    }
    pub fn pad(&mut self, x: i16, y: i16, ms: u32) {
        let d = |v: i16| if v.unsigned_abs() < 20 { 0. } else { v.clamp(-156, 156) as f32 * ms.min(50) as f32 / 400. };
        if x.unsigned_abs().max(y.unsigned_abs()) >= 20 {
            self.drag([-d(x), d(y)])
        }
    }
    pub fn wide(&mut self, on: bool) {
        self.dirty |= self.wide != on;
        self.wide = on;
    }
    pub fn stereo(&mut self, on: bool, shift: f32) {
        let v = if shift.is_finite() { shift.clamp(-12., 12.) } else { 0. };
        self.dirty |= self.stereo != on || self.shift != v;
        self.stereo = on;
        self.shift = v;
    }
    pub fn shift(&self) -> f32 {
        self.shift
    }
    pub fn slide(&mut self, ms: u32) {
        self.slide_ms = if ms == 0 { 0 } else { ms.max(1000) };
        self.elapsed = 0
    }
    pub fn interval(&self) -> u32 {
        self.slide_ms
    }
    /// Pass elapsed music time (zero while paused or asleep) and monotonic time for touch.
    pub fn tick(&mut self, now: u64, music_ms: u32) {
        if self.touch.is_some_and(|t| t.up.is_some_and(|u| now.saturating_sub(u) > 20)) {
            self.release()
        }
        if self.touch.is_some() {
            return;
        }
        let old = self.pan;
        self.clamp(false);
        for (a, b) in self.pan.iter_mut().zip(old) {
            if (*a - b).abs() > 0.25 {
                *a += (b - *a) * 0.65
            }
        }
        self.dirty |= old != self.pan;
        if self.slide_ms != 0 {
            self.elapsed += music_ms as u64;
            if self.elapsed >= self.slide_ms as u64 {
                self.elapsed = 0;
                self.advance(1)
            }
        }
    }
    /// Lower screen touch. A brief missing sample doesn't end a stroke.
    pub fn touch(&mut self, now: u64, point: Option<[i16; 2]>) {
        self.tick(now, 0);
        let Some([x, y]) = point else {
            if let Some(t) = &mut self.touch {
                t.up.get_or_insert(now);
            }
            return;
        };
        let p = [x.clamp(0, 319) as f32, y.clamp(0, 239) as f32];
        let t = self.touch.get_or_insert(Touch { start: p, last: p, down: now, ..Touch::default() });
        t.up = None;
        let d = [p[0] - t.last[0], p[1] - t.last[1]];
        if d[0].abs().max(d[1].abs()) > 64. {
            return;
        }
        t.moved |= (p[0] - t.start[0]).abs().max((p[1] - t.start[1]).abs()) > 4.;
        t.last = p;
        if t.moved && d != [0.; 2] {
            self.drag(d)
        }
    }
    fn release(&mut self) {
        let Some(t) = self.touch.take() else { return };
        let now = t.up.unwrap_or(t.down);
        if t.moved {
            self.tap = None;
            let dx = t.last[0] - t.start[0];
            if self.scale == self.fit() && dx.abs() > 48. && dx.abs() > (t.last[1] - t.start[1]).abs() {
                self.advance(if dx < 0. { 1 } else { -1 })
            }
        } else if now.saturating_sub(t.down) < 400 {
            if self.tap.take().is_some_and(|(u, p)| {
                now.saturating_sub(u) <= 330 && (p[0] - t.last[0]).abs().max((p[1] - t.last[1]).abs()) <= 12.
            }) {
                if self.scale > self.fit() {
                    self.reset()
                } else {
                    let r = self.overview();
                    let [w, h] = self.size();
                    let mut p = [(t.last[0] - r.x) / r.w, (t.last[1] - r.y) / r.h];
                    p[0] = (p[0].clamp(0., 1.) - 0.5) * w * self.scale + 200.;
                    p[1] = (p[1].clamp(0., 1.) - 0.5) * h * self.scale + 120.;
                    self.zoom((self.scale * 2.).max(1.), p);
                }
            } else {
                self.tap = Some((now, t.last))
            }
        }
    }
    pub fn overview(&self) -> Rect {
        let [w, h] = self.size();
        let Rect { x, y, w: wide, h: high } = self.below;
        let scale = (wide / w).min(high / h);
        Rect { x: x + (wide - w * scale) * 0.5, y: y + (high - h * scale) * 0.5, w: w * scale, h: h * scale }
    }
    /// Where the whole picture has its place on the lower screen
    pub fn set_below(&mut self, room: Rect) {
        self.dirty |= self.below != room;
        self.below = room
    }
    /// The corners of the whole picture on one of the screens, in the order of `Piece::corners`
    pub fn place(&self, bottom: bool, right: bool) -> Option<[Point; 4]> {
        let r = if bottom { self.overview() } else { self.top(right) };
        Some(self.corners(self.info()?, Layer::Preview, r))
    }
    /// Is the preview of this eye here?
    pub fn ready(&self, right: bool) -> bool {
        self.has(Key { index: self.index, right, layer: Layer::Preview })
    }
    /// What the viewer has of a picture that is not looked at: the preview, or else the small one out of its header
    pub fn beside(&self, index: usize) -> Option<(Layer, &Picture, Info)> {
        let of = |layer| self.cache.iter().find(|s| s.key == Key { index, right: false, layer });
        let s = of(Layer::Preview).or_else(|| of(Layer::Thumbnail))?;
        Some((s.key.layer, &s.pixels, (*self.info.get(index)?)?))
    }
    /// Moves on until this place of the picture (0 to 1 from its upper left corner, as it is held) is in the middle.
    pub fn look_at(&mut self, p: Point) {
        let (old, size) = (self.pan, self.size());
        for a in 0..2 {
            if p[a].is_finite() {
                self.pan[a] = (0.5 - p[a].clamp(0., 1.)) * size[a] * self.scale;
            }
        }
        self.clamp(false);
        self.dirty |= old != self.pan
    }
    /// The scale at which the whole picture is seen
    pub fn whole(&self) -> f32 {
        self.fit()
    }
    pub fn frame(&self) -> Option<Rect> {
        if self.scale <= self.fit() {
            return None;
        }
        let r = self.overview();
        let [w, h] = self.size();
        let k = r.w / (w * self.scale);
        let x = r.x.max(r.x + r.w * 0.5 - (200. + self.pan[0]) * k);
        let y = r.y.max(r.y + r.h * 0.5 - (120. + self.pan[1]) * k);
        Some(Rect {
            x,
            y,
            w: (r.x + r.w).min(r.x + r.w * 0.5 + (200. - self.pan[0]) * k) - x,
            h: (r.y + r.h).min(r.y + r.h * 0.5 + (120. - self.pan[1]) * r.h / (h * self.scale)) - y,
        })
    }
    fn top(&self, right: bool) -> Rect {
        let [w, h] = self.size();
        let shift = if self.stereo && self.info().is_some_and(|i| i.stereo()) {
            if right {
                -self.shift
            } else {
                self.shift
            }
        } else {
            0.
        };
        Rect {
            x: 200. + self.pan[0] - w * self.scale * 0.5 + shift,
            y: 120. + self.pan[1] - h * self.scale * 0.5,
            w: w * self.scale,
            h: h * self.scale,
        }
    }
    fn corners(&self, i: Info, layer: Layer, r: Rect) -> [Point; 4] {
        let [x, y, w, h] = if let Layer::Tile(t, _) | Layer::Detail(t, ..) = layer { t } else { [0, 0, i.w, i.h] };
        [[x, y], [x + w, y], [x + w, y + h], [x, y + h]].map(|[a, b]| {
            let mut p = i.upright([a as f32 / i.w as f32, b as f32 / i.h as f32]);
            for _ in 0..self.rotation {
                p = [1. - p[1], p[0]]
            }
            [r.x + p[0] * r.w, r.y + p[1] * r.h]
        })
    }
    /// Back to front. Use a flat preview in both eyes until the other eye is ready.
    pub fn pieces(&self, bottom: bool, right: bool, mut emit: impl FnMut(Piece<'_>)) {
        let Some(i) = self.info() else { return };
        let right =
            !bottom && right && self.stereo && self.has(Key { index: self.index, right: true, layer: Layer::Preview });
        let r = if bottom { self.overview() } else { self.top(right) };
        // the whole of it, coarse parts, fine ones
        for layer in [None, Some(2), Some(1), Some(0)] {
            if bottom && layer.is_some() {
                break;
            }
            for s in &self.cache {
                if s.key.index != self.index || s.key.right != right || s.key.layer.tile() != layer {
                    continue;
                }
                if layer == Some(0) && !self.current_tile(s.key.layer) {
                    continue;
                }
                let corners = self.corners(i, s.key.layer, r);
                if layer.is_some() && !bounds(corners).overlap() {
                    continue;
                }
                emit(Piece { key: s.key, pixels: &s.pixels, corners })
            }
        }
    }
    fn has(&self, key: Key) -> bool {
        self.cache.iter().any(|s| s.key == key)
    }
    fn need(&self, key: Key) -> bool {
        !self.has(key) && !self.failed.iter().any(|&(k, _)| k == key)
    }
    fn wanted(&self, index: usize) -> Option<Key> {
        let key = |right, layer| Key { index, right, layer };
        let Some(i) = self.info[index] else { return Some(key(false, Layer::Header)).filter(|&k| self.need(k)) };
        let preview = key(false, Layer::Preview);
        if !self.has(preview) {
            let thumb = key(false, Layer::Thumbnail);
            // Skip the extra pass when the preview itself needs only the DC terms.
            let [w, h] = i.size();
            let first = matches!(i.kind, Format::Jpeg)
                && u32::from(w) * u32::from(h) >= 3_000_000
                && !i.stereo()
                && !i.progressive
                && w <= 8 * 800
                && h <= 8 * 480;
            if index == self.index && (i.thumbnail.is_some() || first) && self.need(thumb) {
                return Some(thumb);
            }
            return self.need(preview).then_some(preview);
        }
        if index != self.index || matches!(i.kind, Format::Webp) {
            return None;
        }
        let stereo = self.stereo && i.stereo();
        let right = key(true, Layer::Preview);
        if stereo && self.need(right) {
            return Some(right);
        }
        // the whole of it is as fine as the screen up to here
        let fine = self.cache.iter().find(|s| s.key == preview).map_or(1., |s| s.pixels.w as f32 / i.w as f32);
        let detail = self.detail();
        let enough = if detail.is_some() {
            fine >= 1. || self.scale * 2. <= fine * 1.01
        } else {
            self.scale <= fine * 1.1 || self.scale < 0.25
        };
        if self.failed.len() >= SLOTS - 3 || self.scale <= self.fit() || enough {
            return None;
        }
        let by = self.by();
        let (sx, sy) = match detail {
            Some((side, true)) => (side * 2, side.max(256)),
            Some((side, false)) => (side.max(256), side * 2),
            None => (256 * by as u16, 256 * by as u16),
        };
        for eye in [false, true] {
            if eye && (!stereo || !self.has(right)) {
                continue;
            }
            let r = self.top(eye);
            let mapped = [[0., 0.], [400., 0.], [400., 240.], [0., 240.]].map(|[x, y]| {
                let mut p = [(x - r.x) / r.w, (y - r.y) / r.h];
                for _ in 0..self.rotation {
                    p = [p[1], 1. - p[0]]
                }
                let [u, v] = i.encoded(p);
                [u.clamp(0., 1.) * i.w as f32, v.clamp(0., 1.) * i.h as f32]
            });
            let b = bounds(mapped);
            let mut best = None;
            let mut distance = f32::MAX;
            for y in (b.y as u16 / sy * sy..i.h.min((b.y + b.h + 0.999) as u16)).step_by(sy as usize) {
                for x in (b.x as u16 / sx * sx..i.w.min((b.x + b.w + 0.999) as u16)).step_by(sx as usize) {
                    let rect = [x, y, (i.w - x).min(sx), (i.h - y).min(sy)];
                    let t = key(
                        eye,
                        match detail {
                            Some((side, turned)) => Layer::Detail(rect, side, turned),
                            None => Layer::Tile(rect, by),
                        },
                    );
                    let d = (x as f32 + sx as f32 * 0.5 - b.x - b.w * 0.5).abs()
                        + (y as f32 + sy as f32 * 0.5 - b.y - b.h * 0.5).abs();
                    if d < distance && self.need(t) {
                        best = Some(t);
                        distance = d
                    }
                }
            }
            if best.is_some() {
                return best;
            }
        }
        None
    }
    // One tile covers at least 128×256 logical points, so at most five by two touch the screen.
    fn detail(&self) -> Option<(u16, bool)> {
        let i = self.info()?;
        // From 0.8 up ordinary tiles span at least 204.8 points, so at most three by three are seen.
        if !self.wide || i.stereo() || self.scale >= 0.8 {
            return None;
        }
        let span = (128. / self.scale).clamp(160., 32767.);
        let floor = span as u16;
        let side = floor + u16::from(span > floor as f32);
        Some((side, (i.orientation >= 5) ^ (self.rotation % 2 != 0)))
    }
    pub fn current_tile(&self, layer: Layer) -> bool {
        match (layer, self.detail()) {
            (Layer::Detail(_, s, t), Some(pair)) => (s, t) == pair,
            (Layer::Tile(_, by), None) => by == self.by(),
            _ => false,
        }
    }
    /// How fine the parts are that are read at this scale: so many points of the file, each way, become one
    pub fn by(&self) -> u8 {
        if self.scale < 0.5 {
            2
        } else {
            1
        }
    }
    /// What will be asked for next
    pub fn next(&self) -> Option<Key> {
        self.wanted(self.index)
            .or_else(|| self.wanted(self.adjacent(self.direction)))
            .or_else(|| self.wanted(self.adjacent(-self.direction)))
    }
    /// Somebody else has read the header already: it need not be asked for.
    pub fn know(&mut self, index: usize, i: Info) {
        let Some(known) = self.info.get_mut(index).filter(|k| k.is_none() && i.w != 0 && i.h != 0) else { return };
        *known = Some(i);
        if i.date.is_some() {
            self.photos[index].date = i.date
        }
        if index == self.index {
            self.reset()
        }
    }
    /// One outstanding request. A cancelled worker must return Stopped before its memory can be reused.
    pub fn request(&mut self, music_busy: bool) -> Option<Request> {
        if music_busy || self.waiting.is_some() {
            return None;
        }
        let key = self.next()?;
        let info = self.info[key.index];
        let reserve = match key.layer {
            Layer::Header => 131072,
            Layer::Thumbnail if info.is_some_and(|i| i.thumbnail.is_none()) => 1600000,
            Layer::Thumbnail => 262144,
            Layer::Preview => {
                if info.is_some_and(|i| i.stereo()) {
                    600000
                } else {
                    1600000
                }
            }
            Layer::Tile(..) | Layer::Detail(..) => {
                if info.is_some_and(|i| i.progressive) {
                    2800000
                } else {
                    520000
                }
            }
        };
        let foreground = key.index == self.index;
        let mut room = self.limit - self.used();
        if foreground {
            while room < reserve || self.cache.len() >= SLOTS {
                let Some(pos) = self.cache.iter().position(|s| s.key.index != self.index).or_else(|| {
                    self.cache.iter().position(|s| {
                        s.key.layer.tile().is_some()
                            && (!self.stereo && s.key.right
                                || self.info().is_some_and(|i| {
                                    !bounds(self.corners(i, s.key.layer, self.top(s.key.right))).overlap()
                                }))
                    })
                }) else {
                    // those of another scale last: until the new ones are here they are better than nothing
                    let Some(pos) =
                        self.cache.iter().position(|s| s.key.layer.tile().is_some() && !self.current_tile(s.key.layer))
                    else {
                        break;
                    };
                    room += self.cache.remove(pos).pixels.rgb.capacity();
                    continue;
                };
                room += self.cache.remove(pos).pixels.rgb.capacity();
            }
        }
        if self.cache.len() >= SLOTS || room < 131072 || (!foreground && room < reserve) {
            return None;
        }
        let limit = if matches!(key.layer, Layer::Header) { reserve } else { room };
        self.serial = self.serial.wrapping_add(1);
        let jps = self.photos[key.index].path.rsplit_once('.').is_some_and(|(_, s)| s.eq_ignore_ascii_case("jps"));
        let request = Request { key, serial: self.serial, info, jps, limit };
        self.waiting = Some(request);
        Some(request)
    }
    pub fn still_wanted(&self, r: Request) -> bool {
        self.waiting.is_some_and(|w| w.serial == r.serial)
            && self.wanted(self.index).is_none_or(|k| k == r.key)
            && self.wanted(r.key.index) == Some(r.key)
    }
    fn keep(&mut self, key: Key, pixels: Picture) {
        if key.layer == Layer::Preview {
            self.cache.retain(|s| s.key.index != key.index || s.key.layer != Layer::Thumbnail)
        }
        self.cache.push(Slot { key, pixels });
        self.dirty |= key.index == self.index
    }
    pub fn accept(&mut self, r: Request, result: Res<Answer>) {
        let Some(req) = self.waiting.filter(|w| w.serial == r.serial) else { return };
        self.waiting = None;
        let key = req.key;
        let current = key.index == self.index;
        // The original header was sound, but its pixels failed. Start again with the page file's geometry.
        if let Ok(Answer::Header(i)) = &result {
            if key.layer == Layer::Preview && matches!(i.kind, Format::Pages) && !key.right {
                self.info[key.index] = None;
                self.cache.retain(|s| s.key.index != key.index);
                self.failed.retain(|(k, _)| k.index != key.index);
                self.know(key.index, *i);
                return;
            }
        }
        let failure = match result {
            Ok(Answer::Header(i)) if key.layer == Layer::Header && i.w != 0 && i.h != 0 => {
                self.know(key.index, i);
                return;
            }
            Ok(Answer::Pixels(p))
                if key.layer != Layer::Header
                    && p.w != 0
                    && p.h != 0
                    && p.rgb.capacity() <= req.limit
                    && p.w as u64 * p.h as u64 * 3 == p.rgb.len() as u64 =>
            {
                self.keep(key, p);
                return;
            }
            Ok(Answer::Tiles(p))
                if key.layer != Layer::Header
                    && p.w != 0
                    && p.h != 0
                    && p.rgb.capacity() <= req.limit
                    && p.w.next_multiple_of(8) as u64 * p.h.next_multiple_of(8) as u64 * 2 == p.rgb.len() as u64 =>
            {
                self.keep(key, p);
                return;
            }
            Err(Error::Stopped) => return,
            Err(e) => e,
            _ => BAD,
        };
        if self.failed.len() == SLOTS {
            self.failed.remove(0);
        }
        self.failed.push((key, failure));
        self.dirty |= current;
    }
}
fn bounds(c: [Point; 4]) -> Rect {
    let [x, y] = c[0];
    let [u, v] = c[2];
    Rect { x: x.min(u), y: y.min(v), w: (u - x).abs(), h: (v - y).abs() }
}
