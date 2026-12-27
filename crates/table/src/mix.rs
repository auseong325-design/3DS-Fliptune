// SPDX-License-Identifier: GPL-3.0-only
//! Mixtape: a cassette above, the paper out of its case below. Songs go onto two sides of 30 or 45 minutes or onto a CD; what is
//! left of the tape is seen. A side stops at its end and waits until the tape is turned over. The tapes lie in a pile, each is an
//! M3U8 that other players can read (`ft_drawer::tape`).
use crate::{
    art as groups,
    kit::{self, Bar, Board, Choice, Editor, Hand, Keys, Noise, Pen, Picked, Press, Sheet, Side, Sound},
    page,
    work::{self, Asked},
};
use alloc::{boxed::Box, format, string::String, vec, vec::Vec};
use ft_base::Res;
use ft_draw::{Align, Font, List, Rect, Type};
use ft_drawer::{
    store::Place as Drawer,
    tape::{Kind, Tape},
};
use ft_view::{
    art::cassette_snd as snd,
    input::Phase,
    model::{Kind as Row, Model, Playing},
    scene::Moment,
    toy::{voices::Voices, Given, Toy, Want},
    words::Words,
    Input, Intent, Shelf as Lists,
};

mod art;
mod deck;
mod inlay;
mod keep;
mod shelf;
mod songs;
#[cfg(test)]
mod tests;

use deck::{Deck, Shown};
use inlay::{Did, Inlay, Touched};
use keep::Store;
use shelf::{Case, Shelf};
use songs::Songs;

pub fn new() -> Box<dyn Toy> {
    Box::new(Mix::default())
}
const LINE: f32 = 175.0;
const NEW: Rect = Rect::new(8.0, LINE, 120.0, kit::HIGH);
const TAKE: Rect = Rect::new(132.0, LINE, 88.0, kit::HIGH);
const THROW: Rect = Rect::new(224.0, LINE, 88.0, kit::HIGH);
const ADD: Rect = Rect::new(14.0, LINE, 88.0, kit::HIGH);
const PLAY: Rect = Rect::new(108.0, LINE, 64.0, kit::HIGH);
const MORE: Rect = Rect::new(242.0, LINE, 64.0, kit::HIGH);
const DONE: Rect = Rect::new(250.0, 14.0, 64.0, kit::HIGH);
const SLIP: Rect = Rect::new(8.0, 5.0, 236.0, 45.0);
/// Seconds in which the paper unfolds, and the pile goes aside
const OPENS: f32 = 0.22;
/// The song has come so near to its end, in ms, that what stopped was the side
const ENDS: u32 = 3000;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Thing {
    New,
    Take,
    Throw,
    Back(usize),
    Add,
    Play,
    More,
    Side(bool),
    Song(usize),
    /// A place on the tape
    Band,
    Done,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Slip {
    Song(usize),
    More,
}
/// What is written on the paper with the keys
#[derive(Clone, Copy, Debug, PartialEq)]
enum Field {
    Title,
    To,
    Date,
}
struct Typing {
    field: Field,
    editor: Editor,
    board: Board,
    seen: u32,
    blink: u32,
}
/// The tape on the desk
struct Open {
    songs: Songs,
    folder: String,
    store: Store,
    side: bool,
    inlay: Inlay,
    /// The side that plays, and the song and place where it was seen last
    plays: Option<bool>,
    last: (u32, u32),
    /// What the player was given of it, and how much of the side had been heard when it was seen last, in ms
    lying: Vec<u32>,
    heard: u32,
    /// This side has come to its end: turned over, the other one begins.
    over: Option<bool>,
    seen: u32,
    /// What it is called as long as it has no file
    number: u32,
    /// The case that it came out of. Its file may be called otherwise by now, and one of the DSi has become one of this drawer.
    was: Case,
    /// It is on its way to the tin.
    thrown: bool,
    /// The song that is being measured
    measures: Option<(usize, Asked<ft_base::Res<u32>>)>,
    /// All songs have been looked for: now it is known whether it is this tape that plays.
    known: bool,
}
impl Open {
    /// Plays the side that is up from one of its songs on.
    fn start(&mut self, out: &mut Vec<Intent>, at: usize, ms: u32) {
        (self.plays, self.over, self.last) = (Some(self.side), None, (0, 0));
        let rows = self.songs.playable(self.side);
        let from = rows.get(at).map_or(0, |r| self.songs.before(self.side, r.0));
        self.heard = from.saturating_mul(1000).saturating_add(ms);
        self.lying = rows.iter().map(|r| r.1).collect();
        out.push(Intent::PlaySide(self.lying.clone(), at as u32));
        if ms > 0 {
            out.push(Intent::Seek(ms));
        }
    }
    fn new(tape: Tape, case: Option<&Case>, number: u32) -> Open {
        let side = tape.side_b;
        let mut o = Open {
            songs: Songs::new(tape),
            folder: case.map_or(String::from("/"), Case::folder),
            store: case.map_or(Store::default(), Store::of),
            side,
            inlay: Inlay::new(false),
            plays: None,
            last: (0, 0),
            lying: Vec::new(),
            heard: 0,
            over: None,
            seen: 0,
            number,
            was: case.cloned().unwrap_or_else(|| Case::nameless(number)),
            thrown: false,
            measures: None,
            known: false,
        };
        if let Some(c) = case.filter(|_| o.songs.is_cut()) {
            // the long list stays as it is, and what is changed here becomes another one with its name
            o.store = Store::default();
            if o.songs.look.title.is_empty() {
                o.songs.look.title = ft_base::files::stem(&c.name).into();
            }
        }
        o.side &= songs::sides(o.songs.look.kind) == 2;
        o.inlay = Inlay::new(o.side);
        o
    }
    /// Its case in the pile
    fn case(&self) -> Case {
        let file = |name: &String| Case { name: name.clone(), place: Drawer::Ctr };
        self.store.name.as_ref().map_or(Case::nameless(self.number), file)
    }
    /// Tells the pile what its file is called now. True if that is something new.
    fn file(&mut self, shelf: &mut Shelf) -> bool {
        let is = self.case();
        let new = is != self.was;
        if new {
            shelf.named(&self.was, is.clone());
            self.was = is;
        }
        new
    }
    /// The row of the song that plays on this side, if it is this tape that plays
    fn row(&self, m: &dyn Model, b: bool) -> Option<usize> {
        let now = m.now();
        let rows = self.songs.playable(b);
        // the queue knows which one, also when a song is on the tape twice; those that were pushed in between do not count
        let (mut at, mut found) = (0, None);
        for i in 0..m.rows(Lists::Queue).min(rows.len() as u32 + 100) {
            match m.row(Lists::Queue, i) {
                Some(r) if r.playing => {
                    found = Some(at);
                    break;
                }
                Some(r) => at += !r.pushed as usize,
                None => break,
            }
        }
        let same = |r: &&(usize, u32)| r.1 == now.id;
        found.and_then(|i| rows.get(i)).filter(same).or(rows.iter().find(same)).map(|r| r.0)
    }
    /// Are these the songs in the queue? Those that somebody has pushed in between do not count.
    fn lies(m: &dyn Model, songs: &[u32]) -> bool {
        let mut left = songs.iter().peekable();
        let all = m.rows(Lists::Queue);
        all as usize >= songs.len()
            && !songs.is_empty()
            && (0..all).all(|i| {
                m.row(Lists::Queue, i).is_some_and(|r| {
                    let next = !r.pushed && left.next_if(|&&id| r.kind == Row::Song(id)).is_some();
                    next || r.pushed || r.playing
                })
            })
            && left.next().is_none()
    }
    /// The songs of a side as the player gets them
    fn side(&self, b: bool) -> Vec<u32> {
        self.songs.playable(b).iter().map(|r| r.1).collect()
    }
    /// It has been taken out while it plays: the hand finds it running.
    fn recognise(&mut self, m: &dyn Model) {
        self.known = self.songs.is_through();
        if !self.known || self.plays.is_some() || m.now().state == Playing::Nothing {
            return;
        }
        for b in [self.side, !self.side] {
            let rows = self.side(b);
            if Open::lies(m, &rows) {
                (self.plays, self.lying) = (Some(b), rows);
                return;
            }
        }
    }
    /// The side that plays has been changed: the player goes on with what is on it now.
    fn relist(&mut self, m: &dyn Model, out: &mut Vec<Intent>) {
        let Some(b) = self.plays.filter(|_| self.known) else { return };
        let rows = self.side(b);
        if rows != self.lying && !rows.is_empty() && Open::lies(m, &self.lying) {
            out.push(Intent::Relist(rows.clone()));
            self.lying = rows;
        }
    }
    /// Songs of which nobody knows how long they are, one after the other
    fn measure(&mut self, m: &dyn Model, out: &mut Vec<Intent>) -> bool {
        let answer = self.measures.as_ref().and_then(|(n, a)| Some((*n, a.take()?)));
        if let Some((n, ms)) = answer {
            self.measures = None;
            self.songs.measured(n, ms.unwrap_or(0));
        }
        if self.measures.is_none() {
            self.measures = self.songs.unmeasured(m).map(|(n, path)| {
                let long = move |card: &dyn ft_base::Files, _: &work::Bench| {
                    let probe = |mut f: Box<dyn ft_base::Source>| ft_media::probe(&mut *f, ft_base::files::name(&path));
                    card.open(&path).and_then(probe).map(|i| i.ms)
                };
                (n, work::read(out, long))
            });
        }
        answer.is_some()
    }
    fn rest(&mut self) {
        self.measures.take().iter().for_each(|m| m.1.stop());
    }
}
/// Songs that another page has put together as a tape
struct Wish {
    title: String,
    color: u8,
    songs: Vec<(u32, u32)>,
    /// The tape with this title is being looked into.
    looked: bool,
}
/// Tapes that the card had not taken when the page was left: they are still being written, and lie in the pile when it is opened
/// again. Only the main thread asks for them.
fn left(with: impl FnOnce(&mut Vec<Open>)) {
    #[cfg(not(test))]
    static LEFT: ft_base::sync::Try<Vec<Open>> = ft_base::sync::Try::new(Vec::new());
    #[cfg(not(test))]
    if let Some(mut l) = LEFT.get() {
        with(&mut l);
    }
    // the tests go on beside each other
    #[cfg(test)]
    std::thread_local!(static LEFT: core::cell::RefCell<Vec<Open>> = const { core::cell::RefCell::new(Vec::new()) });
    #[cfg(test)]
    LEFT.with_borrow_mut(with);
}
#[derive(Default)]
struct Mix {
    hand: Hand,
    bar: Bar,
    press: Press<Thing>,
    sheet: Option<(Slip, Sheet)>,
    noise: Noise,
    voices: Voices,
    shelf: Shelf,
    open: Option<Open>,
    /// Tapes that have been put away and are not on the card yet
    late: Vec<Open>,
    /// How many have been on the desk
    laid: u32,
    /// 0: the pile, 1: the paper
    paper: f32,
    typing: Option<Typing>,
    /// 0: the paper, 1: the keys
    keys: f32,
    deck: Deck,
    /// The tape that the upper screen shows out of the pile
    above: Option<Shown>,
    /// The case that is being opened, with the wish for its tape
    takes: Option<(Case, Asked<Res<Tape>>)>,
    want: Option<Want>,
    /// Songs that were brought from somewhere else, until the page can ask what they are called
    brought: Option<Vec<u32>>,
    wish: Option<Wish>,
    begun: bool,
    /// The pen lies on the tape and looks for a place on it.
    winds: bool,
    /// Another page has given the songs of this tape: from here the way goes back there.
    through: bool,
    away: bool,
    back: bool,
}
impl Mix {
    fn click(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, id: u16, loud: f32) {
        self.voices.once(m, i, out, id, loud, 0.0);
    }
    /// Puts a tape on the desk.
    fn lay(&mut self, tape: Tape, case: Option<&Case>, m: &Moment, out: &mut Vec<Intent>) {
        // another one that was still on its way would push this one off the desk
        self.takes.take().iter().for_each(|t| t.1.stop());
        self.laid += 1;
        let mut o = Open::new(tape, case, self.laid);
        while o.songs.find(m.model, &o.folder) && o.songs.playable(o.side).len() < 40 {}
        o.recognise(m.model);
        if let Some(c) = case {
            out.push(Intent::Keep(page::MIX, c.name.clone().into_bytes()));
        }
        self.open = Some(o);
    }
    /// A new one: as long as the last one, and of the next colour
    fn blank(&mut self, m: &Moment, out: &mut Vec<Intent>) {
        let kind = self.shelf.tape().map_or(Kind::default(), |t| t.kind);
        let color = (self.shelf.count() % 4) as u8;
        self.new_one(Tape { kind, color, ..Tape::default() }, m, out);
    }
    fn new_one(&mut self, tape: Tape, m: &Moment, out: &mut Vec<Intent>) {
        let d = m.model.status().date;
        let date = if d.year > 2000 { format!("{}.{}.{}", d.year, d.month, d.day) } else { String::new() };
        self.lay(Tape { date, ..tape }, None, m, out);
        self.deck.bring(self.shown().unwrap_or_default());
    }
    /// Another page wants its songs on a tape. If it has made this one before, that is taken out.
    fn made(&mut self, m: &Moment, out: &mut Vec<Intent>) {
        let Some(w) = self.wish.as_mut().filter(|_| self.shelf.known && self.takes.is_none()) else { return };
        if !core::mem::replace(&mut w.looked, true) {
            if let Some(c) = self.shelf.called(&w.title) {
                self.takes = Some((c.clone(), shelf::open(out, c)));
                return;
            }
        }
        let Some(w) = self.wish.take() else { return };
        self.new_one(Tape { title: w.title, color: w.color, ..Tape::default() }, m, out);
        if let Some(o) = &mut self.open {
            o.songs.put(m.model, false, &w.songs);
            o.songs.go_on();
            o.store.touched();
        }
    }
    /// The tape that lies on the upper screen
    fn shown(&self) -> Option<Shown> {
        let Some(o) = &self.open else { return self.above.clone() };
        let l = &o.songs.look;
        let mut s = Shown {
            title: l.title.clone(),
            date: l.date.clone(),
            to: l.to.clone(),
            kind: l.kind,
            color: l.color,
            side_b: o.side,
            songs: o.songs.count(false) + o.songs.count(true),
            whole: o.songs.seconds(false).saturating_add(o.songs.seconds(true)),
            long: o.songs.seconds(o.side).saturating_mul(1000),
            at: 0,
        };
        if let Some(t) = &self.typing {
            let text = t.editor.text();
            match t.field {
                Field::Title => s.title = text.into(),
                Field::To => s.to = text.into(),
                Field::Date => s.date = text.into(),
            }
        }
        if o.plays == Some(o.side) {
            s.at = o.heard;
        } else if o.over == Some(o.side) {
            s.at = s.long;
        }
        Some(s)
    }
    fn turn(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        let Some(o) = &mut self.open else { return };
        if songs::sides(o.songs.look.kind) == 1 || self.deck.turns() {
            return;
        }
        o.side = !o.side;
        o.inlay.turn();
        o.inlay.side.set(Some(o.side));
        let goes_on = o.over == Some(!o.side);
        self.noise.make(m, i, out, Sound::Paper);
        self.click(m, i, out, snd::RATTLE0, 0.7);
        if goes_on {
            self.play(m, i, out, None);
        }
    }
    /// The side that is up, from its beginning, from a song on, or a stop
    fn play(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, from: Option<usize>) {
        let Some(o) = &mut self.open else { return };
        if from.is_none() && o.plays == Some(o.side) && m.model.now().state != Playing::Nothing {
            out.push(Intent::Toggle);
        } else {
            let rows = o.songs.playable(o.side);
            let at = rows.iter().position(|r| r.0 >= from.unwrap_or(0));
            let Some(at) = at else { return };
            o.start(out, at, 0);
        }
        self.click(m, i, out, snd::DOWN, 1.0);
    }
    /// Winds the side to a place, in seconds, and plays from there.
    fn wind(&mut self, to: f32, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        let Some(o) = &mut self.open else { return };
        let (b, mut from, mut row) = (o.side, 0, 0);
        while let Some(t) = o.songs.track(b, row) {
            let secs = t.seconds.unwrap_or(0);
            if to < (from + secs) as f32 {
                break;
            }
            (from, row) = (from + secs, row + 1);
        }
        let rows = o.songs.playable(b);
        // behind the last song the tape is empty; one that is not there is passed over
        let Some(at) = rows.iter().position(|r| r.0 >= row).filter(|_| row < o.songs.count(b)) else { return };
        let ms = if rows[at].0 == row { ((to - from as f32) * 1000.0) as u32 } else { 0 };
        if o.plays == Some(b) && o.row(m.model, b) == Some(row) {
            out.push(Intent::Seek(ms));
        } else {
            o.start(out, at, ms);
        }
        self.click(m, i, out, snd::TAP, 0.8);
    }
    /// What the player does with this tape: whether it still plays, and whether a side is over
    fn listen(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        let Some(o) = &mut self.open else { return };
        let Some(b) = o.plays else { return };
        let now = m.model.now();
        let rows = o.songs.playable(b);
        let (id, ms) = o.last;
        let on = matches!(now.state, Playing::Yes | Playing::Loading);
        let here = rows.iter().any(|r| r.1 == now.id);
        let ended = !on && rows.last().is_some_and(|r| r.1 == id) && (now.id != id || now.ms + ENDS < ms) && {
            let long = m.model.info(id).ms;
            ms + ENDS >= long
        };
        if ended {
            (o.plays, o.over) = (None, Some(b));
            if o.side == b {
                self.deck.stop();
                self.click(m, i, out, snd::UP, 1.0);
            }
        } else if now.state == Playing::Nothing || id != 0 && !here && now.id != id && !Open::lies(m.model, &o.lying) {
            // somebody listens to something else
            o.plays = None;
        } else if now.state != Playing::Loading {
            o.last = (now.id, now.ms);
            // a song that was pushed in between is not on the tape: that stands still meanwhile
            if let Some(r) = o.row(m.model, b).filter(|_| here) {
                o.heard = o.songs.before(b, r).saturating_mul(1000).saturating_add(now.ms);
            }
        }
    }
    fn write(&mut self, field: Field, m: &Moment) {
        let Some(o) = &self.open else { return };
        let l = &o.songs.look;
        let (text, limit) = match field {
            Field::Title => (&l.title, songs::TITLE_LIMIT),
            Field::To => (&l.to, songs::TO_LIMIT),
            Field::Date => (&l.date, songs::DATE_LIMIT),
        };
        let mut editor = Editor::new(limit);
        editor.set(text);
        editor.go_to(text.len(), false);
        let seen = editor.changes();
        self.typing = Some(Typing { field, editor, board: Board::new(kit::tongue(m)), seen, blink: 0 });
    }
    /// The keys go away, and what was written with them counts as one change.
    fn written(&mut self) {
        let (Some(t), Some(o)) = (self.typing.take(), &mut self.open) else { return };
        let text = t.editor.text().trim().replace(['\n', '\r'], " ");
        let new = o.songs.change(|l| match t.field {
            Field::Title => l.title = text,
            Field::To => l.to = text,
            Field::Date => l.date = text,
        });
        if new {
            // whoever has written a title is done with it: that does not wait for more changes
            o.store.touched();
            o.store.now();
        }
    }
    fn slip(&mut self, s: Slip, from: Rect, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        let w = m.model.words();
        let Some(o) = &self.open else { return };
        let choices = match s {
            Slip::Song(r) => song_choices(o, r, w),
            Slip::More => more_choices(o, m, w),
        };
        let sheet = Sheet::new(from, choices);
        // the same two buttons put a song onto it again and again, instead of taking the last one back every other time
        self.sheet = Some((s, if s == Slip::More { sheet.begin(1) } else { sheet }));
        self.noise.make(m, i, out, Sound::Clip);
    }
    /// A choice of the slip over a song. False: the slip stays.
    fn song(&mut self, r: usize, n: usize, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        let w = m.model.words();
        let Some(o) = &mut self.open else { return };
        let mut row = r;
        match n {
            0 => return self.play(m, i, out, Some(r)),
            1 => o.songs.across(o.side, r),
            2 if r > 0 => row = r - 1,
            3 if r + 1 < o.songs.count(o.side) => row = r + 1,
            4 => o.songs.remove(o.side, r),
            _ => {}
        }
        if row != r {
            o.songs.shift(o.side, r, row);
            o.inlay.go(m, &o.songs, o.side, Some(row));
        } else {
            o.inlay.go(m, &o.songs, o.side, o.inlay.row.filter(|_| false));
        }
        if let Some((s, sheet)) = &mut self.sheet {
            if matches!(n, 2 | 3) {
                *s = Slip::Song(row);
                sheet.choices = song_choices(o, row, w);
                sheet.stay();
            }
        }
        o.store.touched();
        self.noise.make(m, i, out, Sound::Paper);
    }
    fn more(&mut self, n: usize, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        let w = m.model.words();
        let Some(o) = &mut self.open else { return };
        let mut stays = false;
        match n {
            0 => {
                o.songs.undo();
                o.side &= songs::sides(o.songs.look.kind) == 2;
                o.inlay.side.set(Some(o.side));
                o.inlay.go(m, &o.songs, o.side, None);
                stays = true;
            }
            1 => {
                let now = m.model.now();
                if now.state != Playing::Nothing {
                    o.songs.add(m.model, o.side, &[now.id]);
                }
            }
            2 => {
                let ids: Vec<u32> = queue(m.model);
                o.songs.add(m.model, o.side, &ids);
            }
            3 => return self.write(Field::Title, m),
            4 => return self.write(Field::To, m),
            5 => return self.write(Field::Date, m),
            6 => {
                let next = match o.songs.look.kind {
                    Kind::C60 => Kind::C90,
                    Kind::C90 => Kind::Cd80,
                    Kind::Cd80 => Kind::C60,
                };
                o.songs.set_kind(next);
                if songs::sides(next) == 1 && o.side {
                    o.side = false;
                    o.inlay.turn();
                    o.inlay.side.set(Some(false));
                }
                stays = true;
            }
            7 => {
                o.songs.change(|l| l.color = (l.color + 1) % 4);
                stays = true;
            }
            _ => return self.throw(m, i, out),
        }
        o.store.touched();
        if let Some((_, sheet)) = self.sheet.as_mut().filter(|_| stays) {
            sheet.choices = more_choices(o, m, w);
            sheet.stay();
        }
        self.noise.make(m, i, out, if n < 3 { Sound::Pencil } else { Sound::Paper });
    }
    /// The tape goes to the tin: the one on the desk or the chosen one in the pile. Those of the DSi stay where they are.
    fn throw(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        let chosen = if self.open.is_some() { None } else { self.shelf.case().cloned() };
        let late = chosen.as_ref().and_then(|c| self.is_late(c)).map(|n| self.late.remove(n));
        let mine = chosen.filter(|c| c.place == Drawer::Ctr).map(|c| {
            let title = self.shelf.tape().map_or(String::new(), |t| t.title.clone());
            Open::new(Tape { title, ..Tape::default() }, Some(&c), 0)
        });
        let Some(mut o) = self.open.take().or(late).or(mine) else { return };
        o.rest();
        // what was changed a moment ago goes with it, and what the card refuses is tried again
        o.thrown = o.store.throw(&o.songs.look.title);
        if o.thrown {
            self.late.push(o);
            self.pile_up();
        }
        self.noise.make(m, i, out, Sound::Paper);
    }
    /// The one of this case is not on the card yet.
    fn is_late(&self, c: &Case) -> Option<usize> {
        self.late.iter().position(|o| !o.thrown && o.case() == *c)
    }
    /// Tapes that were put away and that the card has not taken yet lie in the pile as they are, until it has.
    fn settle(&mut self, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut new = false;
        for o in &mut self.late {
            let (songs, side) = (&o.songs, o.side);
            new |= o.store.step(i.dt, out, || songs.tape(side));
            if o.file(&mut self.shelf) && self.shelf.case() == Some(&o.was) {
                out.push(Intent::Keep(page::MIX, o.was.name.clone().into_bytes()));
            }
        }
        let n = self.late.len();
        self.late.retain(|o| o.store.unsaved());
        if n != self.late.len() {
            self.shelf.look(out);
        } else if new {
            self.pile_up();
        }
        new
    }
    /// The card only knows what has been written: the pile gets what is not on it yet, and loses what is being thrown away.
    fn pile_up(&mut self) {
        for o in &self.late {
            match o.thrown {
                true => [&o.was, &o.case()].iter().for_each(|c| self.shelf.remove(c)),
                false => self.shelf.lay(&o.case(), o.songs.tape(o.side), o.store.off()),
            }
        }
    }
    /// The paper is folded and put away.
    fn put_away(&mut self) {
        self.away = true;
        if let Some(o) = &mut self.open {
            o.store.leave();
        }
    }
    fn gone(&mut self, out: &mut Vec<Intent>) {
        if !self.away {
            return;
        }
        if let Some(o) = self.open.as_ref().filter(|o| !o.store.is_gone()) {
            // it could not be saved, and stays once to show that
            self.away = o.store.leaves();
            return;
        }
        let shown = self.shown();
        self.away = false;
        let Some(mut o) = self.open.take() else {
            self.back = true;
            return;
        };
        o.rest();
        let late = o.store.unsaved();
        // one that nothing was put on is gone
        let is = o.store.name.is_some() || late;
        self.above = shown.filter(|_| is);
        self.back = self.through || !is && self.shelf.count() == 0;
        if is {
            // it lies there at once as it is, whatever the card has to do
            o.file(&mut self.shelf);
            self.shelf.lay(&o.was, o.songs.tape(o.side), o.store.off());
            self.shelf.choose_named(&o.was.name);
        }
        if let Some(name) = o.store.name.clone() {
            out.push(Intent::Keep(page::MIX, name.into_bytes()));
        }
        if late {
            self.late.push(o);
        } else {
            self.shelf.look(out);
        }
    }
    /// What the hand does while the pile lies there
    fn pile(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let shelf = &self.shelf;
        let some = shelf.chosen.is_some();
        let hit = |p: (f32, f32)| {
            let all = [(Thing::New, NEW), (Thing::Take, TAKE), (Thing::Throw, THROW)];
            let on = all.into_iter().find(|b| b.1.has(p.0, p.1) && (some || b.0 == Thing::New)).map(|b| b.0);
            on.or_else(|| shelf.hit(p).map(Thing::Back))
        };
        let did = self.press.step(&self.hand.finger, hit);
        let pushes = self.hand.finger.far > 5.0;
        let moves = self.shelf.step(m.dt, &self.hand.finger);
        let keys = &self.hand.keys;
        let by = keys.again.has(Keys::DOWN) as isize - keys.again.has(Keys::UP) as isize;
        if by != 0 {
            let was = self.shelf.chosen;
            self.shelf.go(by);
            if was != self.shelf.chosen {
                self.click(m, i, out, snd::TAP, 0.5);
            }
        }
        let down = self.hand.keys.down;
        let mut act = match did {
            kit::Did::Down(Thing::New | Thing::Take | Thing::Throw) => {
                self.noise.make(m, i, out, Sound::Rubber);
                None
            }
            kit::Did::Tap(Thing::Back(_)) if pushes => None,
            kit::Did::Tap(t) => Some(t),
            _ => None,
        };
        for (k, t) in [(Keys::A, Thing::Take), (Keys::X, Thing::New)] {
            if down.has(k) && act.is_none() {
                self.press.push(t);
                act = Some(t);
            }
        }
        match act {
            Some(Thing::New) => self.blank(m, out),
            Some(Thing::Back(n)) if self.shelf.chosen != Some(n) => {
                self.shelf.choose(n);
                self.click(m, i, out, snd::TAP, 0.5);
            }
            Some(Thing::Back(_) | Thing::Take) => {
                let case = self.shelf.case().cloned();
                if let Some(n) = case.as_ref().and_then(|c| self.is_late(c)) {
                    // it is still in the hand
                    let mut o = self.late.remove(n);
                    o.store.stay();
                    self.open = Some(o);
                    self.noise.make(m, i, out, Sound::Paper);
                } else if let Some(c) = case.filter(|_| self.takes.is_none() && !self.shelf.broken()) {
                    let tape = shelf::open(out, &c);
                    self.takes = Some((c, tape));
                }
            }
            Some(Thing::Throw) => self.throw(m, i, out),
            _ => {}
        }
        self.away |= down.has(Keys::B);
        moves
    }
    /// What the hand does with the paper
    fn paper(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some(o) = &mut self.open else { return false };
        let some = !o.songs.playable(o.side).is_empty();
        let hit = |p: (f32, f32)| {
            let all = [(Thing::Add, ADD), (Thing::Play, PLAY), (Thing::More, MORE)];
            let on = all.into_iter().find(|b| b.1.has(p.0, p.1) && (some || b.0 != Thing::Play)).map(|b| b.0);
            on.or_else(|| match o.inlay.hit(m, &o.songs, o.side, p) {
                Touched::Side(b) => Some(Thing::Side(b)),
                Touched::Row(r) => Some(Thing::Song(r)),
                Touched::Band => some.then_some(Thing::Band),
                Touched::Nothing => None,
            })
        };
        let did = self.press.step(&self.hand.finger, hit);
        let plays = o.row(m.model, o.side).filter(|_| o.plays == Some(o.side));
        let (moved, moves) = o.inlay.step(m, &self.hand.finger, &o.songs, o.side, plays);
        let pushes = self.hand.finger.far > 5.0;
        let mut sound = None;
        match moved {
            Did::Nothing => {}
            Did::Lifted => {
                self.press.forget();
                o.inlay.row = None;
                sound = Some(Sound::Paper);
            }
            Did::Laid { from, to } => {
                if from != to {
                    o.songs.shift(o.side, from, to);
                    o.store.touched();
                }
                sound = Some(Sound::Paper);
            }
            Did::Across(r) => {
                o.songs.across(o.side, r);
                o.store.touched();
                sound = Some(Sound::Paper);
            }
        }
        if let Some(s) = sound {
            self.noise.make(m, i, out, s);
        }
        let f = &self.hand.finger;
        // however long it takes to find the place; whoever draws the pen far away from the tape has changed his mind
        self.winds =
            (self.winds || did == kit::Did::Down(Thing::Band)) && f.at.1 > inlay::LIST.y + inlay::LIST.h - 24.0;
        let winds = self.winds && f.phase == Phase::Up;
        self.winds &= f.phase != Phase::Up && f.phase != Phase::None;
        let mut act = match did {
            _ if winds => Some(Thing::Band),
            kit::Did::Down(Thing::Add | Thing::Play | Thing::More) => {
                self.noise.make(m, i, out, Sound::Rubber);
                None
            }
            kit::Did::Tap(Thing::Song(_)) if pushes => None,
            kit::Did::Tap(Thing::Band) => None,
            kit::Did::Tap(t) if moved == Did::Nothing => Some(t),
            _ => None,
        };
        let k = &self.hand.keys;
        let row = o.inlay.row;
        let n = o.songs.count(o.side);
        if k.again.has(Keys::DOWN | Keys::UP) && n > 0 && !o.inlay.lifts() {
            let to = match row {
                None => 0,
                Some(r) if k.again.has(Keys::DOWN) => (r + 1).min(n - 1),
                Some(r) => r.saturating_sub(1),
            };
            o.inlay.go(m, &o.songs, o.side, Some(to));
            self.noise.make(m, i, out, Sound::Pencil);
        }
        let k = self.hand.keys.down;
        if k.has(Keys::LEFT | Keys::RIGHT) {
            act = Some(Thing::Side(k.has(Keys::RIGHT)));
        } else if k.has(Keys::A) {
            self.press.push(Thing::Play);
            act = Some(row.map_or(Thing::Play, Thing::Song));
        } else if k.has(Keys::Y) {
            self.press.push(Thing::More);
            act = Some(Thing::More);
        } else if k.has(Keys::X) {
            self.write(Field::Title, m);
            self.noise.make(m, i, out, Sound::Paper);
        }
        let Some(o) = &mut self.open else { return moves };
        match act {
            Some(Thing::Side(b)) if b != o.side => self.turn(m, i, out),
            Some(Thing::Song(r)) => {
                let h = inlay::high(m);
                let y = inlay::LIST.y + r as f32 * h - o.inlay.roll.at;
                self.slip(Slip::Song(r), Rect::new(60.0, y, 160.0, h), m, i, out);
            }
            Some(Thing::Add) => self.want = Some(Want::Songs),
            Some(Thing::Play) => self.play(m, i, out, None),
            Some(Thing::Band) => {
                let to = inlay::second(o.songs.look.kind, self.hand.finger.at.0);
                self.wind(to, m, i, out);
            }
            Some(Thing::More) => self.slip(Slip::More, MORE, m, i, out),
            _ => {}
        }
        if k.has(Keys::B) {
            self.put_away();
        }
        moves
    }
    fn type_(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some(t) = &mut self.typing else { return false };
        let done = |(x, y): (f32, f32)| DONE.has(x, y).then_some(Thing::Done);
        let did = self.press.step(&self.hand.finger, done);
        let mut draw = t.board.step(m, i, &self.hand, &mut self.noise, out, &mut t.editor);
        let line = t.editor.text().contains('\n');
        if line {
            let text = t.editor.text().replace('\n', "");
            t.editor.set(&text);
        }
        let was = t.blink;
        t.blink = t.blink.wrapping_add(i.dt);
        let blink = was / 500 != t.blink / 500;
        if core::mem::replace(&mut t.seen, t.editor.changes()) != t.editor.changes() {
            t.blink = 0;
            draw = true;
        }
        if did == kit::Did::Down(Thing::Done) {
            self.noise.make(m, i, out, Sound::Rubber);
        }
        if line || did == kit::Did::Tap(Thing::Done) || self.hand.keys.down.has(Keys::B | Keys::X) {
            self.written();
            self.noise.make(m, i, out, Sound::Pencil);
            return true;
        }
        draw | blink
    }
    fn draw_typing(p: &mut Pen, t: &mut Typing, off: f32, feel: kit::Feel) {
        let at = SLIP.moved(0.0, -off);
        kit::paper(p, at, kit::Stock::White, kit::Ruling::Plain, 0.0);
        let name = match t.field {
            Field::Title => p.tr("제목", "Title"),
            // tr: on a mixtape: the person it is for
            Field::To => p.tr("받는 사람", "For"),
            Field::Date => p.tr("날짜", "Date"),
        };
        p.t.draw(p.l, Font::Small, at.x + 8.0, at.y + 3.0, kit::FAINT, name);
        p.l.rect(Rect::new(at.x + 8.0, at.y + 40.0, at.w - 16.0, 1.0), kit::FAINT.fade(0.5), 0.0);
        let text = t.editor.text();
        let mut from = 0;
        let wide = |p: &Pen, s: &str| p.t.width(Font::Pen, s) as f32;
        // the end of what is typed is seen
        while wide(p, &text[from..t.editor.at().max(from)]) > at.w - 26.0 {
            from += text[from..].chars().next().map_or(1, char::len_utf8);
        }
        let y = at.y + 18.0;
        let shown = kit::fitting(p.t, Font::Pen, &text[from..], at.w - 18.0);
        p.t.draw(p.l, Font::Pen, at.x + 10.0, y, kit::BLUE, &shown);
        if t.blink / 500 % 2 == 0 {
            let (x, left) = p.t.place(Font::Pen, &text[from..], t.editor.at().saturating_sub(from));
            let x = at.x + x as f32 + if left { 9.0 } else { 11.0 };
            p.l.rect(Rect::new(x, y + 2.0, 1.0, 18.0), kit::INK, 0.0);
        }
        // tr: key: ends the writing
        let name = p.tr("완료", "Done");
        kit::button(p, DONE.moved(0.0, -off), name, feel);
        t.board.draw(p);
    }
}
fn queue(m: &dyn Model) -> Vec<u32> {
    let song = |i| match m.row(Lists::Queue, i)?.kind {
        Row::Song(id) => Some(id),
        _ => None,
    };
    (0..m.rows(Lists::Queue)).filter_map(song).take(songs::MOST).collect()
}
fn song_choices(o: &Open, r: usize, w: &Words) -> Vec<Choice> {
    let tr = |a, b| w.tr(a, b);
    let other = if o.side { tr("A면으로", "To side A") } else { tr("B면으로", "To side B") };
    vec![
        Choice::new(tr("여기부터 재생", "Play from here"))
            .off(!matches!(o.songs.place(o.side, r), songs::Place::Here(_))),
        Choice::new(other).off(songs::sides(o.songs.look.kind) == 1),
        Choice::new(tr("위로", "Up")).off(r == 0),
        Choice::new(tr("아래로", "Down")).off(r + 1 >= o.songs.count(o.side)),
        // tr: takes the song off the tape
        Choice::new(tr("빼기", "Remove")),
    ]
}
fn more_choices(o: &Open, m: &Moment, w: &Words) -> Vec<Choice> {
    let tr = |a, b| w.tr(a, b);
    let l = &o.songs.look;
    let kind = match l.kind {
        Kind::C60 => tr("60분", "60 min"),
        Kind::C90 => tr("90분", "90 min"),
        Kind::Cd80 => tr("CD 80분", "CD 80 min"),
    };
    // tr(Wine): a dark red. The colors of a tape
    let colour = [tr("빨강", "Red"), tr("파랑", "Blue"), tr("분홍", "Pink"), tr("자주", "Wine")][l.color as usize % 4];
    vec![
        Choice::new(tr("되돌리기", "Undo")).off(!o.songs.can_undo()),
        // tr: the song that is playing goes onto the tape
        Choice::new(tr("지금 듣는 곡 넣기", "Add this song")).off(m.model.now().state == Playing::Nothing),
        Choice::new(tr("대기열 모두 넣기", "Add the whole queue")).off(m.model.rows(Lists::Queue) == 0),
        Choice::new(tr("제목 쓰기", "Write a title")),
        Choice::new(tr("받는 사람", "For")),
        Choice::new(tr("날짜", "Date")),
        Choice::new(tr("길이", "Length")).value(kind),
        Choice::new(tr("색", "Color")).value(colour),
        Choice::new(tr("버리기", "Throw away")),
    ]
}
impl Toy for Mix {
    fn group(&self) -> u16 {
        groups::MIX
    }
    fn also(&self) -> &'static [u16] {
        kit::ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut draw = !self.begun;
        if !core::mem::replace(&mut self.begun, true) {
            left(|l| self.late.append(l));
            for o in &mut self.late {
                self.laid += 1;
                (o.number, o.was) = (self.laid, Case::nameless(self.laid));
            }
            self.hand.ignore(i.now);
            self.shelf.look(out);
        }
        self.hand.step(i);
        let knows = self.open.is_some() || self.shelf.known;
        if let Some(ids) = self.brought.take_if(|_| knows) {
            let blank = self.open.is_none();
            self.through = blank;
            if blank {
                self.blank(m, out);
            }
            if let Some(o) = &mut self.open {
                o.songs.add(m.model, o.side, &ids);
                if blank {
                    o.songs.go_on();
                }
                o.store.touched();
                let end = o.inlay.end(m, o.songs.count(o.side));
                o.inlay.roll.see(end, end + 1.0, 1.0, end);
            }
            draw = true;
        }
        let wanted = String::from_utf8_lossy(m.model.kept(page::MIX)).into_owned();
        let knew = self.shelf.known;
        if self.shelf.card(i.dt, &wanted, out) {
            draw = true;
            self.pile_up();
            // nothing was made yet: a new one lies there
            let wanted = self.brought.is_some() || self.wish.is_some();
            if !knew && self.shelf.count() == 0 && self.open.is_none() && !self.shelf.failed && !wanted {
                self.blank(m, out);
                self.paper = 1.0;
            }
        }
        if let Some((case, tape)) = self.takes.as_ref().and_then(|(c, a)| Some((c.clone(), a.take()?))) {
            self.takes = None;
            let wish = self.wish.as_ref();
            let right = |t: &Tape| wish.is_none_or(|w| songs::holds(t, m.model, &case.folder(), &w.songs));
            if let Some(t) = tape.ok().filter(right) {
                self.lay(t, Some(&case), m, out);
                self.wish = None;
                self.noise.make(m, i, out, Sound::Paper);
            }
            draw = true;
        }
        self.made(m, out);
        draw |= self.settle(i, out);
        if let Some((slip, s)) = &mut self.sheet {
            let slip = *slip;
            match s.step(m.dt, &self.hand) {
                Picked::Gone => self.sheet = None,
                Picked::One(n) => match slip {
                    Slip::Song(r) => self.song(r, n, m, i, out),
                    Slip::More => self.more(n, m, i, out),
                },
                Picked::Nothing => {}
            }
            draw |= self.sheet.as_ref().is_none_or(|s| s.1.moves()) | self.bar.waits(m);
            if let Some(o) = &mut self.open {
                let plays = o.row(m.model, o.side).filter(|_| o.plays == Some(o.side));
                draw |= o.inlay.step(m, &Hand::default().finger, &o.songs, o.side, plays).1;
            }
        } else if self.typing.is_some() {
            draw |= self.type_(m, i, out) | self.bar.waits(m);
        } else {
            draw |= if self.open.is_some() { self.paper(m, i, out) } else { self.pile(m, i, out) };
            draw |= self.bar.step(m, &self.hand, out);
            if core::mem::take(&mut self.bar.back) {
                self.put_away();
            }
            draw |= self.hand.finger.phase == Phase::Down || self.hand.keys.down != Keys(0);
        }
        self.listen(m, i, out);
        if let Some(o) = &mut self.open {
            draw |= o.songs.find(m.model, &o.folder);
            draw |= o.measure(m.model, out);
            draw |= core::mem::replace(&mut o.seen, o.songs.changes()) != o.songs.changes();
            if !o.known {
                o.recognise(m.model);
            }
            o.relist(m.model, out);
            let (songs, side) = (&o.songs, o.side);
            draw |= o.store.step(i.dt, out, || songs.tape(side));
        } else if let Some(t) = self.shelf.tape() {
            let (secs, whole) = (t.time(false).0, t.time(false).0.saturating_add(t.time(true).0));
            let s = Shown {
                title: t.title.clone(),
                date: t.date.clone(),
                to: songs::to_of(t).into(),
                kind: t.kind,
                color: t.color,
                side_b: false,
                songs: t.tracks.len(),
                whole: if t.kind == Kind::Cd80 { secs } else { whole },
                long: secs.saturating_mul(1000),
                at: 0,
            };
            if self.above.as_ref() != Some(&s) {
                if self.above.is_some() || self.paper == 0.0 {
                    self.deck.bring(s.clone());
                }
                self.above = Some(s);
            }
        } else if self.shelf.known && (self.shelf.count() == 0 || self.shelf.broken()) {
            self.above = None;
        }
        self.gone(out);
        if let Some(s) = self.shown() {
            draw |= self.deck.step(m.dt, s);
        }
        draw |= kit::toward(&mut self.paper, self.open.is_some() as u8 as f32, m.dt, OPENS);
        draw |= kit::toward(&mut self.keys, self.typing.is_some() as u8 as f32, m.dt, 0.16);
        draw | self.press.moves(m.dt)
    }
    fn rest(&self) -> u32 {
        let stores = self.open.iter().chain(&self.late).map(|o| o.store.rest());
        let seeks = self.open.iter().filter(|o| !o.songs.is_through()).map(|_| 0);
        // the cursor
        let cursor = self.typing.iter().map(|t| 500 - t.blink % 500);
        stores.chain(seeks).chain(cursor).chain([self.shelf.rest(), self.bar.rest()]).min().unwrap_or(u32::MAX)
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        if self.open.is_some() || self.above.is_some() {
            self.deck.draw(p);
        } else {
            kit::mat(p, Side::Top);
        }
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        kit::mat(p, Side::Bottom);
        if self.open.is_none() && self.shelf.known {
            self.shelf.draw(p, self.press.held().and_then(|t| if let Thing::Back(n) = t { Some(n) } else { None }));
            let some = self.shelf.chosen.is_some();
            // tr(Take out): key: takes the tape out of the player
            let (a, b, c) = (p.tr("새 테이프", "New tape"), p.tr("꺼내기", "Eject"), p.tr("버리기", "Throw away"));
            kit::button(p, NEW, a, self.press.feel(Thing::New));
            let mine = self.shelf.case().is_some_and(|c| c.place == Drawer::Ctr);
            if some {
                let feel = self.press.feel(Thing::Take);
                kit::button(p, TAKE, b, kit::Feel { off: self.shelf.broken(), ..feel });
                let feel = self.press.feel(Thing::Throw);
                kit::button(p, THROW, c, kit::Feel { off: !mine, ..feel });
            }
            if self.shelf.failed {
                let s = p.tr("카드를 읽을 수 없음", "Can't read the card");
                let r = Rect::new(60.0, 70.0, 200.0, 26.0);
                kit::paper(p, r, kit::Stock::White, kit::Ruling::Plain, 0.0);
                p.t.label(p.l, Font::Body, r, Align::Middle, kit::RED, s);
            }
        }
        if let Some(o) = &self.open {
            // it comes up from the hand
            let off = libm::roundf((1.0 - kit::ease(self.paper)) * 190.0);
            let playing = o.plays == Some(o.side);
            // under the pen it shows where the tape would be wound to
            let now = match self.winds {
                true => Some(inlay::second(o.songs.look.kind, self.hand.finger.at.0)),
                false => playing.then_some(o.heard as f32 / 1000.0),
            };
            o.inlay.draw(p, &o.songs, o.side, now, o.store.off(), off);
            let runs = playing && matches!(m.model.now().state, Playing::Yes | Playing::Loading);
            let names = [
                (Thing::Add, ADD, p.tr("곡 넣기", "Add songs")),
                (Thing::Play, PLAY, if runs { p.tr("멈춤", "Pause") } else { p.tr("틀기", "Play") }),
                // tr: key: opens more choices; very short
                (Thing::More, MORE, p.tr("더", "More")),
            ];
            let none = o.songs.playable(o.side).is_empty();
            for (t, at, name) in names {
                let feel = kit::Feel { off: none && t == Thing::Play, ..self.press.feel(t) };
                kit::button(p, at.moved(0.0, off), name, feel);
            }
        }
        if let Some(t) = &mut self.typing {
            kit::mat(p, Side::Bottom);
            let off = libm::roundf((1.0 - kit::ease(self.keys)) * 50.0);
            Self::draw_typing(p, t, off, self.press.feel(Thing::Done));
        }
        self.bar.draw(p);
        if let Some((_, s)) = &mut self.sheet {
            s.draw(p);
        }
    }
    fn wants(&mut self) -> Option<Want> {
        self.want.take()
    }
    fn given(&mut self, g: Given) {
        match g {
            Given::Songs(ids) => self.brought = Some(ids),
            Given::Tape { title, color, songs } => {
                (self.wish, self.through) = (Some(Wish { title, color, songs, looked: false }), true);
            }
            _ => {}
        }
    }
    fn back(&self) -> bool {
        self.back
    }
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        self.written();
        if let Some(o) = &mut self.open {
            o.store.now();
            let (songs, side) = (&o.songs, o.side);
            o.store.step(0, out, || songs.tape(side));
        }
    }
    fn unsaved(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.store.unsaved()) || !self.late.is_empty()
    }
    fn leave(&mut self, _: &mut Vec<Intent>) {
        self.shelf.leave();
        self.open.iter_mut().for_each(Open::rest);
        self.late.extend(self.open.take().filter(|o| o.store.unsaved()));
        left(|l| l.append(&mut self.late));
        self.takes.take().iter().for_each(|t| t.1.stop());
    }
}
