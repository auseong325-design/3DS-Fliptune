// SPDX-License-Identifier: MIT
//! Visit each painted image in order, including nested forms. The graphics
//! stack is separate for every form. No recursion on the worker stack.
use super::*;
use alloc::sync::Arc;

pub(super) const IMAGE: u32 = PACKED | 0x40000000;
pub(super) struct Draw {
    pub id: usize,
    pub matrix: [f32; 6],
    pub ink: [u8; 3],
    pub clip: [f32; 4],
    pub inline: Option<(Obj, Vec<u8>)>,
}
pub(super) struct Block {
    pub owner: usize,
    pub hidden: bool,
    pub modes: Vec<bool>,
    pub bytes: Vec<u8>,
    pub picture: Option<usize>,
}
pub(super) struct Page {
    pub draws: Vec<Draw>,
    pub size: [u16; 2],
    pub visible: bool,
    pub scan: bool,
    pub blocks: Vec<Block>,
}

const FULL: [f32; 4] = [0., 0., 1., 1.];
fn clipped(m: [f32; 6], [l, b, r, t]: [f32; 4], clip: [f32; 4]) -> [f32; 4] {
    let [a, b1, c, d, x, y] = m;
    let (u, v) = (a * l + c * b + x, b1 * l + d * b + y);
    let (p, q) = (a * r + c * t + x, b1 * r + d * t + y);
    [clip[0].max(u.min(p)), clip[1].max(v.min(q)), clip[2].min(u.max(p)), clip[3].min(v.max(q))]
}
fn empty(c: [f32; 4]) -> bool {
    c[0] >= c[2] || c[1] >= c[3]
}

fn number(s: &[u8]) -> Option<f32> {
    if s.len() > 32 {
        return None;
    }
    core::str::from_utf8(s).ok()?.parse::<f32>().ok().filter(|n| n.abs() <= 1e7)
}

fn bounds(d: &[u8], name: &[u8]) -> Option<[f32; 4]> {
    let mut s = key(d, name)?.strip_prefix(b"[")?;
    let mut b = [0.; 4];
    for v in &mut b {
        *v = number(next(&mut s)?)?;
    }
    (b[2] > b[0] && b[3] > b[1]).then_some(b)
}

fn concat([a, b, c, d, e, f]: [f32; 6], [g, h, i, j, k, l]: [f32; 6]) -> [f32; 6] {
    [a * g + c * h, b * g + d * h, a * i + c * j, b * i + d * j, a * k + c * l + e, b * k + d * l + f]
}
const UNIT: [f32; 6] = [1., 0., 0., 1., 0., 0.];

#[derive(Clone, Copy)]
struct Graphics {
    matrix: [f32; 6],
    hidden: bool,
    ink: [u8; 3],
}
struct Frame {
    id: usize,
    owner: usize,
    objects: Arc<Vec<u8>>,
    clip: [f32; 4],
    data: Vec<u8>,
    pos: usize,
    state: Graphics,
    stack: Vec<Graphics>,
}
impl Frame {
    // Stop at a placement. Leave inline binary and form bodies out of the
    // text parser, which receives just the intervening operators.
    fn content(&mut self, visible: &mut bool, calls: &mut usize) -> Res<(usize, Option<usize>)> {
        let mut s = &self.data[self.pos..];
        let mut args = [0.; 6];
        let mut count = 0;
        let mut name = &[][..];
        let mut string = false;
        loop {
            s = skip(s);
            match s.first() {
                None => {
                    self.pos = self.data.len();
                    return Ok((self.pos, None));
                }
                Some(b'%') => {
                    s = &s[s.iter().position(|b| matches!(b, 10 | 13)).unwrap_or(s.len())..];
                    continue;
                }
                Some(b'(' | b'<') if !s.starts_with(b"<<") => {
                    string |= !text::literal(&mut s)?.is_empty();
                    continue;
                }
                Some(b'<') => {
                    s = &s[2..];
                    continue;
                }
                _ => (),
            }
            let t = next(&mut s).ok_or(BAD)?;
            if let Some(v) = number(t) {
                if count < 6 {
                    args[count] = v;
                }
                count += 1;
                continue;
            }
            if let Some(n) = t.strip_prefix(b"/") {
                name = n;
                continue;
            }
            let colour = |v: f32| (v * 255. + 0.5) as u8;
            match t {
                b"q" => push(&mut self.stack, self.state, 64)?,
                b"Q" => {
                    if let Some(g) = self.stack.pop() {
                        self.state = g;
                    }
                }
                b"cm" if count == 6 => self.state.matrix = concat(self.state.matrix, args),
                b"g" if count == 1 => self.state.ink = [colour(args[0]); 3],
                b"rg" if count == 3 => self.state.ink = [colour(args[0]), colour(args[1]), colour(args[2])],
                b"Tr" if count == 1 => self.state.hidden = args[0] == 3.,
                b"Tj" | b"TJ" | b"'" | b"\"" => {
                    *visible |= string && !self.state.hidden;
                    string = false;
                }
                b"Do" | b"BI" => {
                    *calls += 1;
                    if *calls > 512 {
                        return Err(Error::TooBig);
                    }
                    let id = if t == b"BI" {
                        0
                    } else {
                        if name.is_empty() || name.len() > 128 {
                            return Err(BAD);
                        }
                        let Some(id) = key(&self.objects, name).and_then(|v| refs(v).next()) else {
                            count = 0;
                            continue;
                        };
                        if id == 0 {
                            return Err(BAD);
                        }
                        id
                    };
                    self.pos = self.data.len() - s.len();
                    return Ok((self.pos - t.len(), Some(id)));
                }
                _ => (),
            }
            count = 0;
        }
    }
}

impl Pdf {
    async fn objects(&self, input: &mut Input<'_>, res: &[u8]) -> Res<Arc<Vec<u8>>> {
        let obj;
        let res = if let Some(id) = refs(res).next() {
            obj = self.get(input, id).await?;
            &obj.d[..]
        } else {
            res
        };
        let x = key(res, b"XObject").unwrap_or_default();
        let objects = if let Some(id) = refs(x).next() {
            self.get(input, id).await?.d
        } else {
            let mut buf = Vec::new();
            reserve(&mut buf, x.len())?;
            buf.extend_from_slice(x);
            buf
        };
        if objects.len() > 65536 {
            return Err(Error::TooBig);
        }
        Ok(Arc::new(objects))
    }

    pub(super) async fn plan(&self, input: &mut Input<'_>, page: &Obj, text: bool) -> Res<Page> {
        let (mut media, mut crop, mut rotate, mut objects) = (None, None, None, None);
        let mut d = &page.d;
        let mut parent;
        for _ in 0..24 {
            media = media.or_else(|| bounds(d, b"MediaBox"));
            crop = crop.or_else(|| bounds(d, b"CropBox"));
            rotate = rotate.or_else(|| number(val(d, b"Rotate")));
            if let Some(res) = key(d, b"Resources").filter(|_| objects.is_none()) {
                objects = Some(self.objects(input, res).await?);
            }
            if media.is_some() && crop.is_some() && rotate.is_some() && objects.is_some() {
                break;
            }
            let Some(id) = num(d, b"Parent") else { break };
            parent = self.get(input, id).await?;
            d = &parent.d;
        }
        let objects = objects.unwrap_or_default();
        let mut visible = false;
        let mut blocks = Vec::new();
        let mut draws = Vec::new();
        let mut dims = [0, 0];
        let mut state = Graphics { matrix: UNIT, hidden: false, ink: [0; 3] };
        let mut stack = Vec::new();
        let mut frames = Vec::new();
        let mut work = MAX;
        let mut bytes = 1usize << 20;
        let mut calls = 0usize;
        for id in refs(key(&page.d, b"Contents").unwrap_or_default()) {
            calls += 1;
            if calls > 512 {
                return Err(Error::TooBig);
            }
            let o = self.get(input, id).await?;
            let data = stream(input, &o).await?;
            bytes = bytes.checked_sub(data.len()).ok_or(Error::TooBig)?;
            let mut f = Frame {
                id,
                owner: 0,
                objects: objects.clone(),
                clip: [-1e20, -1e20, 1e20, 1e20],
                data,
                pos: 0,
                state,
                stack,
            };
            loop {
                let start = f.pos;
                let hidden = f.state.hidden;
                let mut modes = Vec::new();
                if text {
                    for g in &f.stack {
                        push(&mut modes, g.hidden, 64)?;
                    }
                }
                let (end, id) = f.content(&mut visible, &mut calls)?;
                if text {
                    let mut part = Vec::new();
                    reserve(&mut part, end - start)?;
                    part.extend_from_slice(&f.data[start..end]);
                    push(&mut blocks, Block { owner: f.owner, hidden, modes, bytes: part, picture: None }, 1024)?;
                }
                let Some(id) = id else {
                    if let Some(parent) = frames.pop() {
                        f = parent;
                        continue;
                    }
                    break;
                };
                pause().await;
                let (obj, inline) = if id == 0 {
                    let mut rest = &f.data[f.pos..];
                    let (o, b) = inline::read(&mut rest, &mut work)?;
                    f.pos = f.data.len() - rest.len();
                    (o, Some(b))
                } else {
                    match self.get(input, id).await {
                        Ok(obj) => (obj, None),
                        Err(Error::Missing) => continue,
                        Err(e) => return Err(e),
                    }
                };
                if id != 0 {
                    match entry(&obj.d, b"/Subtype") {
                        b"/Form" => {
                            if frames.len() >= 6 || f.id == id || frames.iter().any(|p: &Frame| p.id == id) {
                                return Err(BAD);
                            }
                            let mut g = f.state;
                            if let Some(mut s) = key(&obj.d, b"Matrix").and_then(|v| v.strip_prefix(b"[")) {
                                let mut m = UNIT;
                                for v in &mut m {
                                    *v = number(next(&mut s).ok_or(BAD)?).ok_or(BAD)?;
                                }
                                g.matrix = concat(g.matrix, m);
                            }
                            let clip = clipped(g.matrix, bounds(&obj.d, b"BBox").ok_or(BAD)?, f.clip);
                            if empty(clip) {
                                continue;
                            }
                            let (owner, objects) = if let Some(res) = key(&obj.d, b"Resources") {
                                (id, self.objects(input, res).await?)
                            } else {
                                (f.owner, f.objects.clone())
                            };
                            let data = stream(input, &obj).await?;
                            bytes = bytes.checked_sub(data.len()).ok_or(Error::TooBig)?;
                            push(&mut frames, f, 6)?;
                            f = Frame { id, owner, objects, clip, data, pos: 0, state: g, stack: Vec::new() };
                            continue;
                        }
                        b"/Image" => (),
                        _ => continue,
                    }
                }
                if let Ok(size) = dimensions(&obj.d) {
                    if draws.is_empty() {
                        dims = size;
                    }

                    if let Some(block) = blocks.last_mut() {
                        block.picture = Some(draws.len());
                    }
                    push(
                        &mut draws,
                        Draw {
                            id,
                            matrix: f.state.matrix,
                            ink: f.state.ink,
                            clip: f.clip,
                            inline: inline.map(|b| (obj, b)),
                        },
                        256,
                    )?;
                }
            }
            state = f.state;
            stack = f.stack;
            pause().await;
        }
        let mut covered = [0u16; 16];
        let mut size = [dims[0] as u16, dims[1] as u16];
        if let Some([x, y, r, t]) = crop.or(media) {
            let (w, h) = (r - x, t - y);
            let turn = (rotate.unwrap_or_default() as i32).rem_euclid(360);
            let mut view = [1. / w, 0., 0., -1. / h, -x / w, t / h];
            let unit = number(val(&page.d, b"UserUnit")).unwrap_or(1.).clamp(1., 75000.);
            let scale = unit.min(32767. / w.max(h));
            size = [w, h].map(|v| ((v * scale + 0.5) as u16).max(1));
            for _ in 0..turn / 90 {
                view = concat([0., 1., -1., 0., 1., 0.], view);
                size.swap(0, 1);
            }
            for d in &mut draws {
                // Flip the image's top-down raster into PDF coordinates.
                d.matrix = concat(view, concat(d.matrix, [1., 0., 0., -1., 0., 1.]));
                d.clip = clipped(view, d.clip, FULL);
                let area = clipped(d.matrix, FULL, d.clip);
                if empty(area) {
                    continue;
                }
                let [u, p, v, q] = area.map(|v| ((v * 16. + 0.5) as usize).min(16));
                for line in &mut covered[p.min(q)..p.max(q)] {
                    *line |= ((1u32 << u.max(v)) - (1u32 << u.min(v))) as u16;
                }
            }
        } else if draws.len() == 1 {
            draws[0].matrix = UNIT;
            draws[0].clip = FULL;
            covered.fill(u16::MAX);
        }
        let scan = !visible && covered.iter().map(|n| n.count_ones()).sum::<u32>() >= 128;
        Ok(Page { draws, size, visible, scan, blocks })
    }

    pub(crate) async fn comic(&self, input: &mut Input<'_>) -> Res<bool> {
        let mut count = 0;
        for &id in self.pages.iter().take(3) {
            let o = self.get(input, id).await?;
            match self.plan(input, &o, false).await {
                Ok(plan) => count += usize::from(plan.scan),
                Err(e @ (Error::Io(_) | Error::NoMemory)) => return Err(e),
                Err(_) => (),
            }
        }
        Ok(count * 2 > self.pages.len().min(3))
    }

    pub(super) async fn layout(&self, input: &mut Input<'_>, id: u32) -> Res<Page> {
        let page = self.get(input, *self.pages.get((id & 0xffff) as usize).ok_or(BAD)?).await?;
        let mut plan = self.plan(input, &page, false).await?;
        if id & IMAGE == IMAGE {
            let i = ((id >> 16) & 255) as usize;
            if i >= plan.draws.len() {
                return Err(BAD);
            }
            let mut draw = plan.draws.swap_remove(i);
            plan.size = if let Some((ref obj, _)) = draw.inline {
                dimensions(&obj.d)?
            } else {
                dimensions(&self.get(input, draw.id).await?.d)?
            }
            .map(|v| v as u16);
            draw.matrix = UNIT;
            draw.clip = FULL;
            plan.draws.clear();
            plan.draws.push(draw);
        }
        Ok(plan)
    }
}

pub(super) fn dimensions(d: &[u8]) -> Res<[usize; 2]> {
    let (w, h) = (num(d, b"Width").ok_or(BAD)?, num(d, b"Height").ok_or(BAD)?);
    if w == 0 || h == 0 || w.max(h) > 16384 || w * h > 48_000_000 {
        return Err(Error::TooBig);
    }
    Ok([w, h])
}
