// SPDX-License-Identifier: GPL-3.0-only
//! Photo sticker machine. The shutter advances only after the previous print has reached the drawer.
use crate::{
    art,
    kit::{self, Did, Keys},
    paint::{
        canvas::{self, Canvas},
        easel::{self, Easel, Nib},
        files,
    },
    work,
};
use alloc::{boxed::Box, format, string::String, sync::Arc, vec, vec::Vec};
use ft_base::{room, Error, Res};
use ft_draw::{Blend, Fill, Font, List, Rect, Rgba, Tex, Type, Upload};
use ft_drawer::store::Kind;
use ft_view::{
    input::Phase,
    model::{Eye, Seeing, Shoot, Shot},
    scene::Moment,
    toy::{camera::film, Given, Toy, Want},
    Input, Intent,
};
use print::{Print, SourcePic, H, W};
mod chute;
mod draw;
mod edit;
mod inks;
mod print;
#[cfg(test)]
mod tests;

pub(crate) const ALSO: &[u16] = &[art::TABLE, ft_view::art::CASSETTE, art::PAINT];

pub fn new() -> Box<dyn Toy> {
    Box::new(Booth::new())
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Key {
    Shutter,
    Curtain,
    Flip,
    Number,
    Card,
    Original,
    Tool(edit::Tool),
    Sample(usize),
    Size,
    Next,
    Undo,
    Redo,
    More,
}
/// Seconds until sheet and strip are out
const FEEDS: f32 = 2.4;
#[derive(Default, PartialEq, Debug)]
enum Timer {
    #[default]
    Still,
    /// Three seconds, only while the camera sees
    Count(u32),
    Shot(u32),
    /// Counts as soon as the picture before it is safe
    Dry,
}
impl Timer {
    fn lamp(&self) -> usize {
        match self {
            Self::Count(ms) => ms.div_ceil(1000) as usize,
            _ => 0,
        }
    }
}
struct Booth {
    hand: kit::Hand,
    bar: kit::Bar,
    noise: kit::Noise,
    press: kit::Press<Key>,
    confirm: Option<kit::Sheet>,
    keeper: work::Keeper,
    /// The strip before this one, as long as it is on its way to the card
    last: Option<work::Keeper>,
    print: Print,
    easel: Option<Easel>,
    /// The clear sheet for the first photograph, made while the curtain opens
    clear: Option<work::Asked<Res<Canvas>>>,
    timer: Timer,
    outer: bool,
    relay: ft_view::toy::voices::Voices,
    curtain: usize,
    /// 1 when the cloth before the glass is drawn aside
    open: f32,
    /// 0 before the glass, 1 where the prints come out
    pan: f32,
    /// How far the paper has come out
    feed: f32,
    prints: chute::Prints,
    delay: f32,
    flash: f32,
    eye: Eye,
    seeing: Seeing,
    expose: Option<print::Exposure>,
    original: bool,
    film: film::Film,
    film_busy: bool,
    want: Option<Want>,
    choosing: bool,
    path: Option<(String, bool)>,
    opening: Option<work::Asked<Res<print::Opened>>>,
    loading: Option<work::Asked<Res<files::Dots>>>,
    failure: Option<Error>,
    nib: Option<Nib>,
    edit: edit::Edit,
    fresh: bool,
    row: usize,
    made: bool,
    /// Pictures that are given back with the next uploads
    drops: Vec<Upload>,
    gone: bool,
    throwing: bool,
    /// Another strip is wanted.
    again: bool,
    /// The curtain as it was kept, `None` before it has been looked up
    kept: Option<usize>,
}
impl Booth {
    fn new() -> Self {
        Self {
            hand: Default::default(),
            bar: Default::default(),
            noise: Default::default(),
            press: Default::default(),
            confirm: None,
            keeper: work::Keeper::new(Kind::Photo, "png"),
            last: None,
            print: Print { four: true, ..Default::default() },
            easel: None,
            clear: None,
            timer: Timer::Still,
            outer: false,
            relay: Default::default(),
            curtain: 0,
            open: 0.,
            pan: 0.,
            feed: 0.,
            prints: Default::default(),
            delay: 0.,
            flash: 0.,
            eye: Eye::Off,
            seeing: Seeing::Off,
            expose: None,
            original: false,
            film: Default::default(),
            film_busy: false,
            want: None,
            choosing: false,
            path: None,
            opening: None,
            loading: None,
            failure: None,
            nib: None,
            edit: edit::Edit::default(),
            fresh: true,
            row: H,
            made: false,
            drops: Vec::new(),
            gone: false,
            throwing: false,
            again: false,
            kept: None,
        }
    }
    fn live(&self) -> bool {
        !self.print.full() && !self.reading() && !self.choosing && !self.keeper.is_leaving() && !self.throwing
    }
    /// The console refuses its camera.
    fn blind(&self) -> bool {
        matches!(self.seeing, Seeing::Failed(_))
    }
    fn reading(&self) -> bool {
        self.path.is_some() || self.opening.is_some() || self.loading.is_some()
    }
    fn busy(&self) -> bool {
        self.reading() || self.expose.is_some() || self.timer != Timer::Still || self.film_busy
    }
    fn look(&mut self, out: &mut Vec<Intent>) {
        let next = if !self.live() {
            Eye::Off
        } else if self.outer {
            Eye::Both
        } else {
            Eye::Inner
        };
        if self.eye != next {
            self.eye = next;
            self.seeing = Seeing::Opening;
            out.push(Intent::Eye(next));
            self.fresh = true;
        }
    }
    fn begin(&mut self, pic: SourcePic) {
        let r = self.print.begin(pic).and_then(|e| {
            if self.easel.is_none() {
                let ready = self.clear.take().and_then(|c| c.take()).and_then(Res::ok);
                self.easel = Some(match ready {
                    Some(c) => Easel::new(c, 0),
                    None => easel::sheet(W, H, canvas::paper::CLEAR, 0)?,
                });
            }
            Ok(e)
        });
        match r {
            Ok(e) => self.expose = Some(e),
            Err(err) => {
                self.failure = Some(err);
                self.timer = Timer::Still
            }
        }
        self.fresh = true;
    }
    fn advance(&mut self, m: &Moment, out: &mut Vec<Intent>) {
        let Some(e) = &mut self.expose else { return };
        if !self.print.expose(e) {
            return;
        }
        if e.from.camera && self.original {
            let d = m.model.status().date;
            let s = film::Shots {
                w: e.from.w as u16,
                h: e.from.h as u16,
                left: core::mem::take(&mut e.from.pixels),
                right: e.from.right.take(),
            };
            self.film.save(s, format!("{}. {}. {}", d.year, d.month, d.day));
            self.film.orders(out);
            self.film_busy = true;
        }
        self.timer = if e.from.camera && !self.print.full() { Timer::Dry } else { Timer::Still };
        self.expose = None;
        self.keeper.touched();
        self.keeper.now();
        self.row = 0;
        self.prints.stale();
        self.fresh = true;
    }
    fn poll(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        if let Some((path, pick)) = self.path.take() {
            if pick {
                let (_, _, w, h) = print::window(self.print.four, 0);
                self.loading = Some(files::filling(out, path, (w, h)))
            } else {
                self.opening = Some(print::open(path, out))
            }
        }
        if let Some(answer) = answer(&mut self.opening) {
            match answer {
                Ok(print::Opened(photo, c, n)) => {
                    self.print = photo;
                    self.easel = Some(Easel::new(c, 0));
                    self.keeper = work::Keeper::of(n);
                    self.row = 0;
                    self.prints.stale();
                    self.feed = 1.;
                }
                Err(err) => self.failure = Some(err),
            }
            self.fresh = true;
        }
        if let Some(answer) = answer(&mut self.loading) {
            match answer {
                Ok((w, h, pixels)) => self.begin(SourcePic { w, h, pixels, camera: false, right: None }),
                Err(err) => self.failure = Some(err),
            }
            self.fresh = true;
        }
        self.film.news(|_, c| {
            if let Some(end) = c.end {
                self.film_busy = false;
                if let Err(err) = end {
                    self.failure = Some(err)
                }
                self.fresh = true;
            }
        });
        if self.eye != Eye::Off && self.live() {
            let seeing = m.model.eye();
            self.fresh |= seeing != self.seeing;
            self.seeing = seeing;
            let before = self.timer.lamp();
            match self.timer {
                Timer::Count(_) | Timer::Dry if matches!(seeing, Seeing::Failed(_)) => self.timer = Timer::Still,
                Timer::Count(left) if matches!(seeing, Seeing::Yes(_)) => {
                    let left = left.saturating_sub(i.dt);
                    if left == 0 {
                        let _ = m.model.shot();
                        self.timer = Timer::Shot(0);
                        self.flash = 1.;
                        out.push(Intent::Shoot(Shoot::Picture));
                    } else {
                        self.timer = Timer::Count(left)
                    }
                }
                Timer::Shot(age) => {
                    let age = age.saturating_add(i.dt);
                    match m.model.shot() {
                        Some(Shot::Picture { w, h, left, right }) if !self.outer || right.is_some() => {
                            self.timer = Timer::Still;
                            self.begin(SourcePic { w: w as usize, h: h as usize, pixels: left, right, camera: true });
                        }
                        None if age < 5000 => self.timer = Timer::Shot(age),
                        other => {
                            self.timer = Timer::Still;
                            self.failure = Some(match other {
                                Some(Shot::Failed(n)) => Error::Io(n),
                                _ => Error::Short,
                            });
                            self.fresh = true;
                        }
                    }
                }
                Timer::Dry
                    if !self.keeper.unsaved() && self.last.is_none() && !self.film_busy && self.confirm.is_none() =>
                {
                    self.timer = Timer::Count(3000)
                }
                _ => {}
            }
            if self.timer.lamp() != before {
                self.fresh = true;
                if self.timer.lamp() > 0 {
                    if let Some(id) = self.relay.pick(&art::booth_snd::RELAY) {
                        self.relay.once(m, i, out, id, 0.86, 0.)
                    }
                }
            }
        }
        self.advance(m, out);
        let sees = self.eye != Eye::Off && matches!(self.seeing, Seeing::Yes(_));
        self.fresh |= kit::toward(&mut self.open, if sees { 1. } else { 0. }, m.dt, if sees { 0.6 } else { 0.25 });
        // first the curtain, then the way down to the mouth
        if self.print.full() && self.flash == 0. && self.open == 0. {
            self.fresh |= kit::toward(&mut self.pan, 1., m.dt, 0.6);
            if self.pan == 1. && self.feed < 1. && !self.prints.pending() {
                let beat = (self.feed * 5.) as i32;
                self.fresh |= kit::toward(&mut self.feed, 1., m.dt, FEEDS);
                if self.feed <= m.dt / FEEDS || beat != (self.feed * 5.) as i32 && self.feed < 0.9 {
                    if let Some(id) = self.relay.pick(&art::booth_snd::FEED) {
                        self.relay.once(m, i, out, id, 0.9, 0.)
                    }
                }
            }
        } else if !self.print.full() && self.pan > 0. {
            // up again to the window, for another strip
            self.fresh |= kit::toward(&mut self.pan, 0., m.dt, 0.6);
            if self.pan == 0. {
                self.feed = 0.;
                self.prints.gone(&mut self.drops);
            }
        }
        self.fresh |= kit::toward(&mut self.flash, 0., m.dt, 0.25);
        self.fresh |= kit::toward(&mut self.delay, 0., m.dt, 0.2);
    }
    /// The machine as it was before the first picture. What was made goes on to the card by itself.
    fn restart(&mut self) {
        let old = core::mem::replace(&mut self.keeper, work::Keeper::new(Kind::Photo, "png"));
        self.last = old.unsaved().then_some(old);
        self.print = Print { four: self.print.four, ..Default::default() };
        if let Some(mut e) = self.easel.take() {
            e.leave(&mut self.drops);
        }
        if core::mem::take(&mut self.made) {
            self.drops.push(Upload { tex: Tex::page(2), what: Fill::Drop });
        }
        self.row = H;
        self.edit.restart();
        (self.again, self.failure, self.fresh) = (false, None, true);
    }
    fn save(&mut self, ms: u32, out: &mut Vec<Intent>) {
        if let Some(k) = &mut self.last {
            self.fresh |= k.follow(out);
            if !k.unsaved() {
                self.last = None
            }
        }
        let mut ready = None;
        if self.keeper.is_due(ms) {
            let Some(e) = &self.easel else { return };
            if e.canvas.is_busy() {
                return;
            }
            match room::copy(e.canvas.layer(1)) {
                Ok(v) => ready = Some(v),
                Err(e) => {
                    self.failure = Some(e);
                    self.again = false;
                    self.fresh = true;
                    return;
                }
            }
        }
        let was = self.keeper.unsaved();
        let print = &self.print;
        self.fresh |=
            self.keeper.step(ms, out, || (Box::new(print::Snapshot(print.clone(), ready.unwrap_or_default())), None));
        self.fresh |= was != self.keeper.unsaved();
        if self.throwing && !self.keeper.is_dirty() {
            self.keeper.throw(out);
            self.keeper.leave();
            self.throwing = false;
        }
        if self.again && !self.keeper.is_dirty() && self.last.is_none() {
            self.restart()
        }
    }
    fn act(&mut self, key: Key, m: &Moment) {
        if key == Key::Number
            && self.print.count > 0
            && !self.print.full()
            && self.expose.is_none()
            && !matches!(self.timer, Timer::Shot(_))
            && !self.reading()
        {
            self.timer = Timer::Still;
            if let Err(err) = self.print.finish() {
                self.failure = Some(err)
            } else {
                self.keeper.touched();
                self.row = 0;
                self.prints.stale();
            }
            self.fresh = true;
            return;
        }
        if key == Key::Shutter && matches!(self.timer, Timer::Count(_) | Timer::Dry) {
            self.timer = Timer::Still;
            self.fresh = true;
            return;
        }
        if (!self.print.full() && self.busy()) || self.keeper.is_leaving() {
            return;
        }
        self.failure = None;
        self.fresh = true;
        match key {
            // without a camera the machine works with photographs of the card
            Key::Shutter | Key::Card if self.live() && !self.keeper.unsaved() && (key == Key::Card || self.blind()) => {
                self.want = Some(Want::Picture);
                self.choosing = true
            }
            // begins as soon as the last picture is on the card and the camera sees
            Key::Shutter if self.live() && !self.blind() => self.timer = Timer::Dry,
            Key::Number if self.print.count == 0 => self.print.four = !self.print.four,
            Key::Curtain => {
                self.curtain = (self.curtain + 1) % 4;
                self.delay = 1.;
            }
            Key::Flip => self.outer = !self.outer,
            Key::Original => self.original = !self.original,
            Key::Undo | Key::Redo | Key::Tool(_) | Key::Sample(_) | Key::Size | Key::Next => self.change(key, m),
            Key::More if self.print.count > 0 => {
                let p = m.model.words();
                // another strip, or none of this one
                let names = [p.tr("찍기", "Shoot"), p.tr("버리기", "Throw away")];
                self.confirm = Some(kit::Sheet::new(draw::MORE, names.map(kit::Choice::new).into()));
            }
            _ => {}
        }
    }
    fn controls(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        if let Some(s) = &mut self.confirm {
            let picked = s.step(m.dt, &self.hand);
            let draw = s.moves() | self.bar.waits(m);
            match picked {
                kit::Picked::One(n) => {
                    *[&mut self.again, &mut self.throwing][(n == 1) as usize] = true;
                    self.keeper.now();
                }
                kit::Picked::Gone => self.confirm = None,
                _ => {}
            }
            return draw || picked != kit::Picked::Nothing;
        }
        if self.print.full() {
            return self.decorate(m, i, out);
        }
        let draw = self.bar.step(m, &self.hand, out);
        let k = self.hand.keys.down;
        if core::mem::take(&mut self.bar.back) || k.has(Keys::B) {
            if matches!(self.timer, Timer::Count(_) | Timer::Dry) {
                self.timer = Timer::Still
            } else if self.expose.is_none() && !matches!(self.timer, Timer::Shot(_)) {
                self.keeper.leave()
            }
            return true;
        }
        let did =
            self.press.step(&self.hand.finger, |(x, y)| draw::PANEL.iter().find(|(_, r)| r.has(x, y)).map(|v| v.0));
        let physical = if k.has(Keys::A) {
            Some(Key::Shutter)
        } else if k.has(Keys::X) {
            Some(Key::Card)
        } else if k.has(Keys::Y) {
            Some(Key::Flip)
        } else if k.has(Keys::LEFT | Keys::RIGHT) {
            Some(Key::Number)
        } else if k.has(Keys::DOWN) {
            Some(Key::Curtain)
        } else if k.has(Keys::UP) {
            Some(Key::Original)
        } else {
            None
        };
        match did {
            Did::Tap(key) => self.act(key, m),
            Did::Down(_) => self.noise.make(m, i, out, kit::Sound::Rubber),
            _ => {
                if let Some(key) = physical {
                    self.press.push(key);
                    self.act(key, m)
                }
            }
        }
        draw | self.press.moves(m.dt) | (did != Did::Nothing)
    }
}
fn answer<T>(job: &mut Option<work::Asked<Res<T>>>) -> Option<Res<T>> {
    let j = job.as_ref()?;
    let result = j.take().or_else(|| j.is_over().then(|| j.take().unwrap_or(Err(Error::Missing))))?;
    *job = None;
    Some(result)
}
impl Toy for Booth {
    fn group(&self) -> u16 {
        art::BOOTH
    }
    fn also(&self) -> &'static [u16] {
        ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        self.hand.step(i);
        if self.kept.is_none() {
            self.curtain = m.model.kept(crate::page::BOOTH).first().map_or(0, |&n| n as usize % 4);
        }
        self.poll(m, i, out);
        if self.easel.is_none() && self.clear.is_none() && !self.reading() {
            self.clear = Some(files::clear(out, (W, H), canvas::paper::CLEAR));
        }
        if let Some(e) = &mut self.easel {
            self.fresh |= e.canvas.is_behind();
            e.canvas.work();
        }
        let draw = self.controls(m, i, out);
        if self.kept.replace(self.curtain).is_some_and(|c| c != self.curtain) {
            out.push(Intent::Keep(crate::page::BOOTH, vec![self.curtain as u8]))
        }
        self.save(i.dt, out);
        self.look(out);
        draw | core::mem::take(&mut self.fresh)
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.top_screen(&mut kit::Pen::new(m, l, t))
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.panel(&mut kit::Pen::new(m, l, t))
    }
    fn rest(&self) -> u32 {
        if self.busy() || self.keeper.unsaved() || self.eye != Eye::Off {
            16
        } else {
            self.bar.rest()
        }
    }
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        self.send(out)
    }
    fn back(&self) -> bool {
        self.keeper.is_gone()
    }
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        if self.nib.take().is_some() {
            if let Some(e) = &mut self.easel {
                e.canvas.stroke_ends();
                e.canvas.end();
                self.keeper.touched();
                self.prints.stale()
            }
        }
        // Nobody stands before the machine when the lid opens again. A photograph that was on its way comes later and is
        // thrown away before the next one.
        if self.timer != Timer::Still {
            self.timer = Timer::Still;
            self.fresh = true;
        }
        self.keeper.now();
        self.save(0, out);
    }
    fn leave(&mut self, out: &mut Vec<Intent>) {
        if self.eye != Eye::Off {
            out.push(Intent::Eye(Eye::Off));
            self.eye = Eye::Off
        }
        if let Some(j) = self.opening.take() {
            j.stop()
        }
        if let Some(j) = self.loading.take() {
            j.stop()
        }
        if let Some(j) = self.clear.take() {
            j.stop()
        }
        self.gone = true;
    }
    fn unsaved(&self) -> bool {
        self.keeper.unsaved() || self.last.is_some() || self.expose.is_some() || self.film_busy
    }
    fn may_dim(&self) -> bool {
        self.eye == Eye::Off
    }
    fn given(&mut self, g: Given) {
        if let Given::File(path) = g {
            self.path = Some((path, self.choosing))
        }
        self.choosing = false;
        self.fresh = true;
    }
    fn wants(&mut self) -> Option<Want> {
        self.want.take()
    }
}
