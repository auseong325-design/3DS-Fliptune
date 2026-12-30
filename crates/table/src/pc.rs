// SPDX-License-Identifier: GPL-3.0-only
//! The netbook and the console it runs on, with a small router between them.
pub mod disk;
mod paint;
mod scanner;
mod setup;
#[cfg(feature = "wireless")]
pub(crate) use paint::POCKETS;
pub mod player;
pub mod port;
use crate::{art, kit, work};
use alloc::{
    boxed::Box,
    collections::VecDeque,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use core::{net::Ipv4Addr, sync::atomic::Ordering::Release};
use ft_base::Error;
use ft_draw::{Fill, List, Rect, Tex, Type, Upload};
use ft_link::{End, Key, Pairing, Phase};
use ft_view::{
    model::Playing,
    scene::Moment,
    toy::{voices::Voices, Toy},
    work::Work,
    Input, Intent, Keys, Setting,
};
use port::*;

/// For `Toy::also`: its crates are those of the drawer.
pub const ALSO: &[u16] = &[art::TABLE, ft_view::art::CASSETTE, ft_view::art::CRATES];
/// The same with the picture of one console, by `Status::model`
pub(crate) const WITH: [[u16; 4]; 6] = {
    let mut all = [[art::TABLE, ft_view::art::CASSETTE, ft_view::art::CRATES, art::POCKET]; 6];
    let mut i = 0;
    while i < all.len() {
        all[i][3] += i as u16;
        i += 1;
    }
    all
};
/// The group with the picture of the console
pub fn pocket(model: u8) -> u16 {
    art::POCKET + model.min(5) as u16
}

pub fn new() -> Box<dyn Toy> {
    Box::new(Page::default())
}
/// The example uses the same mailbox as the worker.
pub fn with_desk(d: Desk) -> Box<dyn Toy> {
    Box::new(Page { desk: Some(d), begun: true, ..Page::default() })
}

#[derive(Default)]
struct Air {
    title: String,
    artist: String,
    album: String,
    state: u8,
    can: u8,
    output: u8,
    serial: u8,
    ms: u32,
    len: u32,
    lyrics: Vec<(u32, String)>,
    picture: bool,
    full: bool,
    at: u64,
}
#[derive(Default)]
struct Page {
    /// `Status::model`, known from the first step on
    model: Option<u8>,
    hand: kit::Hand,
    bar: kit::Bar,
    press: kit::Press<Button>,
    noise: kit::Noise,
    jack: Voices,
    state: State,
    desk: Option<Desk>,
    reader: Option<scanner::Scanner>,
    pairing: setup::Controls,
    sd_guide: bool,
    timeout: u64,
    check: Option<work::Asked<Stop>>,
    begun: bool,
    /// An explicit Check SD. Keep its negative answer visible until the guide is opened.
    again: bool,
    cancelling: bool,
    after_pairing: bool,
    back: bool,
    remote: bool,
    /// Independent of music sharing. None until an authenticated Hello,
    /// Some("") when the user has deliberately removed their nickname.
    peer_name: Option<String>,
    air: Air,
    up: Vec<Upload>,
    made: bool,
    note: Option<(String, bool)>,
    resume: port::Resume,
    address: Option<[u8; 4]>,
    place: usize,
    known: Vec<(Ipv4Addr, String)>,
    sheet: Option<kit::Sheet>,
    flight: f32,
    plug: f32,
    scan: bool,
    rescan_at: u64,
    missing: bool,
    queue: VecDeque<(String, bool, u32)>,
    until: u64,
    asked: bool,
    second: u32,
}
#[derive(Copy, Clone, PartialEq, Debug)]
enum Button {
    Link,
    Guide,
    Address,
    Known,
    Remote,
    Cancel,
    Resume,
    Up(usize),
    Down(usize),
    Join,
    Auto,
    Play,
    Prev,
    Next,
    Less,
    More,
    Mute,
    Seek,
    Words,
    Note,
}
use Button::*;
/// The two keys at the lower edge, in the same places in every state
/// Milliseconds the card has to tell of the pairing, and how long it can be read that a check goes on
const PATIENCE: u64 = 8500;
const READ: u64 = 350;
const KEYS: [Rect; 2] = [Rect::new(24., 156., 120., 36.), Rect::new(176., 156., 120., 36.)];
/// The left edge of the first key of an address, and from one to the next
const FIGURES: (f32, f32) = (32., 67.);
fn buttons(s: &State, address: bool, remote: bool, can_resume: bool, note: bool) -> Vec<(Button, Rect)> {
    let r = Rect::new;
    if note {
        return vec![(Note, r(32., 18., 256., 176.))];
    }
    if address {
        let mut a = vec![(Join, KEYS[1]), (Auto, KEYS[0])];
        for j in 0..4 {
            let x = FIGURES.0 + FIGURES.1 * j as f32;
            a.push((Up(j), r(x, 35., 56., 31.)));
            a.push((Down(j), r(x, 107., 56., 31.)))
        }
        return a;
    }
    if s.transfer() {
        return vec![(Cancel, KEYS[0]), (Link, KEYS[1])];
    }
    if remote {
        return vec![
            (Prev, r(26., 65., 76., 34.)),
            (Play, r(110., 62., 100., 40.)),
            (Next, r(218., 65., 76., 34.)),
            (Less, r(26., 110., 76., 33.)),
            (Mute, r(110., 110., 100., 33.)),
            (More, r(218., 110., 76., 33.)),
            (Remote, KEYS[0]),
            (Words, KEYS[1]),
            (Seek, r(25., 20., 270., 32.)),
        ];
    }
    if s.phase == Phase::Ended && s.stop == Stop::Reading {
        return Vec::new();
    }
    let mut v = vec![(Link, KEYS[1])];
    if s.phase == Phase::Ended && matches!(s.stop, Stop::End(End::Unpaired) | Stop::Damaged) {
        v.push((Guide, KEYS[0]));
    } else if s.phase == Phase::Discovery {
        v.push((Address, KEYS[0]));
        v.push((Known, r(180., 110., 108., 31.)))
    } else if s.linked() {
        v.push((Remote, KEYS[0]));
        if can_resume {
            v.push((Resume, r(172., 108., 120., 34.)))
        }
    } else if s.phase == Phase::Ended
        && !matches!(s.stop, Stop::Waiting | Stop::End(End::Unpaired) | Stop::Damaged | Stop::Card | Stop::Full)
    {
        v.push((Known, KEYS[0]))
    }
    v
}
impl Page {
    // An old command, or the release of an old touch, must never reach a new session.
    fn clear_session(&mut self) {
        self.press.forget();
        self.pairing = setup::Controls::default();
        self.sd_guide = false;
        self.sheet = None;
        self.address = None;
        self.remote = false;
        self.note = None;
        self.peer_name = None;
        self.air = Air::default();
        self.resume = port::Resume::default();
        self.queue.clear();
        self.asked = false;
        self.missing = false;
        self.cancelling = false;
        self.after_pairing = false;
    }
    fn request(&mut self, out: &mut Vec<Intent>) {
        let (ui, w) = cable();
        ui.cable.finish(Stop::Waiting);
        self.clear_session();
        self.timeout = 0;
        self.desk = Some(ui);
        self.state = State { stop: Stop::Waiting, ..State::default() };
        out.push(Intent::Work(Work::new(Start(Some(w)))));
    }
    fn close(&mut self, out: &mut Vec<Intent>) {
        if let Some(mut reader) = self.reader.take() {
            reader.close(out);
        }
        if let Some(d) = self.desk.take() {
            d.cable.stop.store(true, Release);
            out.push(Intent::Attenuate(0))
        }
        self.clear_session();
        self.state.setup = None;
        self.state.phase = Phase::Ended;
        self.state.stop = Stop::End(End::Closed);
        self.state.local = Ipv4Addr::UNSPECIFIED;
        if self.scan {
            out.push(Intent::Rescan);
            self.scan = false
        }
    }
    fn key(&mut self, k: Key) {
        if let Some(d) = self.desk.as_mut() {
            let _ = d.keys.put(k);
        }
    }
    // The PC advertises the controls of the current song, not of the whole app.
    fn enabled(&self, b: Button) -> bool {
        match b {
            Seek => self.air.can & 1 != 0 && self.air.len != 0,
            Next => self.air.can & 2 != 0,
            Prev => self.air.can & 4 != 0,
            Play => self.air.can & 8 != 0,
            // A legacy PC accepts the mixer keys while sharing a song.
            // An idle link alone cannot collect these keys on such a PC.
            Less | More | Mute => match self.air.output {
                0 => self.air.state != 0,
                127 => false,
                _ => true,
            },
            Words => !self.air.lyrics.is_empty(),
            _ => true,
        }
    }
    fn join(&mut self, ip: Ipv4Addr, out: &mut Vec<Intent>) {
        if self.desk.is_none() {
            self.request(out)
        }
        // Keep the entered digits until the worker accepts the address.
        if let Some(mut a) = self.desk.as_ref().and_then(|d| d.cable.address.get()) {
            *a = Some(ip.to_string());
        }
    }
    fn remember(&mut self, out: &mut Vec<Intent>) {
        let ip = self.state.peer;
        if ip.is_unspecified() || !self.state.linked() || self.state.setup.is_some() {
            return;
        }
        if self.known.first().is_some_and(|(a, n)| *a == ip && self.peer_name.as_ref().is_none_or(|s| s == n)) {
            return;
        }
        let name = self
            .peer_name
            .clone()
            .unwrap_or_else(|| self.known.iter().find(|(a, _)| *a == ip).map(|x| x.1.clone()).unwrap_or_default());
        // A nickname belongs to the user, not to a unique computer.
        self.known.retain(|(a, _)| *a != ip);
        self.known.insert(0, (ip, name));
        self.known.truncate(6);
        let mut data = Vec::new();
        for (ip, name) in &self.known {
            data.extend(ip.octets());
            data.push(name.len() as u8);
            data.extend(name.as_bytes())
        }
        out.push(Intent::Keep(crate::page::PC, data));
    }
    fn receive(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some(d) = &mut self.desk else { return false };
        let mut dirty = false;
        if let Some(mut n) = d.cable.local.get().filter(|_| self.state.setup.is_none()) {
            let now = m.model.now();
            n.state = match now.state {
                Playing::Yes => 1,
                Playing::Paused => 2,
                _ => 0,
            };
            n.ms = now.ms;
            n.len = now.len_ms;
            n.artist.clear();
            n.artist.push_str(now.artist);
            n.title.clear();
            n.title.push_str(now.title);
            n.path = if now.state == Playing::Nothing {
                String::new()
            } else {
                let path = m.model.file_of(now.id).0;
                path.strip_prefix("/3ds/Fliptune/").unwrap_or("").into()
            };
            n.repeat = m.model.repeat();
            n.shuffle = m.model.shuffle();
            n.theme = m.model.setting(Setting::Theme);
        }
        if let Some(s) = d.cable.state.get() {
            if *s != self.state {
                let interrupted = self.state.transfer() && s.phase == Phase::Ended;
                if self.state.setup.is_some() || s.setup.is_some() {
                    // A list update or a new challenge invalidates an old press,
                    // even when both views have the same transport phase.
                    if s.setup != self.state.setup || s.phase != self.state.phase || s.peer != self.state.peer {
                        self.pairing.changed(&s);
                        self.press.forget();
                        if i.any() {
                            self.hand.ignore(i.now);
                        }
                    }
                    if s.setup.as_ref().map(|v| v.phase) != self.state.setup.as_ref().map(|v| v.phase)
                        || s.local != self.state.local
                    {
                        self.timeout = 0;
                    }
                }
                if s.phase != self.state.phase {
                    self.press.forget();
                    self.sheet = None;
                    self.cancelling = false;
                    self.flight = 0.
                }
                if s.file != self.state.file && s.transfer() {
                    self.press.forget();
                    self.cancelling = false;
                }
                if s.phase != Phase::Discovery {
                    self.address = None;
                }
                if !s.linked() {
                    self.remote = false
                }
                if s.peer != self.state.peer && !self.state.peer.is_unspecified() {
                    self.peer_name = None;
                }
                self.state.clone_from(&s);
                if interrupted {
                    // The mailbox retains the previous file's result during the next transfer.
                    self.state.last = None;
                }
                dirty = true;
            }
        }
        if let Some(stop) = d.cable.interrupted() {
            if self.state.transfer() {
                self.state.last = None;
            }
            if self.state.phase != Phase::Ended || self.state.stop == Stop::Waiting {
                self.state.phase = Phase::Ended;
                self.state.stop = stop;
            }
        }
        for _ in 0..12 {
            let Some(msg) = d.news.take() else { break };
            if self.state.phase == Phase::Ended && self.state.stop != Stop::Waiting && !matches!(msg, News::Changed) {
                continue;
            }
            let remote_visible = self.remote && !self.state.transfer() && self.note.is_none();
            dirty |= match &msg {
                News::Do(_) | News::Track(..) | News::Changed => false,
                News::Play(state, can, serial, ms, len, output) => {
                    self.air.serial != *serial
                        || self.remote
                            && (self.air.state != *state
                                || self.air.can != *can
                                || self.air.output != *output
                                || self.air.len != *len
                                || self.second != ms / 1000)
                }
                News::Hello(name) => self.peer_name.as_ref() != Some(name),
                News::Lyrics(_) => self.remote,
                News::Resume(r) => self.resume != *r,
                _ => true,
            };
            match msg {
                News::Do(n) => out.push(n),
                News::Changed => {
                    self.scan = true;
                    self.rescan_at = i.now + 2200
                }
                News::Track(path, play) => {
                    if self.queue.len() < 512 {
                        self.queue.push_back((path, play, 0));
                        self.until = i.now + 45000
                    }
                }
                News::Resume(r) => self.resume = r,
                News::Hello(name) => self.peer_name = Some(pc_name(&name)),
                News::Play(state, can, serial, ms, len, output) => {
                    if self.air.serial != serial {
                        if remote_visible {
                            self.press.forget();
                        }
                        self.air.title.clear();
                        self.air.album.clear();
                        self.air.artist.clear();
                        self.air.picture = false;
                        self.air.lyrics.clear();
                        self.air.full = false;
                        self.air.serial = serial
                    }
                    self.air.state = state;
                    self.air.can = can;
                    self.air.output = output;
                    self.air.ms = ms;
                    self.air.len = len;
                    self.air.at = i.now;
                }
                News::Song(serial, title, artist, album) => {
                    if self.air.serial != serial {
                        if remote_visible {
                            self.press.forget();
                        }
                        self.air.can = 0;
                        self.air.output = 0;
                        self.air.len = 0;
                        self.air.ms = 0;
                        self.air.state = 0;
                        self.air.picture = false;
                        self.air.full = false;
                        self.air.lyrics.clear();
                    }
                    self.air.serial = serial;
                    self.air.title = title;
                    self.air.artist = artist;
                    self.air.album = album
                }
                News::Lyrics(v) => {
                    self.air.full &= !v.is_empty();
                    self.air.lyrics = v;
                }
                News::Cover(v) => {
                    self.air.picture = v.len() == 96 * 96 * 2;
                    if self.air.picture {
                        let tex = Tex::page(0);
                        if !self.made {
                            self.made = true;
                            self.up
                                .push(Upload { tex, what: Fill::Make { w: 128, h: 128, clear: false, smooth: true } })
                        }
                        self.up.push(Upload { tex, what: Fill::Part { x: 0, y: 0, w: 96, h: 96, tiles: v } })
                    }
                }
                News::Note(text, saved) => {
                    if !self.state.transfer() {
                        self.press.forget();
                    }
                    self.note = Some((text, saved));
                }
                News::Bye => {
                    if remote_visible {
                        self.press.forget();
                    }
                    self.air = Air::default();
                }
            }
        }
        if self.air.state == 1 {
            let at = self.air.ms.saturating_add(i.now.saturating_sub(self.air.at).min(6000) as u32);
            let sec = if self.air.len == 0 { at } else { at.min(self.air.len) } / 1000;
            dirty |= self.remote && self.second != sec;
            self.second = sec;
        } else {
            self.second = self.air.ms / 1000
        }
        if self.state.stop == Stop::Waiting && (self.state.phase == Phase::Ended || self.state.setup.is_some()) {
            if self.timeout == 0 {
                // Also bound a queued job which never reaches the worker.
                self.timeout = i.now
                    + if self.state.setup.is_some() && !self.state.local.is_unspecified() { 180_000 } else { 24_000 };
            }
            if i.now >= self.timeout {
                d.cable.stop.store(true, Release);
                self.state.phase = Phase::Ended;
                self.state.stop = Stop::End(End::Timeout)
            }
        }
        if self.state.phase == Phase::Ended && self.state.stop != Stop::Waiting {
            self.clear_session();
            self.desk = None;
            out.push(Intent::Attenuate(0));
            dirty = true;
        }
        if dirty {
            self.remember(out)
        }
        dirty
    }
    fn songs(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        if self.scan
            && !self.state.transfer()
            && (self.desk.is_none() || i.now >= self.rescan_at || !self.queue.is_empty())
        {
            out.push(Intent::Rescan);
            self.scan = false;
            self.asked = true
        }
        let Some((path, play, ms)) = self.queue.front() else {
            self.asked = false;
            return false;
        };
        if let Some(id) = m.model.song_of(path, "/3ds/Fliptune", None) {
            if *play {
                out.push(Intent::PlaySide(vec![id], 0));
                if *ms != 0 {
                    out.push(Intent::Seek(*ms))
                }
            } else if let Some(row) = m.model.find(ft_view::Shelf::Songs, ft_view::model::Kind::Song(id)) {
                out.push(Intent::Append(ft_view::Shelf::Songs, row))
            } else {
                out.push(Intent::Push(id, true))
            }
            self.queue.pop_front();
            self.missing = false;
            return true;
        }
        if !self.asked {
            out.push(Intent::Rescan);
            self.asked = true
        }
        if i.now >= self.until {
            self.missing = true;
            self.queue.clear();
            return true;
        }
        false
    }
    fn act(&mut self, b: Button, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        match b {
            Link => {
                if self.desk.is_some() {
                    self.close(out)
                } else if matches!(self.state.stop, Stop::Card | Stop::Damaged | Stop::Full | Stop::End(End::Unpaired))
                {
                    (self.begun, self.again) = (false, true);
                    self.after_pairing = false;
                } else if self.check.is_none() && self.state.stop != Stop::Reading {
                    self.request(out)
                }
            }
            Guide => {
                self.again = false;
                self.after_pairing = !self.after_pairing;
            }
            Address => {
                let mut ip = self.state.local.octets();
                ip[3] = if ip[3] == 1 { 2 } else { 1 };
                self.address = Some(ip);
                self.place = 3
            }
            Known => {
                let mut rows: Vec<_> = self
                    .known
                    .iter()
                    .map(|(ip, name)| {
                        kit::Choice::new(if name.is_empty() { "PC" } else { name }).value(&ip.to_string())
                    })
                    .collect();
                if !self.state.manual {
                    rows.push(kit::Choice::new(m.model.words().tr("자동 찾기", "Find PC")));
                }
                let from = self.hit().into_iter().find(|(b, _)| *b == Known);
                if let Some((_, r)) = from {
                    self.sheet = Some(kit::Sheet::new(r, rows));
                }
            }
            Up(j) | Down(j) => {
                self.place = j;
                if let Some(a) = &mut self.address {
                    a[j] = if matches!(b, Up(_)) { a[j].wrapping_add(1) } else { a[j].wrapping_sub(1) }
                }
            }
            Join => {
                if let Some(a) = self.address {
                    self.join(a.into(), out)
                }
            }
            Auto => self.address = None,
            Remote => self.remote = !self.remote,
            Cancel => {
                if let Some(d) = &self.desk {
                    self.cancelling = true;
                    d.cable.cancel.store(true, Release)
                }
            }
            Resume => {
                let r = &self.resume;
                if self.queue.len() >= 512
                    || self.queue.iter().any(|(path, play, at)| *play && *path == r.path && *at == r.at)
                {
                    return;
                }
                self.queue.push_back((r.path.clone(), true, r.at));
                self.until = i.now + 15000;
                self.missing = false
            }
            Play => {
                if self.air.state == 1 {
                    self.key(Key::Pause)
                } else {
                    self.key(Key::Play)
                }
            }
            Prev => self.key(Key::Previous),
            Next => self.key(Key::Next),
            Less => self.key(Key::Volume(-1)),
            More => self.key(Key::Volume(1)),
            Mute => self.key(Key::Mute),
            Seek => {
                self.key(Key::Seek((self.air.len as f32 * ((self.hand.finger.at.0 - 29.) / 262.).clamp(0., 1.)) as u32))
            }
            Words => self.air.full = !self.air.full,
            Note => self.note = None,
        }
    }
    fn key_action(&mut self) -> Option<Button> {
        let k = self.hand.keys.down;
        let a = self.hand.keys.again;
        if self.note.is_some() && !self.state.transfer() {
            return k.has(Keys::A | Keys::B).then_some(Note);
        }
        if self.address.is_some() {
            if k.has(Keys::B | Keys::Y) {
                return Some(Auto);
            }
            if a.has(Keys::LEFT) {
                self.place = (self.place + 3) % 4
            }
            if a.has(Keys::RIGHT) {
                self.place = (self.place + 1) % 4
            }
            if a.has(Keys::UP) {
                return Some(Up(self.place));
            }
            if a.has(Keys::DOWN) {
                return Some(Down(self.place));
            }
            return k.has(Keys::A).then_some(Join);
        }
        if (k.has(Keys::B) && self.after_pairing)
            || (k.has(Keys::Y) && matches!(self.state.stop, Stop::End(End::Unpaired) | Stop::Damaged))
        {
            return Some(Guide);
        }
        if k.has(Keys::B) && self.desk.is_some() && (!self.remote || self.state.transfer()) {
            return Some(Link);
        }
        if self.state.transfer() {
            return (!self.cancelling && k.has(Keys::A | Keys::X)).then_some(Cancel);
        }
        if self.remote {
            if k.has(Keys::B | Keys::X) {
                return Some(Remote);
            }
            if k.has(Keys::Y) && self.enabled(Words) {
                return Some(Words);
            }
            if k.has(Keys::A) && self.enabled(Mute) {
                return Some(Mute);
            }
            if a.has(Keys::UP) && self.enabled(More) {
                return Some(More);
            }
            if a.has(Keys::DOWN) && self.enabled(Less) {
                return Some(Less);
            }
            if k.has(Keys::LEFT | Keys::RIGHT) && self.enabled(Seek) {
                let ms = self.second.saturating_mul(1000);
                self.key(Key::Seek(if k.has(Keys::LEFT) {
                    ms.saturating_sub(10000)
                } else {
                    ms.saturating_add(10000).min(self.air.len)
                }))
            }
            return None;
        }
        if self.state.linked() {
            if k.has(Keys::X) {
                return Some(Remote);
            }
            if k.has(Keys::Y) && !self.resume.path.is_empty() {
                return Some(Resume);
            }
        } else {
            if k.has(Keys::Y) && self.state.phase == Phase::Discovery {
                return Some(Address);
            }
            if k.has(Keys::X) && self.hit().iter().any(|(b, _)| *b == Known) {
                return Some(Known);
            }
            if k.has(Keys::A) && self.desk.is_none() && self.state.stop != Stop::Reading {
                return Some(Link);
            }
        }
        None
    }
    fn hit(&self) -> Vec<(Button, Rect)> {
        let mut hits = buttons(
            &self.state,
            self.address.is_some(),
            self.remote,
            !self.resume.path.is_empty(),
            self.note.is_some() && !self.state.transfer(),
        );
        hits.retain(|(b, _)| match b {
            Known => !self.known.is_empty(),
            Cancel => !self.cancelling,
            _ => true,
        });
        hits
    }
    fn sound(&mut self, b: Button, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        use art::pc_snd::*;
        if matches!(b, Link | Join) {
            if let Some(id) = self.jack.pick(&[JACK0, JACK1, JACK2, JACK3]) {
                self.jack.once(m, i, out, id, 0.6, 0.15)
            }
        } else {
            self.noise.make(m, i, out, kit::Sound::Rubber)
        }
    }
}
/// Stored names and the original Hello may be longer than a new nickname.
/// Keep the old 32-byte field intact without a partial UTF-8 character or
/// control sequences that could move text into the address column.
fn pc_name(s: &str) -> String {
    let mut clean = String::with_capacity(s.len().min(32));
    for c in s.trim().chars().filter(|&c| ft_link::nickname_char(c)) {
        if clean.is_empty() && c.is_whitespace() {
            continue;
        }
        if clean.len() + c.len_utf8() > 32 {
            break;
        }
        clean.push(c);
    }
    clean.truncate(clean.trim_end().len());
    if clean.chars().all(|c| c.is_whitespace() || matches!(c, '\u{200c}' | '\u{200d}')) {
        clean.clear();
    }
    clean
}
fn known(mut b: &[u8]) -> Vec<(Ipv4Addr, String)> {
    let mut records = Vec::new();
    for _ in 0..6 {
        if b.len() < 5 {
            break;
        }
        let n = 5 + b[4] as usize;
        let Some(v) = b.get(5..n) else { break };
        let ip = Ipv4Addr::new(b[0], b[1], b[2], b[3]);
        if !ip.is_unspecified() && !records.iter().any(|(a, _)| *a == ip) {
            let name = core::str::from_utf8(v).map(pc_name).unwrap_or_default();
            records.push((ip, name));
        }
        b = &b[n..]
    }
    records
}
impl Toy for Page {
    fn group(&self) -> u16 {
        art::PC
    }
    fn also(&self) -> &'static [u16] {
        self.model.map_or(ALSO, |n| &WITH[n as usize])
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        self.hand.step(i);
        let model = Some(m.model.status().model.min(5));
        let mut dirty = self.model != model;
        self.model = model;
        if self.reader.is_some() {
            return dirty | self.scan_invitation(m, i, out);
        }
        if !self.begun {
            self.begun = true;
            self.known = known(m.model.kept(crate::page::PC));
            self.state = State::default();
            dirty = true;
            self.timeout = i.now + PATIENCE;
            self.check = Some(work::read(out, |fs, _| match Pairing::read(fs) {
                Ok(_) => Stop::Ready,
                Err(Error::Missing) => Stop::End(End::Unpaired),
                Err(Error::Io(_)) => Stop::Card,
                Err(Error::NoMemory) => Stop::End(End::Memory),
                Err(_) => Stop::Damaged,
            }));
        }
        let early = self.again && i.now + PATIENCE < self.timeout + READ;
        if let Some(s) = self.check.as_ref().filter(|_| !early).and_then(|q| q.take_or(|| Stop::Card)) {
            self.check = None;
            self.again &= s == Stop::End(End::Unpaired);
            self.state.stop = s;
            if self.state.stop == Stop::End(End::Unpaired) && !self.again {
                self.enroll(ft_link::SetupRequest::Search, out);
            } else if !self.again {
                self.sd_guide = false;
            }
            dirty = true;
        }
        if self.check.is_some() && i.now >= self.timeout {
            self.check = None;
            self.again = false;
            self.state.stop = Stop::Card;
            dirty = true
        }
        let active = self.desk.is_some();
        dirty |= self.receive(m, i, out) | self.songs(m, i, out);
        if active && self.desk.is_none() && i.any() {
            self.hand.ignore(i.now);
        }
        if self.state.setup.is_some() {
            return dirty | self.pair_step(m, i, out);
        }
        if self.state.transfer() && !m.still() && !self.cancelling {
            self.flight = (self.flight + m.dt * 1.55) % 1.;
            dirty = true
        }
        let dt = if m.still() { 1. } else { m.dt };
        dirty |= kit::toward(&mut self.plug, if self.state.linked() { 1. } else { 0. }, dt, 0.22);
        if let Some(sheet) = &mut self.sheet {
            let pick = sheet.step(dt, &self.hand);
            dirty |= sheet.moves() | self.bar.waits(m);
            match pick {
                kit::Picked::One(j) => {
                    if let Some(&(ip, _)) = self.known.get(j) {
                        self.join(ip, out)
                    } else if self.desk.is_none() {
                        self.request(out)
                    }
                    dirty = true
                }
                kit::Picked::Gone => {
                    self.sheet = None;
                    dirty = true
                }
                _ => {}
            }
        } else {
            dirty |= self.bar.step(m, &self.hand, out);
            let tap = if self.hand.finger.phase == ft_view::input::Phase::None {
                self.press.forget();
                kit::Did::Nothing
            } else {
                let mut buttons = self.hit();
                buttons.retain(|(b, _)| self.enabled(*b));
                // A held button can still be cancelled by sliding off before release.
                let mut finger = self.hand.finger;
                finger.ms = finger.ms.min(kit::LONG - 1);
                self.press.step(&finger, |(x, y)| buttons.iter().find(|b| b.1.has(x, y)).map(|b| b.0))
            };
            let old = self.place;
            let key = self.key_action();
            dirty |= old != self.place;
            if let Some(b) = key {
                self.press.forget();
                self.press.push(b);
                self.sound(b, m, i, out);
                self.act(b, m, i, out);
                dirty = true
            } else if self.bar.back || self.hand.keys.down.has(Keys::B) {
                if self.sd_guide && self.check.is_none() {
                    self.enroll(ft_link::SetupRequest::Search, out);
                    dirty = true;
                } else {
                    self.back = true
                }
            } else if self.hand.keys.down.has(Keys::A) && self.state.linked() && !self.state.transfer() && !self.remote
            {
                out.push(Intent::Toggle)
            } else {
                match tap {
                    kit::Did::Down(b) => self.sound(b, m, i, out),
                    kit::Did::Tap(b) if self.enabled(b) => {
                        self.act(b, m, i, out);
                        dirty = true
                    }
                    _ => {}
                }
            }
        }
        dirty | self.press.moves(m.dt)
    }
    fn rest(&self) -> u32 {
        if let Some(reader) = &self.reader {
            return reader.rest();
        }
        self.bar.rest().min(if self.desk.is_some() || self.check.is_some() || !self.queue.is_empty() {
            50
        } else {
            1000
        })
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        if let Some(reader) = &self.reader {
            return reader.top(m, l, t);
        }
        self.upper(&mut kit::Pen::new(m, l, t))
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        if let Some(reader) = &mut self.reader {
            return reader.bottom(m, l, t);
        }
        self.lower(&mut kit::Pen::new(m, l, t))
    }
    fn back(&self) -> bool {
        self.back
    }
    fn leave(&mut self, out: &mut Vec<Intent>) {
        self.close(out);
        if self.made {
            self.up.clear();
            self.up.push(Upload { tex: Tex::page(0), what: Fill::Drop })
        }
    }
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        if self.reader.is_some() {
            self.close(out);
            self.begun = false;
            self.again = false;
        }
        if let Some(d) = &self.desk {
            d.cable.stop.store(true, Release)
        }
    }
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        out.append(&mut self.up)
    }
    fn may_dim(&self) -> bool {
        self.reader.is_none() && !self.state.transfer()
    }
}

#[cfg(test)]
mod regression;

#[cfg(test)]
mod nickname_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::size_of;
    use ft_view::demo::Demo;
    #[test]
    fn boundaries_and_known_hosts() {
        let mut p = Page::default();
        let mut out = Vec::new();
        for n in 1..=10u8 {
            p.state.phase = Phase::Connected;
            p.state.peer = Ipv4Addr::new(127, 0, 0, n);
            p.peer_name = Some(pc_name(&alloc::format!("긴 이름 {n}{}", "한".repeat(120))));
            p.remember(&mut out);
        }
        assert_eq!(p.known.len(), 6);
        let Some(Intent::Keep(_, v)) = out.last() else { panic!() };
        for cut in 0..v.len() {
            let _ = known(&v[..cut]);
        }
        assert_eq!(known(v), p.known);
        assert_eq!(p.known[0].0.octets()[3], 10);
        for phase in [Phase::Discovery, Phase::Connecting, Phase::Connected, Phase::Receiving, Phase::Ended] {
            p.state.phase = phase;
            for (a, r) in [(true, false), (false, true), (false, false)] {
                let hits = buttons(&p.state, a, r, true, false);
                for (k, (_, b)) in hits.iter().enumerate() {
                    assert!(
                        b.w >= 32. && b.h >= 28. && b.x >= 0. && b.y >= 0. && b.x + b.w <= 320. && b.y + b.h <= 207.
                    );
                    for (_, z) in &hits[k + 1..] {
                        assert!(b.x >= z.x + z.w || b.y >= z.y + z.h || z.x >= b.x + b.w || z.y >= b.y + b.h)
                    }
                }
            }
        }
        assert!(size_of::<Page>() + size_of::<Cable>() + size_of::<News>() * 64 + size_of::<Key>() * 24 < 32768);
    }
    #[test]
    fn touch_and_keys() {
        let demo = Demo::default();
        let m = Moment { model: &demo, dt: 0.016, time: 0., tilt: (0., 0.), depth: 1. };
        let (ui, mut w) = cable();
        w.cable.state.get().unwrap().phase = Phase::Connected;
        let mut p = Page { begun: true, remote: true, desk: Some(ui), ..Default::default() };
        let mut out = Vec::new();
        let mut i = Input { dt: 16, ..Input::default() };
        let tick = |p: &mut Page, i: &mut Input, out: &mut Vec<Intent>| {
            i.now += 16;
            p.step(&m, i, out)
        };
        w.news.put(News::Play(0, 0, 0, 0, 0, 31)).ok();
        for _ in 0..11 {
            for pt in [Some((55., 125.)), Some((57., 124.)), None, None] {
                i.touch = pt;
                tick(&mut p, &mut i, &mut out);
            }
            assert!(matches!(w.keys.take(), Some(Key::Volume(-1))));
        }
        assert!(w.keys.take().is_none());
        for _ in 0..80 {
            tick(&mut p, &mut i, &mut out);
        }
        assert!(!tick(&mut p, &mut i, &mut out));
        let mut v = 0x821ac_u32;
        for j in 0..10000 {
            v = v.wrapping_mul(1664525).wrapping_add(1013904223);
            i.touch = (v & 1 != 0).then_some(((v % 320) as f32, ((v >> 16) % 240) as f32));
            i.keys =
                [Keys::A, Keys::B, Keys::X, Keys::Y, Keys::UP, Keys::DOWN, Keys::LEFT, Keys::RIGHT, Keys::default()]
                    [(v as usize >> 8) % 9];
            if j % 25 == 0 {
                let (ui, worker) = cable();
                w = worker;
                w.cable.state.get().unwrap().phase =
                    [Phase::Discovery, Phase::Receiving, Phase::Connected, Phase::Sending][j / 25 % 4];
                p = Page { begun: true, desk: Some(ui), ..Default::default() };
            }
            tick(&mut p, &mut i, &mut out);
            out.clear();
            assert!(p.place < 4 && p.queue.len() <= 512);
        }
    }
}
