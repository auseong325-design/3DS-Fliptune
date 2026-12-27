// SPDX-License-Identifier: GPL-3.0-only
//! One sticky note: the pen on its front layer, a photograph behind it, typed words between them. The file is the one of the DSi
//! edition: 192 x 144 points with two layers in a PNG, or a short text when nothing was drawn.
use crate::{
    kit::Editor,
    made,
    paint::{
        canvas::{self, paper, rgb, Canvas, PAINT},
        easel::Easel,
    },
    work::{self, Asked, Body, Keeper},
};
use alloc::{boxed::Box, string::String, vec::Vec};
use ft_base::{room, sync::Try, Error, Res};
use ft_draw::{Font, Rect, Type};
use ft_drawer::{
    page::{self, Page},
    sticky,
    store::{same, Kind, Note, Pin, Song},
};
use ft_image::{Fit, Loader};
use ft_view::Intent;

pub const W: usize = sticky::SIZE.0;
pub const H: usize = sticky::SIZE.1;
/// Where typed words stand on it: under the strip with the glue
pub const TEXT: Rect = Rect::new(11.0, 18.0, 172.0, 116.0);
/// So the words of a drawn note are kept beside their picture (`from` in `month.ini`), and can be changed again.
const WORDS: &str = "words:";

/// What a note sticks to
#[derive(Clone, Debug, PartialEq)]
pub struct Goal {
    pub pin: Pin,
    /// A moment of the song in milliseconds, or a place in the book
    pub at: Option<u32>,
    /// The end of the page that lies open; it may have been broken otherwise when the others were written.
    pub till: u32,
    pub song: Song,
}
impl Goal {
    pub fn lid() -> Goal {
        Goal { pin: Pin::Home, at: None, till: 0, song: Song::default() }
    }
    pub fn of(n: &Note) -> Goal {
        Goal { pin: n.pin, at: n.at, till: n.at.unwrap_or(0), song: n.song.clone() }
    }
    pub fn is_album(&self) -> bool {
        self.pin == Pin::Song && self.song.path.ends_with('/')
    }
    /// Whether a note is there, too. Moments of a song are all in one place.
    pub fn has(&self, n: &Note) -> bool {
        n.kind == Kind::Sticky
            && match self.pin {
                Pin::Home => n.pin == Pin::Home,
                Pin::Song => n.is_stuck_on(&self.song),
                Pin::Page => {
                    n.pin == Pin::Page
                        && n.at.zip(self.at).is_none_or(|(n, at)| (at..=self.till.max(at)).contains(&n))
                        && same(&n.song.path, &self.song.path)
                }
                pin => n.pin == pin && same(&n.song.path, &self.song.path),
            }
    }
}

/// Typed words as covered points, 0 to 255 for each point of the note
#[derive(Default)]
struct Soft {
    dots: Vec<u8>,
    of: Option<u32>,
}
pub struct Leaf {
    pub easel: Easel,
    /// The first of the two pictures of the page that the easel uses
    pub tex: u16,
    pub words: Editor,
    soft: Soft,
    /// The letters are small ones, and how far one line is from the next
    pub small: bool,
    pub step: f32,
    pub color: u8,
    pub goal: Goal,
    pub keep: Option<Keeper>,
    /// The text that became a picture. It goes into the tin when the picture is on the card.
    pub old: Option<Keeper>,
    /// It was read from the card, and nobody has changed it.
    pub read: bool,
}
impl Leaf {
    pub fn new(canvas: Canvas, tex: u16, color: u8, goal: Goal) -> Leaf {
        Leaf {
            easel: Easel::new(canvas, tex),
            tex,
            words: Editor::new(sticky::LETTERS),
            soft: Soft::default(),
            small: false,
            step: 16.0,
            color,
            goal,
            keep: None,
            old: None,
            read: false,
        }
    }
    /// One that lies in the drawer
    pub fn of(tex: u16, (n, text, canvas): Found) -> Leaf {
        let mut l = Leaf::new(canvas, tex, n.color, Goal::of(&n));
        l.words.set(&text);
        // a picture that is no note of ours stays as it is: what is drawn on it becomes a new one
        l.keep = (!n.file.is_empty()).then(|| Keeper::of(n));
        l.read = true;
        l
    }
    pub fn is_empty(&self) -> bool {
        self.words.text().trim().is_empty() && self.is_blank()
    }
    /// Neither pen nor photograph
    pub fn is_blank(&self) -> bool {
        self.easel.canvas.is_empty()
    }
    pub fn font(&self) -> Font {
        if self.small {
            Font::Small
        } else {
            Font::Pen
        }
    }
    /// The letters that it can have: written by hand, or small ones when there are more than that
    fn fitting(&mut self, t: &Type) -> Font {
        for f in [Font::Pen, Font::Small] {
            self.words.fit(t, crate::kit::Layout::Lines(f, TEXT.w as i32));
            if f == Font::Small || self.words.rows() <= rows(t, f) {
                return f;
            }
        }
        Font::Small
    }
    /// The words as points, for the file. Only while drawing is it known how letters look.
    pub fn set_words(&mut self, t: &Type) {
        if self.soft.of == Some(self.words.changes()) {
            return;
        }
        let f = self.fitting(t);
        (self.small, self.step) = (f == Font::Small, step(t, f) as f32);
        self.soft.dots.clear();
        if !self.words.text().trim().is_empty() {
            let Ok(dots) = room::zeros(W * H) else { return };
            self.soft.dots = dots;
        }
        let step = step(t, f);
        for row in 0..self.words.rows().min(rows(t, f)) {
            let (r, y) = (self.words.row(row), TEXT.y as i32 + row as i32 * step);
            let line = self.words.printed(&r);
            let mut x = TEXT.x as i32 + if self.words.from_right(row) { self.words.indent(t, row) as i32 } else { 0 };
            for c in ft_text::turn::seen(line.trim_end()).chars() {
                x += t.soft(f, c, |i, j, v| {
                    let (i, j) = (x + i, y + j);
                    if (0..W as i32).contains(&i) && (0..H as i32).contains(&j) {
                        if let Some(p) = self.soft.dots.get_mut(j as usize * W + i as usize) {
                            *p = v.max(*p);
                        }
                    }
                });
            }
        }
        if !t.waits() {
            self.soft.of = Some(self.words.changes());
        }
    }
    /// Something was changed: from now on it is kept. A text on which somebody draws becomes a picture (`old`).
    pub fn touched(&mut self) {
        self.read = false;
        let ext = if self.is_blank() { "txt" } else { "png" };
        let was = self.keep.take();
        let fits = was.as_ref().is_some_and(|k| ext == "txt" || ft_base::files::ext(&k.note.file) == "png");
        let mut keep = match was {
            Some(k) if fits => k,
            Some(mut k) => {
                let mut new = Keeper::new(Kind::Sticky, ext);
                new.note.date = k.note.date;
                // one that never was on the card is not missed
                k.blank();
                self.old = Some(k).filter(|k| !k.is_new() || k.unsaved());
                new
            }
            None => Keeper::new(Kind::Sticky, ext),
        };
        self.mark(&mut keep.note);
        keep.touched();
        self.keep = Some(keep);
    }
    fn mark(&self, n: &mut Note) {
        (n.kind, n.color) = (Kind::Sticky, self.color);
        (n.pin, n.at, n.song) = (self.goal.pin, self.goal.at, self.goal.song.clone());
        // under a photograph they cannot be told from it any more
        let alone = !self.easel.canvas.has_paint(0);
        let words = self.words.text().trim_end();
        let keeps = alone && !words.is_empty() && ft_base::files::ext(&n.file) == "png";
        n.from = if keeps { alloc::format!("{WORDS}{}", words.replace('\n', "\u{2028}")) } else { String::new() };
    }
    /// Every frame. True when something that is shown has changed (it could not be saved, or can be again).
    pub fn save(&mut self, ms: u32, out: &mut Vec<Intent>) -> bool {
        let Some(mut keep) = self.keep.take() else { return false };
        if keep.is_due(ms) {
            self.mark(&mut keep.note);
        }
        let typed = ft_base::files::ext(&keep.note.file) != "png";
        let shows = keep.step(ms, out, || (self.contents(typed), None));
        self.keep = Some(keep);
        shows
    }
    fn contents(&self, typed: bool) -> Box<dyn Body> {
        if typed {
            return Box::new(Vec::from(self.words.text().trim_end()));
        }
        let c = &self.easel.canvas;
        let mut layers = Vec::new();
        let mut soft = Vec::new();
        // without memory for a copy nothing is written, and that is what the note then says
        let room = layers.try_reserve_exact(2 * W * H).and(soft.try_reserve_exact(self.soft.dots.len()));
        if room.is_ok() {
            layers.extend_from_slice(c.layer(0));
            layers.extend_from_slice(c.layer(1));
            soft.extend_from_slice(&self.soft.dots);
        }
        let page = Page { w: W, h: H, layers, active: 1, paper: paper::CLEAR, mark: self.color, ..Page::default() };
        Box::new(Drawn { page: Try::new(page), soft })
    }
}
/// The rows that a note has room for, and from one to the next
fn rows(t: &Type, f: Font) -> usize {
    (TEXT.h as i32 / step(t, f)).max(1) as usize
}
pub fn step(t: &Type, f: Font) -> i32 {
    t.line(f).0.max(8)
}
fn point(c: u32) -> u16 {
    rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
/// A note on its way to the card. How it looks with its paper and its words is worked out by the worker.
struct Drawn {
    page: Try<Page>,
    soft: Vec<u8>,
}
impl Body for Drawn {
    fn write(&self, put: &mut dyn FnMut(&[u8]) -> Res<()>) -> Res<()> {
        // nobody else has it: the page has given it away
        let mut p = self.page.get().ok_or(Error::Missing)?;
        let p = &mut *p;
        if p.layers.len() != 2 * W * H {
            return Err(Error::NoMemory);
        }
        if p.flat.is_empty() {
            let ground = point(made::PAPERS[p.mark as usize % 8]);
            let (below, above) = p.layers.split_at_mut(W * H);
            for (v, &a) in below.iter_mut().zip(&self.soft).filter(|(_, a)| **a > 0) {
                *v = canvas::mix(if *v & PAINT != 0 { *v } else { ground }, INK, a as u32 * 32 / 255) | PAINT;
            }
            let mut flat = room::copy(above)?;
            for (v, b) in flat.iter_mut().zip(below).filter(|(v, _)| **v & PAINT == 0) {
                *v = if *b & PAINT != 0 { *b } else { ground };
            }
            p.flat = flat;
        }
        p.write(put)
    }
}
/// The ink of the DSi edition
pub const INK: u16 = rgb(48, 38, 34);

/// A note, its words, and what is drawn on it
pub type Found = (Note, String, Canvas);
pub enum Opened {
    Leaf(Box<Found>),
    /// A picture on which a note is to be stuck
    Other(String),
}
/// Reads what the page was opened with: one of its own notes, or something else on the card.
pub fn open(out: &mut Vec<Intent>, path: String) -> Asked<Res<Opened>> {
    let mut loader: Option<(Loader, Note)> = None;
    work::steps(out, move |card| {
        if let Some((l, _)) = &mut loader {
            // a few rows of a picture that is no note of ours
            for _ in 0..8 {
                if l.step()? {
                    let Some((l, mut n)) = loader.take() else { return Err(Error::Missing) };
                    let turn = l.turn();
                    let p = l.take()?.turned(turn)?;
                    n.file.clear();
                    return Ok(Some(Opened::Leaf(Box::new((n, String::new(), pasted(p.w as usize, &p.rgb)?)))));
                }
            }
            return Ok(None);
        }
        let Some(n) = made::note_at(card, &path)?.filter(|n| n.kind == Kind::Sticky) else {
            return Ok(Some(Opened::Other(path.clone())));
        };
        if ft_base::files::ext(&n.file) != "png" {
            let text = work::beginning(&mut *card.open(&path)?, sticky::LETTERS)?;
            return Ok(Some(Opened::Leaf(Box::new((n, text, Canvas::new(W, H, paper::CLEAR)?)))));
        }
        if let Ok(p) = page::read(&card.read(&path, sticky::FILE)?) {
            if (p.w, p.h) == (W, H) && p.layers.len() == 2 * W * H {
                let mut layers = p.layers;
                let words = n.from.strip_prefix(WORDS).map(|w| w.replace('\u{2028}', "\n"));
                if words.is_some() {
                    // they are written anew
                    layers[..W * H].fill(0);
                }
                let c = Canvas::of(W, H, &layers, paper::CLEAR, 1, Vec::new())?;
                return Ok(Some(Opened::Leaf(Box::new((n, words.unwrap_or_default(), c)))));
            }
        }
        let fit = Fit { w: W as u16, h: H as u16, fill: true };
        loader = Some((Loader::open(card.open(&path)?, fit, 2 << 20)?, n));
        Ok(None)
    })
}
fn pasted(w: usize, rgb8: &[u8]) -> Res<Canvas> {
    let mut px = room::zeros::<u16>(rgb8.len() / 3)?;
    px.iter_mut().zip(rgb8.as_chunks::<3>().0).for_each(|(v, c)| *v = rgb(c[0], c[1], c[2]));
    let mut c = Canvas::new(W, H, paper::CLEAR)?;
    c.active = 0;
    c.paste(&px, w, (W as i32 - w as i32) / 2, 0, 1);
    c.active = 1;
    Ok(c)
}
/// The same for the screen
pub fn ink() -> ft_draw::Rgba {
    ft_draw::Rgba::hex(0x302622)
}
