// SPDX-License-Identifier: GPL-3.0-only
//! A DSi diary is a pair of screens in each plane, with the writing beside the PNG.
use super::*;
use ft_base::{room, Files, Source};
use ft_drawer::page::{self, Page};
use paint::canvas::{rgb, PAINT};

const HALF: usize = 256 * 192;
const FULL: usize = 2 * HALF;
const OFFSET: usize = 41 * 256 + 12;

pub(super) struct Leaf {
    pub picture: Easel,
    pub ink: Easel,
}
impl Leaf {
    fn new(p: Option<Page>) -> Res<Leaf> {
        let (mut a, mut b) = (room::zeros(2 * W * H)?, room::zeros(FULL)?);
        let mut paper = 0;
        if let Some(p) = p {
            if (p.w, p.h, p.layers.len()) != (256, 384, 2 * FULL) {
                return Err(Error::Bad("diary"));
            }
            paper = p.paper % 7;
            for l in 0..2 {
                for y in 0..H {
                    let i = l * FULL + OFFSET + y * 256;
                    let j = (l * H + y) * W;
                    a[j..j + W].copy_from_slice(&p.layers[i..i + W]);
                }
                b[l * HALF..][..HALF].copy_from_slice(&p.layers[l * FULL + HALF..][..HALF]);
            }
        }
        // both are seen smaller on the upper screen
        let soft = |mut e: Easel| {
            e.smooth = true;
            e
        };
        Ok(Leaf {
            picture: soft(Easel::new(Canvas::of(W, H, &a, paper, 0, Vec::new())?, 0)),
            ink: soft(Easel::new(Canvas::of(256, 192, &b, 7, 1, Vec::new())?, 3)),
        })
    }
    pub fn snapshot(&self, print: &Print) -> Res<Copy> {
        let both = |c: &Canvas| Ok([room::copy(c.layer(0))?, room::copy(c.layer(1))?]);
        Ok(Copy {
            picture: both(&self.picture.canvas)?,
            ink: both(&self.ink.canvas)?,
            paper: self.picture.canvas.paper(),
            letters: print.letters.clone(),
            squares: print.squares,
        })
    }
}
/// The writing for the flat picture. It is set a row at a time, one for each picture of the screen, beside the last whole one.
#[derive(Default)]
pub(super) struct Print {
    pub squares: bool,
    pub version: Option<(u32, u8)>,
    pub letters: Vec<u8>,
    pub next: Vec<u8>,
    /// Parts that are set: the head and six rows
    pub set: u8,
    /// Pictures of the screen for which it has waited for letters from the card
    pub late: u8,
}
/// The layers of both halves as they are. The worker puts them into one picture.
pub(super) struct Copy {
    picture: [Vec<u16>; 2],
    ink: [Vec<u16>; 2],
    paper: u8,
    letters: Vec<u8>,
    squares: bool,
}
impl work::Body for Copy {
    fn write(&self, put: &mut dyn FnMut(&[u8]) -> Res<()>) -> Res<()> {
        let mut flat = room::zeros(FULL)?;
        flat.fill(rgb(255, 251, 236));
        let rule = rgb(137, 183, 164);
        for y in 0..H + 2 {
            let i = OFFSET - 257 + y * 256;
            if y == 0 || y == H + 1 {
                flat[i..i + W + 2].fill(rule)
            } else {
                flat[i] = rule;
                flat[i + W + 1] = rule;
                for x in 0..W {
                    flat[i + 1 + x] = paint::canvas::paper_at(self.paper, x, y - 1) | PAINT;
                }
            }
        }
        for row in 0..6 {
            let i = HALF + (25 + row * 24) * 256 + 8;
            flat[i + 20 * 256..][..241].fill(rule);
            if self.squares {
                flat[i..][..241].fill(rule);
                for x in (0..=240).step_by(20) {
                    for y in 1..20 {
                        flat[i + y * 256 + x] = rule;
                    }
                }
            }
        }
        let inks = [0, rgb(54, 48, 50), rgb(48, 118, 148), rgb(211, 51, 55)];
        for (b, row) in self.letters.iter().zip(flat.as_chunks_mut::<4>().0) {
            if *b != 0 {
                for (j, point) in row.iter_mut().enumerate() {
                    let c = inks[((b >> (j * 2)) & 3) as usize];
                    if c != 0 {
                        *point = c
                    }
                }
            }
        }
        let mut layers = room::zeros(2 * FULL)?;
        for (l, (picture, ink)) in self.picture.iter().zip(&self.ink).enumerate() {
            let layer = &mut layers[l * FULL..][..FULL];
            for (y, row) in picture.as_chunks::<W>().0.iter().enumerate() {
                layer[OFFSET + y * 256..][..W].copy_from_slice(row);
            }
            layer[HALF..].copy_from_slice(ink);
        }
        for layer in layers.as_chunks::<FULL>().0 {
            for (p, &v) in flat.iter_mut().zip(layer) {
                if v & PAINT != 0 {
                    *p = v
                }
            }
        }
        Page { w: 256, h: 384, flat, layers, paper: self.paper, ..Page::default() }.write(put)
    }
}
pub(super) struct Opened {
    pub leaf: Leaf,
    pub note: Option<Note>,
    pub text: String,
    pub date: Date,
}
fn text(card: &dyn Files, n: &Note) -> Res<String> {
    let path = format!("{}/{}", n.place.root(), n.second().ok_or(Error::Bad("diary"))?);
    for suffix in ["", ".dsnew", ".dsold"] {
        match card.read(&format!("{path}{suffix}"), LIMIT) {
            Ok(data) => return String::from_utf8(data).map_err(|_| Error::Bad("diary text")),
            Err(Error::Missing) => {}
            Err(e) => return Err(e),
        }
        if n.place == Place::Ctr {
            break;
        }
    }
    Ok(String::new())
}
pub(super) fn same_day(a: &Date, b: &Date) -> bool {
    (a.year, a.month, a.day) == (b.year, b.month, b.day)
}
/// `here`: the file of the page that is open, if it has one, and its day
pub(super) fn open(
    out: &mut Vec<Intent>,
    turn: Turn,
    (current, here): (Option<String>, Date),
    today: Date,
) -> Asked<Res<Opened>> {
    let mut names = None;
    let mut newer = None;
    let mut found = false;
    let mut src: Option<Box<dyn Source>> = None;
    let mut data = Vec::new();
    let mut at = 0;
    let mut note = None;
    let mut words = String::new();
    work::steps(out, move |card| {
        if let Some(f) = src.as_mut() {
            let end = data.len().min(at + 32768);
            f.read_full(at as u64, &mut data[at..end])?;
            at = end;
            if at < data.len() {
                return Ok(None);
            }
            let p = page::read(&data)?;
            drop(core::mem::take(&mut data));
            let leaf = Leaf::new(Some(p))?;
            return Ok(Some(Opened { leaf, note: note.take(), text: core::mem::take(&mut words), date: today }));
        }
        let blank = |date| Ok(Some(Opened { leaf: Leaf::new(None)?, note: None, text: String::new(), date }));
        let diary = |n: &Note| n.kind == Kind::Diary;
        let selected = match &turn {
            Turn::New(d) => {
                // a day has one page: what was written on it goes on
                let month = format!("{:04}-{:02}", d.year, d.month);
                let mut all = ft_drawer::store::list(card, &month)?.into_iter();
                match all.find(|n| diary(n) && same_day(&n.date, d)) {
                    Some(n) => n,
                    None => return blank(*d),
                }
            }
            Turn::File(path) => made::note_at(card, path)?.ok_or(Error::Missing)?,
            Turn::Older | Turn::Newer => {
                let ahead = matches!(turn, Turn::Newer);
                // behind the last page is the one of today, but not behind a day that is still to come
                let ends = here.seconds() / 86400 >= today.seconds() / 86400;
                if names.is_none() {
                    names = Some(made::months(card)?.into_iter());
                    return Ok(None);
                }
                let Some(month) = names.as_mut().and_then(Iterator::next) else {
                    return match newer.take() {
                        Some(n) if ahead && current.is_none() => {
                            note = Some(n);
                            begin(card, &mut note, &mut src, &mut data, &mut words)
                        }
                        _ if ahead && current.is_none() && !ends => blank(today),
                        _ => Err(Error::Missing),
                    };
                };
                let mut pick = None;
                // a page without a file may just get one: it is not its own neighbour
                let own = |n: &Note| current.is_none() && same_day(&n.date, &here);
                for n in ft_drawer::store::list(card, &month)?.into_iter().filter(|n| diary(n) && !own(n)) {
                    if found {
                        pick = Some(n);
                        break;
                    }
                    let is_here = match &current {
                        Some(s) => n.is_at(s),
                        None => n.date.seconds() < here.seconds(),
                    };
                    if is_here && ahead {
                        match newer.take() {
                            None if ends => return Err(Error::Missing),
                            None => return blank(today),
                            n => pick = n,
                        }
                        break;
                    }
                    if is_here && current.is_none() {
                        pick = Some(n);
                        break;
                    }
                    found = is_here;
                    newer = Some(n);
                }
                let Some(n) = pick else { return Ok(None) };
                n
            }
            Turn::Trash => return Err(Error::Bad("diary")),
        };
        if selected.kind != Kind::Diary || selected.trash() {
            return Err(Error::Bad("diary"));
        }
        note = Some(selected);
        begin(card, &mut note, &mut src, &mut data, &mut words)
    })
}
/// The writing at once, and the picture in the next steps
fn begin(
    card: &dyn Files,
    note: &mut Option<Note>,
    src: &mut Option<Box<dyn Source>>,
    data: &mut Vec<u8>,
    words: &mut String,
) -> Res<Option<Opened>> {
    let n = note.as_ref().ok_or(Error::Missing)?;
    let f = card.open(&n.path())?;
    if f.len() > 1536 << 10 {
        return Err(Error::TooBig);
    }
    *data = room::zeros(f.len() as usize)?;
    *words = text(card, n)?;
    *src = Some(f);
    Ok(None)
}
