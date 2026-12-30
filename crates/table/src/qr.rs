// SPDX-License-Identifier: GPL-3.0-only
//! A hand-held receipt printer. A scan is inert until a key below the receipt is used.
use crate::{
    art,
    kit::{
        self, Bar, Board, Choice, Chosen, Did, Editor, Hand, Keys, Noise, Pen, Picked, Press, Sheet, Sound, Writing,
    },
    page,
    work::{self, Asked},
};
use alloc::{boxed::Box, format, string::String, vec::Vec};
use ft_base::{sync::Try, Error, Res};
use ft_draw::{Fill, Font, List, Rect, Tex, Type, Upload};
use ft_drawer::{
    qr::Maker,
    store::{self, Place},
};
use ft_qr::Read;
use ft_view::{
    model::{Eye, Seeing, Setting, Shoot, Shot},
    scene::Moment,
    toy::{voices::Voices, Given, Toy, Want},
    words::Pair,
    Input, Intent,
};
mod camera;
mod print;
mod ticket;
pub(crate) use camera::scan_screen;
use camera::From;
pub(crate) use print::preview;
use ticket::{Parts, Ticket};
#[cfg(test)]
mod tests;
pub fn new() -> Box<dyn Toy> {
    Box::<Till>::default()
}
fn for_router(text: &str) -> bool {
    let s = text.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    s.get(..ft_link::INVITE_FAMILY.len()).is_some_and(|v| v.eq_ignore_ascii_case(ft_link::INVITE_FAMILY))
}
fn save_note(fs: &dyn ft_base::Files, date: ft_base::Date, text: &str) -> Res<()> {
    let mut note = store::create(fs, date, "txt")?;
    note.date = date;
    store::save(fs, &note, None, |sink| sink.put(text.as_bytes())).map(|_| ())
}
static CLIP: Try<String> = Try::new(String::new());
/// The drawer clipboard is volatile. A wireless password never goes into it.
pub fn copied() -> String {
    CLIP.get().map(|s| s.clone()).unwrap_or_default()
}
pub fn copy(text: &str) {
    if let Some(mut clip) = CLIP.get() {
        *clip = text.into();
    }
}
fn has_copy() -> bool {
    CLIP.get().is_some_and(|s| !s.is_empty())
}
#[derive(Clone, Copy, PartialEq, Default)]
enum Mode {
    #[default]
    Live,
    Photo,
    Paper,
    Router,
    Code,
    Edit,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Key {
    Read,
    Swap,
    Photo,
    Make,
    Note,
    Copy,
    Code,
    Add,
    Show,
    Done,
    Undo,
    Paste,
    Prev,
    Next,
}
#[derive(Clone, Copy, PartialEq, Default)]
enum Status {
    #[default]
    Ready,
    Looking,
    Miss,
    Same,
    Failed,
    Copied,
    Writing,
    Saved,
    Full,
    NoSpace,
    Missing,
    NoMemory,
    NoSongs,
    Empty,
    Busy,
}
const KEYS: [Rect; 4] = [
    Rect::new(71., 110., 88., 28.),
    Rect::new(163., 110., 88., 28.),
    Rect::new(71., 142., 88., 28.),
    Rect::new(163., 142., 88., 28.),
];
const THREE: [Rect; 3] = [KEYS[0], KEYS[1], Rect::new(117., 142., 88., 28.)];
const EDIT: [Rect; 3] = [Rect::new(12., 13., 88., 28.), Rect::new(116., 13., 88., 28.), Rect::new(220., 13., 88., 28.)];
const BACK: [Rect; 3] =
    [Rect::new(16., 173., 88., 28.), Rect::new(116., 173., 88., 28.), Rect::new(216., 173., 88., 28.)];
type Printed = Asked<Res<(usize, Vec<u8>)>>;
struct Draft {
    editor: Editor,
    board: Board,
    cursor: Option<Rect>,
    cross: Hand,
    writing: Writing,
}
#[derive(Default)]
struct Till {
    hand: Hand,
    press: Press<Key>,
    choice: Chosen<Key>,
    bar: Bar,
    noise: Noise,
    voices: Voices,
    mode: Mode,
    // A preview goes back to its source. None means another page requested the code.
    return_to: Option<Mode>,
    paper_scroll: usize,
    drag_start: usize,
    status: Status,
    sheet: Option<Sheet>,
    draft: Option<Draft>,
    want: Option<Want>,
    answer: Given,
    gone: bool,
    caller: bool,
    dirty: bool,
    eye: Eye,
    inside: bool,
    seeing: Seeing,
    asked: bool,
    manual: bool,
    resume_at: u64,
    // Match only the printable text. No camera image or raw payload survives the receipt.
    previous: Option<(u32, usize)>,
    absent_since: Option<u64>,
    last: Option<u32>,
    age: u32,
    scan: Option<Asked<Res<Read>>>,
    parts: Parts,
    ticket: Option<Ticket>,
    reveal: bool,
    save: Option<Asked<Res<()>>>,
    saving_here: bool,
    saved: bool,
    load: Option<Asked<Res<String>>>,
    feed: f32,
    scroll: usize,
    limit: usize,
    file: Option<String>,
    pending: Option<String>,
    codes: Vec<core::ops::Range<usize>>,
    index: usize,
    maker: Option<Printed>,
    side: usize,
    tiles: Option<Vec<u8>>,
    drop_tex: bool,
}
impl Till {
    fn disabled(&self, k: Key) -> bool {
        match k {
            Key::Undo => self.draft.as_ref().is_none_or(|d| !d.editor.can_undo()),
            Key::Paste => !has_copy(),
            Key::Code => self.draft.as_ref().is_some_and(|d| d.editor.is_empty()),
            Key::Note => self.saved || self.save.is_some(),
            _ => false,
        }
    }
    fn buttons(&self) -> &'static [Key] {
        use Key::*;
        match self.mode {
            Mode::Live => &[Read, Swap, Photo, Make],
            Mode::Router => &[Done],
            Mode::Photo if self.status == Status::Looking => &[Done],
            Mode::Photo => &[Photo, Done],
            Mode::Edit => &[Undo, Paste, Code],
            Mode::Code if self.codes.len() > 1 => &[Prev, Done, Next],
            Mode::Code => &[Done],
            Mode::Paper if self.ticket.as_ref().is_some_and(|t| !t.password.is_empty()) => &[Note, Copy, Code, Show],
            Mode::Paper
                if self.caller
                    || self.ticket.as_ref().is_some_and(|t| t.songs || t.kind == ft_drawer::qr::Form::Note) =>
            {
                &[Note, Copy, Code, Add]
            }
            Mode::Paper => &[Note, Copy, Code],
        }
    }
    fn places(&self) -> &'static [Rect] {
        match self.mode {
            Mode::Edit => &EDIT,
            Mode::Router => &THREE[2..],
            Mode::Code if self.status == Status::Empty => &THREE[2..],
            Mode::Code if self.codes.len() > 1 => &BACK,
            Mode::Code => &BACK[1..2],
            Mode::Photo if self.status == Status::Looking => &THREE[2..],
            Mode::Photo => &KEYS[..2],
            Mode::Paper if self.buttons().len() == 3 => &THREE,
            _ => &KEYS,
        }
    }
    fn change(&mut self, mode: Mode) {
        self.mode = mode;
        self.press = Press::default();
        self.choice = Chosen::default();
        self.dirty = true;
        self.reveal = false;
        self.scroll = 0;
        self.limit = 0;
        self.status = Status::Ready;
    }
    fn close_eye(&mut self, out: &mut Vec<Intent>) {
        if self.eye != Eye::Off {
            out.push(Intent::Eye(Eye::Off))
        }
        self.eye = Eye::Off;
        self.asked = false;
        self.seeing = Seeing::Off;
        self.last = None;
        self.manual = false;
        if let Some(j) = self.scan.take() {
            j.stop()
        }
    }
    fn clean_code(&mut self) {
        if let Some(j) = self.maker.take() {
            j.stop()
        }
        self.tiles = None;
        self.drop_tex |= self.side > 0;
        self.side = 0;
    }
    fn back_one(&mut self, now: u64, out: &mut Vec<Intent>) {
        if let Some(j) = self.load.take() {
            j.stop();
            self.status = Status::Ready;
            self.dirty = true;
            return;
        }
        match self.mode {
            Mode::Live => {
                self.close_eye(out);
                self.gone = true
            }
            Mode::Photo | Mode::Paper => {
                self.close_eye(out);
                self.file = None;
                self.ticket = None;
                self.saving_here = false;
                self.saved = false;
                self.change(Mode::Live)
            }
            Mode::Code | Mode::Router => {
                self.clean_code();
                let to = self.return_to.take();
                if to == Some(Mode::Paper) {
                    self.change(Mode::Paper);
                    self.scroll = self.paper_scroll;
                    if self.saved {
                        self.status = Status::Saved;
                    } else if self.saving_here {
                        self.status = Status::Writing;
                    }
                } else {
                    self.ticket = None;
                    self.gone = to.is_none();
                    self.change(to.unwrap_or(Mode::Live))
                }
            }
            Mode::Edit => {
                self.draft = None;
                self.change(Mode::Live)
            }
        }
        // A stationary code must not take over again while the hand moves away.
        if self.mode == Mode::Live && !self.gone {
            self.resume_at = now.saturating_add(1500);
        }
    }
    // A PC invitation carries a one-use credential. Never print it, put it
    // on the clipboard, or return it to the page that asked for a scan.
    fn router(&mut self, to: Option<Mode>, out: &mut Vec<Intent>) {
        self.close_eye(out);
        self.clean_code();
        self.ticket = None;
        self.codes.clear();
        self.return_to = to;
        self.change(Mode::Router);
    }
    fn print(&mut self, r: Read, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        if for_router(&r.text) {
            self.router(Some(Mode::Live), out);
            self.hand.ignore(i.now);
            return;
        }
        let ticket = Ticket::new(r, m.model.words());
        if self.mode == Mode::Live {
            self.absent_since = None;
            let mark = (ft_base::crc32(0, ticket.text.as_bytes()), ticket.text.len());
            if self.previous.replace(mark) == Some(mark) && !self.manual {
                self.status = Status::Same;
                return;
            }
        }
        self.close_eye(out);
        self.ticket = Some(ticket);
        self.change(Mode::Paper);
        self.hand.ignore(i.now);
        self.feed = 0.;
        if let Some(id) = self.voices.pick(&art::qr_snd::FEED) {
            self.voices.say(m, i, out, id, 0.75, 0., 1.)
        }
    }
    fn encode(&mut self, out: &mut Vec<Intent>) {
        self.clean_code();
        let Some(t) = &self.ticket else { return };
        let Some(range) = self.codes.get(self.index) else { return };
        let Some(s) = t.text.get(range.clone()) else { return };
        let s = String::from(s);
        let mut maker = None;
        let mut code = None;
        let mut data = Vec::new();
        let mut row_at = 0;
        self.maker = Some(work::steps(out, move |_| {
            if code.is_none() {
                if maker.is_none() {
                    maker = Some(Maker::new(&s)?)
                }
                code = maker.as_mut().ok_or(Error::Missing)?.step()?;
            }
            let Some(q) = &code else { return Ok(None) };
            maker = None;
            let wide = q.side.next_multiple_of(8);
            if data.is_empty() {
                data = ft_base::room::zeros(wide * wide * 2)?
            }
            let end = (row_at + 5).min(wide / 8);
            for (i, row) in data.chunks_mut(16 * wide).enumerate().take(end).skip(row_at) {
                row.copy_from_slice(&ft_draw::tiled(wide, 8, |x, j| {
                    let y = i * 8 + j;
                    if x < q.side && y < q.side && q.modules[y * q.side + x] != 0 {
                        0
                    } else {
                        65535
                    }
                }));
            }
            row_at = end;
            Ok((end == wide / 8).then(|| (q.side, core::mem::take(&mut data))))
        }));
        self.dirty = true
    }
    fn display(&mut self, out: &mut Vec<Intent>) {
        let Some(t) = &self.ticket else { return };
        if t.text.is_empty() {
            self.status = Status::Empty;
            return;
        }
        self.codes.clear();
        self.index = 0;
        let mut at = 0;
        while at < t.text.len() {
            let mut end = t.text.floor_char_boundary((at + 2953).min(t.text.len()));
            if end < t.text.len() {
                if let Some(i) = t.text[at..end].rfind('\n').filter(|&i| i > 2000) {
                    end = at + i + 1
                }
            }
            self.codes.push(at..end);
            at = end
        }
        self.close_eye(out);
        self.return_to = Some(self.mode);
        self.paper_scroll = self.scroll;
        self.change(Mode::Code);
        if self.codes.len() > 1 {
            self.choice = Chosen::new(Some(Key::Next));
        }
        self.encode(out)
    }
    fn source(&mut self, s: String, out: &mut Vec<Intent>) {
        if s.is_empty() {
            self.status = Status::Empty;
            self.dirty = true;
            return;
        }
        let mut r = Read::default();
        r.text = s;
        if for_router(&r.text) {
            self.router((self.mode == Mode::Edit).then_some(Mode::Edit), out);
            return;
        }
        self.ticket = Some(Ticket::new(r, &ft_view::words::ENGLISH));
        self.display(out)
    }
    fn note(&mut self, secret: bool, out: &mut Vec<Intent>) {
        if let Some(t) = &self.ticket {
            // Read wipes the optional secret also if the job is cancelled before its first turn.
            let mut copy = Read::default();
            copy.text.reserve(t.text.len() + t.password.len() + 1);
            copy.text.push_str(&t.text);
            if secret {
                copy.text.push('\n');
                copy.text.push_str(&t.password);
            }
            self.status = Status::Writing;
            self.saving_here = true;
            self.save = Some(work::write(out, move |fs, b| save_note(fs, b.date, &copy.text)));
        }
    }
    fn choose(&mut self, n: usize, m: &Moment, out: &mut Vec<Intent>) {
        if self.mode == Mode::Paper {
            self.note(n == 1, out);
            return;
        }
        match n {
            0 => {
                self.close_eye(out);
                self.change(Mode::Edit);
                self.draft = Some(Draft {
                    editor: Editor::new(kit::LIMIT),
                    board: Board::new(kit::tongue(m)),
                    cursor: None,
                    cross: Hand::default(),
                    writing: Writing::lines(Rect::new(56., 22., 288., 193.), Font::Body, 21.),
                })
            }
            1 => {
                let now = m.model.now();
                self.source(format!("{}\n{}", now.title, now.artist), out)
            }
            2 => {
                self.close_eye(out);
                self.status = Status::Busy;
                self.load = Some(work::read(out, |card, b| {
                    let mut l = ft_drawer::todo::open(card, Place::Ctr, b.date)?;
                    if l.text().is_empty() {
                        l = ft_drawer::todo::open(card, Place::Dsi, b.date)?
                    }
                    Ok(l.entries().filter(|e| !e.done).map(|e| e.text).collect::<Vec<_>>().join("\n"))
                }))
            }
            _ => self.source(copied(), out),
        }
    }
    fn act(&mut self, key: Key, now: u64, m: &Moment, out: &mut Vec<Intent>) {
        self.dirty = true;
        if let Some(job) = self.load.take() {
            job.stop();
            self.status = Status::Ready;
        }
        match key {
            Key::Read => {
                if matches!(self.seeing, Seeing::Failed(_)) {
                    self.close_eye(out)
                }
                if let Some(j) = self.scan.take() {
                    j.stop()
                }
                self.manual = true;
                self.last = None;
                self.status = Status::Looking
            }
            Key::Swap => {
                self.close_eye(out);
                self.resume_at = 0;
                self.previous = None;
                self.inside = !self.inside;
                self.status = Status::Ready
            }
            Key::Photo => {
                self.close_eye(out);
                self.want = Some(Want::Picture)
            }
            Key::Make => {
                let w = m.model.words();
                let choices = [
                    // tr: the QR code comes from a text one writes
                    Pair("글쓰기", "Write"),
                    // tr: the song that is playing
                    Pair("지금 곡", "Now playing"),
                    // tr: things that have to be done
                    Pair("할 일", "To do"),
                    // tr: the text that was copied
                    Pair("복사한 글", "Clipboard"),
                ]
                .into_iter()
                .enumerate()
                .map(|(i, name)| {
                    Choice::new(w.say(name)).off((i == 1 && m.model.now().title.is_empty()) || (i == 3 && !has_copy()))
                })
                .collect();
                self.close_eye(out);
                self.sheet = Some(Sheet::new(KEYS[3], choices).by_buttons());
            }
            Key::Undo => {
                if let Some(d) = &mut self.draft {
                    d.editor.undo();
                }
            }
            Key::Paste => {
                if let Some(d) = &mut self.draft {
                    d.editor.insert(&copied());
                }
            }
            Key::Code => {
                if let Some(d) = &self.draft {
                    self.source(d.editor.text().into(), out)
                } else {
                    self.display(out)
                }
            }
            Key::Prev | Key::Next => {
                let count = self.codes.len();
                if count > 0 {
                    self.index = (self.index + if key == Key::Next { 1 } else { count - 1 }) % count;
                    self.scroll = 0;
                    self.encode(out)
                }
            }
            Key::Note => {
                if self.ticket.as_ref().is_some_and(|t| !t.password.is_empty()) {
                    let choices = [Pair("암호 빼고 저장", "Omit password"), Pair("암호도 저장", "Save password")]
                        .into_iter()
                        .map(|name| Choice::new(m.model.words().say(name)))
                        .collect();
                    self.reveal = false;
                    self.sheet = Some(Sheet::new(KEYS[0], choices).by_buttons());
                } else {
                    self.note(false, out)
                }
            }
            Key::Copy => {
                if let Some(t) = &self.ticket {
                    copy(&t.text);
                    self.status = Status::Copied
                }
            }
            Key::Add => {
                if let Some(t) = &self.ticket {
                    if self.caller {
                        self.answer = Given::Text(t.text.clone());
                        self.gone = true
                    } else if t.songs {
                        let songs = t.playlist(m.model);
                        if songs.is_empty() {
                            self.status = Status::NoSongs
                        } else {
                            self.want = Some(Want::Page(page::MIX, Given::Tape { title: "QR".into(), color: 0, songs }))
                        }
                    } else {
                        self.want = Some(Want::Page(page::TODO, Given::Text(t.text.clone())))
                    }
                }
            }
            Key::Done => self.back_one(now, out),
            Key::Show => {}
        }
    }
}
fn answer<T>(job: &mut Option<Asked<Res<T>>>) -> Option<Res<T>> {
    let j = job.as_ref()?;
    let a = j.take()?;
    *job = None;
    Some(a)
}
impl Till {
    fn poll(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        // hand_in cancels the old job. Keep the chosen path until a result or Back.
        if self.scan.is_none() {
            if let Some(path) = self.file.clone() {
                self.close_eye(out);
                self.scan = Some(camera::scan(From::Card(path), out))
            }
        }
        if let Some(result) = answer(&mut self.save) {
            if core::mem::take(&mut self.saving_here) {
                self.saved = result.is_ok();
                self.status = match result {
                    Ok(()) => Status::Saved,
                    Err(Error::Full) => Status::NoSpace,
                    Err(_) => Status::Full,
                };
            }
            self.dirty = true
        }
        if let Some(s) = self.pending.take() {
            self.file = None;
            if s.is_empty() {
                self.close_eye(out);
                self.clean_code();
                self.ticket = None;
                self.codes.clear();
                self.change(Mode::Code);
                self.status = Status::Empty;
            } else {
                self.source(s, out);
            }
            self.return_to = None;
        }
        if let Some(r) = answer(&mut self.load) {
            match r {
                Ok(text) => self.source(text, out),
                Err(_) => {
                    self.status = Status::Full;
                    self.dirty = true
                }
            }
        }
        if let Some(r) = answer(&mut self.maker) {
            if let Ok((side, data)) = r {
                self.side = side;
                self.tiles = Some(data)
            } else {
                self.status = Status::NoMemory
            }
            self.dirty = true
        }
        if let Some(r) = answer(&mut self.scan) {
            self.file = None;
            let before = (self.status, self.parts.count());
            match r {
                Ok(r) => {
                    if let Some(r) = self.parts.add(r) {
                        self.print(r, m, i, out)
                    } else if self.mode == Mode::Photo {
                        self.change(Mode::Live)
                    }
                }
                Err(Error::NoMemory) => self.status = Status::NoMemory,
                Err(Error::Io(_) | Error::Missing) if self.mode == Mode::Photo => self.status = Status::Missing,
                Err(Error::Io(_)) => self.status = Status::Failed,
                Err(_) => {
                    if self.mode == Mode::Live && self.previous.is_some() {
                        let since = *self.absent_since.get_or_insert(i.now);
                        if i.now.saturating_sub(since) >= 1500 {
                            self.previous = None;
                            if self.status == Status::Same {
                                self.status = Status::Ready;
                            }
                        }
                    }
                    if self.manual || self.mode == Mode::Photo {
                        self.status = Status::Miss
                    }
                }
            }
            self.dirty |= before != (self.status, self.parts.count());
            self.manual = false
        }
        if self.mode != Mode::Live || self.load.is_some() || self.sheet.is_some() || self.want.is_some() || self.gone {
            return;
        }
        if self.eye == Eye::Off {
            self.eye = if self.inside { Eye::Inner } else { Eye::Outer };
            out.push(Intent::Eye(self.eye));
            self.dirty = true;
            return;
        }
        let eye = m.model.eye();
        if self.seeing != eye {
            if matches!(eye, Seeing::Yes(_)) && self.status == Status::Failed {
                self.status = Status::Ready;
            }
            self.seeing = eye;
            self.dirty = true
        }
        if let Seeing::Failed(_) = eye {
            self.status = Status::Failed;
            self.asked = false;
            return;
        }
        if self.asked {
            self.age = self.age.saturating_add(i.dt);
            if let Some(shot) = m.model.shot() {
                self.asked = false;
                if let Shot::Failed(_) = shot {
                    self.status = Status::Failed;
                    self.dirty = true
                } else if self.manual && matches!(shot, Shot::Grey(_)) {
                    self.last = None;
                } else {
                    self.scan = Some(camera::scan(From::Camera(shot), out))
                }
            } else if self.age > 2500 {
                self.asked = false;
                self.last = None
            }
        }
        if let Seeing::Yes(frame) = eye {
            if !self.asked
                && self.scan.is_none()
                && self.last != Some(frame)
                && (self.manual || i.now >= self.resume_at)
            {
                out.push(Intent::Shoot(if self.manual { Shoot::Picture } else { Shoot::Grey }));
                self.last = Some(frame);
                self.age = 0;
                self.asked = true;
            }
        }
    }
    fn controls(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut draw = self.bar.step(m, &self.hand, out);
        let left = m.model.setting(Setting::LeftHand) == 1;
        let keys = &self.hand.keys;
        let down = keys.down;
        if self.bar.back || down.has(Keys::B) || (left && down.has(Keys::LEFT) && self.mode != Mode::Edit) {
            self.bar.back = false;
            self.back_one(i.now, out);
            return true;
        }
        let buttons = self.buttons();
        let places = self.places();
        let hit = self
            .press
            .step(&self.hand.finger, |(x, y)| buttons.iter().zip(places).find(|(_, r)| r.has(x, y)).map(|(k, _)| *k));
        let mut action = None;
        if let Did::Down(key) = hit {
            if self.disabled(key) {
                self.press.forget();
            } else {
                self.choice.set(Some(key));
                self.noise.make(m, i, out, Sound::Rubber);
                draw = true
            }
        }
        if let Did::Tap(key) | Did::Long(key) = hit {
            action = Some(key)
        }
        if self.mode == Mode::Edit {
            if let Some(d) = &mut self.draft {
                let go = if left { Keys::RIGHT | Keys::A } else { Keys::A };
                if i.touch.is_some() {
                    d.cursor = None
                }
                if keys.again.has(Keys::UP | Keys::DOWN | Keys::LEFT | Keys::RIGHT) && !i.keys.has(go) {
                    let mut caps = d.board.places();
                    caps.extend_from_slice(&EDIT);
                    caps.sort_by_key(|r| ((r.y as i32 + 4) / 12, r.x as i32));
                    let old = d.cursor.and_then(|r| caps.iter().position(|v| *v == r)).unwrap_or(2);
                    let index = if left || keys.again.has(Keys::LEFT | Keys::RIGHT) {
                        (old + if keys.again.has(Keys::LEFT | Keys::UP) { caps.len() - 1 } else { 1 }) % caps.len()
                    } else {
                        let (x, y) = caps[old].middle();
                        let sign = if keys.again.has(Keys::UP) { -1. } else { 1. };
                        (0..caps.len())
                            .min_by_key(|&j| {
                                let (a, b) = caps[j].middle();
                                let diff = sign * (b - y);
                                ((if diff < 12. { diff + 210. } else { diff }) * 16. + (a - x).abs()) as i32
                            })
                            .unwrap_or(old)
                    };
                    d.cursor = Some(caps[index]);
                    draw = true;
                }
                let cap = d.cursor.filter(|r| r.y > 45.);
                d.cross.step(&Input { touch: cap.filter(|_| i.keys.has(go)).map(|r| r.middle()), ..*i });
                let hand = if cap.is_some() { &d.cross } else { &self.hand };
                draw |= d.board.step(m, i, hand, &mut self.noise, out, &mut d.editor);
            }
            if down.has(if left { Keys::A | Keys::RIGHT } else { Keys::A }) {
                action = match self.draft.as_ref().and_then(|d| d.cursor) {
                    None => Some(Key::Code),
                    Some(r) => EDIT.iter().position(|x| *x == r).map(|i| buttons[i]),
                }
            } else if down.has(Keys::Y) {
                action = Some(Key::Undo)
            } else if down.has(Keys::X) {
                action = Some(Key::Paste)
            }
        } else {
            let next = keys.again.has(if left { Keys::DOWN } else { Keys::RIGHT });
            let prev = keys.again.has(if left { Keys::UP } else { Keys::LEFT });
            if next || prev {
                let n = buttons.len();
                let pos = buttons.iter().position(|&k| Some(k) == self.choice.one).unwrap_or(0);
                let choice = buttons[(pos + if next { 1 } else { n - 1 }) % n];
                draw |= self.choice.set(Some(choice));
            }
            let old = self.scroll;
            if (!left && keys.again.has(Keys::DOWN)) || (left && keys.again.has(Keys::Y)) {
                self.scroll = (self.scroll + 1).min(self.limit)
            }
            if (!left && keys.again.has(Keys::UP)) || (left && keys.again.has(Keys::X)) {
                self.scroll = self.scroll.saturating_sub(1)
            }
            let f = &self.hand.finger;
            let area = match self.mode {
                Mode::Code => Rect::new(20., 8., 280., 152.),
                Mode::Paper => Rect::new(45., 10., 230., 92.),
                _ => Rect::new(0., 0., 0., 0.),
            };
            if f.phase == ft_view::input::Phase::Down {
                self.drag_start = old;
            } else if self.limit > 0 && f.is_down() && area.has(f.from.0, f.from.1) {
                let dy = f.from.1 - f.at.1;
                let pitch = if m.model.setting(Setting::Letters) == 1 { 22. } else { 19. };
                let lines = libm::roundf(dy / pitch) as isize;
                self.scroll = self.drag_start.saturating_add_signed(lines).min(self.limit);
            }
            draw |= old != self.scroll;
            let go = if left { Keys::A | Keys::RIGHT } else { Keys::A };
            let pick = self.choice.one.unwrap_or(buttons[0]);
            if down.has(go) {
                action = Some(pick)
            }
            if self.mode == Mode::Live {
                if down.has(Keys::X) {
                    action = Some(Key::Swap)
                }
                if down.has(Keys::Y) {
                    action = Some(Key::Make)
                }
            }
            let held = buttons.contains(&Key::Show)
                && !self.hand.is_deaf()
                && ((i.touch.is_some() && self.press.held() == Some(Key::Show))
                    || i.keys.has(Keys::X)
                    || (pick == Key::Show && i.keys.has(go)));
            if held != self.reveal {
                self.reveal = held;
                draw = true
            }
        }
        if let Some(k) = action.filter(|&k| !self.disabled(k)) {
            if hit == Did::Nothing {
                self.press.forget();
                self.press.push(k);
                self.noise.make(m, i, out, Sound::Rubber)
            }
            self.act(k, i.now, m, out)
        }
        draw | self.press.moves(m.dt) | self.choice.moves(m.dt)
    }
}
impl Toy for Till {
    fn group(&self) -> u16 {
        art::QR
    }
    fn also(&self) -> &'static [u16] {
        kit::ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        self.hand.step(i);
        self.poll(m, i, out);
        let mut draw = if let Some(s) = &mut self.sheet {
            let mut hand = self.hand;
            if m.model.setting(Setting::LeftHand) == 1 {
                if hand.keys.down.has(Keys::RIGHT) {
                    hand.keys.down = hand.keys.down | Keys::A
                }
                if hand.keys.down.has(Keys::LEFT) {
                    hand.keys.down = hand.keys.down | Keys::B
                }
            }
            let picked = s.step(m.dt, &hand);
            let moving = s.moves();
            match picked {
                Picked::One(n) => self.choose(n, m, out),
                Picked::Gone => self.sheet = None,
                _ => {}
            }
            moving | self.bar.waits(m) | self.press.moves(m.dt) | !matches!(picked, Picked::Nothing)
        } else {
            self.controls(m, i, out)
        };
        if self.mode == Mode::Paper {
            draw |= kit::toward(&mut self.feed, 1., m.dt, 0.22)
        }
        draw | core::mem::take(&mut self.dirty)
    }
    fn rest(&self) -> u32 {
        if self.scan.is_some()
            || self.maker.is_some()
            || self.load.is_some()
            || self.save.is_some()
            || self.asked
            || self.file.is_some()
            || self.pending.is_some()
        {
            16
        } else {
            self.bar.rest()
        }
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.above(&mut Pen::new(m, l, t))
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.below(&mut Pen::new(m, l, t))
    }
    fn wants(&mut self) -> Option<Want> {
        self.want.take()
    }
    fn given(&mut self, g: Given) {
        match g {
            Given::Choose => self.caller = true,
            Given::Text(s) => self.pending = Some(s),
            Given::File(path) => {
                if let Some(old) = self.scan.take() {
                    old.stop();
                }
                self.change(Mode::Photo);
                self.status = Status::Looking;
                self.file = Some(path)
            }
            _ => {}
        }
        self.dirty = true
    }
    fn answer(&mut self) -> Given {
        core::mem::take(&mut self.answer)
    }
    fn may_dim(&self) -> bool {
        !matches!(self.mode, Mode::Live | Mode::Code)
    }
    fn back(&self) -> bool {
        self.gone
    }
    fn unsaved(&self) -> bool {
        self.save.as_ref().is_some_and(|j| !j.is_over())
    }
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        self.close_eye(out);
        self.reveal = false;
        self.dirty = true
    }
    fn leave(&mut self, out: &mut Vec<Intent>) {
        self.close_eye(out);
        self.file = None;
        self.clean_code();
        if let Some(j) = self.load.take() {
            j.stop()
        }
        self.ticket = None;
        self.previous = None;
        self.parts = Parts::default();
        self.reveal = false;
        self.draft = None;
        if let Some(s) = &mut self.pending {
            ft_qr::forget(s)
        }
    }
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        let tex = Tex::page(0);
        if core::mem::take(&mut self.drop_tex) {
            out.push(Upload { tex, what: Fill::Drop })
        }
        if let Some(tiles) = self.tiles.take() {
            let size = (self.side as u16).next_power_of_two();
            let w = (self.side as u16).next_multiple_of(8);
            out.push(Upload { tex, what: Fill::Make { w: size, h: size, clear: false, smooth: false } });
            out.push(Upload { tex, what: Fill::Part { x: 0, y: 0, w, h: w, tiles } })
        }
    }
}
