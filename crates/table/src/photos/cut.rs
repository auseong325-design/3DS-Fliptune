// SPDX-License-Identifier: GPL-3.0-only
//! Cutting a sticker out of a picture: the pen goes round something on the print below, the worker cuts it out with a white rim,
//! and it lies on its sheet above. Put in, it is a stamp of the drawer; the picture stays as it is. A card that does not take it
//! gets it again and again, also when the page is left meanwhile.
use super::look::{fit, fit_size, Four, Look};
use crate::{
    kit::{self, Did, Hand, Keys, Noise, Pen, Press, Sound},
    work::{self, Asked},
};
use alloc::{boxed::Box, string::String, vec::Vec};
use ft_base::{Error, Res};
use ft_draw::{Blend, Fill, Rect, Rgba, Sprite, Tex, Upload};
use ft_drawer::{page::Page, stamps};
use ft_image::{Fit, Picture};
use ft_photo::{is_line, Info, Sticker};
use ft_view::{input::Phase, scene::Moment, Input, Intent};

const TEX: Tex = Tex::page(15);
/// The side of its texture
const HELD: u16 = 128;
const ROOM: Rect = Rect::new(18.0, 9.0, 284.0, 150.0);
const AGAIN: Rect = Rect::new(90.0, 170.0, 64.0, kit::HIGH);
const PUT: Rect = Rect::new(166.0, 170.0, 64.0, kit::HIGH);
/// Memory for decoding the picture once more, as large as a sticker needs it
const MEMORY: usize = 1400 << 10;
/// Points of a line round something
const POINTS: usize = 500;

#[derive(Clone, Copy, PartialEq)]
enum Button {
    Again,
    Put,
}
pub struct Cut {
    path: String,
    asked: Option<Asked<Res<Picture>>>,
    /// Seconds until the card is asked for the picture again
    rest: f32,
    picture: Option<Box<Picture>>,
    line: Vec<(f32, f32)>,
    /// The pen has come round.
    closed: bool,
    /// This line still has to be cut along: the picture may not be here yet, or lie with the worker for the line before it.
    due: bool,
    work: Option<Asked<Res<Done>>>,
    page: Option<Page>,
    /// The same with more points, for the sheet, until it lies in a texture
    held: Option<Page>,
    size: (u16, u16),
    made: bool,
    /// How far it has come up onto its sheet, and how far away again
    up: f32,
    off: f32,
    pub saving: Option<Asked<Res<String>>>,
    saved: bool,
    failed: Option<Error>,
    press: Press<Button>,
}
/// The picture comes back from the worker with what was cut out of it, as a stamp and as it is held in the hand.
type Done = (Box<Picture>, Res<(Page, Page)>);
impl Cut {
    pub fn new(path: &str, out: &mut Vec<Intent>) -> Cut {
        Cut {
            path: path.into(),
            asked: Some(Cut::ask(path, out)),
            rest: 0.0,
            picture: None,
            line: Vec::new(),
            closed: false,
            due: false,
            work: None,
            page: None,
            held: None,
            size: (0, 0),
            made: false,
            up: 0.0,
            off: 0.0,
            saving: None,
            saved: false,
            failed: None,
            press: Press::default(),
        }
    }
    fn ask(path: &str, out: &mut Vec<Intent>) -> Asked<Res<Picture>> {
        let (path, mut job) = (String::from(path), None);
        work::steps(out, move |card| {
            let Some((_, _, j)) = &mut job else {
                let fit = Fit { w: 480, h: 320, fill: false };
                job = Some(super::small_file(card, &path, false, fit, MEMORY)?);
                return Ok(None);
            };
            if !super::some_steps(j)? {
                return Ok(None);
            }
            let Some((info, _, j)) = job.take() else { return Ok(None) };
            match j.finish()? {
                ft_photo::Answer::Pixels(p) => p.turned(info.orientation).map(Some),
                _ => Err(Error::Short),
            }
        })
    }
    /// A sticker lies there that nobody has put in.
    pub fn lies(&self) -> bool {
        self.page.is_some() && self.saving.is_none() && !self.saved
    }
    /// `at`: where the print lies below. Something moves; it is finished.
    pub fn step(
        &mut self,
        m: &Moment,
        i: &Input,
        hand: &Hand,
        at: Option<Rect>,
        noise: &mut Noise,
        out: &mut Vec<Intent>,
    ) -> (bool, bool) {
        let mut draw = self.answers();
        // the console was closed meanwhile: what was asked is not coming any more
        for lost in [self.asked.as_ref().is_some_and(|a| a.is_over()), self.work.as_ref().is_some_and(|a| a.is_over())]
        {
            if lost && !self.answers() {
                (self.asked, self.work, self.rest) = (None, None, 0.1);
                self.due = self.closed;
            }
        }
        if self.rest > 0.0 {
            self.rest -= m.dt;
            if self.rest <= 0.0 {
                self.asked = Some(Cut::ask(&self.path, out));
            }
        }
        let f = hand.finger;
        // while the card does not take it, one may cut another one, or press again and not wait for the next try
        let free = self.saving.is_none() || self.failed.is_some();
        let ready = self.page.is_some() && !self.saved && free;
        let hit = |(x, y): (f32, f32)| {
            let at = [(Button::Again, AGAIN), (Button::Put, PUT)].into_iter().find(|b| b.1.has(x, y));
            at.filter(|_| ready).map(|b| b.0)
        };
        let did = self.press.step(&f, hit);
        draw |= did != Did::Nothing;
        draw |= self.press.moves(m.dt);
        if let Did::Down(_) = did {
            noise.make(m, i, out, Sound::Rubber);
        }
        if did == Did::Tap(Button::Again) || ready && hand.keys.down.has(Keys::X) {
            self.begin();
            draw = true;
        }
        if did == Did::Tap(Button::Put) || ready && hand.keys.down.has(Keys::A) {
            if let Some(page) = self.page.as_ref().map(copy) {
                // it stays on the sheet until the card has it
                self.stop();
                self.saving = Some(work::insist(out, move |card| stamps::save(card, None, &page)));
            }
        }
        if let Some(r) = at.filter(|_| self.press.held().is_none() && !self.saved && free) {
            let inside = |(x, y): (f32, f32)| (x.clamp(r.x, r.x + r.w), y.clamp(r.y, r.y + r.h));
            match f.phase {
                Phase::Held if f.far > 4.0 && r.inset(-8.0).has(f.from.0, f.from.1) => {
                    if self.closed {
                        self.begin();
                    }
                    if self.line.is_empty() {
                        self.line.push(inside(f.from));
                        noise.make(m, i, out, Sound::Pencil);
                    }
                    let (to, last) = (inside(f.at), self.line[self.line.len() - 1]);
                    let far = (to.0 - last.0).abs().max((to.1 - last.1).abs());
                    if far >= 2.0 && self.line.len() < POINTS && !self.closed {
                        self.line.push(to);
                        draw = true;
                    }
                }
                Phase::Up | Phase::None if !self.line.is_empty() && !self.closed => {
                    (self.closed, self.due, draw) = (true, true, true);
                }
                _ => {}
            }
            if self.due {
                self.cut(r, out);
            }
        }
        if self.page.is_some() {
            draw |= kit::toward(&mut self.up, 1.0, m.dt, 0.26);
        }
        if self.saved {
            draw |= kit::toward(&mut self.off, 1.0, m.dt, 0.3);
        }
        (draw, self.off >= 1.0)
    }
    /// The sticker is taken off the sheet, and the picture lies there as before.
    pub fn begin(&mut self) {
        self.stop();
        self.line.clear();
        (self.closed, self.due, self.page, self.up) = (false, false, None, 0.0);
    }
    fn stop(&mut self) {
        if let Some(a) = self.saving.take() {
            a.stop();
        }
        self.failed = None;
    }
    fn answers(&mut self) -> bool {
        let mut news = false;
        if let Some(a) = self.asked.as_ref().and_then(|a| a.take()) {
            (self.asked, news) = (None, true);
            match a {
                Ok(p) => (self.picture, self.failed) = (Some(Box::new(p)), None),
                Err(e) => {
                    self.failed = Some(e);
                    if matches!(e, Error::Io(_) | Error::NoMemory) {
                        self.rest = 1.5;
                    }
                }
            }
        }
        if let Some(a) = self.work.as_ref().and_then(|a| a.take()) {
            (self.work, news) = (None, true);
            // a line that goes round nothing is no sticker
            match a.map(|(picture, page)| (self.picture.insert(picture), page).1) {
                // it was cut along a line that is no longer there
                Ok(_) if !self.closed || self.due => {}
                Ok(Ok((page, held))) => {
                    self.size = (held.w as u16, held.h as u16);
                    (self.page, self.held, self.up) = (Some(page), Some(held), 0.0);
                }
                Ok(Err(_)) => self.begin(),
                // the picture has gone with it, which does not happen as long as the app runs
                Err(_) => {
                    self.begin();
                    self.rest = 0.1;
                }
            }
        }
        if let Some(a) = self.saving.as_ref().and_then(|a| a.take()) {
            news = true;
            match a {
                Ok(_) => (self.saving, self.saved, self.failed) = (None, true, None),
                // the worker tries again by itself
                Err(e) => self.failed = Some(e),
            }
        }
        news
    }
    fn cut(&mut self, r: Rect, out: &mut Vec<Intent>) {
        let Some(picture) = self.picture.take() else { return };
        self.due = false;
        let (w, h) = (picture.w as f32, picture.h as f32);
        let on = |&(x, y): &(f32, f32)| [((x - r.x) / r.w * w) as u16, ((y - r.y) / r.h * h) as u16];
        let path: Vec<[u16; 2]> = self.line.iter().map(on).collect();
        // sixty rows with four lines each and twice as many with twice as many points: 0.1 s on the old console (estimated)
        let mut from = Some(picture);
        let mut cut: Option<Sticker<Box<Picture>, _>> = None;
        let mut stamp = None;
        self.work = Some(work::steps(out, move |_| {
            if let Some(picture) = from.take() {
                if !is_line(&picture, &path) {
                    return Ok(Some((picture, Err(Error::Missing))));
                }
                cut = Some(Sticker::new(picture, path.clone())?);
            }
            for _ in 0..12 {
                let Some(s) = &mut cut else { return Err(Error::Short) };
                if let Ok(false) = s.step() {
                    continue;
                }
                // finished, or there is nothing in it
                let Some((picture, page)) = cut.take().map(|s| s.back()) else { return Err(Error::Short) };
                let page = match page {
                    Ok(p) => p,
                    Err(e) => return Ok(Some((picture, Err(e)))),
                };
                match stamp.take() {
                    None => (stamp, cut) = (Some(page), Some(Sticker::held(picture, path.clone())?)),
                    Some(stamp) => return Ok(Some((picture, Ok((stamp, page))))),
                }
                break;
            }
            Ok(None)
        }));
    }
    pub fn uploads(&mut self, out: &mut Vec<Upload>) {
        let Some(page) = self.held.take() else { return };
        if !core::mem::replace(&mut self.made, true) {
            out.push(Upload { tex: TEX, what: Fill::Make { w: HELD, h: HELD, clear: true, smooth: true } });
        }
        let tiles = work::tiles(&page.flat, page.w, HELD as usize, HELD as usize);
        out.push(Upload { tex: TEX, what: Fill::Part { x: 0, y: 0, w: HELD, h: HELD, tiles } });
    }
    /// Gives the texture back.
    pub fn leave(&mut self, out: &mut Vec<Upload>) {
        _ = self.asked.take().map(|a| a.stop());
        _ = self.work.take().map(|a| a.stop());
        if core::mem::take(&mut self.made) {
            out.push(Upload { tex: TEX, what: Fill::Drop });
        }
    }
    /// The sheet that stickers are peeled from
    pub fn top(&self, p: &mut Pen) {
        let r = Rect::new(116.0, 26.0, 168.0, 186.0);
        kit::paper(p, r, kit::Stock::White, kit::Ruling::Grid(12.0), 9.0);
        if self.page.is_some() {
            let y = 119.0 + (1.0 - kit::ease(self.up)) * 220.0 - self.off * self.off * 260.0;
            let s = Sprite { tex: TEX, x: 0, y: 0, w: self.size.0, h: self.size.1, scale: 1 };
            // it lies flat on the sheet; while it is on its way it throws a shade
            let lift = 1.0 - self.up + self.off;
            let shade = Rgba::hex(0).fade(0.22);
            p.l.turned(&s, 200.0 + 1.0 + 5.0 * lift, y + 1.5 + 7.0 * lift, -0.04, 1.1, shade, 0.0);
            p.l.turned(&s, 200.0, y, -0.04, 1.1, Rgba::WHITE, 0.0);
        }
        if let Some(e) = self.failed {
            let s = match (&self.page, e) {
                // on the card, or among the stickers
                // tr: the memory card is full
                (Some(_), Error::Full) => p.tr("카드 가득 참", "Card full"),
                (Some(_), _) => p.tr("카드에 쓸 수 없음", "Can't write to the card"),
                _ => super::why(p, e),
            };
            kit::label(p, (200.0, 222.0), 300.0, s, -0.015);
        }
    }
    pub fn bottom(&self, p: &mut Pen, look: &Look) {
        let at = look.info().map_or(fit_size(400, 300, ROOM), |i| place(&i));
        super::paper(p.l, (at, 0.0), super::RIM, super::FLAT_ON, 1.0);
        super::empty(p.l, at, 0.0);
        look.draw_at(p.l, at, 0.0);
        // white first, and the pencil on it: it can be seen on every picture
        let ends = self.closed.then(|| self.line.first()).flatten();
        for (wide, c) in [(1.7, Rgba::hex(0xFFFDF6)), (0.8, kit::RED)] {
            let mut last: Option<(f32, f32)> = None;
            for &b in self.line.iter().chain(ends) {
                if let Some(a) = last {
                    let (x, y) = (b.0 - a.0, b.1 - a.1);
                    let k = wide / libm::sqrtf(x * x + y * y).max(0.5);
                    let (u, v) = (x * k, y * k);
                    let to = [
                        (a.0 - u * 0.5 + v, a.1 - v * 0.5 - u),
                        (b.0 + u * 0.5 + v, b.1 + v * 0.5 - u),
                        (a.0 - u * 0.5 - v, a.1 - v * 0.5 + u),
                        (b.0 + u * 0.5 - v, b.1 + v * 0.5 + u),
                    ];
                    p.l.quad(Tex::NONE, Blend::Alpha, to, [(0.0, 0.0); 4], [c; 4], [0.0; 4]);
                }
                last = Some(b);
            }
        }
        if self.page.is_some() && !self.saved {
            let (again, put) = (p.tr("다시", "Again"), p.tr("넣기", "Put in"));
            let off = self.saving.is_some() && self.failed.is_none();
            let feel = |b| kit::Feel { off, ..self.press.feel(b) };
            kit::button(p, AGAIN, again, feel(Button::Again));
            kit::button(p, PUT, put, feel(Button::Put));
        }
    }
}
/// Where the print lies below
pub fn place(i: &Info) -> Four {
    fit(i, ROOM)
}
fn copy(p: &Page) -> Page {
    Page { w: p.w, h: p.h, flat: p.flat.clone(), ..Page::default() }
}
