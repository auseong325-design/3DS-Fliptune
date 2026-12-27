// SPDX-License-Identifier: GPL-3.0-only
//! Looking through things that were made: spread out below, the chosen one large above, and a slip with what can be done with it.
//! The heap and the search are this with something around it.
use crate::{
    art::things as art,
    kit::{self, Choice, Hand, Keys, Noise, Pen, Picked, Sheet, Side, Sound},
    made::{self, Shown, Way},
    spread::{Did, Spread},
};
use alloc::{sync::Arc, vec, vec::Vec};
use ft_draw::{Rect, Rgba, Tex, Upload};
use ft_drawer::store::{Note, Place};
use ft_view::{
    model::{Model, Shelf},
    scene::Moment,
    toy::{Given, Want},
    Input, Intent,
};

/// Where things are spread out: down to behind the bar, and nothing looks out under it.
pub const SHEET: Rect = Rect::new(0.0, 0.0, 320.0, 222.0);
pub struct Browse {
    pub spread: Spread,
    pub shown: Shown,
    pub noise: Noise,
    sheet: Option<Sheet>,
    want: Option<Want>,
    open: Option<Opened>,
}
/// Its page is open, or was.
struct Opened {
    note: Arc<Note>,
    /// Milliseconds until it is looked at again
    wait: Option<u32>,
    /// It is looked at twice.
    last: bool,
}
/// What was changed on a page is on the card soon after it has closed; a slow card may need seconds.
const SOON: u32 = 300;
const LATE: u32 = 4000;
/// What the rest of the page has to know
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Nothing,
    /// It is to go into the tin (`Everything::throw`).
    Thrown(Arc<Note>),
    /// It may have been changed.
    Changed(Arc<Note>),
}
impl Browse {
    /// Uses `Tex::page(0)` and `Tex::page(1)`.
    pub fn new(high: f32) -> Browse {
        Browse {
            spread: Spread::new(high, Tex::page(0)),
            shown: Shown::on(Tex::page(1)),
            noise: Noise::default(),
            sheet: None,
            want: None,
            open: None,
        }
    }
    /// The slip is out: it has pen and buttons.
    pub fn busy(&self) -> bool {
        self.sheet.is_some()
    }
    /// `below`: the pen is for the things on the lower screen
    pub fn step(&mut self, m: &Moment, i: &Input, hand: &Hand, below: bool, out: &mut Vec<Intent>) -> (News, bool) {
        let mut news = self.returned(i.dt, out);
        let mut moves = news != News::Nothing;
        if self.sheet.is_some() {
            // a page that was opened from the slip can be back before the slip has gone
            let done = self.slip(m, i, hand, out);
            news = if done == News::Nothing { news } else { done };
            // what moves by itself goes on under it, and a slip that lies there costs nothing
            let still = &Hand::default();
            let under = if below { self.spread.step(m, still, out) } else { self.spread.step_above(m, still, out) };
            moves |= under.1 || self.sheet.as_ref().is_none_or(|s| s.moves());
        } else {
            let (did, moving) =
                if below { self.spread.step(m, hand, out) } else { self.spread.step_above(m, hand, out) };
            moves |= moving;
            match did {
                Did::Chose => self.noise.make(m, i, out, Sound::Paper),
                Did::Open => self.open(),
                Did::Nothing => {}
            }
            if below && hand.keys.down.has(Keys::Y) && self.spread.chosen().is_some() {
                self.offer(m, i, out);
            }
        }
        self.shown.show(self.spread.chosen().map(|n| &**n), out);
        (news, moves | self.shown.step_with(m, self.spread.small()))
    }
    fn open(&mut self) {
        let Some(n) = self.spread.chosen().cloned() else { return };
        self.want = Some(Want::Page(made::page_of(&n), Given::File(n.path())));
        self.open = Some(Opened { note: n, wait: None, last: false });
    }
    fn returned(&mut self, dt: u32, out: &mut Vec<Intent>) -> News {
        let Some(Opened { note, wait: Some(ms), last }) = &mut self.open else { return News::Nothing };
        *ms = ms.saturating_sub(dt);
        if *ms > 0 {
            return News::Nothing;
        }
        let n = note.clone();
        self.open = (!*last).then(|| Opened { note: n.clone(), wait: Some(LATE), last: true });
        self.spread.again(&n.path());
        self.shown.again(out);
        News::Changed(n)
    }
    fn offer(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        let (Some(n), Some(at)) = (self.spread.chosen(), self.spread.chosen_at()) else { return };
        let w = m.model.words();
        let tr = |k, e| w.tr(k, e);
        let song = if self.shown.song().is_some() { &n.song.title[..] } else { "" };
        self.sheet = Some(Sheet::new(
            Rect::new(at.0 - 28.0, at.1 - 22.0, 56.0, 44.0),
            vec![
                Choice::new(tr("열기", "Open")),
                // tr: the song that was playing when it was made
                Choice::new(tr("그때 들은 곡", "Song at the time")).off(song.is_empty()),
                // what the DSi has written is only looked at
                // tr: a tin for things thrown away; they can come back
                Choice::new(tr("휴지통으로", "Move to bin")).off(n.place == Place::Dsi),
            ],
        ));
        self.noise.make(m, i, out, Sound::Clip);
    }
    fn slip(&mut self, m: &Moment, i: &Input, hand: &Hand, out: &mut Vec<Intent>) -> News {
        let Some(s) = &mut self.sheet else { return News::Nothing };
        match s.step(m.dt, hand) {
            Picked::Gone => self.sheet = None,
            Picked::One(0) => self.open(),
            Picked::One(1) => out.extend(self.shown.song().map(|row| Intent::Play(Shelf::Songs, row))),
            Picked::One(_) => {
                let (Some(n), Some(at)) = (self.spread.chosen().cloned(), self.spread.chosen) else {
                    return News::Nothing;
                };
                self.spread.remove(at, true);
                self.noise.make(m, i, out, Sound::Paper);
                return News::Thrown(n);
            }
            Picked::Nothing => {}
        }
        News::Nothing
    }
    pub fn wants(&mut self) -> Option<Want> {
        self.want.take()
    }
    /// The page that was open has closed.
    pub fn given(&mut self) {
        if let Some(o) = &mut self.open {
            o.wait = Some(SOON);
        }
    }
    /// The mat with the chosen thing. `none`: there is nothing at all
    pub fn top(&self, p: &mut Pen, none: bool) {
        kit::mat(p, Side::Top);
        if none {
            made::picture(p.l, Way::lying((206.0, 126.0), 0.0), &art::PENCIL, &art::PENCIL_SHADE, Rgba::WHITE);
        }
        self.shown.draw(p);
    }
    pub fn slip_over(&mut self, p: &mut Pen) {
        if let Some(s) = &mut self.sheet {
            s.draw(p);
        }
    }
    pub fn uploads(&mut self, out: &mut Vec<Upload>) {
        self.spread.uploads(out);
        self.shown.uploads(out);
    }
    pub fn covers(&self, m: &dyn Model, out: &mut Vec<u32>) {
        out.extend(self.shown.cover(m));
    }
    pub fn leave(&mut self) {
        self.spread.leave();
        self.shown.leave();
    }
}
