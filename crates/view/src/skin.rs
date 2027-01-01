// SPDX-License-Identifier: MIT
//! What a theme is. The behaviour (what can be touched, what it does, how lists move) is the same everywhere and lives in
//! `kit` and `screens`. Everything that is seen belongs to the theme, and that includes how a list is built: a theme takes it
//! from the thing it is made of. A theme that only changes colours is not a theme.
use crate::{
    keys, kit,
    model::{Now, Row, Shelf, Status},
    scene::{crates::Dress, lagoon, shop, Moment, Scene},
    screens::{dial, Rows},
    themes,
    words::Words,
};
use alloc::{boxed::Box, vec::Vec};
use ft_draw::{Align, Font, List, Rect, Rgba, Sprite, Type};

/// What a theme draws with.
pub struct Pen<'a> {
    pub list: &'a mut List,
    pub letters: &'a mut Type,
    pub words: &'static Words,
    pub m: &'a Moment<'a>,
    /// Text size from the settings: 0 ordinary (11 points), 1 large (14 points)
    pub large: bool,
    pub page: Page,
    /// The list that is shown, and the number of the row that is drawn (or of the first answer)
    pub shelf: Shelf,
    pub index: u32,
    /// Seconds since this row was chosen or this title appeared; 0 for things whose long names lie still
    pub run: f32,
    /// The name of this row, and how much of its beginning the row above or below has as well: see `kit::apart`
    pub twin: (&'a str, usize),
    /// What the list is clipped to at the moment. Whoever clips something smaller puts this back.
    pub clip: Option<Rect>,
    /// For how many seconds the picture stays as it is; `kit::STILL`: nothing in it moves by itself. `text` shortens it while a
    /// long name runs.
    pub wait: f32,
    /// Where a list heading or song title must end when other buttons or a menu lie beside it
    pub end: Option<f32>,
    /// What is typed is a name and not something to look for: no lens
    pub naming: bool,
    /// The keys of the search as they are now
    pub keys: keys::Face,
}
impl Pen<'_> {
    /// The exposed part of a file or playlist button. Err leaves room only for a minus.
    pub(crate) fn button_room(&self, at: Rect, name: &str, padding: f32) -> Result<Rect, Rect> {
        let Some(clip) = self.clip.filter(|_| self.page == Page::Shelf && name == self.words.throw) else {
            return Ok(at);
        };
        let w = (at.x + at.w - clip.x - 3.0).clamp(0.0, at.w);
        let room = Rect { x: at.x + at.w - w, w, ..at };
        if w < 32.0 || w < self.letters.width(Font::Small, name) as f32 + padding {
            Err(room)
        } else {
            Ok(room)
        }
    }
    /// A narrow gap cannot yet show the whole swipe action.
    pub(crate) fn minus(&mut self, room: Rect, ink: Rgba) {
        if room.w >= 15.0 {
            let (x, y) = room.middle();
            self.list.rect(Rect::new(x - 5., y - 1., 10., 2.), ink, 0.);
        }
    }
    /// Letters for names in lists, as large as the settings say
    pub fn font(&self) -> Font {
        if self.large {
            Font::Title
        } else {
            Font::Body
        }
    }
    /// What is printed on the row that is drawn in a theme with `Way::Jukebox`: `A1` to `K9`, over and over. The way up of a
    /// folder has none.
    pub fn number(&self) -> Option<[u8; 2]> {
        let ups = Rows::new(self.m.model, self.shelf).ups();
        self.index.checked_sub(ups).filter(|_| self.page == Page::Shelf).map(dial::number)
    }
    /// For what is drawn here left and right change places when the words are read from the right (`List::turn`): in a field whose
    /// left and right edge add up to `sum`. A theme gives and gets all places as in the other languages.
    pub fn turned<R>(&mut self, sum: f32, draw: impl FnOnce(&mut Self) -> R) -> R {
        self.turned_above(sum, f32::INFINITY, draw)
    }
    /// The same, and what lies below `y` stays.
    pub fn turned_above<R>(&mut self, sum: f32, y: f32, draw: impl FnOnce(&mut Self) -> R) -> R {
        if !self.words.tongue.from_right() {
            return draw(self);
        }
        self.list.turn_above(Some(sum), y);
        self.letters.turned = true;
        let r = draw(self);
        self.list.turn(None);
        self.letters.turned = false;
        r
    }
    /// One line inside `r`, for every name that may be too long: cut with `…`, and in the chosen row it runs once to its end.
    pub fn text(&mut self, f: Font, r: Rect, a: Align, c: Rgba, s: &str) {
        let (name, same) = self.twin;
        if self.run == 0.0 && same > 0 && s == name {
            if let Some(s) = kit::apart(self.letters, f, r.w, s, same) {
                return self.letters.draw_in(self.list, f, r, a, c, &s);
            }
        }
        let wait = kit::text(self.list, self.letters, f, r, a, c, s, self.run);
        self.wait = self.wait.min(wait);
    }
}
/// How a thing that can be touched is right now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Feel {
    /// Under the finger, or its button is held
    pub down: bool,
    /// Switched on, or the present choice
    pub on: bool,
    /// The row the buttons act on
    pub chosen: bool,
    pub off: bool,
    /// 0 to 1: how far it has come since it was touched, chosen or appeared
    pub t: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Play,
    Shelf,
    Queue,
    Search,
    Drawer,
    Settings,
    /// All words of the song, below; opened from the play page
    Lyrics,
    /// The ten sliders, below; it lies on the ground of the settings
    Equalizer,
    /// The ring and the way through the lists, only for a theme with `Way::Wheel`
    Wheel,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Plain,
    Wheel,
    Jukebox,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Play,
    Pause,
    Prev,
    Next,
}
/// What stands at the right end of a chosen song: `다음에`, or `넣음` when it is in
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Push {
    pub at: Rect,
    pub feel: Feel,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyKind {
    Letter,
    /// Shift, language
    Mode,
    Space,
    Back,
    /// Show the answers
    Go,
}
/// Places on the lower screen that are the same in every theme, because the hand remembers them.
pub mod at {
    use ft_draw::Rect;
    pub const TABS: [Rect; 5] = {
        let mut r = [Rect::new(0.0, 0.0, 64.0, 28.0); 5];
        let mut i = 1;
        while i < 5 {
            r[i].x = 64.0 * i as f32;
            i += 1;
        }
        r
    };
    /// What lies under the tabs and over the small player
    pub const PAPER: Rect = Rect::new(7.0, 28.0, 306.0, 172.0);
    /// Star, title and time; the line for the place in the song: `x` to `x + w` is the whole song, its middle is at y 62
    pub const TRACK: Rect = Rect::new(10.0, 34.0, 300.0, 43.0);
    pub const STAR: (f32, f32) = (27.0, 45.0);
    pub const LINE: Rect = Rect::new(22.0, 59.0, 276.0, 7.0);
    /// Middle and radius of the big buttons
    pub const BIG: [(f32, f32, f32); 3] = [(56.0, 134.0, 33.0), (160.0, 134.0, 46.0), (264.0, 134.0, 33.0)];
    pub const SMALL: [Rect; 4] = [
        Rect::new(12.0, 202.0, 69.0, 28.0),
        Rect::new(88.0, 202.0, 69.0, 28.0),
        Rect::new(163.0, 202.0, 69.0, 28.0),
        Rect::new(239.0, 202.0, 69.0, 28.0),
    ];
    /// The small player, and the middle of its button (radius 12)
    pub const MINI: Rect = Rect::new(7.0, 203.0, 308.0, 32.0);
    pub const MINI_BUTTON: (f32, f32) = (284.0, 219.0);
    /// Ten columns. Knob centre: y + 10 (top) to y + 106 (bottom). Names in the last 20 points.
    pub const EQ: [Rect; 10] = {
        let mut r = [Rect::new(10.0, 63.0, 30.0, 136.0); 10];
        let mut i = 1;
        while i < 10 {
            r[i].x += i as f32 * 30.0;
            i += 1;
        }
        r
    };
    pub const SPECTRUM: Rect = Rect::new(12.0, 30.0, 376.0, 200.0);
    pub const WHEEL: ((f32, f32), f32, f32) = ((160.0, 115.0), 83.0, 31.0);
    /// The number of a row takes so much of its left side, for a theme with `Way::Jukebox`
    pub const NUMBER: f32 = 36.0;
    /// Beside the wheel: the same list, to be touched
    pub const SHOW: Rect = Rect::new(250.0, 34.0, 58.0, 24.0);
    /// What is typed in the search
    pub const TYPED: Rect = Rect::new(8.0, 32.0, 304.0, 24.0);
}
/// Places a theme may choose, for lists that have no strip of letters. Where a strip is shown that would lie over the rows,
/// rows and `push` end 2 points before it. Other positions are shared across themes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Places {
    /// Where the rows of a list lie, for the ordinary and the large letters
    pub rows: [Rect; 2],
    /// Height of a row; the rows field is a whole number of them
    pub row: [f32; 2],
    /// `다음에`, counted from the top left corner of its row
    pub push: [Rect; 2],
    /// The strip of first letters
    pub letters: Rect,
    /// The two buttons above a list (`모두`, `셔플`)
    pub all: Rect,
    pub mix: Rect,
}

/// A small triangle that points to the right, `h` points up and down from its middle
fn pointer(l: &mut List, (x, y): (f32, f32), h: f32, c: Rgba) {
    (0..h as i32 + 1).for_each(|i| {
        let h = h - i as f32;
        l.rect(Rect::new(x - 2.0 + i as f32, y - h, 1.0, 2.0 * h), c, 0.0);
    });
}

#[allow(clippy::too_many_arguments)]
pub trait Theme: Send {
    /// Korean and English name
    fn name(&self) -> [&'static str; 2];
    /// The group of assets with everything it needs, `art::…`
    fn group(&self) -> u16;
    fn places(&self) -> &Places;
    /// The upper screen while a song plays. Shows the cover somewhere natural.
    fn scene(&mut self) -> &mut dyn Scene;
    /// Boxes, background and labels for choosing records
    fn dress(&self) -> &Dress;
    /// Display cases have their own horizon, lighting and floor. A playback scene cannot bleed through.
    fn rack(&self) -> Dress {
        let mut d = *self.dress();
        if let Some(room) = crate::art::records::panel(self.group(), false) {
            d.room = room;
            d.ground = 89.0;
            d.room_z = 11.0;
        }
        d
    }
    /// Album navigation, cover requests and input stay with the player.
    /// A theme may present that selection differently on the upper display.
    fn album_shelf(&mut self, p: &mut Pen, albums: &mut crate::scene::crates::Crates) -> bool {
        albums.draw(p.m, &self.rack(), p.list, p.letters)
    }

    /// Everything that lies still under the other things, for each page
    fn ground(&mut self, p: &mut Pen, page: Page);
    /// `names`: that of the open list ends with ` ▾`, because it can be changed there; `kit::tab` makes an arrow of that.
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]);
    /// Star, title, time and progress line of the play page. `grab`: the place the finger drags to, 0 to 1. When nothing plays
    /// the title stays empty, here and in `mini`: the scene says it.
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel);
    /// The three big buttons
    fn transport(&mut self, p: &mut Pen, middle: Sign, feel: [Feel; 3]);
    /// The four small ones: name, and the value if it switches something
    fn small(&mut self, p: &mut Pen, at: Rect, name: &str, value: Option<&str>, feel: Feel);
    /// Name and note above a list, and its buttons (`all`, `mix`). With `p.end` nothing reaches further to the right than that.
    fn head(&mut self, p: &mut Pen, name: &str, note: &str, buttons: Option<[Feel; 2]>);
    /// Any other button above a list: `비우기`, `비울까요?`, `저장`, `고치기`; also `버릴까요?` beside a row
    fn button(&mut self, p: &mut Pen, at: Rect, name: &str, feel: Feel) {
        match p.button_room(at, name, 6.0) {
            Ok(room) => self.small(p, room, name, None, feel),
            Err(room) => {
                self.small(p, at, "", None, feel);
                p.minus(room, self.dress().ink);
            }
        }
    }
    /// One row. In the queue (`p.page`) there is no `push`; the 32 points at its right end are the handle for moving it.
    /// `feel.down` with `feel.t` above 0: it is being moved and lies above the others.
    fn row(&mut self, p: &mut Pen, at: Rect, row: &Row, feel: Feel, push: Option<Push>);
    /// The strip of first letters in `Places::letters`, evenly spaced: letter `i` of `n` has its middle at `(i + 0.5) / n` of
    /// the height. There are never more than fit (9 points each). `now`: the one the list stands at.
    fn letters(&mut self, p: &mut Pen, letters: &[&str], now: Option<usize>, feel: Feel);
    /// The letter under the finger, large, beside the strip; `y`: height of the finger. `t`: 0 to 1, coming and going
    fn bubble(&mut self, p: &mut Pen, y: f32, letter: &str, t: f32);
    /// Where the visible part of a long list lies in the whole, 0 to 1, when there is no strip of letters
    fn scroll(&mut self, p: &mut Pen, at: Rect, from: f32, to: f32) {
        let (rule, ink) = (self.dress().rule, self.dress().note);
        p.list.rect(at, rule, 0.0);
        let y = libm::roundf(at.y + at.h * from);
        p.list.rect(Rect::new(at.x, y, at.w, libm::roundf(at.h * (to - from)).max(8.0)), ink, 0.0);
    }
    /// A page or list with nothing in it: the empty thing of this theme, what is missing, and a small line below (may be empty)
    fn empty(&mut self, p: &mut Pen, text: &str, note: &str);
    /// A folder with nothing in it but the way up: `at` is the room below that row
    fn bare(&mut self, p: &mut Pen, at: Rect, text: &str, note: &str) {
        let ink = self.dress().note;
        let y = libm::roundf(at.y + at.h / 2.0 - 16.0);
        p.letters.draw_in(p.list, Font::Body, Rect { y, h: 16.0, ..at }, Align::Middle, ink, text);
        p.letters.draw_in(p.list, Font::Small, Rect { y: y + 18.0, h: 12.0, ..at }, Align::Middle, ink, note);
    }
    /// The player at the bottom of the other pages. `feel`: its button; `feel.chosen`: the rest of it is under the finger
    fn mini(&mut self, p: &mut Pen, now: &Now, feel: Feel);
    /// One line of the words of a song on the lower page; `feel.on`: it is sung now. Long ones are broken so that they fit into
    /// `at` less 30 points, in every font; `p.index`: which part of its line this is, 0 for the first (a sign goes there).
    fn line(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel);
    /// `at` is where it is touched, 30x34 and next to each other: draw it a little smaller. `Mode` has the names `⇧` (draw your
    /// own arrow; `feel.on`: for the next letter, with `feel.chosen`: until it is touched again) and `한글`, `ABC`. `Back`: draw
    /// your own sign, no name.
    fn key(&mut self, p: &mut Pen, at: Rect, name: &str, kind: KeyKind, feel: Feel);
    /// The digit that a letter key of the first row gives when it is held, small in its corner
    fn digit(&mut self, p: &mut Pen, at: Rect, digit: &str) {
        let c = self.dress().note;
        p.letters.draw(p.list, Font::Small, at.x + at.w - 9.0, at.y + 3.0, c, digit);
    }
    /// What was typed, at `at::TYPED`, with the open syllable marked; `blink`: with the place where the next letter comes. It is
    /// on as long as the keyboard is shown, nothing blinks.
    fn typed(&mut self, p: &mut Pen, text: &str, open: bool, blink: bool);
    /// The answers on the upper screen while typing: a layout for none, one, a few, many. How many of each kind there are:
    /// `p.words.answers(p.m.model.found())`; what was typed: `p.m.model.typed()`. Never called with nothing typed.
    fn answers(
        &mut self,
        p: &mut Pen,
        rows: &[(Row, Option<core::ops::Range<usize>>)],
        first: u32,
        total: u32,
        chosen: Option<u32>,
    );
    /// A sheet with choices that comes out of the thing that was touched. Open is `kit::unfold(at, from, t)`; the choices are
    /// clipped to that.
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32);
    fn choice(&mut self, p: &mut Pen, at: Rect, name: &str, feel: Feel);
    /// One of the themes to choose from: its picture is drawn already, `name` is the place below it. Names are long and the place
    /// is narrow, so the mark for the present one is a frame around the picture. For a theme whose `dress().ink` cannot be
    /// read on its `sheet`: draw your own.
    fn tile(&mut self, p: &mut Pen, picture: Rect, at: Rect, name: &str, feel: Feel) {
        self.choice(p, at, "", Feel { on: false, ..feel });
        let d = *self.dress();
        if feel.on {
            let (r, c) = (picture.inset(-3.0), d.ink);
            for side in [
                Rect { h: 2.0, ..r },
                Rect { y: r.y + r.h - 2.0, h: 2.0, ..r },
                Rect { w: 2.0, ..r },
                Rect { x: r.x + r.w - 2.0, w: 2.0, ..r },
            ] {
                p.list.rect(side, c, 0.0);
            }
        }
        p.letters.label(p.list, Font::Body, at, Align::Middle, d.ink, name);
    }
    /// The present value at the right end of a choice that leads to another sheet (`자동 멈춤`: `30분`)
    fn choice_value(&mut self, p: &mut Pen, at: Rect, value: &str) {
        let c = self.dress().note;
        p.letters.label(p.list, Font::Body, Rect::new(at.x, at.y, at.w - 12.0, at.h), Align::Right, c, value);
    }
    /// The four groups of the settings; `feel.on` is the open one
    fn parts(&mut self, p: &mut Pen, at: &[Rect; 4], names: &[&str; 4], feel: &[Feel; 4]) {
        for i in 0..4 {
            self.small(p, at[i], names[i], None, feel[i]);
        }
    }
    /// One line of the settings: name and the possible values, the present one filled. The values lie exactly in
    /// `kit::cells(p.letters, p.large, at, values)`. A single value opens a sheet with choices when it is touched;
    /// with `now` 1 it is a button that does something at once.
    /// `chosen` in all of `feel`: the buttons act on this line (never when it is used with a finger).
    fn setting(&mut self, p: &mut Pen, at: Rect, name: &str, values: &[&str], now: usize, feel: &[Feel]);
    /// Name and value that only inform: details of a song, numbers of the card
    fn fact(&mut self, p: &mut Pen, at: Rect, name: &str, value: &str);
    /// One line that says something for a moment, coming up behind the player at the bottom. `t`: 0 to 1, how far it is out
    fn note(&mut self, p: &mut Pen, text: &str, t: f32);
    /// Clock, battery and the like on the upper screen, over any scene
    fn status(&mut self, p: &mut Pen, s: &Status);
    /// Said before the scene is drawn: `lyrics` will lie over it, so that what they cover may be left out
    fn sings(&mut self, _on: bool) {}
    /// Words of the song over the scene: before, now, after. The present ones may be too long for one line or in two languages
    /// with `\n` between them: `build::sung` takes them apart.
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32);
    /// Lower screen, over Settings ground. Gains in half dB (-24..24); see at::EQ.
    fn equalizer(
        &mut self,
        p: &mut Pen,
        at: &[Rect; 10],
        gains: &[i8; 10],
        names: &[&str; 10],
        feel: &[Feel; 10],
        on: bool,
    ) {
        let d = self.dress();
        p.list.nine(&d.label, Rect::new(7., 62., 306., 138.), Rgba::WHITE, 0.);
        for (i, r) in at.iter().enumerate() {
            let x = r.x + 15.;
            let y = r.y + 58. - 2. * gains[i] as f32;
            let ink = if on || feel[i].chosen { d.ink } else { d.note };
            for j in -4..=4 {
                let w = if j == 0 { 24. } else { 12. };
                p.list.rect(Rect::new(x - w * 0.5, r.y + 58. + 12. * j as f32, w, 1.), d.rule, 0.);
            }
            p.list.rect(Rect::new(x - 1., r.y + 9., 3., 99.), d.note, 0.);
            let c = if feel[i].chosen { d.ink } else { d.rule };
            p.list.shade(Rect::new(x - 10., y - 6., 21., 13.), c.mix(Rgba::WHITE, 0.28), c, 0.);
            p.list.rect(Rect::new(x - 9., y, 19., 1.), if feel[i].chosen { d.edge } else { d.ink }, 0.);
            p.letters.label(p.list, Font::Small, Rect::new(r.x, r.y + 114., r.w, 18.), Align::Middle, ink, names[i]);
        }
    }
    /// Upper screen, status above. Left/right are 96 PCM points each (128 = silence).
    /// Bands and held peaks: 24 each, low to high. Levels: L,R. All unsigned, 0..255.
    fn spectrum(
        &mut self,
        p: &mut Pen,
        at: Rect,
        left: &[u8],
        right: &[u8],
        bands: &[u8; 24],
        peaks: &[u8; 24],
        levels: [u8; 2],
    ) {
        let d = self.dress();
        p.list.nine(&d.label, at, Rgba::WHITE, 0.);
        for (j, wave) in [left, right].iter().enumerate() {
            let y = at.y + 28. + j as f32 * 36.;
            let dx = (at.w - 40.) / wave.len().max(1) as f32;
            p.letters.label(
                p.list,
                Font::Body,
                Rect::new(at.x + 8., y - 10., 18., 20.),
                Align::Middle,
                d.ink,
                ["L", "R"][j],
            );
            let mut prev = y;
            for (i, v) in wave.iter().enumerate() {
                let b = y + (128. - *v as f32) * 0.1;
                p.list.rect(Rect::new(at.x + 28. + dx * i as f32, b.min(prev), dx, 1. + (prev - b).abs()), d.ink, 0.);
                prev = b;
            }
            p.list.rect(Rect::new(at.x + 28., y + 15., (at.w - 40.) * levels[j] as f32 / 255., 2.), d.note, 0.);
        }
        let dx = (at.w - 24.) / 24.;
        for i in 0..24 {
            let x = at.x + 13. + i as f32 * dx;
            let y = at.y + at.h - 12.;
            let h = bands[i] as f32 * 0.38;
            p.list.shade(Rect::new(x, y - h, dx - 3., h), d.note, d.ink, 0.);
            p.list.rect(Rect::new(x, y - peaks[i] as f32 * 0.38 - 2., dx - 3., 2.), d.ink, 0.);
        }
    }
    fn way(&self) -> Way {
        Way::Plain
    }
    /// Extra controls on the playback dial. Other themes keep their transport keys.
    fn dial_track(&mut self, _p: &mut Pen, _now: &Now, _star: Feel, _scrub: Option<u32>) {}
    /// Lower screen; angle clockwise in radians from top. MENU, next, play/pause, previous, centre.
    /// Centre on = seeking. See at::WHEEL.
    fn wheel(&mut self, p: &mut Pen, middle: (f32, f32), radius: f32, hub: f32, _angle: f32, feel: [Feel; 5]) {
        let d = self.dress();
        let (x, y) = middle;
        let (dark, light) = (|c: Rgba, t| c.mix(Rgba::BLACK, t), |c: Rgba, t| c.mix(Rgba::WHITE, t));
        // a turned disc with a rounded edge, and a key of its own in a hollow in its middle; the light comes from above
        let shade = Rgba::BLACK.fade(0.0);
        kit::ring(p.list, (x, y + 3.0), (radius + 5.0, [shade; 2]), (radius - 3.0, [Rgba::BLACK.fade(0.4); 2]));
        let (face, edge) = ([light(d.rule, 0.1), dark(d.rule, 0.08)], [light(d.rule, 0.5), dark(d.rule, 0.5)]);
        let key = if feel[4].down || feel[4].on { d.note } else { d.edge };
        let (hollow, rim) = ([dark(d.rule, 0.55), dark(d.rule, 0.2)], [light(key, 0.6), dark(key, 0.35)]);
        let pressed = feel[4].down as usize;
        let top = [[light(key, 0.12), dark(key, 0.06)], [dark(key, 0.15), key]][pressed];
        let rim = [rim, [rim[1], rim[0]]][pressed];
        for (outer, inner) in [
            ((radius + 1.0, edge.map(|c| c.fade(0.0))), (radius, edge)),
            ((radius, edge), (radius - 4.0, face)),
            ((radius - 4.0, face), (hub + 4.0, face)),
            ((hub + 4.0, face), (hub + 3.0, hollow)),
            ((hub + 3.0, hollow), (hub + 1.0, hollow)),
            ((hub + 1.0, hollow), (hub, rim)),
            ((hub, rim), (hub - 3.0, top)),
            ((hub - 3.0, top), (0.0, [top[0].mix(top[1], 0.5); 2])),
        ] {
            kit::ring(p.list, middle, outer, inner);
        }
        let a = (radius + hub) * 0.5;
        p.letters.label(p.list, Font::Body, Rect::new(x - 25., y - a - 10., 50., 20.), Align::Middle, d.ink, "MENU");
        for (j, (cx, cy, dir)) in [(x + a, y, 1.), (x - 5., y + a, 1.), (x - a, y, -1.)].into_iter().enumerate() {
            let c = if feel[j + 1].down { d.note } else { d.ink };
            for i in 0..10 {
                let h = 6. - 0.5 * i as f32;
                p.list.rect(Rect::new(cx + dir * (i as f32 - 5.), cy - h, 1., 2. * h), c, 0.);
            }
            p.list.rect(Rect::new(cx + dir * 7., cy - 6., 3., 12.), c, 0.);
            if j == 1 {
                p.list.rect(Rect::new(cx + 12., cy - 6., 3., 12.), c, 0.);
            }
        }
    }
    /// Upper screen, status above: the list the wheel goes through. `rows` are the ones that are seen, eight at most; `first` is
    /// the number of the first of them, `total` how many there are. `letter`: shown large while the wheel jumps by letters, and
    /// how much of it is seen, 0 to 1.
    fn wheel_list(
        &mut self,
        p: &mut Pen,
        title: &str,
        rows: &[Row],
        first: u32,
        total: u32,
        chosen: u32,
        letter: (&str, f32),
    ) {
        const TOP: f32 = 58.0;
        const ROW: f32 = 21.5;
        let d = *self.dress();
        let (w, h) = d.room.size();
        p.list.sprite(&d.room, (400.0 - w) / 2.0, (240.0 - h) / 2.0, Rgba::WHITE, d.room_z);
        p.list.nine(&d.label, Rect::new(48.0, 27.0, 304.0, 209.0), Rgba::WHITE, 0.0);
        p.text(Font::Bold, Rect::new(64.0, 34.0, 272.0, 16.0), Align::Middle, d.ink, title);
        p.list.rect(Rect::new(58.0, 54.0, 284.0, 1.0), d.rule, 0.0);
        let (font, run) = (p.font(), p.run);
        for (i, row) in rows.iter().enumerate() {
            let r = Rect::new(58.0, TOP + i as f32 * ROW, 276.0, ROW);
            let here = first + i as u32 == chosen;
            if here {
                p.list.rect(r, d.rule.fade(0.55), 0.0);
            }
            p.run = if here { run } else { 0.0 };
            let c = if row.broken { d.note } else { d.ink };
            if row.playing {
                pointer(p.list, (r.x + 7.0, r.y + ROW / 2.0), 3.5, d.ink);
            }
            let name = p.letters.centre(font, Rect { x: r.x + 14.0, w: r.w - 58.0, ..r });
            p.text(font, name, Align::Left, c, row.name);
            if matches!(row.kind, crate::model::Kind::Song(_)) {
                let time = Rect { w: r.w - 6.0, ..r };
                p.letters.label(p.list, Font::Body, time, Align::Right, d.note, &crate::words::length(row.ms));
            } else if !row.playing {
                pointer(p.list, (r.x + r.w - 9.0, r.y + ROW / 2.0), 3.5, d.note);
            }
        }
        p.run = run;
        if total > rows.len() as u32 {
            let (y, h) = (TOP, ROW * 8.0);
            let long = (h * rows.len() as f32 / total as f32).max(8.0);
            let at = (h - long) * first as f32 / (total - rows.len() as u32) as f32;
            p.list.rect(Rect::new(339.0, y, 2.0, h), d.rule.fade(0.5), 0.0);
            p.list.rect(Rect::new(338.0, y + at, 4.0, long), d.note, 0.0);
        }
        if letter.1 > 0.0 {
            p.list.nine(&d.label, Rect::new(164.0, 100.0, 72.0, 72.0), Rgba::WHITE.fade(letter.1), 0.0);
            let wide = p.letters.width(Font::Title, letter.0) as f32 * 2.0;
            let r = p.letters.centre(Font::Title, Rect::new(0.0, 0.0, 36.0, 36.0));
            p.letters.twice(p.list, Font::Title, 200.0 - wide / 2.0, 100.0 + 2.0 * r.y, d.ink.fade(letter.1), letter.0);
        }
    }
    /// A..K or 1..9, in reading order, over the list ground. Unavailable numbers have feel.off.
    fn keys_of_choice(&mut self, p: &mut Pen, at: &[Rect], names: &[&str], lit: &[Feel]) {
        for ((r, name), f) in at.iter().zip(names).zip(lit) {
            self.key(p, *r, name, KeyKind::Letter, *f);
        }
    }
    /// Sounds of this theme for what the hand does; `None` = silent
    fn sound(&self, s: Touch) -> Option<u16>;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Tab,
    Row,
    Open,
    Close,
    Press,
    Release,
    On,
    Off,
    Push,
    Unpush,
    Key,
    Star,
    /// One record passes by
    Flip,
    /// The end of a list, something that is not possible
    Stop,
}
/// Themes by their number in the settings.
pub const SHOP: i32 = 0;
pub const LAGOON: i32 = 1;
pub const BOOK: i32 = 2;
/// Theme with this number; the first one for numbers that do not exist (yet).
pub fn theme(number: i32) -> Box<dyn Theme> {
    match number {
        LAGOON => Box::new(lagoon::Lagoon::default()),
        BOOK => Box::new(crate::scene::book::Book::new()),
        _ => themes::theme(number).unwrap_or_else(|| Box::new(shop::Shop::new())),
    }
}
/// Numbers and names of the themes that can be chosen
pub fn offers() -> Vec<(i32, [&'static str; 2])> {
    let first =
        [(SHOP, ["음반 가게", "Record Shop"]), (LAGOON, ["라군 CD", "Lagoon CD"]), (BOOK, ["펼침책", "Pop-up Book"])];
    // The catalogue and thumbnails use permanent settings IDs. Only the picker groups the two wheels.
    let mut choices = Vec::with_capacity(first.len() + themes::ALL.len());
    choices.extend(first);
    let mut after_classic = None;
    for (t, id) in themes::ALL.iter().zip(themes::FIRST..) {
        if (t.make)().is_none() {
            continue;
        }
        match (t.group, after_classic) {
            (crate::art::WHEELBLACK, Some(at)) => choices.insert(at, (id, t.name)),
            _ => choices.push((id, t.name)),
        }
        if t.group == crate::art::WHEEL {
            after_classic = Some(choices.len());
        }
    }
    choices
}
/// The small picture of a theme in the list to choose from: a print of its upper screen, made by `tools/thumbs.py`
pub fn thumb(l: &mut List, number: i32, at: Rect, there: bool) {
    l.rect(Rect::new(at.x - 1.0, at.y - 1.0, at.w + 2.0, at.h + 2.0), Rgba::hex(0x201810).fade(0.45), 0.0);
    match there {
        true => l.sprite(&print(number), at.x, at.y, Rgba::WHITE, 0.0),
        false => l.rect(at, Rgba::hex(0xE9E4DA), 0.0),
    }
}
/// Where the print of a theme lies on the sheet with all of them: five in a row
fn print(number: i32) -> Sprite {
    // Five nearest-filtered 51×32 cells per row fit the original 256² atlas.
    let n = number.clamp(0, 39) as u16;
    Sprite { tex: crate::art::thumbs::ALL, x: 51 * (n % 5), y: 32 * (n / 5), w: 51, h: 32, scale: 1 }
}
/// The bar of the volume while the slider moves, on the theme's label, between the clock and the battery where no theme shows
/// anything; `signs`: where the signs left of the battery begin. `loud`: 0 to 63; `t`: how much of it is to be seen. All cells have the same size and distance, whatever the volume.
pub fn volume(l: &mut List, d: &Dress, signs: f32, loud: u8, t: f32) {
    let r = Rect::new((signs - 6.0 - 168.0).clamp(60.0, 126.0), 0.0, 168.0, 28.0);
    l.nine(&d.label, r, Rgba::WHITE.fade(t), 0.0);
    let (x, y, ink) = (r.x + 12.0, r.y + 7.0, d.ink.fade(t));
    // a loudspeaker: box, cone, and as many waves as there is sound
    l.rect(Rect::new(x, y + 4.0, 3.0, 4.0), ink, 0.0);
    (0..4).for_each(|i| l.rect(Rect::new(x + 3.0 + i as f32, y + 3.0 - i as f32, 1.0, 6.0 + 2.0 * i as f32), ink, 0.0));
    for (i, _) in [1, 32].into_iter().enumerate().filter(|w| loud >= w.1) {
        let (x, k) = (x + 8.0 + 2.0 * i as f32, i as f32);
        l.rect(Rect::new(x, y + 4.0 - 2.0 * k, 1.0, 4.0 + 4.0 * k), ink, 0.0);
    }
    for i in 0..16 {
        let full = (loud as f32 * 16.0 / 63.0 - i as f32).clamp(0.0, 1.0);
        l.rect(Rect::new(r.x + 28.0 + 8.0 * i as f32, y + 1.0, 6.0, 10.0), d.rule.mix(d.ink, full).fade(t), 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_wheels_share_a_row_without_renumbering_any_theme() {
        let all = offers();
        let numbers: Vec<_> = all.iter().map(|entry| entry.0).collect();
        let expected: Vec<_> = (0..=3).chain([26]).chain(4..26).chain(27..36).collect();
        assert_eq!(numbers, expected);
        assert_eq!(all[3].1, ["휠 클래식", "Wheel Classic"]);
        assert_eq!(all[4].1, ["휠 블랙", "Wheel Black"]);
        assert_eq!(theme(3).group(), crate::art::WHEEL);
        assert_eq!(theme(26).group(), crate::art::WHEELBLACK);
    }
    #[test]
    fn all_prints_have_room_and_the_desktops_follow_the_new_year() {
        let list = offers();
        let end = &list[list.len() - 9..];
        assert_eq!(theme(end[0].0).group(), crate::art::YEAR2027);
        assert_eq!(theme(end[1].0).group(), crate::art::YEAR2027N);
        assert_eq!(theme(end[2].0).group(), crate::art::AERO);
        assert_eq!(theme(end[3].0).group(), crate::art::LEOPARD);
        assert_eq!(theme(end[4].0).group(), crate::art::SEVEN);
        assert_eq!(theme(end[5].0).group(), crate::art::SNOWLEO);
        assert_eq!(theme(end[6].0).group(), crate::art::CANYON);
        assert_eq!(theme(end[7].0).group(), crate::art::KOI);
        assert_eq!(theme(end[8].0).group(), crate::art::CATCHER);
        assert!(crate::art::GROUPS.len() <= 64);
        let mut occupied = std::collections::HashSet::new();
        for (id, _) in list {
            let thumb = print(id);
            assert!((0..40).contains(&id));
            assert!(occupied.insert((thumb.x, thumb.y)));
            assert!(thumb.x + thumb.w <= 256 && thumb.y + thumb.h <= 256);
        }
    }
    /// Whoever adds a theme also makes its small picture: `tools/thumbs.py`
    #[test]
    fn every_theme_has_its_print() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../art/thumbs");
        for (number, name) in offers() {
            assert!(std::fs::exists(std::format!("{folder}/{number:02}.png")).unwrap(), "no print of {}", name[1]);
            let p = print(number);
            assert!(p.x + p.w <= 256 && p.y + p.h <= 256);
        }
    }
}
