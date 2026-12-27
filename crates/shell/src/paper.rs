// SPDX-License-Identifier: GPL-3.0-only
//! What is written down: the state of the player, that a song is playing, and what went wrong.
use crate::state::State;
use crate::trade::News;
use crate::worker::{Did, Job, Patience, Turn};
use crate::Os;
use alloc::{format, string::String, vec::Vec};
use ft_base::slots::{Saving, Slots};
use ft_base::{Error, Files, Res};
use ft_library::HOME;
use ft_view::model::Note;

/// The log is two files of this size: when the newer one is full the older one goes. So are the numbers about each run.
const LOG: u64 = 32 << 10;
/// Milliseconds between two visits to the log
const LOG_PAUSE: u32 = 20_000;
/// So many writes in a row have failed, for 7 seconds, before the owner is told that it is not possible.
const LOCKED: u32 = 3;

/// The music needs the card.
const NOT_NOW: Did = Did::Later(500);

/// Is there while music plays, and goes when the player is left. If it is there at the start, the last run ended badly.
fn mark() -> String {
    format!("{HOME}/playing")
}
/// Did the last run end while a song was playing?
pub fn ended_badly(card: &dyn Files) -> bool {
    card.size(&mark()).is_ok()
}
pub struct Paper {
    slots: Slots,
    /// The newest state that is not on the card, and one on its way there
    pub state: Option<Vec<u8>>,
    saving: Option<Saving>,
    /// A song is heard.
    pub playing: bool,
    marked: bool,
    home: bool,
    /// Taken from the log and not on the card yet
    lines: String,
    page: Page,
    log_at: u32,
    patience: Patience,
}
impl Paper {
    pub fn new(slots: Slots) -> Paper {
        Paper {
            slots,
            state: None,
            saving: None,
            playing: false,
            marked: false,
            home: false,
            lines: String::new(),
            page: Page::default(),
            log_at: 0,
            patience: Patience::default(),
        }
    }
    /// Another card: it has a state of its own, but the player goes on with ours.
    pub fn moved(&mut self, card: &dyn Files) {
        (self.slots, self.saving) = (State::load(card).1, None);
        (self.marked, self.home) = (false, false);
        self.page.at = None;
    }
    pub fn folder(&mut self, card: &dyn Files, may: &dyn Fn() -> bool) -> Res<Did> {
        if !self.home {
            card.make_dir("/3ds")?;
            if !may() {
                return Ok(NOT_NOW);
            }
            card.make_dir(HOME)?;
            self.home = true;
        }
        Ok(Did::Something)
    }
    /// One write, if there is something to write (`Nothing`: there is not). `may`: does the music still leave the card to us?
    fn write(&mut self, os: &dyn Os, log: bool, may: &dyn Fn() -> bool) -> Res<Did> {
        let card = os.card();
        if !self.home {
            return self.folder(card, may);
        } else if let Some(s) = &mut self.saving {
            let done = self.slots.step(card, s);
            // what could not be written is tried again, unless there is something newer
            if done == Ok(true) || done.is_err() && self.state.is_some() {
                self.saving = None;
            }
            done?;
        } else if let Some(state) = &self.state {
            self.slots.confirm(card)?;
            self.saving = Some(self.slots.start(state)?);
            self.state = None;
        } else if self.playing && !self.marked {
            card.write(&mark(), b"1")?;
            self.marked = true;
        } else if log {
            if self.lines.is_empty() {
                self.lines = os.logged();
            }
            if self.lines.is_empty() {
                return self.page.write(os, may);
            }
            match room(card, "trouble", may)? {
                Room::At(at) => {
                    card.write_at(&format!("{HOME}/trouble.log"), at, self.lines.as_bytes())?;
                    self.lines.clear();
                }
                Room::Not(did) => return Ok(did),
            }
        } else {
            return Ok(Did::Nothing);
        }
        Ok(Did::Something)
    }
    /// Everything that is left, at once: the player is left.
    pub fn finish(&mut self, os: &dyn Os) {
        while let Ok(Did::Something) = self.write(os, true, &|| true) {}
        _ = os.card().remove(&mark());
    }
}
/// Where the next lines of a file go that may get as long as `LOG`
enum Room {
    At(u64),
    /// Something else had to be done first, or cannot be done now.
    Not(Did),
}
/// `name.log`, and `name.old` for what is older
fn room(card: &dyn Files, name: &str, may: &dyn Fn() -> bool) -> Res<Room> {
    let [path, old] = ["log", "old"].map(|end| format!("{HOME}/{name}.{end}"));
    let at = match card.size(&path) {
        Ok(n) => n,
        Err(Error::Missing) => 0,
        Err(e) => return Err(e),
    };
    let there = at >= LOG && card.size(&old).is_ok();
    if !may() {
        return Ok(Room::Not(NOT_NOW));
    }
    match (at >= LOG, there) {
        (true, true) => card.remove(&old)?,
        (true, false) => card.rename(&path, &old)?,
        _ => return Ok(Room::At(at)),
    }
    Ok(Room::Not(Did::Something))
}
/// The page of numbers about this run at the end of `measured.log`. A new one takes the place of the last.
#[derive(Default)]
struct Page {
    text: String,
    /// Where it begins, and how long the longest one was
    at: Option<u64>,
    len: usize,
}
impl Page {
    fn write(&mut self, os: &dyn Os, may: &dyn Fn() -> bool) -> Res<Did> {
        let new = os.measured();
        if !new.is_empty() {
            self.text = new;
        }
        if self.text.is_empty() {
            return Ok(Did::Nothing);
        }
        let at = match self.at {
            Some(at) => at,
            None => match room(os.card(), "measured", may)? {
                Room::At(at) => at,
                Room::Not(did) => return Ok(did),
            },
        };
        // nothing of a longer one may be left behind it
        while self.text.len() < self.len {
            self.text.push('\n');
        }
        if !may() {
            return Ok(NOT_NOW);
        }
        (self.at, self.len) = (Some(at), self.text.len());
        let done = os.card().write_at(&format!("{HOME}/measured.log"), at, self.text.as_bytes());
        if let Err(Error::Bad(_) | Error::Missing) = done {
            (self.at, self.len) = (None, 0); // somebody has taken the file away
        }
        done?;
        self.text.clear();
        Ok(Did::Something)
    }
}
impl Job for Paper {
    fn step(&mut self, t: &mut Turn) -> Did {
        if let Some(ms) = self.patience.left(t.now) {
            return Did::Later(ms);
        }
        if !t.may_write() {
            return NOT_NOW;
        }
        let log = t.now >= self.log_at;
        match self.write(t.os, log, &|| t.may_write()) {
            Ok(Did::Nothing) => {}
            Ok(did) => return did,
            Err(e) => {
                match (e, self.patience.fails) {
                    (Error::Full, 0) => t.out.tell(News::Say(Note::CardFull)),
                    // it can be read, but nothing will be remembered
                    (Error::Io(_), LOCKED) => t.out.tell(News::Say(Note::CardLocked)),
                    _ => {}
                }
                t.trouble("saving", e);
                self.home = false; // somebody may have taken the folder away
                self.patience.failed(t.now);
                return Did::Something;
            }
        }
        self.patience = Patience::default();
        if log {
            self.log_at = t.now + LOG_PAUSE;
        }
        Did::Later(self.log_at - t.now)
    }
}

#[test]
fn measured_rechecks_even_at_a_known_offset() {
    let b = crate::tests::Bench::on(crate::tests::music(1, 2, 60000));
    let mut page = Page { text: "again".into(), at: Some(0), len: 9 };
    let os = b.p.ui.os();
    assert!(matches!(page.write(os, &|| false), Ok(Did::Later(_))));
    assert_eq!(page.text.trim_end(), "again");
}
