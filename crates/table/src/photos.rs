// SPDX-License-Identifier: GPL-3.0-only
//! Looking at photographs. An envelope of the photo shop for every folder with pictures; out of it the
//! prints come and lie about below, the chosen one large above; and one of them over both screens, to go close, to turn it, to
//! look at it with both eyes, to cut a sticker out of it. Nothing here writes to a picture or beside it.
use crate::{
    art,
    kit::{self, Askew, Bar, Choice, Did, Hand, Keys, Noise, Pen, Picked, Press, Sheet, Side, Sound, Stock},
    page,
    spread::Roll,
    work::{self, Asked},
};
use alloc::{boxed::Box, format, string::String, vec, vec::Vec};
use ft_base::{Error, Res};
use ft_draw::{Blend, Font, List, Rect, Rgba, Tex, Type, Upload};
use ft_drawer::store;
use ft_photo::{Album, Viewer};
use ft_view::{
    input::Phase,
    scene::Moment,
    toy::{Given, Toy, Want},
    words::Words,
    Input, Intent,
};

mod cut;
mod envelopes;
mod film;
mod find;
mod lay;
mod look;
mod prints;
#[cfg(test)]
mod tests;

use cut::Cut;
use envelopes::Shop;
use look::{bounds, Four, Look};
use prints::Prints;

pub fn new() -> Box<dyn Toy> {
    Box::new(Photos::default())
}
/// The lower screen down to the bar
const HIGH: f32 = 204.0;
/// Where the picture lies on the lower screen while it is large above, without its rim
const LOW: Rect = Rect::new(14.0, 9.0, 292.0, 186.0);
/// Where it lies on the mat of the upper screen
const ON_MAT: Rect = Rect::new(40.0, 13.0, 320.0, 172.0);
const RIM: f32 = 5.0;
/// Rows and columns of the prints that lie about
const ACROSS: usize = 4;
const STEP: (f32, f32) = (76.0, 62.0);
const FIRST: (f32, f32) = (46.0, 96.0);
/// Memory for the names of one envelope
const NAMES: usize = 700 << 10;
/// Seconds from the mat to the whole screen
const GROW: f32 = 0.22;
/// Seconds until the prints lie where they fall
const SPILL: f32 = 0.42;

/// A file with a picture. The moving notes of old have the same ending as one kind of picture: a leaf of theirs stands for them.
fn picture(card: &dyn ft_base::Files, path: &str) -> Res<Box<dyn ft_base::Source>> {
    let mut file = card.open(path)?;
    if ft_base::files::ext(path).eq_ignore_ascii_case("ppm") {
        if let Some(leaf) = crate::flip::one_leaf(&mut *file)? {
            return Ok(Box::new(alloc::sync::Arc::new(leaf)));
        }
    }
    Ok(file)
}
fn small_file(
    card: &dyn ft_base::Files,
    path: &str,
    quick: bool,
    fit: ft_image::Fit,
    limit: usize,
) -> Res<(ft_photo::Info, ft_photo::Layer, ft_photo::Job)> {
    let jps = path.to_ascii_lowercase().ends_with(".jps");
    let result = ft_photo::small(picture(card, path)?, jps, quick, fit, limit);
    if matches!(result, Err(Error::Bad(_) | Error::Unsupported(_) | Error::TooBig | Error::Short)) {
        if let Some(f) = ft_image::companion(path).and_then(|p| card.open(&p).ok()) {
            if let Ok(found) = ft_photo::small(f, false, quick, fit, limit) {
                if matches!(found.0.kind, ft_photo::Format::Pages) {
                    return Ok(found);
                }
            }
        }
    }
    result
}
/// A few steps of a decoder, 0.2 to 0.4 ms each on the old console
fn some_steps(job: &mut ft_photo::Job) -> Res<bool> {
    for _ in 0..6 {
        if job.step()? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// By themselves the pictures go on after so many seconds, or with every song.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Slide {
    #[default]
    Off,
    After(u8),
    Song,
}
impl Slide {
    const ALL: [Slide; 5] = [Slide::Off, Slide::After(5), Slide::After(10), Slide::After(30), Slide::Song];
    fn next(self) -> Slide {
        let i = Slide::ALL.iter().position(|&s| s == self).unwrap_or(0);
        Slide::ALL[(i + 1) % Slide::ALL.len()]
    }
    fn name(self, w: &Words) -> String {
        match self {
            Slide::Off => w.off.into(),
            Slide::After(s) => w.trf("{0}초", "{0} s", &[&s]), // tr: {0} seconds, as short as it can be
            Slide::Song => w.tr("곡마다", "Every song").into(), // tr: the next photo with the next song
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Thing {
    Print(usize),
    Envelope,
    /// Gives this picture to the page that asked for one.
    Take,
    /// The pictures go on by themselves; touched, they stop.
    Slide,
}
/// What the slip offers
#[derive(Clone, Copy, Debug, PartialEq)]
enum Do {
    Take,
    Open,
    Slide,
    Cut,
    Note,
    Back,
    Depth,
}
/// The prints of one envelope
struct Open {
    name: String,
    look: Look,
    roll: Roll,
    /// How far they have come out
    out: f32,
    /// How far the chosen one has grown over the screen, and where to
    grow: f32,
    large: bool,
    /// How far the whole of it has come up from the pile, below, when only a part is seen above
    near: f32,
    /// The pen pushes the picture aside (or rolls the pile): decided when it has gone a little way
    aside: Option<bool>,
    /// How far the chosen print has come up to the mat above, and the one before it that it pushes away
    laid: f32,
    before: Option<(usize, Four)>,
    /// How far it is turned over, 0 to 1, and to which side
    turn: f32,
    back: bool,
    /// How far the hand has pushed the large picture aside
    push: f32,
    /// The scale that was asked for, and the place that stays where it is
    aim: Option<(f32, [f32; 2])>,
    /// The last touch that was let go: when and where, for the second one
    tap: Option<(u64, (f32, f32))>,
    slid: f32,
    song: u32,
}
type Listed = (String, Asked<Res<Viewer>>);
/// The chosen envelope is looked into while it still lies there: its first prints are at hand when it is opened.
#[derive(Default)]
struct Ahead {
    dirs: Vec<String>,
    asked: Option<Asked<Res<Viewer>>>,
    open: Option<Open>,
    /// It has been looked into, with whatever came of it.
    seen: bool,
}
impl Ahead {
    fn forget(&mut self) {
        if let Some(asked) = core::mem::take(self).asked {
            asked.stop();
        }
    }
}

#[derive(Default)]
struct Photos {
    large_heap: bool,
    hand: Hand,
    bar: Bar,
    noise: Noise,
    press: Press<Thing>,
    slip: Option<(Sheet, Vec<Do>)>,
    shop: Shop,
    prints: Option<Prints>,
    listing: Option<Listed>,
    ahead: Ahead,
    /// When and where the pen opened an envelope: the second tap of two is not meant for the prints that fall there.
    opened: Option<(u64, (f32, f32))>,
    /// An envelope that could not be opened
    failed: Option<Error>,
    open: Option<Open>,
    cut: Option<Cut>,
    /// One that was left: its texture goes back with the next pictures.
    old: Option<Cut>,
    /// Stickers that the card has not taken yet
    putting: Vec<Asked<Res<String>>>,
    slide: Slide,
    /// Somebody wants one picture.
    choose: bool,
    answer: Option<String>,
    /// It was opened with this picture: the way back leads out at once.
    direct: Option<String>,
    want: Option<Want>,
    fresh: bool,
    begun: bool,
    gone: bool,
    /// The strength of the depth that was drawn
    depth: f32,
}
impl Photos {
    fn prints(&mut self) -> &mut Prints {
        self.prints.get_or_insert_with(|| Prints::on(Tex::page(0)))
    }
    fn begin(&mut self, m: &Moment, out: &mut Vec<Intent>) {
        self.large_heap = m.model.status().new;
        let kept = core::str::from_utf8(m.model.kept(page::PHOTOS)).unwrap_or("");
        let mut kept = kept.split('\n');
        self.slide = match kept.next().unwrap_or("") {
            "song" => Slide::Song,
            s => s.parse().map_or(Slide::Off, Slide::After),
        };
        if !Slide::ALL.contains(&self.slide) {
            self.slide = Slide::Off;
        }
        self.shop.last = kept.next().unwrap_or("").into();
        self.shop.known = kept.map(String::from).collect();
        match self.direct.clone() {
            Some(file) => {
                let dir = file.rsplit_once('/').map_or("/", |d| if d.0.is_empty() { "/" } else { d.0 });
                self.list(dir.rsplit('/').next().unwrap_or(""), vec![dir.into()], Some(file.clone()), false, out);
            }
            None => self.shop.begin(out),
        }
    }
    fn keep(&self, out: &mut Vec<Intent>) {
        let slide = match self.slide {
            Slide::Off => "0".into(),
            Slide::After(s) => format!("{s}"),
            Slide::Song => String::from("song"),
        };
        // the settings, the envelope that was open last, and all the folders there is room for
        let mut all: String = slide;
        for dir in core::iter::once(&self.shop.last).chain(&self.shop.known) {
            if all.len() + 1 + dir.len() > 1000 {
                break;
            }
            all.push('\n');
            all += dir;
        }
        out.push(Intent::Keep(page::PHOTOS, all.into_bytes()));
    }
    /// Asks for the pictures of an envelope. `file`: the one to begin with; `newest`: with the last one
    fn list(&mut self, name: &str, dirs: Vec<String>, file: Option<String>, newest: bool, out: &mut Vec<Intent>) {
        let asked = Self::ask(self.large_heap, dirs, file, newest, out);
        if let Some((_, old)) = self.listing.replace((name.into(), asked)) {
            old.stop();
        }
        self.failed = None;
    }
    fn ask(
        large_heap: bool,
        dirs: Vec<String>,
        file: Option<String>,
        newest: bool,
        out: &mut Vec<Intent>,
    ) -> Asked<Res<Viewer>> {
        let mut album: Option<Album> = None;
        work::steps(out, move |card| {
            let a = match &mut album {
                Some(a) => a,
                none => none.insert(Album::folders(&dirs, NAMES)?),
            };
            if !a.step(card)? {
                return Ok(None);
            }
            let Some(a) = album.take() else { return Ok(None) };
            let mut photos = a.finish()?;
            photos.retain(|p| !p.name().starts_with('.'));
            let is = |p: &ft_photo::Photo| file.as_ref().is_some_and(|f| p.path.eq_ignore_ascii_case(f));
            let at = photos.iter().position(is);
            let at = at.unwrap_or(if newest { photos.len().saturating_sub(1) } else { 0 });
            Viewer::new(photos, at, if large_heap { 44 << 20 } else { look::LIMIT }).map(Some)
        })
    }
    /// Looks into the chosen envelope as soon as the envelopes have their own prints.
    fn peek(&mut self, out: &mut Vec<Intent>) {
        let Some(e) = self.shop.chosen().filter(|_| self.open.is_none() && self.listing.is_none()) else { return };
        if self.ahead.dirs != e.dirs {
            self.ahead.forget();
            self.ahead.dirs = e.dirs.clone();
        }
        let a = &mut self.ahead;
        if let Some(asked) = &a.asked {
            match asked.take() {
                Some(Ok(v)) => a.open = Some(Open::new(String::new(), v, false)),
                // why it cannot be opened is said when somebody opens it
                Some(Err(_)) => {}
                None => return,
            }
            a.asked = None;
        } else if !a.seen && self.prints.as_ref().is_some_and(|p| !p.lacks()) {
            a.seen = true;
            a.asked = Some(Self::ask(self.large_heap, e.dirs.clone(), None, e.what != find::What::Folder, out));
        }
    }
    fn listed(&mut self, out: &mut Vec<Intent>) -> bool {
        let Some((name, asked)) = &self.listing else { return false };
        let Some(answer) = asked.take() else { return false };
        let name = name.clone();
        self.listing = None;
        match answer {
            Ok(v) => {
                // a picture that is no longer on the card: what lay round it is shown, and no other in its place
                let there = self.direct.take_if(|f| !v.current().path.eq_ignore_ascii_case(f)).is_none();
                self.open = Some(Open::new(name, v, there && self.direct.is_some()));
            }
            Err(Error::Missing) if self.direct.take().is_some() => self.shop.begin(out),
            Err(e) => self.failed = Some(e),
        }
        true
    }
    /// One level back
    fn close(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        if let Some(c) = &mut self.cut {
            // first the sticker that lies there is given up, then the cutting
            if c.lies() {
                c.begin();
                self.noise.make(m, i, out, Sound::Paper);
            } else {
                self.put_away();
            }
            return;
        }
        let Some(o) = &mut self.open else {
            if let Some((_, l)) = self.listing.take() {
                l.stop();
                self.gone |= self.direct.is_some();
            } else {
                self.gone = true;
            }
            return;
        };
        if o.is_close() {
            o.whole();
        } else if self.direct.is_some() {
            self.gone = true;
        } else if o.large {
            o.large = false;
            o.aim = None;
            o.look.viewer.reset();
            o.look.film.leave();
            o.see();
            self.noise.make(m, i, out, Sound::Paper);
        } else {
            o.look.leave();
            self.shop.begin(out);
            self.shop.leaves(o);
            self.noise.make(m, i, out, Sound::Paper);
        }
    }
    /// The scissors go away. What the card has not taken yet goes on without them.
    fn put_away(&mut self) {
        let Some(mut c) = self.cut.take() else { return };
        self.putting.extend(c.saving.take());
        self.old = Some(c);
    }
    fn offer(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        let Some(o) = &self.open else { return };
        let w = m.model.words();
        let tr = |k, e| w.tr(k, e);
        let here = o.look.is_here();
        let mut all = vec![];
        if self.choose {
            // tr: the photo goes into the page that asked for it
            all.push((Do::Take, Choice::new(tr("넣기", "Put in")).off(o.look.error().is_some())));
        }
        if !o.large {
            all.push((Do::Open, Choice::new(tr("크게", "Large")).off(!here)));
        }
        if o.count() > 1 {
            all.push((Do::Slide, Choice::new(tr("슬라이드 쇼", "Slide show")).value(&self.slide.name(w))));
        }
        // tr: a part of the photo is cut out as a sticker
        all.push((Do::Cut, Choice::new(tr("스티커로 오리기", "Cut a sticker")).off(!here)));
        if crate::MADE.contains(&page::STICKY) {
            all.push((Do::Note, Choice::new(tr("쪽지 붙이기", "Add a note"))));
        }
        if o.look.info().is_some_and(|i| i.stereo()) {
            let v = o.look.viewer.shift() as i32;
            // tr: moves both pictures of a 3D photo until they fit
            all.push((Do::Depth, Choice::new(tr("입체 맞추기", "Adjust 3D")).value(&format!("{v:+}"))));
        }
        // tr: the back of the photo, with date and place
        all.push((Do::Back, Choice::new(tr("뒷면", "Back of the photo")).on(o.back)));
        let from = if o.is_close() { Rect::new(130.0, 150.0, 60.0, 40.0) } else { o.chosen_at() };
        let (does, choices) = all.into_iter().unzip();
        self.slip = Some((Sheet::new(from, choices), does));
        self.noise.make(m, i, out, Sound::Clip);
    }
    /// True while the slip has to be drawn.
    fn slipped(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some((s, does)) = &mut self.slip else { return false };
        let picked = s.step(m.dt, &self.hand);
        let does = match picked {
            Picked::Gone => {
                self.slip = None;
                return true;
            }
            Picked::One(n) => does.get(n).copied(),
            Picked::Nothing => None,
        };
        let moves = s.moves();
        let (Some(d), Some(o)) = (does, &mut self.open) else { return moves };
        match d {
            Do::Take => self.take(),
            Do::Open => self.want = o.look_closer(),
            Do::Slide => {
                if !o.large {
                    o.enlarge();
                }
                self.slide = self.slide.next();
                (o.slid, o.song) = (0.0, m.model.now().id);
                let name = self.slide.name(m.model.words());
                self.value(Do::Slide, &name);
                self.keep(out);
            }
            Do::Depth => {
                // from far behind the glass to far before it, and round again
                let v = o.look.viewer.shift() as i32 + 2;
                let v = if v > 12 { -12 } else { v };
                o.look.viewer.stereo(true, v as f32);
                self.value(Do::Depth, &format!("{v:+}"));
            }
            Do::Back => {
                o.back = !o.back;
                if o.back && o.large {
                    o.large = false;
                    o.look.viewer.reset();
                    if self.direct.take().is_some() {
                        // it came alone; now it lies among its own
                        o.see();
                    }
                }
                self.noise.make(m, i, out, Sound::Paper);
            }
            Do::Note => {
                self.want = Some(Want::Page(page::STICKY, Given::File(o.look.path().into())));
            }
            Do::Cut => {
                o.enlarge();
                o.look.viewer.reset();
                self.cut = Some(Cut::new(o.look.path(), out));
            }
        }
        true
    }
    /// The slip stays, with another value on it.
    fn value(&mut self, of: Do, value: &str) {
        let Some((s, does)) = &mut self.slip else { return };
        if let Some(c) = does.iter().position(|&d| d == of).and_then(|n| s.choices.get_mut(n)) {
            c.value = value.into();
        }
        s.stay();
    }
    fn take(&mut self) {
        let Some(o) = &self.open else { return };
        if self.choose && o.look.error().is_none() {
            self.answer = Some(o.look.path().into());
            self.gone = true;
        }
    }
    /// The next picture when it is time for it. True when it went on.
    fn goes_on(&mut self, m: &Moment) -> bool {
        let Some(o) = &mut self.open else { return false };
        let now = m.model.now().id;
        let song = core::mem::replace(&mut o.song, now);
        if !o.large || o.grow < 1.0 || self.slide == Slide::Off {
            o.slid = 0.0;
            return false;
        }
        // nobody is disturbed while he looks closely
        let calm = o.aim.is_none() && o.push == 0.0 && o.look.viewer.scale() <= o.look.viewer.whole();
        if !calm || self.hand.finger.is_down() || !o.look.is_here() && o.look.error().is_none() {
            return false;
        }
        o.slid += m.dt;
        let due = match self.slide {
            Slide::After(s) => o.slid >= s as f32,
            _ => song != 0 && song != now,
        };
        if due {
            o.slid = 0.0;
            o.look.viewer.face(1);
            o.look.go(1, Some(0.0));
            o.see();
        }
        due
    }
    fn takes(&self) -> Option<Rect> {
        (self.choose && self.open.is_some() && self.cut.is_none()).then_some(Rect::new(248.0, 172.0, 64.0, kit::HIGH))
    }
    fn slides(&self) -> Option<Rect> {
        let on = self.slide != Slide::Off && self.cut.is_none() && self.open.as_ref().is_some_and(|o| o.large);
        on.then_some(Rect::new(8.0, 172.0, 64.0, kit::HIGH))
    }
}
/// For the left hand everything lies on the other side.
fn mirrored(r: Rect, left: bool) -> Rect {
    if left {
        Rect::new(320.0 - r.x - r.w, r.y, r.w, r.h)
    } else {
        r
    }
}
/// No two prints fall alike: -1 to 1, the same for the same print.
fn chance(i: usize, salt: u32) -> f32 {
    let v = (i as u32 ^ salt.wrapping_mul(0x9E37_79B9)).wrapping_mul(0x85EB_CA6B);
    ((v ^ v >> 15) & 0xFFFF) as f32 / 32768.0 - 1.0
}
impl Open {
    /// `direct`: somebody else has asked for this picture, and it lies over the whole screen from the beginning.
    fn new(name: String, mut v: Viewer, direct: bool) -> Open {
        v.set_below(ft_photo::Rect { x: LOW.x, y: LOW.y, w: LOW.w, h: LOW.h });
        let mut o = Open {
            name,
            look: Look::new(v),
            roll: Roll::default(),
            out: if direct { 1.0 } else { 0.0 },
            grow: direct as u8 as f32,
            large: direct,
            laid: 1.0,
            before: None,
            turn: 0.0,
            back: false,
            push: 0.0,
            near: 0.0,
            aside: None,
            aim: None,
            tap: None,
            slid: 0.0,
            song: 0,
        };
        let row = (o.look.viewer.index() / ACROSS) as f32 * STEP.1;
        o.roll.go((row - 40.0).clamp(0.0, o.end()));
        o
    }
    /// The small prints that are needed, the most urgent first
    fn list(&self) -> impl Iterator<Item = &str> {
        let (seen, all) = (self.seen(), self.look.viewer.photos());
        let chosen = self.look.viewer.index();
        let first = seen.contains(&chosen).then_some(chosen);
        first.into_iter().chain(self.needed()).map(|i| all[i].path.as_str())
    }
    fn count(&self) -> usize {
        self.look.viewer.photos().len()
    }
    fn end(&self) -> f32 {
        (FIRST.1 + (self.count().div_ceil(ACROSS) as f32 - 1.0) * STEP.1 + 46.0 - HIGH).max(0.0)
    }
    /// The middle and the turn of a print
    fn spot(&self, i: usize) -> ((f32, f32), f32) {
        let (c, r) = ((i % ACROSS) as f32, (i / ACROSS) as f32);
        let x = FIRST.0 + c * STEP.0 + 4.0 * chance(i, 1);
        let y = FIRST.1 + r * STEP.1 + 4.0 * chance(i, 2) - self.roll.at;
        ((x, y), 0.085 * chance(i, 3))
    }
    fn chosen_at(&self) -> Rect {
        let ((x, y), _) = self.spot(self.look.viewer.index());
        Rect::new(x - 32.0, y - 26.0, 64.0, 52.0)
    }
    /// The prints that can be seen
    fn seen(&self) -> core::ops::Range<usize> {
        let row = |y: f32| (libm::floorf((self.roll.at + y - FIRST.1) / STEP.1).max(0.0)) as usize;
        let last = (row(HIGH + 34.0) + 1) * ACROSS;
        (row(-38.0) * ACROSS).min(self.count())..last.min(self.count())
    }
    /// ... and the row that comes after them
    fn needed(&self) -> core::ops::Range<usize> {
        let seen = self.seen();
        seen.start..(seen.end + ACROSS).min(self.count())
    }
    /// Rolls until the chosen one is in sight.
    fn see(&mut self) {
        let y = FIRST.1 + (self.look.viewer.index() / ACROSS) as f32 * STEP.1;
        let above = if self.look.viewer.index() < ACROSS { 0.0 } else { y - 44.0 };
        self.roll.see(above, y + 44.0, HIGH, self.end());
    }
    /// A moving note of old, or a flipbook of the drawer: the flipbook turns its leaves.
    fn flipbook(&self) -> Option<Want> {
        let (path, ext) = (self.look.path(), ft_base::files::ext(self.look.path()));
        let ours =
            || [store::ROOT, store::DSI].iter().any(|r| path.strip_prefix(r).is_some_and(|p| p.starts_with('/')));
        let moves = ext.eq_ignore_ascii_case("ppm") || ext.eq_ignore_ascii_case("gif") && ours();
        let note = moves && self.look.viewer.info().is_some_and(|i| matches!(i.kind, ft_photo::Format::Gif));
        note.then(|| Want::Page(page::FLIP, Given::File(path.into())))
    }
    /// The picture comes nearer, or what plays it has to open.
    fn look_closer(&mut self) -> Option<Want> {
        let other = self.flipbook();
        if other.is_none() {
            self.enlarge();
        }
        other
    }
    fn enlarge(&mut self) {
        (self.large, self.back) = (true, false);
        self.look.viewer.reset();
        self.slid = 0.0;
    }
    /// Another print is taken up from below.
    fn choose(&mut self, i: usize) -> bool {
        let by = i as i32 - self.look.viewer.index() as i32;
        if by == 0 || i >= self.count() {
            return false;
        }
        self.before = Some((self.look.viewer.index(), self.lies()));
        self.look.go(by, self.large.then_some(0.0));
        (self.slid, self.aim) = (0.0, None);
        (self.laid, self.back, self.turn) = (0.0, false, 0.0);
        true
    }
    /// Only a part of it is seen above.
    fn is_close(&self) -> bool {
        let v = &self.look.viewer;
        self.large && self.aim.map_or(v.scale(), |a| a.0) > v.whole() * 1.01
    }
    /// Back until all of it is seen
    fn whole(&mut self) {
        self.aim = Some((self.look.viewer.whole(), [200.0, 120.0]));
    }
    /// The large picture. As long as all of it is seen above, the pen pushes it aside from below, or rolls the pile; of a part it
    /// moves the frame on the whole one.
    fn handle(&mut self, hand: &Hand, now: u64, dt: f32) -> Option<i32> {
        let f = hand.finger;
        let close = self.is_close();
        let v = &mut self.look.viewer;
        let r = v.overview();
        let on = |(x, y): (f32, f32)| [(x - r.x) / r.w, (y - r.y) / r.h];
        let mut go = None;
        match f.phase {
            Phase::Held if f.far > 5.0 && f.from.1 < HIGH => {
                if close {
                    // the frame goes along with the pen
                    v.look_at(on(f.at));
                    self.aim = None;
                } else if *self.aside.get_or_insert((f.at.0 - f.from.0).abs() > 1.3 * (f.at.1 - f.from.1).abs())
                    && !self.look.turns()
                {
                    let way = f.at.0 - f.from.0;
                    let way = way - 5.0 * way.signum();
                    // the last of only one goes back
                    let way = if self.look.viewer.photos().len() < 2 { way * 0.25 } else { way };
                    if way * self.push <= 0.0 {
                        self.look.viewer.face(if way < 0.0 { 1 } else { -1 });
                    }
                    self.push = way;
                }
            }
            Phase::Up if f.from.1 < HIGH => {
                if f.far > 5.0 {
                    self.tap = None;
                    let fast = f.speed().0;
                    if !close
                        && self.count() > 1
                        && (self.push.abs() > 70.0 || fast * self.push > 0.0 && fast.abs() > 260.0)
                    {
                        go = Some(if self.push < 0.0 { 1 } else { -1 });
                    }
                } else if f.ms < 400 {
                    let again = self.tap.take().is_some_and(|(t, p)| {
                        now.saturating_sub(t) < 380 && (p.0 - f.at.0).abs().max((p.1 - f.at.1).abs()) < 14.0
                    });
                    if again && close {
                        self.nearer(on(f.from), true);
                    } else if close {
                        self.tap = Some((now, f.at));
                        self.look.viewer.look_at(on(f.from));
                    }
                }
            }
            _ => {}
        }
        if !f.is_down() {
            self.aside = None;
        }
        if go.is_none() && !f.is_down() && self.push != 0.0 {
            // it falls back where it lay
            self.push *= 1.0 - (dt * 16.0).min(1.0);
            if self.push.abs() < 0.6 {
                self.push = 0.0;
            }
        }
        go
    }
    /// Twice as large, towards this place of the picture. `round`: from the end it goes back to the whole
    fn nearer(&mut self, at: [f32; 2], round: bool) {
        let v = &self.look.viewer;
        let (now, whole) = (self.aim.map_or(v.scale(), |a| a.0), v.whole());
        let end = (whole * 8.0).clamp(1.0, 4.0);
        let next = if now >= end * 0.99 {
            if round {
                whole
            } else {
                return;
            }
        } else {
            (now * 2.0).min(end)
        };
        let Some([a, b, c, _]) = self.look.corners(false, false) else { return };
        let r = bounds([a, b, c, (b.0 + c.0 - a.0, b.1 + c.1 - a.1)]);
        let p = [r.x + at[0].clamp(0.0, 1.0) * r.w, r.y + at[1].clamp(0.0, 1.0) * r.h];
        // what was touched comes to the middle of the screen while it grows
        let k = next / v.scale();
        let anchor = |p: f32, middle: f32| if k > 1.01 { (k * p - middle) / (k - 1.0) } else { middle };
        self.aim = Some((next, [anchor(p[0], 200.0).clamp(0.0, 400.0), anchor(p[1], 120.0).clamp(0.0, 240.0)]));
    }
    fn further(&mut self) {
        let v = &self.look.viewer;
        let (now, whole) = (self.aim.map_or(v.scale(), |a| a.0), v.whole());
        if now > whole {
            self.aim = Some(((now / 2.0).max(whole), [200.0, 120.0]));
        }
    }
    /// Everything that moves by itself
    fn moves(&mut self, m: &Moment, i: &Input, prints: &mut Prints, out: &mut Vec<Intent>) -> bool {
        for (path, info) in prints.told.drain(..) {
            // it is one of those that lie there
            if let Some(i) = self.needed().find(|&i| self.look.viewer.photos()[i].path == path) {
                self.look.viewer.know(i, info);
            }
        }
        let to = |b: bool| b as u8 as f32;
        let mut moves = kit::toward(&mut self.out, 1.0, m.dt, SPILL);
        let was = self.grow;
        // a print that lies on its face is turned first
        moves |= kit::toward(&mut self.grow, to(self.large && self.turn <= 0.5), m.dt, GROW);
        if was > 0.0 && self.grow == 0.0 {
            self.look.away_from_eyes();
        }
        // the whole one stays below until the one before it has gone
        let near = self.is_close() || self.near == 1.0 && self.look.turns();
        moves |= kit::toward(&mut self.near, to(near), m.dt, 0.2);
        moves |= kit::toward(&mut self.laid, 1.0, m.dt, 0.2);
        moves |= kit::toward(&mut self.turn, to(self.back), m.dt, 0.3);
        if let Some((scale, at)) = self.aim {
            let now = self.look.viewer.scale();
            let next = now + (scale - now) * (1.0 - libm::expf(-16.0 * m.dt));
            let there = (next / scale - 1.0).abs() < 0.004;
            self.look.viewer.zoom(if there { scale } else { next }, at);
            if there {
                self.aim = None;
            }
            moves = true;
        }
        if self.large {
            let (x, y) = (i.pad.0 + i.stick.0, i.pad.1 + i.stick.1);
            if x * x + y * y > 0.03 {
                let k = 360.0 * m.dt;
                self.look.viewer.drag([-x * k, y * k]);
            }
            self.look.viewer.tick(i.now, 0);
        }
        self.look.viewer.wide(m.wide() && self.large);
        moves |= self.look.step(m.dt, m.depth, self.large, self.aim.is_some(), prints, out);
        // A thumbnail is already a picture. A better copy or the next print can wait without a label.
        let blank = self.look.seen == 0.0 && self.look.error().is_none() && !prints.ready(self.look.path());
        moves |= self.look.waiting.step(i.dt, blank);
        moves
    }
}
impl Toy for Photos {
    fn group(&self) -> u16 {
        art::PHOTOS
    }
    fn also(&self) -> &'static [u16] {
        kit::ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut draw = core::mem::take(&mut self.fresh);
        if !core::mem::replace(&mut self.begun, true) {
            self.begin(m, out);
            self.hand.ignore(i.now);
            draw = true;
        }
        self.hand.step(i);
        self.putting.retain(|a| !a.is_over());
        if self.shop.learned() {
            self.keep(out);
        }
        draw |= self.listed(out) | self.shop.step(m.dt, self.open.is_some()) | self.prints().step();
        draw |= core::mem::replace(&mut self.depth, m.depth) != m.depth;
        draw |= self.goes_on(m);
        if self.slip.is_some() {
            draw |= self.slipped(m, i, out) | self.bar.waits(m);
        } else if let Some(c) = &mut self.cut {
            let at = self.open.as_ref().and_then(|o| o.look.info()).map(|i| cut::place(&i));
            let did = c.step(m, i, &self.hand, at.map(bounds), &mut self.noise, out);
            draw |= did.0;
            if did.1 {
                self.put_away();
                draw = true;
            }
            draw |= self.bar.step(m, &self.hand, out);
        } else {
            if !self.shop.is_closing() {
                draw |= self.touched(m, i, out);
            }
            draw |= self.bar.step(m, &self.hand, out);
        }
        if core::mem::take(&mut self.bar.back) || self.slip.is_none() && self.hand.keys.down.has(Keys::B) {
            self.close(m, i, out);
            draw = true;
        }
        let prints = self.prints.get_or_insert_with(|| Prints::on(Tex::page(0)));
        if let Some(o) = &mut self.open {
            draw |= o.moves(m, i, prints, out);
        }
        if self.open.is_some() && self.shop.lies_again() {
            self.open = None;
        }
        let slides = self.slide != Slide::Off && self.open.as_ref().is_some_and(|o| o.large);
        draw |= slides && self.press.moves(m.dt);
        self.peek(out);
        self.show(out);
        draw
    }
    fn rest(&self) -> u32 {
        self.bar.rest().min(self.open.as_ref().map_or(u32::MAX, |o| o.look.waiting.rest()))
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        kit::mat(p, Side::Top);
        if let Some(c) = &self.cut {
            c.top(p);
            return;
        }
        let Some(o) = &self.open else {
            self.shop.top(p, self.prints.as_ref(), self.failed);
            return;
        };
        let Some(prints) = &self.prints else { return };
        o.top(p, prints);
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        kit::mat(p, Side::Bottom);
        let left = p.left;
        p.l.clip(Some(Rect::new(0.0, 0.0, 320.0, 222.0)));
        match (&self.cut, &self.open, &self.prints) {
            (Some(c), Some(o), _) => c.bottom(p, &o.look),
            (_, Some(o), Some(prints)) => {
                if self.shop.goes() > 0.0 && !o.large {
                    self.shop.bottom(p, Some(prints), &self.press);
                }
                o.bottom(p, prints, &self.press, 1.0 - self.shop.goes());
            }
            (_, _, prints) => self.shop.bottom(p, prints.as_ref(), &self.press),
        }
        p.l.clip(None);
        if let Some(at) = self.takes() {
            let name = p.tr("넣기", "Put in");
            kit::button(p, mirrored(at, left), name, self.press.feel(Thing::Take));
        }
        if let Some(at) = self.slides() {
            let name = p.tr("멈춤", "Stop");
            kit::button(p, mirrored(at, left), name, self.press.feel(Thing::Slide));
        }
        self.bar.draw(p);
        if let Some((s, _)) = &mut self.slip {
            s.draw(p);
        }
    }
    fn back(&self) -> bool {
        self.gone && self.slip.is_none()
    }
    fn leave(&mut self, _: &mut Vec<Intent>) {
        if let Some((_, l)) = self.listing.take() {
            l.stop();
        }
        self.ahead.forget();
        self.shop.leave();
        if let Some(o) = &mut self.open {
            o.look.leave();
        }
        if let Some(p) = &mut self.prints {
            p.leave();
        }
        self.put_away();
        (self.begun, self.gone) = (false, false);
    }
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        self.prints().uploads(out);
        if let Some(o) = &mut self.open {
            o.look.uploads(o.large, out);
        }
        if let Some(mut c) = self.old.take() {
            c.leave(out);
        }
        if let Some(c) = &mut self.cut {
            c.uploads(out);
        }
    }
    fn wants(&mut self) -> Option<Want> {
        self.want.take()
    }
    fn given(&mut self, g: Given) {
        match g {
            Given::Choose => self.choose = true,
            Given::File(f) if !self.begun => self.direct = Some(f),
            _ => self.fresh = true,
        }
    }
    fn answer(&mut self) -> Given {
        self.answer.take().map_or(Given::Nothing, Given::File)
    }
    fn unsaved(&self) -> bool {
        self.cut.as_ref().is_some_and(|c| c.saving.is_some()) || self.putting.iter().any(|a| !a.is_over())
    }
    /// The pictures go on by themselves, or move.
    fn may_dim(&self) -> bool {
        !self.open.as_ref().is_some_and(|o| o.large && (self.slide != Slide::Off || o.look.film.runs()))
    }
}
impl Photos {
    /// Which small prints are needed: those in sight first
    fn show(&mut self, out: &mut Vec<Intent>) {
        let prints = self.prints.get_or_insert_with(|| Prints::on(Tex::page(0)));
        match &self.open {
            Some(o) if o.near == 1.0 => {}
            Some(o) => prints.show(o.list(), !o.look.reads(), out),
            None => {
                let ahead = self.ahead.open.iter().flat_map(|o| o.list());
                prints.show(self.shop.seen().chain(ahead), true, out)
            }
        }
    }
    /// Pen and buttons on what lies there. True when something has to be drawn again
    fn touched(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let left = m.model.setting(ft_view::model::Setting::LeftHand) == 1;
        let (take, slide) = (self.takes(), self.slides());
        let on_button = |(x, y): (f32, f32)| {
            let on = |r: Option<Rect>| r.is_some_and(|r| mirrored(r, left).has(x, y));
            on(take).then_some(Thing::Take).or(on(slide).then_some(Thing::Slide))
        };
        let f = self.hand.finger;
        let keys = self.hand.keys;
        let mut moved = false;
        let close = self.open.as_ref().is_some_and(|o| o.is_close());
        let did = {
            let (open, shop) = (&self.open, &self.shop);
            self.press.step(&f, |at| {
                on_button(at).or_else(|| match open {
                    _ if at.1 >= HIGH => None,
                    Some(o) if !o.is_close() => o.hit(at),
                    Some(_) => None,
                    None => shop.hit(at).map(Thing::Print),
                })
            })
        };
        moved |= did != Did::Nothing;
        moved |= !close && self.press.moves(m.dt);
        let twice = |(at, (x, y)): (u64, (f32, f32))| {
            i.now.saturating_sub(at) < 400 && (f.from.0 - x).abs().max((f.from.1 - y).abs()) < 14.0
        };
        match did {
            Did::Down(Thing::Take | Thing::Slide) => self.noise.make(m, i, out, Sound::Rubber),
            Did::Tap(Thing::Take) => self.take(),
            Did::Tap(Thing::Slide) => {
                self.slide = Slide::Off;
                self.keep(out);
            }
            Did::Tap(Thing::Envelope) => {
                if let Some(o) = &mut self.open {
                    o.large = false;
                }
                self.close(m, i, out);
                return true;
            }
            Did::Tap(Thing::Print(_)) if self.open.is_some() && self.opened.take().is_some_and(twice) => {}
            Did::Tap(Thing::Print(n)) => match &mut self.open {
                Some(o) if o.look.viewer.index() == n => {
                    if o.large {
                        // where the small print was touched
                        let r = bounds(o.small());
                        o.nearer([(f.from.0 - r.x) / r.w, (f.from.1 - r.y) / r.h], false);
                    } else {
                        self.want = o.look_closer();
                    }
                    self.noise.make(m, i, out, Sound::Paper);
                }
                Some(o) => {
                    o.choose(n);
                    self.noise.make(m, i, out, Sound::Paper);
                }
                None => {
                    self.shop.chosen = n;
                    self.opened = Some((i.now, f.from));
                    self.unpack(m, i, out);
                }
            },
            _ => {}
        }
        let k = |k| keys.again.has(k) as i32;
        let (x, y) = (k(Keys::RIGHT) - k(Keys::LEFT), k(Keys::DOWN) - k(Keys::UP));
        let Some(o) = &mut self.open else {
            moved |= self.shop.hand(&self.hand, &mut self.press, x, y, m.dt);
            if keys.down.has(Keys::A) {
                self.unpack(m, i, out);
            }
            return moved;
        };
        if !o.is_close() && o.aside != Some(true) {
            let end = o.end();
            match f.phase {
                Phase::Down if f.at.1 < HIGH => o.roll.down(f.at.1),
                Phase::Held if f.far > 8.0 => {
                    self.press.forget();
                    o.roll.hold(f.at.1, end);
                }
                Phase::Up => _ = o.roll.let_go(if f.far > 8.0 { f.speed().1 } else { 0.0 }),
                Phase::None => _ = o.roll.let_go(0.0),
                _ => {}
            }
            moved |= o.roll.step(m.dt, end) && (f.far > 8.0 || !f.is_down());
        } else {
            self.press.forget();
        }
        if o.large {
            let busy = matches!(self.press.held(), Some(Thing::Take | Thing::Slide));
            let push = o.push;
            let still = Hand::default();
            let mut go = o.handle(if busy { &still } else { &self.hand }, i.now, m.dt);
            if x != 0 && go.is_none() {
                o.look.viewer.face(x);
                go = (o.count() > 1).then_some(x);
            }
            if let Some(by) = go {
                o.look.go(by, Some(o.push));
                (o.push, o.slid, o.aim) = (0.0, 0.0, None);
                o.see();
                self.noise.make(m, i, out, Sound::Paper);
            }
            match y {
                -1 => o.nearer([0.5, 0.5], false),
                1 => o.further(),
                _ => {}
            }
            if keys.down.has(Keys::X) {
                o.look.viewer.rotate(1);
                o.aim = None;
                self.noise.make(m, i, out, Sound::Paper);
            }
            if keys.down.has(Keys::A) {
                if o.look.film.runs() {
                    o.look.film.paused = !o.look.film.paused;
                } else if let Some(want) = o.flipbook().filter(|_| !self.choose) {
                    self.want = Some(want);
                } else if self.choose {
                    self.take();
                    return true;
                } else if o.count() > 1 {
                    o.look.viewer.face(1);
                    o.look.go(1, Some(0.0));
                    (o.slid, o.aim) = (0.0, None);
                    o.see();
                    self.noise.make(m, i, out, Sound::Paper);
                }
            }
            moved |= push != o.push || o.aim.is_some();
        } else {
            if (x, y) != (0, 0) {
                let to = o.look.viewer.index() as i32 + x + y * ACROSS as i32;
                if to >= 0 && o.choose(to as usize) {
                    o.see();
                    self.noise.make(m, i, out, Sound::Paper);
                }
                moved = true;
            }
            if keys.down.has(Keys::A) {
                if self.choose {
                    self.take();
                } else {
                    self.want = o.look_closer();
                    self.noise.make(m, i, out, Sound::Paper);
                }
                return true;
            }
            if keys.down.has(Keys::X) {
                o.back = !o.back;
                self.noise.make(m, i, out, Sound::Paper);
            }
        }
        if keys.down.has(Keys::Y) {
            self.offer(m, i, out);
        }
        moved
    }
    /// Shakes the prints out of the chosen envelope.
    fn unpack(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        let Some(e) = self.shop.chosen() else { return };
        let name = envelopes::name(e, m.model.words()).into();
        let newest = e.what != find::What::Folder;
        let (name, dirs): (String, _) = (name, e.dirs.clone());
        if self.ahead.dirs != dirs {
            self.ahead.forget();
        }
        match core::mem::take(&mut self.ahead) {
            Ahead { open: Some(o), .. } => (self.open, self.failed) = (Some(Open { name, ..o }), None),
            Ahead { asked: Some(asked), .. } => (self.listing, self.failed) = (Some((name, asked)), None),
            _ => self.list(&name, dirs, None, newest, out),
        }
        self.shop.opened();
        self.keep(out);
        self.noise.make(m, i, out, Sound::Paper);
    }
}

/// The paper of a print with `rim` points round its picture, and its shade: the picture lies at `at`, turned by `lean`, and the
/// print `high` points above the table. `much`: how much of the paper is to be seen
fn paper(l: &mut List, (at, lean): (Four, f32), rim: f32, high: f32, much: f32) {
    let r = bounds(at);
    let on = Askew::new((r.x + r.w / 2.0, r.y + r.h / 2.0), lean);
    let r = Rect::new(-r.w / 2.0, -r.h / 2.0, r.w, r.h).inset(-rim);
    let shade = r.inset(-3.0 - high * 0.9).moved(high * 0.55, high * 0.8);
    on.nine(l, &art::table::SHADOW, shade, kit::SHADE.fade(much * (1.0 - high * 0.05)), 0.0);
    let [a, b, c] = prints::PAPER;
    l.card(Tex::NONE, on.corners(r), [(0.0, 0.0); 4], Rgba([a, b, c, 255]).fade(much), [0.0; 4]);
    // the cut edges: light above and at the left, dim below and at the right
    let mut edge = |r: Rect, c: [u8; 4], to: [f32; 4]| {
        l.quad(Tex::NONE, Blend::Alpha, on.corners(r), [(0.0, 0.0); 4], to.map(|a| Rgba(c).fade(a * much)), [0.0; 4]);
    };
    let (lit, dim) = ([255, 255, 255, 150], [70, 60, 40, 110]);
    edge(Rect::new(r.x, r.y, r.w, 1.5), lit, [1.0, 1.0, 0.0, 0.0]);
    edge(Rect::new(r.x, r.y, 1.5, r.h), lit, [1.0, 0.0, 1.0, 0.0]);
    edge(Rect::new(r.x, r.y + r.h - 1.5, r.w, 1.5), dim, [0.0, 0.0, 1.0, 1.0]);
    edge(Rect::new(r.x + r.w - 1.5, r.y, 1.5, r.h), dim, [0.0, 0.8, 0.0, 0.8]);
}
/// The light of the lamp on the smooth side of a print
fn gloss(l: &mut List, at: Four, lean: f32, much: f32) {
    let r = bounds(at);
    let to = look::turned([(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)], lean);
    let c = [(255, 0.15), (255, 0.03), (255, 0.03), (0, 0.06)].map(|(v, a)| Rgba([v, v, v, 255]).fade(a * much));
    l.quad(Tex::NONE, Blend::Alpha, to, [(0.0, 0.0); 4], c, [0.0; 4]);
}
/// How high a print lies above the table, and above the mat, where it is large and bends a little
const FLAT_ON: f32 = 1.7;
const ON_TOP: f32 = 2.8;
/// How much of its turn the chosen print keeps: it has been taken up
const TAKEN: f32 = 0.3;
/// Photo paper on which there is no picture (yet), in the light of the lamp
const BLANK: [Rgba; 4] = [Rgba::hex(0xE8E6DF), Rgba::hex(0xDCDAD2), Rgba::hex(0xDAD8CF), Rgba::hex(0xC9C6BD)];
fn empty(l: &mut List, at: Four, lean: f32) {
    l.quad(Tex::NONE, Blend::Alpha, look::turned(at, lean), [(0.0, 0.0); 4], BLANK, [0.0; 4]);
}
fn mixed(a: Four, b: Four, t: f32) -> Four {
    core::array::from_fn(|i| (a[i].0 + (b[i].0 - a[i].0) * t, a[i].1 + (b[i].1 - a[i].1) * t))
}
fn why(p: &Pen, e: Error) -> &'static str {
    match e {
        Error::Io(_) | Error::Stopped => p.tr("카드를 읽을 수 없음", "Can't read the card"),
        Error::Missing => p.tr("사진 없음", "No photos"),
        Error::TooBig | Error::NoMemory => p.tr("너무 큰 그림", "Picture too big"),
        _ => p.tr("열 수 없는 사진", "Can't open this photo"),
    }
}
impl Open {
    fn hit(&self, at: (f32, f32)) -> Option<Thing> {
        // what lies on top has it: the chosen one, then the later ones
        let on = |i: usize| {
            let (mid, turn) = self.spot(i);
            let (x, y) = Askew::new(mid, turn).from(at);
            x.abs() < 34.0 && y.abs() < 29.0
        };
        let chosen = self.look.viewer.index();
        if on(chosen) {
            return Some(Thing::Print(chosen));
        }
        let hit = self.seen().rev().find(|&i| on(i)).map(Thing::Print);
        hit.or((at.1 < 46.0 - self.roll.at).then_some(Thing::Envelope))
    }
    /// The mat with the chosen print, or the picture over the whole screen
    fn top(&self, p: &mut Pen, prints: &Prints) {
        // The print still has depth while it is coming off the mat.
        p.l.wide = self.large && self.grow == 1. && p.m.wide() && self.look.info().is_some_and(|i| !i.stereo());
        let grown = kit::ease(self.grow);
        if self.grow < 1.0 {
            self.on_mat(p, prints, grown);
        }
        if self.grow == 0.0 {
            return;
        }
        // a black sheet of an album lies under it
        let full = Rect::new(0.0, 0.0, 400.0, 240.0);
        let c = Rgba::WHITE.fade(grown);
        let at = [(0.0, 0.0), (400.0, 0.0), (0.0, 240.0), (400.0, 240.0)];
        p.l.quad(Stock::Black.tex(), Blend::Alpha, at, at, [c; 4], [0.0; 4]);
        let to = self.look.corners(false, false).unwrap_or(look::fit_size(400, 300, full));
        if self.grow < 1.0 {
            let (at, lean) = (mixed(self.held().0, to, grown), self.leans(self.look.viewer.index()) * (1.0 - grown));
            paper(p.l, (at, lean), RIM + 2.0, ON_TOP + 3.0 * grown, 1.0 - grown);
            self.blank(p, prints, at, lean);
            self.look.draw_at(p.l, at, lean);
            gloss(p.l, at, lean, 1.0 - grown);
        } else {
            if self.look.seen < 1.0 && self.push == 0.0 {
                self.blank(p, prints, to, 0.0);
            }
            self.look.draw_top(p.l, p.m.depth, self.push, prints);
        }
        self.says(p, (200.0, 120.0));
    }
    /// What is under the picture as long as it is not here: its small print, or nothing on the paper
    fn blank(&self, p: &mut Pen, prints: &Prints, at: Four, lean: f32) {
        if (self.look.seen < 1.0 || !self.look.is_here())
            && !self.look.draw_small(p.l, prints, self.look.viewer.index(), at, lean)
        {
            empty(p.l, at, lean);
        }
    }
    /// Why there is no picture
    fn says(&self, p: &mut Pen, at: (f32, f32)) {
        if let Some(e) = self.look.error().filter(|_| !self.look.is_here()) {
            let ext = ft_image::picture_kind(self.look.viewer.current().name());
            let s = if matches!(e, Error::Io(_) | Error::Missing | Error::NoMemory | Error::Stopped) {
                why(p, e)
            } else {
                ext.unwrap_or_else(|| why(p, e))
            };
            kit::label(p, at, 300.0, s, -0.015);
        } else {
            self.look.waiting.draw(p, at);
        }
    }
    /// Where the chosen print lies above, without its rim
    fn lies(&self) -> Four {
        self.look.info().map_or(look::fit_size(400, 300, ON_MAT), |i| look::fit(&i, ON_MAT))
    }
    /// How far a print lies askew on the mat: nobody lays one down straight.
    fn leans(&self, i: usize) -> f32 {
        let by = chance(i, 9);
        0.006 * by.signum() + 0.009 * by
    }
    /// Where the chosen print is at the moment, how wide it is seen, and how far it still has to come up
    fn held(&self) -> (Four, f32, f32) {
        // it comes up from the lower screen; turned over it gets narrower and wider again, seen from straight above
        let up = (1.0 - kit::ease(self.laid)) * 236.0;
        let wide = (1.0 - 2.0 * kit::ease(self.turn)).abs().max(0.02);
        (self.lies().map(|(x, y)| (200.0 + (x - 200.0) * wide, y + up)), wide, up)
    }
    fn on_mat(&self, p: &mut Pen, prints: &Prints, grown: f32) {
        let half = kit::ease(self.turn);
        let (at, wide, up) = self.held();
        if let Some((i, at)) = self.before.filter(|_| up > 0.0) {
            // the one before it is a little faster out of the way
            let gone = kit::ease((self.laid * 1.3).min(1.0)) * 236.0;
            let (at, lean) = (at.map(|(x, y)| (x, y - gone)), self.leans(i));
            paper(p.l, (at, lean), RIM + 2.0, ON_TOP, 1.0);
            if !self.look.draw_other(p.l, prints, i, at, lean) {
                empty(p.l, at, lean);
            }
            gloss(p.l, at, lean, 1.0);
        }
        if grown == 0.0 {
            let mut whole = at;
            let mut lean = self.leans(self.look.viewer.index());
            if half > 0.5 {
                // the back is always held upright
                let r = bounds(look::fit_size(400, 300, ON_MAT));
                let w = r.w * wide / 2.0;
                whole = [(200.0 - w, r.y), (200.0 + w, r.y), (200.0 - w, r.y + r.h), (200.0 + w, r.y + r.h)];
                lean = 0.0;
            }
            // while it is held it is further from the mat
            let high = ON_TOP + 4.0 * (up / 236.0).max(1.0 - wide);
            paper(p.l, (whole, lean), RIM + 2.0, high, 1.0);
            if half > 0.5 {
                self.reverse(p, bounds(whole).inset(-RIM - 2.0), wide);
            } else {
                self.blank(p, prints, whole, lean);
                self.look.draw_at(p.l, whole, lean);
                gloss(p.l, whole, lean, 1.0);
                self.says(p, (200.0, 100.0 + up));
            }
        }
        if half <= 0.5 {
            let name = self.look.viewer.current().name();
            kit::label(p, (200.0, 221.0 + up * 0.3), 330.0, ft_base::files::stem(name), 0.012);
        }
    }
    /// The back of the paper, and what is written on it. `wide`: as wide as that it is seen while it is turned
    fn reverse(&self, p: &mut Pen, r: Rect, wide: f32) {
        let at = [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)];
        let uv = [(0.0, 0.0), (r.w, 0.0), (0.0, r.h), (r.w, r.h)];
        p.l.quad(art::photos::REVERSE, Blend::Alpha, at, uv, [Rgba::WHITE; 4], [0.0; 4]);
        // written as it lies there, and then seen from the side together with the paper
        let (from, middle) = (p.l.verts.len(), r.x + r.w / 2.0);
        let w = bounds(look::fit_size(400, 300, ON_MAT)).w + 2.0 * RIM + 4.0;
        let r = Rect::new(middle - w / 2.0, r.y, w, r.h);
        let photo = self.look.viewer.current();
        let (x, mut y, room) = (r.x + 18.0, r.y + 14.0, r.w - 36.0);
        let mut line = |p: &mut Pen, s: &str| {
            p.hand_on((x, y), -0.012, room, kit::BLUE, s);
            y += 23.0;
        };
        let stem = photo.name();
        let lines = ft_text::wrap::title(stem, &|c| p.t.letter(Font::Pen, c), (room * 1.15) as i32, 2);
        for r in lines {
            line(p, &ft_text::turn::line(stem, r));
        }
        let dir = photo.path.rsplit_once('/').map_or("", |d| d.0.trim_start_matches('/'));
        line(p, dir);
        if let Some(i) = self.look.info() {
            let [w, h] = i.size();
            let size = format!("{w} × {h}");
            line(p, &if i.stereo() { format!("{size}  {}", p.tr("입체", "3D")) } else { size });
        }
        let kb = photo.bytes.div_ceil(1024);
        let size =
            if kb < 1000 { kit::kilobytes(p.words, kb) } else { kit::megabytes(p.words, (kb * 10 / 1024) as u32) };
        line(p, &size);
        if let Some(d) = photo.date {
            kit::date_stamp(p, (r.x + r.w - 58.0, r.y + r.h - 22.0), &d, -0.03, photo.bytes as u32);
        }
        let middle = middle * 16.0;
        for v in p.l.verts[from..].iter_mut().filter(|_| wide < 1.0) {
            v.x = (middle + (v.x as f32 - middle) * wide) as i16;
        }
    }
    /// The prints that lie about, the envelope they came out of, and over them the large one. `there`: how far the envelopes of
    /// the shop have made room
    fn bottom(&self, p: &mut Pen, prints: &Prints, press: &Press<Thing>, there: f32) {
        let grown = kit::ease(self.near);
        if self.near < 1.0 {
            self.about(p, prints, press, (1.0 - grown) * there);
        }
        if self.near == 0.0 {
            return;
        }
        if self.near == 1.0 {
            self.look.draw_low(p.l, LOW, self.push, prints, |l, at| {
                paper(l, (at, 0.0), RIM, FLAT_ON, 1.0);
                empty(l, at, 0.0);
            });
            self.look.waiting.draw(p, LOW.middle());
            let scale = self.look.viewer.scale();
            if let Some(f) = self.look.viewer.frame().filter(|_| scale > self.look.viewer.whole() * 1.01) {
                marked(p, Rect::new(f.x, f.y, f.w, f.h));
            }
            return;
        }
        let to = self.look.corners(true, false).unwrap_or(look::fit_size(400, 300, LOW));
        let (at, lean) =
            (mixed(self.small(), to, grown), self.spot(self.look.viewer.index()).1 * TAKEN * (1.0 - grown));
        paper(p.l, (at, lean), 3.0 + (RIM - 3.0) * grown, FLAT_ON, 1.0);
        self.blank(p, prints, at, lean);
        self.look.draw_at(p.l, at, lean);
    }
    /// Where the picture of the chosen one is among the small prints
    fn small(&self) -> Four {
        let r = self.chosen_at();
        let room = Rect::new(r.x + 3.0, r.y - 3.0, 58.0, 58.0);
        self.look.info().map_or(look::fit_size(400, 300, room), |i| look::fit(&i, room))
    }
    fn about(&self, p: &mut Pen, prints: &Prints, press: &Press<Thing>, much: f32) {
        let white = Rgba::WHITE.fade(much);
        // the envelope lies the other way round, its mouth to the prints
        let top = -self.roll.at;
        if top > -60.0 {
            let y = top - 40.0;
            p.l.nine(&art::table::SHADOW, Rect::new(30.0, y - 40.0, 262.0, 142.0), kit::SHADE.fade(much), 0.0);
            p.l.turned(&art::photos::INSIDE_LARGE, 160.0, y + 63.0, core::f32::consts::PI, 1.0, white, 0.0);
        }
        let photos = self.look.viewer.photos();
        let chosen = self.look.viewer.index();
        let place = |i: usize, k: usize| {
            let ((x, y), turn) = self.spot(i);
            // out of the mouth of the envelope, one after the other
            let t = kit::ease((self.out * 1.5 - 0.03 * k.min(16) as f32).clamp(0.0, 1.0));
            ((160.0 + (x - 160.0) * t, 34.0 + top + (y - 34.0 - top) * t), turn * t)
        };
        let first = self.seen().start;
        let one = |p: &mut Pen, i: usize, shade: bool| {
            let feel = press.feel(Thing::Print(i));
            let (mid, turn) = place(i, i - first.min(i));
            let up = if i == chosen { 1.0 } else { 0.0 };
            let s = prints.get(&photos[i].path);
            let size = 1.0 + 0.10 * up - 0.03 * feel.t;
            let (w, h) = (s.w as f32 * size, s.h as f32 * size);
            let on = Askew::new((mid.0 - up, mid.1 - 2.0 * up), if up > 0.0 { turn * TAKEN } else { turn });
            let at = Rect::new(-w / 2.0, -h / 2.0, w, h);
            if shade {
                let (wide, down) = (3.6 + 4.0 * up, 1.0 + 3.0 * up);
                on.nine(
                    p.l,
                    &art::table::SHADOW,
                    at.inset(-wide).moved(0.7 + 1.4 * up, down),
                    kit::SHADE.fade(much),
                    0.0,
                );
            } else {
                let c = Rgba::WHITE.mix(Rgba::hex(0xE4E2DC), feel.t).fade(much);
                p.l.card(s.tex, on.corners(at), ft_draw::texels(&s), c, [0.0; 4]);
            }
        };
        // neighbours overlap: every second one lies over the others, and all shades of one half come before its prints
        for half in [0, 1] {
            for shade in [true, false] {
                let some = self.seen().filter(|&i| (i % ACROSS + i / ACROSS) % 2 == half && i != chosen);
                some.for_each(|i| one(p, i, shade));
            }
        }
        if top > -60.0 {
            let y = top - 40.0;
            p.l.turned(&art::photos::POCKET_LARGE, 160.0, y, core::f32::consts::PI, 1.0, white, 0.0);
            if much > 0.6 {
                let w = kit::label(p, (160.0, top + 13.0), 190.0, &self.name, -0.012);
                let n = format!("{}", photos.len());
                p.hand((160.0 + w / 2.0 + 8.0, top + 3.0), 0.0, 44.0, envelopes::PRINT, &n);
            }
        }
        if self.seen().contains(&chosen) {
            one(p, chosen, true);
            one(p, chosen, false);
            if self.look.waiting.shown() && much == 1.0 {
                kit::label(p, self.chosen_at().middle(), 64.0, "…", 0.0);
            }
        }
    }
}
/// What is seen above, marked with the red pencil that is used on prints
fn marked(p: &mut Pen, r: Rect) {
    let r = r.inset(-0.5);
    let (a, b, c, d) = ((r.x, r.y), (r.x + r.w, r.y), (r.x + r.w, r.y + r.h), (r.x, r.y + r.h));
    for (i, (from, to)) in [(a, b), (b, c), (c, d), (d, a)].into_iter().enumerate() {
        // on a red picture the red line is seen by the light one beside it
        let by = |(x, y): (f32, f32)| (x + 1.0, y + 1.0);
        kit::stroke(p, by(from), by(to), i as u32, 1.0, Rgba::WHITE.fade(0.7));
        kit::stroke(p, from, to, i as u32, 1.0, kit::RED);
    }
}
