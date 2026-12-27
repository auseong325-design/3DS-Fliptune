// SPDX-License-Identifier: GPL-3.0-only
//! The tin: what was thrown away, the last thing first. It can be taken back out, or thrown away for good.
use crate::{
    art::{self, things as pics},
    kit::{self, Bar, Choice, Hand, Keys, Noise, Pen, Picked, Press, Sheet, Side, Sound},
    made::{self, Shown, Way},
    spread::{Did, Month, Spread},
    work::{self, Asked},
};
use alloc::{boxed::Box, sync::Arc, vec, vec::Vec};
use ft_base::Res;
use ft_draw::{List, Rect, Rgba, Tex, Type, Upload};
use ft_drawer::store::{self, Note};
use ft_view::{model::Model, scene::Moment, toy::Toy, Input, Intent};

pub fn new() -> Box<dyn Toy> {
    Box::new(Bin {
        hand: Hand::default(),
        bar: Bar::default(),
        noise: Noise::default(),
        press: Press::default(),
        spread: Spread::new(DESK, Tex::page(0)),
        shown: Shown::on(Tex::page(1)),
        sheet: None,
        going: None,
        doing: Vec::new(),
        wait: 0,
        read: false,
        known: false,
        fresh: true,
        back: false,
    })
}
/// The things lie above this line, the buttons below it.
const DESK: f32 = 168.0;
const BACK: Rect = Rect::new(66.0, 172.0, 88.0, kit::HIGH);
const AWAY: Rect = Rect::new(166.0, 172.0, 88.0, kit::HIGH);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Button {
    Back,
    Away,
}
struct Bin {
    hand: Hand,
    bar: Bar,
    noise: Noise,
    press: Press<Button>,
    spread: Spread,
    shown: Shown,
    /// Asks once more before something is gone for good.
    sheet: Option<Sheet>,
    going: Option<Asked<Res<Vec<Note>>>>,
    /// What is being taken back or thrown away for good, and whether the lists have to hear of it
    doing: Vec<(Asked<Res<()>>, bool)>,
    /// Milliseconds until the card is asked again
    wait: u32,
    /// What is seen here is what the card has said last.
    read: bool,
    /// The card has said at least once what there is.
    known: bool,
    fresh: bool,
    back: bool,
}
impl Bin {
    /// True when something has come.
    fn card(&mut self, ms: u32, out: &mut Vec<Intent>) -> bool {
        self.wait = self.wait.saturating_sub(ms);
        // when something is done it is looked at again, whether it has gone well or not
        let had = self.doing.len();
        self.doing.retain(|(d, heard)| match d.take() {
            None => true,
            Some(done) => {
                if *heard && done.is_ok() {
                    out.push(Intent::Look);
                }
                false
            }
        });
        self.read &= self.doing.len() == had;
        if let Some(answer) = self.going.as_ref().and_then(|a| a.take()) {
            self.going = None;
            match answer {
                Ok(notes) => {
                    let notes = notes.into_iter().map(Arc::new).collect();
                    self.spread.set(vec![Month { notes: Some(notes), ..Month::default() }]);
                    (self.read, self.known) = (true, true);
                }
                Err(_) => self.wait = 3000,
            }
            return true;
        }
        if !self.read && self.wait == 0 && self.going.is_none() && self.doing.is_empty() {
            self.going = Some(work::read(out, |card, _| store::list(card, "Trash")));
        }
        false
    }
    fn act(&mut self, b: Button, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        let Some(n) = self.spread.chosen().cloned() else { return };
        match b {
            Button::Back => {
                let mut again = false;
                let back = work::write(out, move |card, _| {
                    if again && n.outside() {
                        ft_base::moves::recover(card)?;
                        if card.size(&n.path()) == Err(ft_base::Error::Missing) {
                            return Ok(());
                        }
                    }
                    again = true;
                    store::restore(card, &n).map(drop)
                });
                self.gone(back, false, m, i, out);
            }
            Button::Away => {
                // tr: it is thrown away and cannot come back
                let sure = m.model.words().tr("완전히 지우기", "Delete for good");
                self.sheet = Some(Sheet::new(AWAY, vec![Choice::new(sure)]));
                self.noise.make(m, i, out, Sound::Clip);
            }
        }
    }
    /// The chosen one goes. `by`: what the card has to do for that
    fn gone(&mut self, by: Asked<Res<()>>, down: bool, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        // songs and lists of songs
        let heard = !down && self.spread.chosen().is_some_and(|n| n.outside());
        self.doing.push((by, heard));
        // what is being read now was there before
        self.going.take().iter().for_each(|a| a.stop());
        self.read = false;
        if let Some(at) = self.spread.chosen {
            self.spread.remove(at, down);
            self.noise.make(m, i, out, Sound::Paper);
        }
    }
}
impl Toy for Bin {
    fn group(&self) -> u16 {
        art::THINGS
    }
    fn also(&self) -> &'static [u16] {
        kit::ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut draw = core::mem::take(&mut self.fresh);
        if draw {
            self.hand.ignore(i.now);
        }
        self.hand.step(i);
        draw |= self.card(i.dt, out);
        if let Some(s) = &mut self.sheet {
            match s.step(m.dt, &self.hand) {
                Picked::Gone => self.sheet = None,
                Picked::One(_) => {
                    if let Some(n) = self.spread.chosen().cloned() {
                        let away = work::write(out, move |card, _| store::erase(card, &n));
                        self.gone(away, true, m, i, out);
                    }
                }
                Picked::Nothing => {}
            }
            // what moves by itself goes on under it, and a slip that lies there costs nothing
            draw |= self.spread.step(m, &Hand::default(), out).1 | self.bar.waits(m);
            draw |= self.sheet.as_ref().is_none_or(|s| s.moves());
        } else {
            let some = self.spread.count() > 0;
            let hit = |(x, y): (f32, f32)| {
                let all = [(Button::Back, BACK), (Button::Away, AWAY)];
                all.into_iter().find(|b| some && b.1.has(x, y)).map(|b| b.0)
            };
            match self.press.step(&self.hand.finger, hit) {
                kit::Did::Down(_) => self.noise.make(m, i, out, Sound::Rubber),
                kit::Did::Tap(b) => self.act(b, m, i, out),
                _ => {}
            }
            let (did, moves) = self.spread.step(m, &self.hand, out);
            draw |= moves | self.bar.step(m, &self.hand, out);
            match did {
                Did::Chose => self.noise.make(m, i, out, Sound::Paper),
                Did::Open => self.act(Button::Back, m, i, out),
                Did::Nothing if self.hand.keys.down.has(Keys::Y) => {
                    self.press.push(Button::Away);
                    self.act(Button::Away, m, i, out);
                }
                Did::Nothing => {}
            }
            self.back |= self.hand.keys.down.has(Keys::B) | core::mem::take(&mut self.bar.back);
        }
        self.shown.show(self.spread.chosen().map(|n| &**n), out);
        // an eraser comes up again also while the slip lies over it
        draw | self.press.moves(m.dt) | self.shown.step_with(m, self.spread.small())
    }
    fn rest(&self) -> u32 {
        self.bar.rest()
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        kit::mat(p, Side::Top);
        if self.known && self.spread.count() == 0 {
            // the empty tin
            made::picture(p.l, Way::lying((200.0, 124.0), 0.1), &pics::TIN, &pics::TIN_SHADE, Rgba::WHITE);
        }
        self.shown.draw(p);
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        kit::mat(p, Side::Bottom);
        p.l.clip(Some(Rect::new(0.0, 0.0, 320.0, DESK)));
        self.spread.draw(p);
        p.l.clip(None);
        if self.spread.count() > 0 {
            // tr(Restore): out of the tin for things thrown away
            let (back, away) = (p.tr("되찾기", "Restore"), p.tr("버리기", "Throw away"));
            kit::button(p, BACK, back, self.press.feel(Button::Back));
            kit::button(p, AWAY, away, self.press.feel(Button::Away));
        }
        self.bar.draw(p);
        if let Some(s) = &mut self.sheet {
            s.draw(p);
        }
    }
    fn back(&self) -> bool {
        self.back
    }
    fn leave(&mut self, _: &mut Vec<Intent>) {
        self.going.take().iter().for_each(|a| a.stop());
        self.spread.leave();
        self.shown.leave();
    }
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        self.spread.uploads(out);
        self.shown.uploads(out);
    }
    fn covers(&self, m: &dyn Model, out: &mut Vec<u32>) {
        out.extend(self.shown.cover(m));
    }
}
