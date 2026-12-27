// SPDX-License-Identifier: GPL-3.0-only
//! A pocket recorder. The upper clips ride on a tape measured by the lower ruler.
use crate::{
    art,
    kit::{self, Bar, Board, Choice, Did, Editor, Hand, Keys, Noise, Pen, Picked, Press, Sheet},
    made, page,
    work::{self, Asked},
};
use alloc::{boxed::Box, format, string::String, sync::Arc, vec, vec::Vec};
use ft_base::{Error, Res};
use ft_draw::{Font, List, Rect, Type};
use ft_drawer::{
    store::{self, Kind, Note, Pin, Place, Song},
    voice::Format,
};
use ft_view::{
    input::Phase,
    model::{Playing, EAR_RATE},
    scene::Moment,
    toy::{Given, Toy},
    words::{Pair, Words},
    Input, Intent,
};

mod draw;
mod play;
mod tape;
#[cfg(test)]
mod tests;
mod write;
use play::Player;
use tape::{Cut, Effect, File, Strip};
use write::Writing;
pub fn new() -> Box<dyn Toy> {
    Box::new(Deck::default())
}

#[derive(Default)]
struct Deck {
    hand: Hand,
    bar: Bar,
    press: Press<Key>,
    noise: Noise,
    sounds: ft_view::toy::voices::Voices,
    left: bool,
    started: bool,
    back: bool,
    pcm: bool,
    copying: bool,
    notes: Vec<Note>,
    index: usize,
    wanted: Option<String>,
    scan: Option<Asked<Res<Vec<Note>>>>,
    read: Option<Asked<Res<File>>>,
    change: Option<Asked<Res<Option<Note>>>>,
    error: Option<Error>,
    free: Option<u64>,
    space: Option<Asked<Res<u64>>>,
    writing: Option<Writing>,
    play: Option<Player>,
    resume: Option<u32>,
    returned: Option<u32>,
    stops: u32,
    silence: u32,
    file: Option<File>,
    live: Strip,
    developing: bool,
    limit: usize,
    buf: Vec<i16>,
    level: u16,
    peak: u16,
    filled: usize,
    cut: Cut,
    at: usize,
    undo: Vec<Cut>,
    edge: Option<bool>,
    drag: Option<(Key, Cut)>,
    sheet: Option<(Menu, Sheet)>,
    typing: Option<Typing>,
    shelf: bool,
    angle: f32,
    wind: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Key {
    Rec,
    Play,
    Stop,
    Rew,
    Fwd,
    Speed,
    Quality,
    More,
    Tape(usize),
    Line,
    Clip(bool),
    Done,
    Effect,
    Deck,
}
#[derive(Clone, Copy, PartialEq)]
enum Menu {
    More,
    Blank,
    Effect,
    Tape,
    Quality,
    Trash,
}
struct Typing {
    board: Board,
    editor: Editor,
    at: usize,
}
const MORE: Rect = Rect::new(228., 170., 88., 28.);
const DONE: Rect = Rect::new(247., 13., 64., 28.);
const RULER: Rect = Rect::new(9., 3., 302., 34.);
const HEAD: f32 = 23.;
const WIDTH: f32 = 274.;
fn song(m: &Moment) -> Song {
    let n = m.model.now();
    if n.state == Playing::Nothing {
        return Song::default();
    }
    Song { path: m.model.file_of(n.id).0, title: n.title.into(), artist: n.artist.into(), seconds: n.len_ms / 1000 }
}
fn name(n: &Note) -> String {
    if let Some(text) = n.from.strip_prefix("voice:") {
        return text.into();
    }
    if n.date.year == 0 {
        return ft_base::files::stem(ft_base::files::name(&n.file)).into();
    }
    let d = n.date;
    // Several takes in a minute share a timestamp. Their filenames already have a serial.
    let stem = ft_base::files::stem(ft_base::files::name(&n.file));
    if let Some((base, tail)) = stem.rsplit_once('-') {
        if base.len() == 9 && base.as_bytes()[4] == b'-' {
            if let Ok(number @ 2..=9999) = tail.parse::<u16>() {
                return format!("{:02}:{:02} · {number}", d.hour, d.min);
            }
        }
    }
    format!("{:02}.{:02} {:02}:{:02}", d.month, d.day, d.hour, d.min)
}
fn list(out: &mut Vec<Intent>) -> Asked<Res<Vec<Note>>> {
    let mut months: Option<alloc::vec::IntoIter<String>> = None;
    let mut all = Vec::new();
    work::steps(out, move |card| {
        let Some(m) = &mut months else {
            months = Some(made::months(card)?.into_iter());
            return Ok(None);
        };
        if let Some(month) = m.next() {
            let mut v = made::list(card, &month)?;
            v.retain(|n| n.kind == Kind::Voice);
            if all.len() + v.len() > 4096 {
                return Err(Error::TooBig);
            }
            all.try_reserve(v.len()).map_err(|_| Error::NoMemory)?;
            all.extend(v);
            return Ok(None);
        }
        Ok(Some(core::mem::take(&mut all)))
    })
}
fn answer<T>(a: &mut Option<Asked<Res<T>>>) -> Option<Res<T>> {
    let q = a.as_ref()?;
    let got = if q.is_over() { q.take().unwrap_or(Err(Error::Stopped)) } else { q.take()? };
    *a = None;
    Some(got)
}
impl Deck {
    fn rec(&self) -> bool {
        self.writing.as_ref().is_some_and(|w| w.capturing)
    }
    fn busy(&self) -> bool {
        self.writing.is_some() || self.change.is_some()
    }
    fn note(&self) -> Option<&Note> {
        self.notes.get(self.index)
    }
    fn fresh(&self) -> Cut {
        Cut { last: self.file.as_ref().map_or(0, |f| f.layout.frames), ..Cut::default() }
    }
    fn rate(&self) -> usize {
        self.file.as_ref().map_or(EAR_RATE as usize, |f| f.layout.rate as usize)
    }
    fn reload(&mut self, out: &mut Vec<Intent>) {
        if let Some(q) = self.scan.take() {
            q.stop()
        }
        self.scan = Some(list(out));
        self.space = Some(work::read(out, |card, _| card.free()));
    }
    fn select(&mut self, index: usize, out: &mut Vec<Intent>) {
        self.stop_play(out);
        self.index = index;
        if let Some(q) = self.read.take() {
            q.stop()
        }
        self.file = None;
        self.at = 0;
        self.cut = Cut::default();
        self.undo.clear();
        self.edge = None;
        self.drag = None;
        self.read = self.note().cloned().map(|n| tape::inspect(n, out));
    }
    fn stop_play(&mut self, out: &mut Vec<Intent>) {
        if self.play.take().is_some() {
            out.push(Intent::Say(None))
        }
    }
    fn stop(&mut self, out: &mut Vec<Intent>) {
        self.stop_play(out);
        if self.rec() {
            if let Some(w) = &mut self.writing {
                if !w.finish() {
                    self.error = Some(Error::Bad("queue"));
                }
            }
            out.push(Intent::Ear(false));

            if self.resume.take().is_some() {
                out.push(Intent::Toggle)
            }
        }
    }
    fn poll(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut draw = false;
        let stops = m.model.stops();
        if self.stops != stops {
            self.stops = stops;
            (self.resume, self.returned) = (None, None);
            // Dropping the reader prevents the next piece from starting on the speakers.
            self.stop_play(out);
            draw = true;
        }
        if let Some(id) = self.resume {
            let now = m.model.now();
            if now.id != id || now.state != Playing::Paused {
                self.resume = None;
            }
        }
        if let Some(id) = self.returned.take() {
            let now = m.model.now();
            if now.id == id && now.state == Playing::Paused {
                out.push(Intent::Toggle)
            }
            draw = true;
        }
        if !self.started {
            self.started = true;
            self.pcm = m.model.kept(page::VOICE).first() == Some(&1);
            self.reload(out);
            draw = true;
        }
        if let Some(result) = answer(&mut self.space) {
            self.free = result.ok();
            draw = true
        }
        if let Some(result) = answer(&mut self.scan) {
            match result {
                Ok(v) => {
                    let want = self.wanted.take().or_else(|| self.note().map(Note::path));
                    self.notes = v;
                    let ix = self.notes.iter().position(|n| want.as_deref().is_some_and(|s| n.is_at(s))).unwrap_or(0);
                    self.select(ix, out);
                }
                Err(e) => self.error = Some(e),
            }
            draw = true;
        }
        if let Some(result) = answer(&mut self.read) {
            match result {
                Ok(file) => {
                    if file.repair {
                        if let Some(n) = self.note().cloned() {
                            _ = work::write(out, move |card, _| write::repair(card, &n));
                        }
                    }
                    self.file = Some(file);
                    self.cut = self.fresh();
                }
                Err(e) => self.error = self.error.or(Some(e)),
            }
            draw = true;
        }
        if let Some(result) = answer(&mut self.change) {
            match result {
                Ok(Some(n)) => {
                    if let Some(note) = self.notes.get_mut(self.index) {
                        *note = n
                    }
                }
                Ok(None) => {
                    self.wanted = None;
                    self.reload(out)
                }
                Err(e) => self.error = Some(e),
            }
            draw = true;
        }
        if let Some(result) = self.writing.as_mut().and_then(Writing::take) {
            self.stop(out);
            self.writing = None;
            self.copying = false;
            match result {
                Ok(n) => {
                    self.wanted = Some(n.path());
                    self.reload(out);
                }
                Err(e) => {
                    // A rescan selects the source again and discards the cut we need to retry.
                    self.error = Some(e);
                    self.space = Some(work::read(out, |card, _| card.free()));
                }
            }
            draw = true;
        }
        if self.writing.is_none() && self.scan.is_none() && self.read.is_none() {
            self.developing = false;
        }
        if self.copying {
            draw |= self.writing.as_mut().is_some_and(Writing::advanced);
        }
        if self.rec() {
            let now = m.model.now();
            if now.state == Playing::Yes {
                self.stop(out);
                self.error = Some(Error::Stopped);
                return true;
            }
            self.buf.clear();
            let lost = m.model.ear(&mut self.buf);
            self.buf.truncate(self.limit.saturating_sub(self.live.frames + self.filled));
            if self.buf.is_empty() {
                self.silence = self.silence.saturating_add(i.dt)
            } else {
                self.silence = 0
            }
            let failed = self.writing.as_mut().is_some_and(|w| w.push(&self.buf).is_err());
            if failed || lost != 0 || self.silence > 3000 {
                self.stop(out);
                self.error = Some(Error::Bad(if failed { "queue" } else { "mic" }));
                return true;
            }
            self.level = tape::peak(&self.buf);
            for v in &self.buf {
                self.peak = self.peak.max(v.unsigned_abs());
                self.filled += 1;
                if self.filled == 512 {
                    let peak = core::mem::take(&mut self.peak);
                    self.live.push(&[peak.min(32767) as i16], 1);
                    self.live.frames += 511;
                    self.filled = 0;
                    draw = true;
                }
            }
            self.angle = (self.angle + self.buf.len() as f32 * 0.00021) % core::f32::consts::TAU;
            if self.live.frames + self.filled == self.limit {
                self.stop(out);
                self.error = Some(if self.limit == write::LIMIT { Error::TooBig } else { Error::Full });
                draw = true
            }
        }
        if let Some(player) = &mut self.play {
            let before = self.at;
            match player.tick(m, out, &mut self.at) {
                Ok(true) => {}
                Ok(false) => {
                    self.play = None;
                    draw = true
                }
                Err(e) => {
                    self.stop_play(out);
                    self.error = Some(e);
                    draw = true
                }
            }
            if before != self.at {
                self.angle = (self.angle + (self.at as f32 - before as f32) * 0.00021) % core::f32::consts::TAU;
                draw = true;
            }
        }
        if self.wind != 0. {
            self.angle = (self.angle + self.wind * m.dt * 13.) % core::f32::consts::TAU;
            self.wind *= 0.78;
            if self.wind.abs() < 0.03 {
                self.wind = 0.
            }
            draw = true
        }
        draw
    }
    fn play(&mut self, out: &mut Vec<Intent>) {
        self.stop_play(out);
        let (Some(n), Some(file)) = (self.notes.get(self.index), &self.file) else { return };
        let mut cut = self.cut;
        if cut.fx == Effect::Back {
            if self.at <= cut.first + self.rate() / 10 {
                self.at = cut.last
            }
            cut.last = self.at;
        } else {
            if self.at + self.rate() / 10 >= cut.last {
                self.at = cut.first
            }
            cut.first = self.at;
        }
        self.play = Some(Player::start(n, file, cut, out));
    }
    fn record(&mut self, m: &Moment, out: &mut Vec<Intent>) {
        self.stop_play(out);
        self.limit = self.free.map_or(write::LIMIT, |bytes| write::capacity(bytes, self.pcm));
        if self.limit < EAR_RATE as usize / 2 {
            self.error = Some(Error::Full);
            self.space = Some(work::read(out, |card, _| card.free()));
            return;
        }
        self.shelf = false;
        self.developing = true;
        self.live = Strip::default();
        self.level = 0;
        self.peak = 0;
        self.filled = 0;
        self.silence = 0;
        let n = m.model.now();
        if matches!(n.state, Playing::Yes | Playing::Loading) {
            self.resume = Some(n.id);
            out.push(Intent::Toggle)
        }
        self.writing = Some(Writing::start(
            out,
            m.model.status().date,
            if self.pcm { Format::Pcm } else { Format::Ima },
            song(m),
            None,
        ));
        out.push(Intent::Ear(true));
    }
    fn update(&mut self, n: Note, out: &mut Vec<Intent>) {
        self.change = Some(work::write(out, move |card, _| {
            store::index_voice(card, &n)?;
            Ok(Some(n.clone()))
        }));
    }
    fn menu(&mut self, m: &Moment, which: Menu) {
        // The scan may finish between opening the sheet and choosing a line.
        let which = if which == Menu::More && self.note().is_none() { Menu::Blank } else { which };
        let w = m.model.words();
        let c = |name: Pair| Choice::new(w.say(name));
        let local = self.note().is_some_and(|n| n.place == Place::Ctr);
        let pinned = self.note().is_some_and(|n| n.pin == Pin::Song);
        let choices = match which {
            Menu::Blank => {
                // tr(Quality): of the recording
                vec![c(Pair("녹음 음질", "Quality")).value(quality(self.pcm, w)), c(Pair("다시 읽기", "Reload"))]
            }
            Menu::More => vec![
                c(Pair("효과", "Effects"))
                    .value(if self.cut.fx == Effect::Plain { "" } else { self.cut.fx.name(w) })
                    .off(self.file.is_none()),
                // tr: saves the recording with its effects as a new tape
                c(Pair("새 테이프", "New copy")).off(self.file.is_none()),
                c(Pair("되돌리기", "Undo")).off(self.undo.is_empty()),
                // tr: sounds like a cassette
                c(Pair("카세트", "Tape")).off(!local),
                c(Pair("녹음 음질", "Quality")).value(quality(self.pcm, w)),
                c(Pair("다시 읽기", "Reload")),
            ],
            Menu::Tape => vec![
                c(Pair("이름", "Rename")),
                if pinned {
                    // tr: the recording no longer belongs to a song
                    c(Pair("떼기", "Unpin"))
                } else {
                    // tr: the recording belongs to the song that is playing
                    c(Pair("지금 곡에", "Pin to song")).off(m.model.now().state == Playing::Nothing)
                },
                // tr: key: throws the tape away; it can come back
                c(Pair("휴지통", "Bin")),
            ],
            Menu::Quality => [false, true]
                .into_iter()
                .map(|pcm| {
                    let mut choice = Choice::new(quality(pcm, w)).on(pcm == self.pcm);
                    if let Some(bytes) = self.free {
                        choice.value = remaining(bytes, pcm, 0, w);
                    }
                    choice
                })
                .collect(),
            Menu::Effect => EFFECTS.iter().map(|fx| Choice::new(fx.name(w)).on(self.cut.fx == *fx)).collect(),
            // tr(Keep): answer: it is not thrown away
            Menu::Trash => vec![c(Pair("두기", "Keep")), c(Pair("휴지통으로", "Move to bin"))],
        };
        let at =
            if which == Menu::Quality && !self.shelf { Rect::new(self.more().x, 111., 88., 53.) } else { self.more() };
        let mut sheet = Sheet::new(at, choices);
        if self.hand.keys.down.0 != 0 || which == Menu::Quality {
            sheet = sheet.by_buttons()
        }
        self.sheet = Some((which, sheet));
    }
    fn picked(&mut self, m: &Moment, which: Menu, k: usize, out: &mut Vec<Intent>) {
        self.sheet = None;
        match (which, k) {
            (Menu::More, 0) => self.menu(m, Menu::Effect),
            (Menu::More, 1) => {
                if let (Some(n), Some(file)) = (self.note().cloned(), &self.file) {
                    self.copying = true;
                    let reel =
                        tape::Reel::new(self.cut, if self.cut.fx == Effect::Plain { 32767 } else { file.strip.peak });
                    self.writing = Some(Writing::start(
                        out,
                        m.model.status().date,
                        file.layout.format,
                        n.song.clone(),
                        Some((n, reel)),
                    ));
                }
            }
            (Menu::More, 2) => {
                if let Some(old) = self.undo.pop() {
                    self.cut = old;
                    self.at = old.first
                }
            }
            (Menu::More, 3) => self.menu(m, Menu::Tape),
            (Menu::Tape, 0) => {
                if let Some(n) = self.note() {
                    let mut editor = Editor::new(128);
                    if let Some(text) = n.from.strip_prefix("voice:") {
                        editor.set(text);
                        editor.go_to(text.len(), false)
                    }
                    self.typing = Some(Typing { editor, board: Board::new(kit::tongue(m)), at: 0 });
                }
            }
            (Menu::Tape, 1) => {
                if let Some(mut n) = self.note().cloned() {
                    if n.pin == Pin::Song {
                        n.pin = Pin::None;
                        n.at = None
                    } else {
                        n.song = song(m);
                        n.at = Some(m.model.now().ms);
                        n.pin = Pin::Song;
                    }
                    self.update(n, out);
                }
            }
            (Menu::Tape, 2) => self.menu(m, Menu::Trash),
            (Menu::Blank, 0) | (Menu::More, 4) => self.menu(m, Menu::Quality),
            (Menu::Quality, 0 | 1) => {
                self.pcm = k == 1;
                out.push(Intent::Keep(page::VOICE, vec![self.pcm as u8]))
            }
            (Menu::Blank, 1) | (Menu::More, 5) => self.reload(out),
            (Menu::Trash, 1) => {
                if let Some(n) = self.note().cloned() {
                    self.change = Some(work::write(out, move |card, b| store::trash(card, &n, b.date).map(|_| None)));
                }
            }
            (Menu::Effect, k) => {
                if let Some(&fx) = EFFECTS.get(k) {
                    self.effect(fx, out)
                }
            }
            _ => {}
        }
    }
    fn remember(&mut self, old: Cut) {
        if self.cut != old {
            if self.undo.len() == 2048 {
                self.undo.remove(1);
            }
            self.undo.push(old);
        }
    }
    fn effect(&mut self, fx: Effect, out: &mut Vec<Intent>) {
        let old = self.cut;
        let play = self.play.is_some() || fx != Effect::Plain;
        self.cut.fx = fx;
        self.remember(old);
        self.at = if fx == Effect::Back { self.cut.last } else { self.cut.first };
        if play {
            self.play(out)
        }
    }
    fn edge_at(&mut self, right: bool, frame: usize) {
        let all = self.fresh().last;
        let least = (self.rate() / 2).min(all);
        if right {
            self.cut.last = frame.clamp(self.cut.first + least, all)
        } else {
            self.cut.first = frame.min(self.cut.last.saturating_sub(least))
        }
        self.at = self.cut.first;
    }
}
const EFFECTS: [Effect; 5] = [Effect::Plain, Effect::Slow, Effect::Fast, Effect::Back, Effect::Robot];
impl Deck {
    fn ratio(&self, n: usize) -> f32 {
        n as f32 / self.fresh().last.max(1) as f32
    }
    fn x(&self, n: usize) -> f32 {
        HEAD + WIDTH * self.ratio(n)
    }
    fn more(&self) -> Rect {
        if self.left && !self.shelf {
            MORE.moved(-224., 0.)
        } else {
            MORE
        }
    }
    fn local(&self, x: f32) -> f32 {
        if self.left {
            x - 90.
        } else {
            x
        }
    }
    fn click(&mut self, m: &Moment, i: &Input, key: Key, out: &mut Vec<Intent>) {
        use art::voice_snd::*;
        let set = match key {
            Key::Rec | Key::Stop => [LATCH0, LATCH1, LATCH2, LATCH3],
            Key::Speed | Key::Clip(_) | Key::Line | Key::Tape(_) => [SLIDE0, SLIDE1, SLIDE2, SLIDE3],
            _ => [KEY0, KEY1, KEY2, KEY3],
        };
        if let Some(id) = self.sounds.pick(&set) {
            self.sounds.once(m, i, out, id, 0.51, 0.)
        }
    }
    fn visible(&self) -> usize {
        self.notes.len().saturating_sub(self.index / 6 * 6).min(6)
    }
    fn hit(&self, (x, y): (f32, f32)) -> Option<Key> {
        if self.shelf {
            if self.more().has(x, y) {
                return Some(Key::Deck);
            }
            return (0..self.visible())
                .find(|&i| draw::slot(i, self.visible()).has(x, y))
                .map(|i| Key::Tape(self.index / 6 * 6 + i));
        }
        if RULER.has(x, y) && self.file.is_some() {
            let a = (x - self.x(self.cut.first)).abs();
            let b = (x - self.x(self.cut.last)).abs();
            return Some(if a.min(b) <= 14. { Key::Clip(b < a) } else { Key::Line });
        }
        if self.more().has(x, y) {
            return Some(Key::More);
        }
        if (if self.left { 4.0..94. } else { 226.0..316. }).contains(&x) && (38.0..164.).contains(&y) {
            return Some(if y < 109. { Key::Deck } else { Key::Quality });
        }
        let x = self.local(x);
        if (13.0..218.).contains(&x) {
            if (148.0..199.).contains(&y) {
                return Some(match x as u32 {
                    0..=62 => Key::Rec,
                    63..=107 => Key::Play,
                    108..=146 => Key::Stop,
                    147..=181 => Key::Rew,
                    _ => Key::Fwd,
                });
            }
            if (43.0..81.).contains(&y) {
                return Some(if x < 122. { Key::Speed } else { Key::Effect });
            }
            if (81.0..148.).contains(&y) {
                return Some(Key::Play);
            }
        }
        None
    }
    fn act(&mut self, m: &Moment, key: Key, x: f32, out: &mut Vec<Intent>) {
        if self.rec() {
            if matches!(key, Key::Rec | Key::Stop) {
                self.stop(out)
            }
            return;
        }
        if self.busy() {
            return;
        }
        self.error = None;
        self.edge = None;
        match key {
            Key::Rec => self.record(m, out),
            Key::Play if self.play.is_some() => self.stop_play(out),
            Key::Play => self.play(out),
            Key::Stop => {
                self.stop_play(out);
                self.at = self.cut.first
            }
            Key::Rew | Key::Fwd => {
                let run = self.play.is_some();
                self.stop_play(out);
                let stride = self.rate().min((self.cut.last - self.cut.first) / 5).max(1);
                self.wind = if key == Key::Rew { -1. } else { 1. };
                self.at = if key == Key::Rew {
                    self.at.saturating_sub(stride).max(self.cut.first)
                } else {
                    (self.at + stride).min(self.cut.last)
                };
                if run && self.at < self.cut.last {
                    self.play(out)
                }
            }
            Key::More | Key::Effect => {
                self.stop_play(out);
                self.menu(m, if key == Key::More || self.file.is_none() { Menu::More } else { Menu::Effect })
            }
            Key::Speed if self.file.is_some() => self.effect(speed(self.local(x)), out),
            Key::Tape(k) if self.shelf && k < self.notes.len() => {
                if k != self.index || self.file.is_none() {
                    self.select(k, out);
                }
                self.shelf = false;
            }
            Key::Quality => self.menu(m, Menu::Quality),
            Key::Deck => {
                self.stop_play(out);
                self.shelf = !self.shelf
            }
            Key::Clip(right) => {
                self.stop_play(out);
                self.edge = Some(right)
            }
            Key::Line => {
                let run = self.play.is_some();
                self.stop_play(out);
                self.at = self.frame(x).clamp(self.cut.first, self.cut.last);
                if run {
                    self.play(out)
                }
            }
            _ => {}
        }
    }
    fn frame(&self, x: f32) -> usize {
        (((x - HEAD) / WIDTH).clamp(0., 1.) * self.fresh().last as f32) as usize
    }
    fn input(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let k = self.hand.keys.down;
        let again = self.hand.keys.again;
        let f = self.hand.finger;
        if self.typing.is_some() {
            return self.type_name(m, i, out);
        }
        if let Some((which, s)) = &mut self.sheet {
            match s.step(m.dt, &self.hand) {
                Picked::One(n) => {
                    let which = *which;
                    self.picked(m, which, n, out);
                    return true;
                }
                Picked::Gone => {
                    self.sheet = None;
                    return true;
                }
                _ => return s.moves(),
            }
        }
        if k.has(Keys::B) || core::mem::take(&mut self.bar.back) {
            self.bar.back = false;
            if let Some(w) = self.writing.as_ref().filter(|w| !w.capturing && self.copying) {
                w.cancel_copy();
            } else if self.rec() || self.play.is_some() {
                self.stop(out)
            } else if self.edge.take().is_some() {
            } else if self.shelf {
                self.shelf = false
            } else {
                self.back = true
            }
            return true;
        }
        if self.busy() && !self.rec() {
            return false;
        }
        if self.shelf && f.far >= 6. && f.phase != Phase::None {
            self.press.forget();
            let drift = f.from.0 - f.at.0;
            if f.phase == Phase::Up && drift.abs() > 26. && drift.abs() > (f.from.1 - f.at.1).abs() {
                let page = (self.index / 6).saturating_add_signed(if drift > 0. { 1 } else { -1 });
                if page * 6 < self.notes.len() && page != self.index / 6 {
                    self.select(page * 6, out);
                }
            }
            return true;
        }
        let mut press = core::mem::take(&mut self.press);
        let did = press.step(&f, |at| self.hit(at));
        self.press = press;
        if !self.rec() {
            if let Did::Down(key @ (Key::Clip(_) | Key::Line | Key::Speed)) = did {
                self.drag = Some((key, self.cut))
            }
            if let Some((key, old)) = self.drag {
                if f.far >= 5. && f.phase != Phase::None {
                    self.press.forget();
                    self.stop_play(out);
                    let before = (self.cut, self.at);
                    let x = f.at.0;
                    match key {
                        Key::Clip(right) => {
                            let delta = ((x - f.from.0) / WIDTH * self.fresh().last as f32) as i32;
                            let base = if right { old.last } else { old.first };
                            self.edge_at(right, base.saturating_add_signed(delta as isize))
                        }
                        Key::Line => self.at = self.frame(x).clamp(self.cut.first, self.cut.last),
                        Key::Speed if self.file.is_some() => self.cut.fx = speed(self.local(x)),
                        _ => {}
                    }
                    if f.phase == Phase::Up {
                        self.drag = None;
                        self.remember(old);
                        if key == Key::Speed && self.file.is_some() {
                            self.click(m, i, key, out);
                            self.at = self.cut.first;
                            self.play(out);
                            return true;
                        }
                    }
                    return before != (self.cut, self.at);
                }
                if !f.is_down() {
                    self.drag = None
                }
            }
        }
        if let Did::Tap(key) | Did::Long(key) = did {
            self.click(m, i, key, out);
            self.act(m, key, f.at.0, out);
            return true;
        }
        if let Some(right) = self.edge {
            if k.has(Keys::X) {
                self.edge = Some(!right);
                return true;
            }
            if k.has(Keys::A) {
                self.edge = None;
                return true;
            }
            let n = if again.has(Keys::LEFT) {
                -1
            } else if again.has(Keys::RIGHT) {
                1
            } else if again.has(Keys::DOWN) {
                -10
            } else if again.has(Keys::UP) {
                10
            } else {
                0
            };
            if n != 0 {
                let old = self.cut;
                let at = if right { old.last } else { old.first };
                self.edge_at(right, at.saturating_add_signed(n * self.rate() as isize / 10));
                self.remember(old);
                return true;
            }
        }
        if self.shelf && !self.notes.is_empty() {
            let n = if again.has(Keys::LEFT) {
                -1
            } else if again.has(Keys::RIGHT) {
                1
            } else if again.has(Keys::UP) {
                -2
            } else if again.has(Keys::DOWN) {
                2
            } else {
                0
            };
            if n != 0 {
                let ix = self.index.saturating_add_signed(n).min(self.notes.len() - 1);
                if ix != self.index {
                    self.select(ix, out);
                    return true;
                }
            }
        }
        let key = if k.has(Keys::A) {
            Some(if self.shelf { Key::Deck } else { Key::Rec })
        } else if k.has(Keys::X) {
            Some(Key::Play)
        } else if k.has(Keys::Y) {
            Some(Key::More)
        } else if !self.shelf && again.has(Keys::LEFT) {
            Some(Key::Rew)
        } else if !self.shelf && again.has(Keys::RIGHT) {
            Some(Key::Fwd)
        } else if k.has(Keys::UP) {
            Some(Key::Deck)
        } else if k.has(Keys::DOWN) && self.file.is_some() {
            Some(Key::Clip(false))
        } else {
            None
        };
        if let Some(key) = key {
            self.click(m, i, key, out);
            self.press.push(key);
            self.act(m, key, 0., out);
            return true;
        }
        did != Did::Nothing
    }
    fn type_name(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some(t) = &mut self.typing else { return false };
        let k = self.hand.keys.down;
        let did = self.press.step(&self.hand.finger, |(x, y)| DONE.has(x, y).then_some(Key::Done));
        let mut draw = t.board.step(m, i, &self.hand, &mut self.noise, out, &mut t.editor);
        if k.has(Keys::B) {
            self.typing = None;
            return true;
        }
        if k.has(Keys::X) || did == Did::Tap(Key::Done) || t.editor.text().contains('\n') {
            let text = t.editor.text().trim().replace(['\n', '\r'], " ");
            self.typing = None;
            if let Some(mut n) = self.note().cloned() {
                n.from = if text.is_empty() { text } else { format!("voice:{text}") };
                self.update(n, out);
            }
            return true;
        }
        let again = self.hand.keys.again;
        let dir = if again.has(Keys::LEFT) {
            -1
        } else if again.has(Keys::RIGHT) {
            1
        } else if again.has(Keys::UP) {
            -10
        } else if again.has(Keys::DOWN) {
            10
        } else {
            0
        };
        let caps = t.board.places();
        t.at %= caps.len();
        if dir != 0 {
            t.at = (t.at as i32 + dir).rem_euclid(caps.len() as i32) as usize;
            draw = true
        }
        if k.has(Keys::Y) {
            t.editor.back();
            draw = true
        }
        if k.has(Keys::A) {
            let mut h = Hand::default();
            h.finger.at = caps[t.at].middle();
            for phase in [Phase::Down, Phase::Up] {
                h.finger.phase = phase;
                t.board.step(m, i, &h, &mut self.noise, out, &mut t.editor);
            }
            draw = true
        }
        draw || did != Did::Nothing
    }
}
fn remaining(bytes: u64, pcm: bool, used: usize, w: &Words) -> String {
    let seconds = write::capacity(bytes, pcm).saturating_sub(used) / EAR_RATE as usize;
    match seconds {
        0..60 => w.trf("{0}초 남음", "{0} s left", &[&seconds]), // tr: {0} seconds of the tape are left
        _ => w.trf("{0}분 남음", "{0} min left", &[&(seconds / 60)]), // tr: {0} minutes of the tape are left
    }
}
fn quality(pcm: bool, w: &Words) -> &'static str {
    if pcm {
        // tr: quality of the recording
        w.tr("좋게", "High")
    } else {
        // tr: quality of the recording
        w.tr("보통", "Standard")
    }
}
fn speed(x: f32) -> Effect {
    if x < 54. {
        Effect::Slow
    } else if x > 84. {
        Effect::Fast
    } else {
        Effect::Plain
    }
}
impl Toy for Deck {
    fn group(&self) -> u16 {
        art::VOICE
    }
    fn also(&self) -> &'static [u16] {
        kit::ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        self.left = m.model.setting(ft_view::Setting::LeftHand) == 1;
        self.hand.step(i);
        let mut draw = self.poll(m, i, out);
        draw |= if self.sheet.is_some() || self.typing.is_some() {
            self.bar.waits(m)
        } else if self.rec() {
            self.bar.step_back(m, &self.hand)
        } else {
            self.bar.step(m, &self.hand, out)
        };
        draw | self.input(m, i, out) | self.press.moves(m.dt)
    }
    fn rest(&self) -> u32 {
        if self.busy() || self.scan.is_some() || self.read.is_some() || self.space.is_some() || self.play.is_some() {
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
    fn given(&mut self, g: Given) {
        if let Given::File(path) = g {
            self.wanted = Some(path)
        }
    }
    fn back(&self) -> bool {
        self.back
    }
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        // A lid or HOME can suspend the player first. Only the returning page can resume it.
        if self.rec() {
            self.returned = self.resume.take();
        }
        self.stop(out)
    }
    fn unsaved(&self) -> bool {
        self.busy()
    }
    fn leave(&mut self, out: &mut Vec<Intent>) {
        self.stop(out);
        if let Some(q) = self.scan.take() {
            q.stop()
        }
        if let Some(q) = self.read.take() {
            q.stop()
        }
    }
    fn may_dim(&self) -> bool {
        !self.rec() && self.play.is_none()
    }
}
