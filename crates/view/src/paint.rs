// SPDX-License-Identifier: MIT
//! Hands everything that is to be seen to the theme, in the order in which it lies on each other.
use crate::{
    art, keys,
    kit::{self, MARKS},
    model::{Kind, Model, Playing, Row, Setting, Shelf},
    scene::Moment,
    screens::{
        both_buttons,
        dial::{self, Dial},
        leaf,
        tone::{self, Meter},
        wheel::{self, MIDDLE, ROWS},
        Above, Rows, Screens, Thing, EDGE, GLASS, LEVEL, MINUTES, OUT, PARTS,
    },
    sheets::{self, Kind as Sheets, Line},
    skin::{self, at, Feel, Page, Pen, Push, Sign},
    words::{self, Short, Words, FORMATS},
};
use alloc::{format, string::String, vec::Vec};
use core::fmt::Write;
use ft_draw::{Align, Blend, Font, List, Rect, Rgba, Type, Vtx};
use ft_text::turn;

/// Middle of the ten bands
const NAMES: [&str; 10] = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
/// Answers on the upper screen
const ANSWERS: u32 = 6;
/// Under the small player: grounds have a place for its cover and one for its button
const FOOT: Rect = Rect::new(0.0, 201.0, 320.0, 39.0);
/// Left and right edge of the upper screen added up
const UPPER: f32 = 400.0;
/// The time and the title lie above, the line for the place in the song below: on the play page, in the small player
const ABOVE_LINE: [f32; 2] = [50.0, 225.0];

/// These sheets are opaque inside the rim after the first quarter. Shop unfolds from a different edge.
/// Keep the whole foot in the last strip so it can still change sides in one piece.
fn around_sheet(group: u16, at: Rect, from: Rect, t: f32, rtl: bool) -> Option<[Rect; 4]> {
    use art::*;
    if t < 0.25
        || (group == SHOP && t < 1.0)
        || !matches!(
            group,
            SHOP | BOOK | FOLDER | ORBIT | BERRY | SODA | MATTE | PULSE | STRIDE | ION | POP | PRISM | TUBE | CLEAR
        )
    {
        return None;
    }
    let r = kit::unfold(at, from, t).inset(8.);
    // Book's fabric has fixed, uneven seams. Retain the same patches behind a menu on either side.
    let r = if group == BOOK {
        kit::both(r, r.turned(GLASS))
    } else if rtl {
        r.turned(GLASS)
    } else {
        r
    };
    let r = kit::both(r, Rect::new(0., 0., GLASS, FOOT.y));
    if r.h < 16. || r.w < 16. {
        return None;
    }
    let (x, y) = (r.x + r.w, r.y + r.h);
    Some([
        Rect::new(0., 0., GLASS, r.y),
        Rect::new(0., r.y, r.x, r.h),
        Rect::new(x, r.y, GLASS - x, r.h),
        Rect::new(0., y, GLASS, 240. - y),
    ])
}

/// Keep the lettering behind the moving rim as the paper opens from either end.
fn sheet_clip(at: Rect, from: Rect, t: f32) -> Rect {
    let r = kit::unfold(at, from, t);
    if r.h >= at.h {
        return r;
    }
    let rim = EDGE.min(r.h);
    Rect { y: if r.y > at.y { r.y + rim } else { r.y }, h: r.h - rim, ..r }
}

/// Keep the action at the end of the row, inside the part already uncovered.
fn revealed(row: Rect, edge: f32) -> Rect {
    let w = (row.x + row.w - edge).clamp(0.0, OUT);
    Rect { x: row.x + row.w - w, w, ..row }
}

/// Name and note above a list
fn title(m: &dyn Model, rows: &Rows, w: &'static Words) -> (String, String) {
    let s = rows.shelf;
    let (name, _, ms) = m.title(s);
    let n = rows.len(m) - rows.ups();
    let name = match s {
        Shelf::Queue => w.queue,
        Shelf::Genre(_) if name.is_empty() => w.no_genre,
        _ if name.is_empty() => w.kinds[sheets::shelf_kind(s)],
        _ => name,
    };
    let note = match (s, m.status().scan) {
        // the page below says how far the reading has come
        (Shelf::Queue | Shelf::Found | Shelf::Stars | Shelf::Recent | Shelf::Lists, Some(scan)) if n == 0 => {
            w.reading(scan)
        }
        // what is missing stands in the middle of the page
        _ if n == 0 => String::new(),
        // nobody has looked into its songs yet: how many there are stands above on the label
        (Shelf::Album(_), Some(scan)) if ms == 0 => w.reading(scan),
        (Shelf::Album(_) | Shelf::Artist(_) | Shelf::Genre(_) | Shelf::List(_), _) => w.about(n, ms),
        (_, Some(scan)) => w.reading(scan),
        (Shelf::Artists | Shelf::Genres | Shelf::Lists, _) => format!("{}", w.count(n)),
        // folders show their numbers in their rows
        (Shelf::Folder(_), _) => String::new(),
        (Shelf::Queue, _) => {
            let heard = m.find(s, Kind::Song(m.now().id)).unwrap_or(0);
            w.about(n - heard.min(n), ms)
        }
        _ => w.about(n, ms),
    };
    (name.into(), note)
}
/// What stands where a list has no rows
fn nothing(m: &dyn Model, s: Shelf, w: &'static Words) -> (&'static str, String) {
    match (s, m.status().scan) {
        (Shelf::Queue, _) => (w.no_queue, String::new()),
        (Shelf::Found, _) => (w.no_answer, m.typed().into()),
        (Shelf::Stars, _) => (w.no_stars, String::new()),
        (Shelf::Recent, _) => (w.no_recent, String::new()),
        (Shelf::Lists, _) => (w.no_lists, String::new()),
        (Shelf::List(_), _) => (w.empty_list, String::new()),
        (_, Some(scan)) => (w.reading, words::so_far(scan, w)),
        (Shelf::Folder(_), _) if m.up(s).is_some() => (w.bare, String::new()),
        _ => (w.no_music, FORMATS.into()),
    }
}

/// How far the status reaches from the left, and where its signs at the right begin: what `Theme::status` drew at the upper edge
fn corner(status: &[Vtx]) -> (f32, f32) {
    let (mut left, mut right) = (0, 400);
    for piece in status.as_chunks::<3>().0.iter().filter(|c| c[0].y < 28 * 16) {
        let x = piece.map(|v| v.x >> 4);
        let from = x[0].min(x[1]).min(x[2]);
        if from < 212 {
            // the scan of the card speaks at the left
            left = left.max(x[0].max(x[1]).max(x[2]) + 1);
        } else {
            right = right.min(from);
        }
    }
    (left as f32, right as f32)
}
/// Words on buttons in one row, for `Type::beside`
fn beside(words: &[(&'static str, Rect)]) -> [(&'static str, f32); 4] {
    let mut all = [("", 0.0); 4];
    all.iter_mut().zip(words).for_each(|(to, w)| *to = (w.0, w.1.w));
    all
}
impl Screens {
    /// The words on the screens. While songs are chosen for a page of the drawer, buttons say so.
    fn names(&self, m: &dyn Model) -> &'static Words {
        let w = Self::words(m);
        if self.asked.is_some() {
            words::giving(w)
        } else {
            w
        }
    }
    fn pen<'a>(&self, w: &'a Moment<'a>, l: &'a mut List, t: &'a mut Type) -> Pen<'a> {
        t.large = Self::large(w.model);
        let shelf = self.rows(w.model).shelf;
        Pen {
            list: l,
            letters: t,
            words: self.names(w.model),
            m: w,
            large: Self::large(w.model),
            // a list that is being changed looks like the queue
            page: if self.edits(w.model) { Page::Queue } else { self.page },
            shelf,
            index: 0,
            run: 0.0,
            clip: None,
            end: None,
            naming: self.naming.is_some(),
            keys: self.keyboard.face(),
            twin: ("", 0),
            wait: kit::STILL,
        }
    }
    /// The upper screen without what comes and goes over it. `line`: how long ago the line that is sung began, 0 to 1.
    /// Returns for how many seconds it stays as it is.
    pub fn paint_top(&mut self, w: &Moment, l: &mut List, t: &mut Type, line: f32) -> f32 {
        let m = w.model;
        let hides = self.hidden(m);
        if hides >= 1.0 {
            self.paint_carry(w, l, t, false);
            return kit::STILL;
        }
        let mut p = self.pen(w, l, t);
        match self.above() {
            Above::Scene => {
                let sung = Self::sung(m).filter(|_| self.page == Page::Lyrics);
                let picture = self.page == Page::Lyrics && m.graphics().is_some();
                self.theme.sings(picture || sung.is_some());
                let note = if self.page == Page::Play { self.stuck.covers(m, self.theme.group()) } else { None };
                if picture {
                    // The bare wall of the cover page keeps the edges clear of song lettering.
                    let dress = self.theme.dress();
                    let (width, height) = dress.room.size();
                    p.list.blend(Blend::Solid);
                    p.list.sprite(
                        &dress.room,
                        (400.0 - width) / 2.0,
                        (240.0 - height) / 2.0,
                        Rgba::WHITE,
                        dress.room_z,
                    );
                    p.list.blend(Blend::Alpha);
                    p.list.nine(&dress.label, Rect::new(43.0, 19.0, 314.0, 221.0), Rgba::WHITE, 0.0);
                    crate::cdg::draw(p.list);
                } else {
                    self.theme.scene().draw_under(w, p.list, p.letters, note);
                }
                if let Some(i) = sung.filter(|_| !picture) {
                    let text = |i: Option<usize>| i.and_then(|i| m.lyrics()?.get(i)).map_or("", |l| l.text.as_str());
                    // of the neighbours one language is enough
                    let one = |i| text(i).split('\n').next().unwrap_or("");
                    self.theme.lyrics(&mut p, [one(i.checked_sub(1)), text(Some(i)), one(Some(i + 1))], line);
                }
            }
            Above::Spectrum => {
                let Meter { wave, bands, peaks, levels, .. } = &self.meter;
                let group = self.theme.group();
                if m.setting(Setting::Upper) == 3 && art::records::panel(group, true).is_some() {
                    crate::instrument::history(&mut p, group, &wave[0], &wave[1], *levels);
                } else {
                    self.theme.spectrum(&mut p, at::SPECTRUM, &wave[0], &wave[1], bands, peaks, *levels);
                }
            }
            Above::Cover => crate::mat::draw(&mut p, self.theme.group(), &self.sleeve, self.louder),
            Above::Wheel => self.paint_way(&mut p),
            Above::Boxes => {
                if self.theme.album_shelf(&mut p, &mut self.crates) {
                    p.wait = 0.0;
                }
            }
            Above::One => {
                let dress = self.theme.rack();
                let rows = self.rows(m);
                let moves = if rows.len(m) == rows.ups() {
                    // an empty box; the lower screen says what is missing
                    self.crates.draw_none(w, &dress, p.list, p.letters)
                } else {
                    let row = preview_row(m, &rows, p.words, self.roll().chosen);
                    let (name, note) = row.map_or(("", String::new()), |r| match r.kind {
                        Kind::Song(_) | Kind::Album(_) => (r.name, r.note.into()),
                        Kind::Folder(_) if r.count == 0 => (r.name, String::new()),
                        _ => (r.name, p.words.songs(r.count)),
                    });
                    let album = row.and_then(|r| album_of(m, r.kind));
                    let track = row.and_then(|r| match r.kind {
                        Kind::Song(i) => m.track_jacket(i),
                        _ => None,
                    });
                    self.crates.draw_one(w, &dress, album, track, name, &note, p.list, p.letters)
                };
                if moves {
                    p.wait = 0.0;
                }
            }
            Above::Answers => self.paint_answers(&mut p),
            Above::Toy if self.carry.is_none() && self.paint_out(w, p.list, p.letters, true) => return p.wait,
            Above::Drawer | Above::Toy if self.furnished(m) => self.drawer.top(w, p.list, p.letters),
            Above::Drawer | Above::Toy => self.theme.scene().draw(w, p.list, p.letters),
            Above::Saver => {
                if let Some(s) = &mut self.saver {
                    s.draw(w, self.theme.dress(), p.words, p.list, p.letters);
                }
                return p.wait;
            }
        }
        p.clip = None;
        p.list.clip(None);
        let (from, mut status) = (p.list.verts.len(), m.status());
        if self.louder {
            // the volume stands there for a moment
            status.scan = None;
        }
        if self.page == Page::Play && matches!(self.above(), Above::Scene | Above::Cover | Above::Spectrum) {
            self.stuck.draw(&mut p, self.theme.group(), self.above());
        }
        if self.above() != Above::Cover {
            self.theme.status(&mut p, &status);
            self.corner = corner(&p.list.verts[from..]);
        }
        if hides > 0.0 {
            self.paint_carry(w, p.list, p.letters, false);
        }
        p.wait
    }
    /// The list the wheel goes through, or how far it has turned in the song
    fn paint_way(&mut self, p: &mut Pen) {
        let (m, w) = (p.m.model, &self.wheel);
        let (total, first, now) = (w.len(m), w.first, self.now(m));
        let rows: Vec<_> = (first..total.min(first + ROWS)).filter_map(|i| w.row(m, p.words, i)).collect();
        let title = match w.shelf() {
            _ if w.seeks.is_some() => format!("{} / {}", &*words::time(now.ms), &*words::time(now.len_ms)),
            None => p.words.shelf.into(),
            Some(s) => match m.up(s).and_then(|up| m.row(up, m.find(up, wheel::kind_of(s)?)?)) {
                Some(row) => row.name.into(),
                None => p.words.kinds[sheets::shelf_kind(s)].into(),
            },
        };
        p.run = w.since;
        let (chosen, letter) = (w.chosen(), w.letter);
        p.turned(UPPER, |p| self.theme.wheel_list(p, &title, &rows, first, total, chosen, letter));
        p.run = 0.0;
        if let (true, Some(s)) = (rows.is_empty(), w.shelf()) {
            let d = self.theme.dress();
            let line = |y| Rect::new(64.0, y, 272.0, 20.0);
            let (name, note) = nothing(m, s, p.words);
            p.letters.draw_in(p.list, Font::Body, line(120.0), Align::Middle, d.ink, name);
            p.letters.draw_in(p.list, Font::Small, line(140.0), Align::Middle, d.note, &note);
        }
    }
    fn paint_answers(&mut self, p: &mut Pen) {
        let m = p.m.model;
        let total = m.rows(Shelf::Found);
        let query = ft_text::Query::new(m.typed());
        let first = first_answer(self.found.chosen, total);
        let rows: Vec<_> = (first..total.min(first + ANSWERS)).filter_map(|i| m.row(Shelf::Found, i)).collect();
        let rows: Vec<_> = rows.into_iter().map(|r| (r, query.place(r.name))).collect();
        (p.index, p.run) = (first, self.found.since);
        let chosen = (total > 0).then_some(self.found.chosen);
        p.turned(UPPER, |p| self.theme.answers(p, &rows, first, total, chosen));
    }

    /// The lower screen. `note`: something to say for a moment, and how far it is out.
    /// Returns for how many seconds it stays as it is.
    pub fn paint_bottom(&mut self, w: &Moment, l: &mut List, t: &mut Type, note: Option<(&str, f32)>) -> f32 {
        let m = w.model;
        let mut p = self.pen(w, l, t);
        let p = &mut p;
        let now = self.now(m);
        let hides = self.hidden(m);
        let out = self.above() == Above::Toy && self.carry.is_none() && self.paint_out(w, p.list, p.letters, false);
        if out || hides >= 1.0 {
            if !out {
                self.paint_carry(w, p.list, p.letters, true);
            }
            // no card, or a bell: that is said on every page
            if let Some((text, t)) = note {
                p.turned(GLASS, |p| self.theme.note(p, text, t));
            }
            return kit::STILL;
        }
        let drawer = self.page == Page::Drawer && self.furnished(m);
        if drawer {
            self.drawer.bottom(w, p.list, p.letters);
        } else {
            let rtl = p.words.tongue.from_right();
            let page = if self.play_wheel() {
                Page::Wheel
            } else if self.page == Page::Equalizer {
                Page::Settings
            } else {
                p.page
            };
            let mut from = p.list.cmds.len();
            if let Some(strips) =
                self.sheet.as_ref().and_then(|s| around_sheet(self.theme.group(), s.at, s.from, s.t, rtl))
            {
                for r in strips {
                    from = p.list.cmds.len();
                    p.list.clip(Some(r));
                    self.theme.ground(p, page);
                }
                p.list.clip(None);
            } else {
                self.theme.ground(p, page);
            }
            if rtl && self.page != Page::Play {
                p.list.reflect(from, FOOT);
            }
        }
        match self.page {
            Page::Play => self.paint_play(p, &now),
            Page::Settings => self.paint_settings(p),
            Page::Lyrics => self.paint_words(p),
            Page::Equalizer => self.paint_tone(p),
            Page::Wheel => {
                let feel = [0, 1, 2, 3, 4]
                    .map(|i| Feel { on: i == MIDDLE && self.wheel.seeks.is_some(), ..self.feel(Thing::Ring(i)) });
                let (middle, radius, hub) = at::WHEEL;
                self.theme.wheel(p, middle, radius, hub, self.wheel.angle, feel);
                self.theme.small(p, at::SHOW, p.words.as_list, None, self.feel(Thing::Show));
            }
            Page::Search if self.typing => self.paint_keys(p),
            Page::Drawer => {}
            _ => self.paint_list(p),
        }
        p.turned(GLASS, |p| self.paint_tabs(p));
        if let Some((text, t)) = note {
            p.turned(GLASS, |p| self.theme.note(p, text, t));
        }
        if self.page == Page::Play {
            p.turned(GLASS, |p| self.paint_small(p, &now));
        } else {
            let button = self.feel(Thing::MiniButton);
            let on = now.state != Playing::Paused && now.state != Playing::Nothing;
            let feel = Feel { on, chosen: self.feel(Thing::Mini).down, ..button };
            p.turned_above(GLASS, ABOVE_LINE[1], |p| self.theme.mini(p, &now, feel));
        }
        if drawer {
            self.drawer.over(w, p.list, p.letters);
            if hides > 0.0 {
                self.paint_carry(w, p.list, p.letters, true);
                if let Some((text, t)) = note {
                    p.turned(GLASS, |p| self.theme.note(p, text, t));
                }
            }
        }
        p.turned(GLASS, |p| self.paint_sheet(p));
        p.wait
    }
    fn paint_tabs(&mut self, p: &mut Pen) {
        let w = p.words;
        let now = match self.page {
            Page::Equalizer if self.tone.from != Page::Settings => 0,
            Page::Play | Page::Lyrics => 0,
            Page::Shelf | Page::Search | Page::Wheel => 1,
            Page::Queue => 2,
            Page::Drawer => 3,
            Page::Settings | Page::Equalizer => 4,
        };
        let mut kind = Short::default();
        let name = w.kinds[sheets::shelf_kind(self.shelf)];
        let _ = write!(kind, "{name} ▾");
        let shelf = if matches!(self.page, Page::Shelf | Page::Wheel) { &*kind } else { w.shelf };
        p.letters.tabs_else = w.shelf;
        let feel = [0, 1, 2, 3, 4].map(|i| Feel { on: i == now, ..self.feel(Thing::Tab(i as u8)) });
        // the kind of the list changes all the time and has its own size
        let always = [w.play, w.shelf, w.queue, w.drawer, w.settings];
        p.letters.tabs_small = always.iter().any(|s| p.letters.width(Font::Body, s) > kit::TAB);
        self.theme.tabs(p, [w.play, shelf, w.queue, w.drawer, w.settings], now, feel);
        p.letters.tabs_small = false;
    }
    fn paint_play(&mut self, p: &mut Pen, now: &crate::Now) {
        let w = p.words;
        let none = now.state == Playing::Nothing;
        // the two plates of the sleep timer would leave one letter of it between them
        let hidden = self.sheet.as_ref().is_some_and(|s| s.kind == Sheets::Sleep);
        let title = if none {
            w.not_playing
        } else if hidden {
            ""
        } else {
            now.title
        };
        let star = Feel { on: now.starred, off: none, ..self.feel(Thing::Star) };
        if self.play_wheel() {
            let (center, radius, hub) = at::WHEEL;
            let feel = [0, 1, 2, 3, 4].map(|i| self.feel(Thing::Ring(i)));
            self.theme.wheel(p, center, radius, hub, self.wheel.angle, feel);
            let preview = self.wheel.scrub.filter(|(id, _)| *id == now.id).and_then(|(_, ms)| ms);
            p.turned(GLASS, |p| {
                self.theme.dial_track(p, now, star, preview);
                self.stuck.draw_ear(p, self.feel(Thing::Slip));
            });
            return;
        }
        // A sheet can leave just the beginning of the title beside it. End on a whole letter.
        if matches!(self.theme.group(), art::SHOP | art::BOOK | art::LAGOON) {
            p.end = self.sheet.as_ref().filter(|s| s.kind == Sheets::Menu && s.at.y < 55.0).map(|s| s.at.x - 7.0);
        }
        p.run = if p.end.is_some() { 0.0 } else { self.title };
        let (now_there, grab) = (crate::Now { title, ..*now }, self.grab);
        p.turned_above(GLASS, ABOVE_LINE[0], |p| self.theme.track(p, &now_there, grab, star));
        p.end = None;
        p.turned(GLASS, |p| self.stuck.draw_ear(p, self.feel(Thing::Slip)));
        p.run = 0.0;
        // A short list of facts or a sheet still unfolding can leave part of the patches in sight.
        if self.theme.group() == art::BOOK
            && self.sheet.as_ref().is_some_and(|s| s.kind == Sheets::Info && s.t >= 1.0 && s.at.y <= 72.0)
        {
            return;
        }
        let middle = if matches!(now.state, Playing::Yes | Playing::Loading) { Sign::Pause } else { Sign::Play };
        let big = [0, 1, 2].map(|i| Feel { off: none && i != 1, ..self.feel(Thing::Big(i)) });
        self.theme.transport(p, middle, big);
    }
    fn paint_small(&mut self, p: &mut Pen, now: &crate::Now) {
        use crate::build::Repeat;
        let (w, m) = (p.words, p.m.model);
        let (repeat, shuffle) = (Repeat::of(now, m.repeat()), m.shuffle());
        let all = [
            (w.repeat, Some(repeat.value(w)), repeat != Repeat::Off, false),
            (w.shuffle, Some(if shuffle { w.on } else { w.off }), shuffle, false),
            (w.lyrics, None, false, m.lyrics().is_none() && m.graphics().is_none()),
            (w.menu, None, self.sheet.is_some(), false),
        ];
        let values = !p.large || crate::build::valued(p);
        if p.large {
            p.letters.beside = beside(&[0, 1, 2, 3].map(|i| (all[i].0, at::SMALL[i])));
        }
        let mut one = Short::default();
        for (i, (name, value, on, off)) in all.into_iter().enumerate() {
            let feel = Feel { on, off, ..self.feel(Thing::Small(i as u8)) };
            let name = if !values && i == 0 { repeat.short(w, &mut one) } else { name };
            self.theme.small(p, at::SMALL[i], name, value.filter(|_| values), feel);
        }
        p.letters.beside = beside(&[]);
    }
    fn paint_list(&mut self, p: &mut Pen) {
        let (w, m) = (p.words, p.m.model);
        let rows = self.rows(m);
        let n = rows.len(m);
        let buttons = self.above_rows(m, p.letters);
        if self.page == Page::Search && buttons[0].is_none() {
            p.turned(GLASS, |p| self.theme.typed(p, &self.keyboard.text, false, false));
        } else {
            if let Some(d) = self.dial {
                return self.paint_dial(p, &d);
            }
            let (mut name, mut note) = title(m, &rows, w);
            if self.page == Page::Search {
                name.clone_from(&self.keyboard.text);
                note.clear();
            }
            if let Some(songs) = &self.asked {
                if self.destination.is_some() {
                    name = format!("{} · {}", w.put, songs.len());
                    note.clear();
                } else if self.picking {
                    if w.kinds.contains(&name.as_str()) {
                        note.clear();
                    } else {
                        note = name;
                    }
                    name = if songs.len() >= m.list_limit() {
                        format!("{}/{}", songs.len(), m.list_limit())
                    } else {
                        w.trf("{0}곡 선택", "{0} selected", &[&songs.len()]) // tr: {0} is the number of selected songs
                    };
                } else {
                    note = w.given(songs.len());
                }
            }
            let mixes = self.plays_all(m).then(|| [self.feel(Thing::All), self.feel(Thing::Mix)]);
            // the name is worth more than how long it all takes
            let left = self.theme.places().rows[0].x;
            let first = buttons.iter().flatten().map(|b| b.1.x).reduce(f32::min);
            p.end = first.map(|x| x - 6.0);
            let room = first.unwrap_or(both_buttons(self.theme.places()).x) - left - 20.0;
            if self.picking && p.letters.width(Font::Title, &name) as f32 + 8.0 > room {
                // The count always survives narrow themes, long words and large type.
                name.clear();
                let _ = write!(name, "{}", self.asked.as_ref().map_or(0, Vec::len));
            }
            if let Some(end) = note.find(" · ") {
                let wide = p.letters.width(Font::Body, &note) as f32;
                // `build::head` leaves out a note that takes more than its share: half of it says more than none
                if p.letters.width(Font::Bold, &name) as f32 + wide > room || wide + 72.0 > room {
                    note.truncate(end);
                }
            }
            p.turned(self.above_sum(), |p| self.paint_head(p, &name, &note, mixes, buttons));
        }
        let sum = |r: Rect| 2.0 * r.x + r.w;
        if n == rows.ups() {
            // in a folder the way up is still there
            let (text, note) = nothing(m, rows.shelf, w);
            if n > 0 {
                self.paint_rows(p, &rows);
                let (r, row, _) = self.field(m);
                let below = Rect { y: r.y + row, h: r.h - row, ..r };
                return p.turned(sum(r), |p| self.theme.bare(p, below, text, &note));
            }
            return p.turned(GLASS, |p| self.theme.empty(p, text, &note));
        }
        self.paint_rows(p, &rows);
        let heads = rows.heads(m);
        let (field, ..) = self.field(m);
        let roll = *self.roll();
        if !heads.is_empty() {
            let at = self.theme.places().letters;
            let mut marks = [""; MARKS];
            let n = marks.iter_mut().zip(kit::marks(at.h, heads)).map(|(to, s)| *to = s).count();
            let row = if let Shelf::Album(i) = rows.shelf { i } else { roll.first() };
            let held = self.feel(Thing::Letters);
            let i = if held.down { Some(self.letter.0) } else { kit::letter_of(row, heads) };
            let now = i.and_then(|i| kit::marked(at.h, heads.len()).take_while(|&k| k <= i).count().checked_sub(1));
            if let (Some(k), Some(i)) = (now, i) {
                // the letter one is at stands there even when there is not room for all
                marks[k] = heads[i].letter;
            }
            self.theme.letters(p, &marks[..n], now, held);
            let (i, y, t) = self.letter;
            if let Some(h) = heads.get(i).filter(|_| t > 0.0) {
                self.theme.bubble(p, y, h.letter, t);
            }
        } else if let Some((from, to)) = roll.part() {
            let x = (field.x + field.w + 1.0).min(at::PAPER.x + at::PAPER.w - 4.0);
            self.theme.scroll(p, Rect::new(x, field.y, 3.0, field.h), from, to);
        }
    }
    /// Draws one of `AHEAD` pieces of the lists as they would open now, for its letters.
    pub fn ready(&mut self, w: &Moment, l: &mut List, t: &mut Type, n: u32) {
        let m = w.model;
        let rows = self.rows(m);
        let places = self.theme.places();
        let k = Self::large(m) as usize;
        let mut p = self.pen(w, l, t);
        match n {
            0 => {
                let mut marks = [""; MARKS];
                let n =
                    marks.iter_mut().zip(kit::marks(places.letters.h, rows.heads(m))).map(|(to, s)| *to = s).count();
                self.theme.letters(&mut p, &marks[..n], None, Feel::default());
            }
            1 => {
                let (name, note) = title(m, &rows, p.words);
                // Preload the same lettering as the visible header, including narrow shelf names.
                let mixes = self.plays_all(m).then(Default::default);
                self.paint_head(&mut p, &name, &note, mixes, [None; 4]);
            }
            _ => {
                // the chosen one first, then those around it
                let (chosen, far) = (self.opens_at(m, &rows).0, (n - 1) / 2);
                let i = if n % 2 == 0 { chosen.checked_sub(far) } else { chosen.checked_add(far) };
                let Some(row) = i.and_then(|i| rows.get(m, p.words, i)) else { return };
                let at = Rect { h: places.row[k], ..places.rows[k] };
                self.theme.row(&mut p, at, &row, Feel { chosen: n == 2, ..Feel::default() }, None);
            }
        }
    }
    /// Left and right edge added up of what stands above the rows
    fn above_sum(&self) -> f32 {
        let r = self.theme.places().rows[0];
        2.0 * r.x + r.w
    }
    fn paint_head(
        &mut self,
        p: &mut Pen,
        name: &str,
        note: &str,
        mixes: Option<[Feel; 2]>,
        buttons: [Option<(Thing, Rect, &'static str)>; 4],
    ) {
        let (w, m) = (p.words, p.m.model);
        p.letters.word = self.picking || self.page == Page::Queue || p.words.kinds.contains(&name);
        // three keys leave little room, and the lit tab says it too
        p.letters.spare = !self.picking && (buttons[2].is_some() || mixes.is_some() && buttons[0].is_some());
        let places = self.theme.places();
        p.letters.beside = match (mixes.is_some(), &buttons) {
            (true, _) => beside(&[(w.all, places.all), (w.mix, places.mix)]),
            (_, [Some(a), Some(b), Some(c), Some(d)]) => beside(&[(a.2, a.1), (b.2, b.1), (c.2, c.1), (d.2, d.1)]),
            (_, [Some(a), Some(b), Some(c), None]) => beside(&[(a.2, a.1), (b.2, b.1), (c.2, c.1)]),
            (_, [Some(a), Some(b), None, None]) => beside(&[(a.2, a.1), (b.2, b.1)]),
            _ => beside(&[]),
        };
        self.theme.head(p, name, note, mixes);
        (p.letters.word, p.letters.spare) = (false, false);
        p.end = None;
        if self.edits(m) {
            // the name stands on a line, to be written anew
            let (r, c) = (self.name_place(m, p.letters), self.theme.dress().note);
            let feel = self.feel(Thing::Name);
            let wide = (p.letters.width(Font::Bold, name) as f32 + 8.0).min(r.w - 12.0);
            p.list.rect(Rect::new(r.x + 9.0, r.y + r.h, wide, 1.0 + feel.t.min(1.0)), c, 0.0);
        }
        for (thing, at, name) in buttons.into_iter().flatten() {
            let on = thing == Thing::Clear && self.sure > 0 || thing == Thing::Save && self.told > 0;
            let off = thing == Thing::PlayPicked && self.asked.as_ref().is_none_or(Vec::is_empty);
            let feel = Feel { on: on || thing == Thing::PlayPicked && !off, off, ..self.feel(thing) };
            self.theme.button(p, at, name, feel);
            if self.picking && name.is_empty() && matches!(thing, Thing::PlayPicked | Thing::Select) {
                let (x, y) = at.middle();
                let y = y + u32::from(feel.down && !off) as f32;
                let ink = self.theme.dress().ink.fade(if off { 0.5 } else { 1. });
                if thing == Thing::PlayPicked {
                    for d in -5_i32..=5 {
                        p.list.rect(Rect::new(x - 4., y + d as f32, (11 - 2 * d.abs()) as f32, 1.), ink, 0.);
                    }
                } else {
                    for d in -4_i32..=4 {
                        for v in [-d, d] {
                            p.list.rect(Rect::new(x + v as f32 - 1., y + d as f32, 2., 1.), ink, 0.);
                        }
                    }
                }
            }
        }
        p.letters.beside = beside(&[]);
    }
    /// The keys of the jukebox in place of the rows
    fn paint_dial(&mut self, p: &mut Pen, d: &Dial) {
        let [a, z] = match d.letter {
            Some(l) => [dial::LETTERS[l as usize]; 2],
            None => ["A", "K"],
        };
        let group = if d.groups() > 1 { format!("{} / {}", d.group + 1, d.groups()) } else { String::new() };
        p.turned(self.above_sum(), |p| self.theme.head(p, &format!("{a}1–{z}9"), &group, None));
        let (field, names) = (self.field(p.m.model).0, d.names());
        let (mut at, mut feel) = ([Rect::default(); dial::LETTERS.len()], [Feel::default(); dial::LETTERS.len()]);
        for i in 0..names.len() {
            at[i] = d.place(field, i as u32);
            feel[i] = Feel { off: !d.there(i as u32), ..self.feel(Thing::Dial(i as u8)) };
        }
        self.theme.keys_of_choice(p, &at[..names.len()], names, &feel[..names.len()]);
    }
    fn paint_rows(&mut self, p: &mut Pen, rows: &Rows) {
        let (r, ..) = self.field(p.m.model);
        p.turned(2.0 * r.x + r.w, |p| self.lay_rows(p, rows));
    }
    fn lay_rows(&mut self, p: &mut Pen, rows: &Rows) {
        let (m, w) = (p.m.model, p.words);
        let (field, high, _) = self.field(m);
        // the whole width of the glass, also in a field that is turned round
        let left = p.list.place(Rect::new(0.0, 0.0, GLASS, 0.0)).x;
        let whole = Rect::new(left, field.y, GLASS, field.h);
        let roll = *self.roll();
        // at rest the rows are whole, and the chosen one may reach over the edge a little
        let moving = roll.top() % high != 0.0 || self.carried.is_some() || self.closing.1 > 0.0;
        p.clip = moving.then_some(whole);
        p.list.clip(p.clip);
        let seen = roll.seen();
        // the chosen one lies over its neighbours, the one in the hand over all
        let carried = self.carried.map(|c| c.from);
        let last = |i: &u32| *i == roll.chosen && carried != Some(*i);
        let order = seen.clone().filter(|i| !last(i) && carried != Some(*i)).chain(seen.clone().filter(last));
        for i in order.chain(carried) {
            let Some(mut row) = rows.get(m, w, i) else { continue };
            if let Kind::List(id) = row.kind {
                if self.destination.is_some() {
                    row.broken = !self.accepts(m, id);
                }
            }
            let mut at = Rect::new(field.x, field.y + roll.y(i), field.w, high);
            let mut feel = self.feel(Thing::Row(i));
            feel.chosen = i == roll.chosen;
            feel.off = row.broken;
            if feel.chosen {
                feel.t = roll.out(i);
            } else if !feel.down {
                feel.t = feel.t.max(roll.out(i));
            }
            if i >= self.closing.0 {
                at.y += libm::roundf(high * (1.0 - kit::ease(1.0 - self.closing.1)));
            }
            if let Some(c) = &self.carried {
                if i == c.from {
                    at.y = field.y + libm::roundf(c.y);
                    feel = Feel { down: true, chosen: true, t: 1.0, ..feel };
                } else {
                    // the others make room
                    let (i, from) = (i as f32, c.from as f32);
                    let up = (c.gap - (i - 1.0)).clamp(0.0, 1.0) * (i > from) as u8 as f32;
                    let down = (i + 1.0 - c.gap).clamp(0.0, 1.0) * (i < from) as u8 as f32;
                    at.y += libm::roundf((down - up) * high);
                }
            }
            if let Some(s) = self.swiped.filter(|s| s.row == i) {
                // The paper of the till receipt ends before the touch area.
                let frame = if self.theme.group() == art::SHOP && p.page == Page::Queue {
                    Rect { x: field.x + 5.0, w: field.w - 10.0, ..field }
                } else {
                    field
                };
                at.x += libm::roundf(s.dx);
                // the word lies under the row and is uncovered by it
                let edge = (at.x + at.w).clamp(left, left + GLASS);
                let lip = revealed(Rect { x: frame.x, w: frame.w, ..at }, edge);
                p.clip = Some(Rect { x: edge, w: left + GLASS - edge, ..whole });
                p.list.clip(p.clip);
                if matches!(self.theme.group(), art::TUBE | art::CLEAR) && (self.moves_rows(m) || s.dx > -OUT) {
                    let lip = Rect::new(edge, at.y, field.x + field.w - edge, at.h);
                    let action = if self.moves_rows(m) { w.remove } else { w.throw };
                    if self.theme.group() == art::CLEAR {
                        crate::themes::clear::reveal(p, lip, action);
                    } else {
                        crate::themes::tube::reveal(p, lip, action);
                    }
                } else if self.moves_rows(m) {
                    let room = lip.inset(2.0);
                    if room.w >= p.letters.width(Font::Small, w.remove) as f32 {
                        p.letters.label(p.list, Font::Body, room, Align::Middle, self.theme.dress().ink, w.remove);
                    } else {
                        p.minus(room, self.theme.dress().ink);
                    }
                } else {
                    // shelves can be dark below their rows: a button of the theme can be read everywhere
                    let at = Rect::new(field.x + field.w - OUT + 3.0, at.y + 1.0, OUT - 6.0, at.h - 2.0);
                    let word = if s.dx > -OUT { w.throw } else { w.throw_sure };
                    self.theme.button(p, at, word, self.feel(Thing::Sure(i)));
                }
                // what lies under the row must not shine through it
                p.clip = Some(Rect { w: (edge - frame.x).clamp(0.0, frame.w), ..frame });
                p.list.clip(p.clip);
            }
            let moves = p.page == Page::Queue;
            if self.picking && !row.broken {
                if let Kind::Song(id) = row.kind {
                    let songs = self.asked.as_deref().unwrap_or_default();
                    let order = songs.iter().position(|&song| song == id);
                    let mut text = Short::default();
                    let label = if let Some(index) = order {
                        let _ = write!(text, "{}", index + 1);
                        &*text
                    } else {
                        "+"
                    };
                    let width = if songs.len() >= 1000 { 40.0 } else { 32.0 };
                    let slot = Rect::new(at.x, at.y + 1.0, width - 2.0, at.h - 2.0);
                    let mark = Feel { on: order.is_some(), down: feel.down, ..Feel::default() };
                    let from = p.list.cmds.len();
                    self.theme.small(p, slot, label, None, mark);
                    if matches!(self.theme.group(), art::SHOP | art::LAGOON) {
                        crate::build::join(p.list, from);
                    }
                    at.x += width;
                    at.w -= width;
                }
            }
            let put = (!self.picking && (feel.chosen && !moves || self.asked.is_some())).then(|| self.can_push(m, i));
            let put = put.flatten();
            let pushed = !self.picking && put.map_or(row.pushed, |p| p.1);
            let row = Row { pushed, note: whose(m, rows.shelf, &row), ..row };
            let push = put.filter(|_| feel.chosen && !moves);
            let push = push.map(|(_, on)| Push {
                at: self.push_place(m, p.letters, at),
                feel: Feel { on, t: roll.out(i), ..self.feel(Thing::Push(i)) },
            });
            (p.index, p.run) = (i, if feel.chosen { roll.since } else { 0.0 });
            if !feel.chosen && row.name.len() > 16 {
                let beside = i.checked_sub(1).into_iter().chain([i + 1]).filter_map(|i| rows.get(m, w, i));
                p.twin = (row.name, beside.map(|b| kit::alike(row.name, b.name)).max().unwrap_or(0));
            }
            self.theme.row(p, at, &row, feel, push);
            p.twin = ("", 0);
            if self.swiped.is_some_and(|s| s.row == i) {
                p.clip = moving.then_some(whole);
                p.list.clip(p.clip);
            }
        }
        (p.clip, p.run) = (None, 0.0);
        p.list.clip(None);
    }
    fn paint_keys(&mut self, p: &mut Pen) {
        p.turned(GLASS, |p| self.theme.typed(p, &self.keyboard.text, self.keyboard.open(), true));
        let (shift, locked) = self.keyboard.shift();
        let naming = self.naming.is_some();
        let none = if naming { !self.name_fits(p.m.model) } else { p.m.model.rows(Shelf::Found) == 0 };
        let face = self.keyboard.face();
        for (k, at) in face.places() {
            let mut feel = self.feel(Thing::Key(k));
            match k {
                keys::Key::Shift => (feel.on, feel.chosen) = (shift, locked),
                keys::Key::Go => feel.off = none,
                _ => feel.down |= face.open(k),
            }
            let name = if naming && k == keys::Key::Go { p.words.save } else { self.keyboard.name(k, p.words) };
            self.theme.key(p, at, name, keys::Keyboard::kind(k), feel);
            if let Some(d) = face.held(k) {
                self.theme.digit(p, at, d);
            }
        }
    }
    fn paint_settings(&mut self, p: &mut Pen) {
        let (m, w) = (p.m.model, p.words);
        let feel = [0, 1, 2, 3].map(|i| Feel { on: i == self.part, ..self.feel(Thing::Part(i)) });
        p.letters.beside = beside(&[0, 1, 2, 3].map(|i| (w.parts[i], PARTS[i])));
        p.turned(GLASS, |p| self.theme.parts(p, &PARTS, &w.parts, &feel));
        p.letters.beside = beside(&[]);
        let (field, high, _) = self.field(m);
        let roll = self.set;
        p.clip = (roll.top() % high != 0.0).then_some(Rect::new(0.0, field.y, 320.0, field.h));
        p.list.clip(p.clip);
        p.letters.word = true;
        // The theme picker hides all the rows, but the scroll marker can still show along its edge.
        if !(matches!(self.theme.group(), art::SHOP | art::BOOK)
            && self
                .sheet
                .as_ref()
                .is_some_and(|s| s.kind == Sheets::Theme && s.t >= 1.0 && s.at.y + s.at.h >= field.y + field.h))
        {
            p.turned(GLASS, |p| self.lay_settings(p));
        }
        p.letters.word = false;
        p.clip = None;
        p.list.clip(None);
        if let Some((from, to)) = roll.part() {
            let x = at::PAPER.x + at::PAPER.w - 4.0;
            self.theme.scroll(p, Rect::new(x, field.y, 3.0, field.h), from, to);
        }
    }
    fn lay_settings(&mut self, p: &mut Pen) {
        let (m, w) = (p.m.model, p.words);
        let (field, high, _) = self.field(m);
        let roll = self.set;
        for i in roll.seen() {
            let at = Rect::new(field.x, field.y + roll.y(i), field.w, high);
            let chosen = self.buttons && i == roll.chosen && self.sheet.is_none();
            let cell = |k: usize| Feel { chosen, ..self.feel(Thing::Cell(i, k as u8)) };
            p.index = i;
            match &self.lines[i as usize] {
                Line::Pick(s, name, names, values) => {
                    let now = values.iter().position(|&v| v == m.setting(*s)).unwrap_or(0);
                    let mut feel = [Feel::default(); kit::CELLS];
                    feel.iter_mut().enumerate().for_each(|(k, f)| *f = Feel { on: k == now, ..cell(k) });
                    self.theme.setting(p, at, name, names, now, &feel[..names.len()]);
                }
                Line::Few(_, name, value) | Line::Open(_, name, value) | Line::Button(_, name, value) => {
                    self.theme.setting(p, at, name, &[value], 0, &[Feel { on: true, ..cell(0) }])
                }
                // a button, not a value: nothing is filled
                Line::Rescan(name) => self.theme.setting(p, at, w.music, &[name], 1, &[cell(0)]),
                Line::Again(name, what) | Line::Credit(name, what, _) => {
                    self.theme.setting(p, at, name, &[what], 1, &[cell(0)])
                }
                Line::Fact(name, value) => self.theme.fact(p, at, name, value),
            }
        }
    }
    fn paint_tone(&mut self, p: &mut Pen) {
        let (m, w) = (p.m.model, p.words);
        let (gains, band) = (self.tone.gains(m), self.tone.band as usize);
        let preset = sheets::eq_name(self.tone.preset(m), w);
        let on = m.setting(Setting::Eq) > 0;
        let mut told = Short::default();
        if self.tone.tells() {
            let (sign, half) = (["", "+", "−"][(gains[band].signum() + 3) as usize % 3], gains[band].unsigned_abs());
            // tr: a band of the equalizer: {0} hertz, louder or softer by {1} decibels, with the signs that are used for them
            told = w.trf_short(
                "{0} Hz  {1} dB",
                "{0} Hz  {1} dB",
                &[&NAMES[band], &format_args!("{sign}{}", w.tenths(half as u32 * 5))],
            );
        }
        let name = if self.tone.tells() { &*told } else { w.eq };
        let (line, _, short, _) = tone::head(p.letters, p.large, w, preset);
        let switch = [0, 1].map(|i| Feel { on: (i == 1) == on, ..self.feel(Thing::Switch(i)) });
        p.turned(GLASS, |p| {
            self.theme.setting(p, line, name, &[w.off, w.on], on as usize, &switch);
            self.theme.setting(p, short, "", &[preset], 0, &[Feel { on: true, ..self.feel(Thing::Preset) }]);
        });
        let feel = core::array::from_fn(|i| {
            let touched = self.feel(Thing::Band(i as u8));
            let chosen = touched.down || self.buttons && i == band && self.sheet.is_none();
            Feel { chosen, t: if chosen { touched.t.max(self.buttons as u8 as f32) } else { touched.t }, ..touched }
        });
        // Only the foot of the shop's faders can be seen below the open presets.
        if self.theme.group() == art::SHOP {
            if let Some(s) = self.sheet.as_ref().filter(|s| s.kind == Sheets::Eq && s.t >= 1.0 && s.at.y <= at::EQ[0].y)
            {
                let y = s.at.y + s.at.h - 4.0;
                p.clip = Some(Rect::new(0.0, y, GLASS, 240.0 - y));
            }
        }
        self.theme.equalizer(p, &at::EQ, &gains, &NAMES, &feel, on);
        p.clip = None;
    }
    fn paint_words(&mut self, p: &mut Pen) {
        let m = p.m.model;
        let (field, high, _) = self.field(m);
        if m.graphics().is_some() && m.lyrics().is_none() {
            // The same paper as timed words. Keep the recording details visible
            // when the only other lettering is part of the disc picture.
            let now = m.now();
            let mut y = field.y + high;
            for (i, text) in [now.title, now.artist, now.album_name, now.format].into_iter().enumerate() {
                if text.is_empty() || (i == 2 && (text == now.title || text == now.artist)) {
                    continue;
                }
                if i == 3 && !p.large {
                    y += high;
                }
                let at = Rect::new(field.x, y, field.w, high);
                let feel = Feel { on: i == 0, ..Feel::default() };
                p.index = 0;
                p.turned(2.0 * field.x + field.w, |p| self.theme.line(p, at, text, feel));
                y += high;
            }
            return;
        }

        let roll = self.song;
        let sung = Self::sung(m);
        p.clip = (roll.top() % high != 0.0).then_some(Rect::new(0.0, field.y, 320.0, field.h));
        p.list.clip(p.clip);
        let lines = m.lyrics().unwrap_or(&[]);
        for i in roll.seen() {
            let Some((line, part)) = self.wrapped.get(i as usize) else { break };
            let text = lines.get(*line as usize).map_or("".into(), |l| turn::line(&l.text, part.clone()));
            let at = Rect::new(field.x, field.y + roll.y(i), field.w, high);
            let feel = Feel { on: sung == Some(*line as usize) && !text.is_empty(), ..self.feel(Thing::Row(i)) };
            p.index = i - self.wrapped.partition_point(|w| w.0 < *line) as u32;
            p.turned(2.0 * field.x + field.w, |p| self.theme.line(p, at, &text, feel));
        }
        p.clip = None;
        p.list.clip(None);
        if let Some((from, to)) = roll.part() {
            let x = at::PAPER.x + at::PAPER.w - 4.0;
            self.theme.scroll(p, Rect::new(x, field.y, 3.0, field.h), from, to);
        }
    }
    fn paint_sheet(&mut self, p: &mut Pen) {
        let Some(s) = &self.sheet else { return };
        if s.kind == Sheets::Sleep {
            self.theme.sheet(p, LEVEL, s.from, s.t);
            p.clip = Some(sheet_clip(LEVEL, s.from, s.t));
            p.list.clip(p.clip);
            let sleep = p.m.model.status().sleep.unwrap_or(0).min(sheets::MOST);
            let feel = self.feel(Thing::Level);
            paint_level(&mut *self.theme, p, self.level.unwrap_or(sleep), feel);
            p.clip = None;
            p.list.clip(None);
        }
        self.theme.sheet(p, s.at, s.from, s.t);
        let inside = if s.pages() > 1 { s.inside() } else { s.at };
        p.clip = Some(kit::both(sheet_clip(s.at, s.from, s.t), inside));
        p.list.clip(p.clip);
        // beside their pictures the names of the themes are ordinary letters
        let large = p.large;
        p.large &= s.kind != Sheets::Theme;
        p.letters.word = true;
        for (i, c) in s.choices.iter().enumerate() {
            let at = s.line(i);
            if kit::both(at, inside).w <= 0.0 {
                continue; // on another page
            }
            let touched = self.feel(Thing::Choice(i as u8));
            let feel = Feel { on: c.on, off: c.off, chosen: self.buttons && i == s.chosen as usize, ..touched };
            if s.kind == Sheets::Theme {
                let (picture, name) = leaf::cell(at);
                let from = p.list.cmds.len();
                skin::thumb(p.list, c.number, picture, p.m.model.ready(art::THUMBS));
                self.theme.tile(p, picture, name, c.name, feel);
                crate::build::join(p.list, from);
                continue;
            }
            self.theme.choice(p, at, c.name, feel);
            if !c.value.is_empty() {
                self.theme.choice_value(p, at, &c.value);
            }
        }
        (p.large, p.letters.word) = (large, false);
        if s.pages() > 1 {
            let (d, n, now) = (self.theme.dress(), s.pages(), libm::roundf(s.leaf.at) as usize);
            let (x, y) = (s.at.x + s.at.w / 2.0 - 6.0 * n as f32 + 4.0, s.at.y + s.at.h - EDGE - leaf::POINTS + 1.0);
            for i in 0..n {
                let ink = if i == now { d.ink } else { d.rule };
                p.list.rect(Rect::new(x + 12.0 * i as f32, y, 4.0, 4.0), ink, 0.0);
            }
        }
        // the one place where a very long title can be read to its end
        p.run = s.since;
        for (i, sheets::Fact { name, value, to }) in s.facts.iter().enumerate() {
            let mut at = s.line(i + s.choices.len());
            if to.is_some() {
                let chosen = self.buttons && i == s.chosen as usize;
                self.theme.choice(p, at, "", Feel { chosen, ..self.feel(Thing::Fact(i as u8)) });
                let (r, ink) = (Rect::new(at.x, at.y, at.w - 6.0, at.h), self.theme.dress().note);
                p.letters.label(p.list, Font::Body, r, Align::Right, ink, p.words.onward());
                at.w -= 12.0;
            }
            self.theme.fact(p, at, name, value);
        }
        p.run = 0.0;
        p.clip = None;
        p.list.clip(None);
    }
    /// Albums whose small covers are to be seen now or soon, the most urgent first
    pub fn covers(&self, m: &dyn Model, out: &mut Vec<u32>) -> Option<u32> {
        let mut track = None;
        out.clear();
        match self.above() {
            Above::Answers => {
                let first = first_answer(self.found.chosen, m.rows(Shelf::Found));
                out.extend((first..first + ANSWERS).filter_map(|i| album_of(m, m.row(Shelf::Found, i)?.kind)));
            }
            Above::One => {
                let row = preview_row(m, &self.rows(m), Self::words(m), self.roll().chosen);
                out.extend(row.and_then(|r| album_of(m, r.kind)));
                if let Some(Kind::Song(i)) = row.map(|r| r.kind) {
                    track = Some(i);
                }
            }
            Above::Drawer => self.drawer.covers(m, out),
            Above::Toy => {
                if let Some(o) = self.seen_out(m).and_then(|level| self.out.get(level)) {
                    o.toy.covers(m, out);
                }
            }
            _ => {}
        }
        out.extend(m.now().album);
        self.crates.wants(out);
        track
    }
}
/// The scale of the water clock; the minutes stand on a button of the theme, which the finger pushes up and down.
fn paint_level(theme: &mut dyn skin::Theme, p: &mut Pen, minutes: u16, feel: Feel) {
    let dress = *theme.dress();
    let y = |m: u16| {
        let part = m as f32 / sheets::MOST as f32;
        libm::roundf(MINUTES.0 + (MINUTES.1 - MINUTES.0) * part)
    };
    let x = LEVEL.x + 8.0;
    for m in (0..=sheets::MOST).step_by(5) {
        let long = if m % 30 == 0 {
            14.0
        } else if m % 15 == 0 {
            9.0
        } else {
            5.0
        };
        p.list.rect(Rect::new(x, y(m), long, 1.0), dress.note, 0.0);
        if m % 30 == 0 {
            let at = Rect::new(x + 17.0, y(m) - 5.0, 16.0, 11.0);
            p.letters.label(p.list, Font::Small, at, Align::Left, dress.note, &format!("{m}"));
        }
    }
    p.list.rect(Rect::new(x, y(minutes) - 1.0, 14.0, 3.0), dress.ink, 0.0);
    let at = Rect::new(LEVEL.x + 40.0, y(minutes) - 11.0, 38.0, 23.0);
    theme.button(p, at, &format!("{minutes}"), feel);
}
/// The first of the answers on the upper screen, so that the chosen one is among them
fn first_answer(chosen: u32, total: u32) -> u32 {
    chosen.saturating_sub(ANSWERS / 2).min(total.saturating_sub(ANSWERS))
}
/// Drawing and prefetch must refer to the same folder on the way up.
fn preview_row<'a>(m: &'a dyn Model, rows: &Rows, words: &'static Words, chosen: u32) -> Option<Row<'a>> {
    if chosen < rows.ups() {
        here(m, rows.shelf)
    } else {
        rows.get(m, words, chosen)
    }
}
/// A folder as it stands in the one above it
fn here(m: &dyn Model, s: Shelf) -> Option<Row<'_>> {
    let (Shelf::Folder(i), up) = (s, m.up(s)?) else { return None };
    m.row(up, m.find(up, Kind::Folder(i))?)
}
/// The album whose cover stands for a row: its own, or that of the first song inside
fn album_of(m: &dyn Model, k: Kind) -> Option<u32> {
    let inside = |s| match m.row(s, 0)?.kind {
        k @ Kind::Song(_) => m.find(Shelf::Albums, k),
        _ => None,
    };
    match k {
        Kind::Album(i) => Some(i),
        Kind::Song(_) => m.find(Shelf::Albums, k),
        Kind::Artist(i) => inside(Shelf::Artist(i)),
        Kind::Genre(i) => inside(Shelf::Genre(i)),
        Kind::Folder(i) => m.folder_album(i),
        Kind::List(i) => inside(Shelf::List(i)),
        Kind::Stars => inside(Shelf::Stars),
        Kind::Recent => inside(Shelf::Recent),
    }
}
/// Whose song it is, where the list does not say so already: an album has one artist, a folder of loose songs has many
fn whose<'a>(m: &'a dyn Model, shelf: Shelf, row: &Row<'a>) -> &'a str {
    let known = match shelf {
        Shelf::Artist(_) => true,
        Shelf::Album(i) => m.album(i).is_some_and(|a| a.artist == row.note),
        _ => false,
    };
    if known {
        ""
    } else {
        row.note
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, words::KOREAN};
    #[test]
    fn a_sheet_hides_only_the_ground_between_its_edges() {
        let at = Rect::new(100., 30., 210., 190.);
        assert!(around_sheet(art::PRISM, at, at, 0.2, false).is_none());
        for rtl in [true, false] {
            let strips = around_sheet(art::MATTE, at, at, 1., rtl).unwrap();
            let paper = if rtl { at.turned(GLASS) } else { at };
            for y in 0..240 {
                for x in 0..320 {
                    let (x, y) = (x as f32, y as f32);
                    let n = strips.iter().filter(|r| r.has(x, y)).count();
                    let hidden = y < FOOT.y && paper.inset(8.).has(x, y);
                    assert_eq!(n, usize::from(!hidden));
                }
            }
        }
    }
    #[test]
    fn choices_clear_the_moving_rim_in_both_directions() {
        for y in [0., 220.] {
            let from = Rect::new(20., y, 60., 20.);
            for step in 0..=10 {
                let t = step as f32 / 10.;
                let r = kit::unfold(LEVEL, from, t);
                let c = sheet_clip(LEVEL, from, t);
                if r.h == LEVEL.h {
                    assert_eq!(c, LEVEL);
                } else if y == 0. {
                    assert_eq!((c.y, c.h), (r.y, r.h - EDGE));
                } else {
                    assert_eq!((c.y, c.h), (r.y + EDGE, r.h - EDGE));
                }
            }
        }
    }
    #[test]
    fn swipe_action_stays_between_the_moving_row_and_the_frame() {
        let row = Rect::new(10., 55., 300., 24.);
        for pull in 0..=320 {
            let edge = 310. - pull as f32;
            let r = revealed(row, edge);
            assert!(r.x >= edge && r.x + r.w == 310.);
            assert_eq!(r.w, (pull as f32).min(OUT));
        }
    }
    #[test]
    fn a_song_of_somebody_else_in_an_album_says_whose_it_is() {
        let mut d = Demo::new();
        let Kind::Song(id) = d.row(Shelf::Album(0), 1).unwrap().kind else { panic!() };
        d.songs[id as usize].artist = "다른 가수".into();
        let notes = |s| (0..2).map(|i| whose(&d, s, &d.row(s, i).unwrap()).to_string()).collect::<Vec<_>>();
        assert_eq!(notes(Shelf::Album(0)), ["", "다른 가수"]);
        assert!(notes(Shelf::Songs).iter().all(|n| !n.is_empty()));
        let Row { note, .. } = d.row(Shelf::Artist(0), 0).unwrap();
        assert!(!note.is_empty() && whose(&d, Shelf::Artist(0), &d.row(Shelf::Artist(0), 0).unwrap()).is_empty());
    }
    #[test]
    fn over_the_way_up_stands_the_folder_one_is_in() {
        let d = Demo::new();
        let seen = |i| here(&d, Shelf::Folder(i)).map(|r| (r.name, r.kind));
        assert_eq!(seen(0), None);
        assert_eq!(seen(2), Some(("Albums", Kind::Folder(2))));
        assert_eq!(seen(4), Some(("2009 겨울", Kind::Folder(4))));
    }
    #[test]
    fn a_card_that_is_read_for_the_first_time_is_not_said_to_be_empty() {
        let mut d = Demo::empty();
        d.status.scan = Some((0, 37));
        let note = |s| title(&d, &Rows::new(&d, s), &KOREAN).1;
        assert_eq!([Shelf::Albums, Shelf::Album(0), Shelf::Songs, Shelf::Folder(0)].map(note), [""; 4]);
        assert_eq!([Shelf::Queue, Shelf::Stars].map(note), ["읽는 중 37"; 2]);
        // nor is one whose library is still on its way
        d.status.scan = Some((0, 0));
        assert_eq!(nothing(&d, Shelf::Albums, &KOREAN), ("읽는 중", String::new()));
        assert_eq!(KOREAN.reading((0, 0)), "읽는 중");
    }
    #[test]
    fn an_album_whose_songs_are_still_to_be_read_says_how_far_it_has_come() {
        let mut d = Demo::new();
        let note = |d: &Demo| title(d, &Rows::new(d, Shelf::Album(0)), &KOREAN).1;
        let known = note(&d);
        d.status.scan = Some((12, 122));
        assert_eq!(note(&d), known);
        d.songs.iter_mut().for_each(|s| s.ms = 0);
        assert_eq!(note(&d), "읽는 중 12/122");
    }
    #[test]
    fn the_signs_of_the_status_begin_where_the_first_one_does() {
        let mut l = List::default();
        // clock, a grip in the middle, moon, battery, and something below
        for (x, y, w) in
            [(10.0, 5.0, 30.0), (130.0, 5.0, 140.0), (291.0, 8.0, 8.0), (370.0, 8.0, 20.0), (230.0, 60.0, 9.0)]
        {
            l.rect(Rect::new(x, y, w, 9.0), Rgba::WHITE, 0.0);
        }
        assert_eq!(corner(&l.verts), (271.0, 291.0));
        assert_eq!(corner(&[]), (0.0, 400.0));
    }
}
