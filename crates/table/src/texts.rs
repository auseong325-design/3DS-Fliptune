// SPDX-License-Identifier: GPL-3.0-only
//! Text files of the owner that are corrected where they lie: the character set and the line ends stay what they were, and the
//! file as it was found is put aside before the first change. The words of a song are written in the same way.
use crate::work::{self, Asked, Bench, Go, Job, Work};
use alloc::{format, string::String, sync::Arc, vec, vec::Vec};
use ft_base::{
    files,
    moves::{self, Moves, Op},
    sync::Try,
    Date, Error, Files, Res,
};
use ft_drawer::tin;
use ft_text::charset::{self, Charset};
use ft_view::Intent;

/// Files that can be corrected here
pub const KINDS: [&str; 8] = ["txt", "md", "lrc", "srt", "csv", "m3u8", "log", "json"];
/// The largest of them
pub const LIMIT: usize = crate::kit::LIMIT;
/// On their way: the file as it will be, and a copy of the one that was found
const NEW: &str = "/3ds/Fliptune/text.new";
const OLD: &str = "/3ds/Fliptune/text.old";
/// The file that was found may be larger than one that is written here.
const FOUND: usize = 1 << 20;

pub fn is_text(path: &str) -> bool {
    let ext = files::ext(path);
    KINDS.iter().any(|k| ext.eq_ignore_ascii_case(k))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Ends {
    #[default]
    Lf,
    CrLf,
    Cr,
}
/// How a file is written
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Form {
    pub set: Charset,
    /// It begins with a byte order mark.
    pub mark: bool,
    pub ends: Ends,
}
/// The text with `\n` at the end of its lines. A file that would not come back whole is no text.
pub fn read(data: &[u8]) -> Res<(String, Form)> {
    const WHOLE: Error = Error::Bad("text");
    let (mark, set) = match data {
        [0xFF, 0xFE, ..] => (2, Charset::Utf16Le),
        [0xFE, 0xFF, ..] => (2, Charset::Utf16Be),
        [0xEF, 0xBB, 0xBF, ..] => (3, Charset::Utf8),
        [1..=127, 0, 1..=127, 0, ..] => (0, Charset::Utf16Le),
        [0, 1..=127, 0, 1..=127, ..] => (0, Charset::Utf16Be),
        _ => (0, charset::guess(data)),
    };
    let body = &data[mark..];
    let text = charset::decode(body, set);
    let whole = match set {
        Charset::Utf16Le | Charset::Utf16Be => text.encode_utf16().count() * 2 == body.len(),
        Charset::Utf8 => text.len() == body.len(),
        _ => !body.contains(&0),
    };
    if !whole || text.contains(char::REPLACEMENT_CHARACTER) {
        return Err(WHOLE);
    }
    let both = text.matches("\r\n").count();
    let (feeds, returns) = (text.matches('\n').count() - both, text.matches('\r').count() - both);
    let ends = match both.max(feeds).max(returns) {
        0 => Ends::Lf,
        n if n == both => Ends::CrLf,
        n if n == feeds => Ends::Lf,
        _ => Ends::Cr,
    };
    let text = if both + returns > 0 { text.replace("\r\n", "\n").replace('\r', "\n") } else { text };
    Ok((text, Form { set, mark: mark > 0, ends }))
}
/// The bytes of the file. A letter that its set does not have makes it UTF-8.
pub fn write(text: &str, form: &mut Form) -> Vec<u8> {
    let long;
    let text = match form.ends {
        Ends::Lf => text,
        Ends::CrLf => {
            long = text.replace('\n', "\r\n");
            &long
        }
        Ends::Cr => {
            long = text.replace('\n', "\r");
            &long
        }
    };
    let mut body = charset::encode(text, form.set);
    // a few old letters could be taken for UTF-8 or for another set when the file is opened again
    if form.set != Charset::Utf8 && !form.mark {
        body = body.filter(|b| charset::guess(b) == form.set || text.is_ascii());
    }
    let body = body.unwrap_or_else(|| {
        form.set = Charset::Utf8;
        text.as_bytes().to_vec()
    });
    let mark: &[u8] = match form.set {
        _ if !form.mark => &[],
        Charset::Utf8 => &[0xEF, 0xBB, 0xBF],
        Charset::Utf16Le => &[0xFF, 0xFE],
        Charset::Utf16Be => &[0xFE, 0xFF],
        _ => &[],
    };
    [mark, &body].concat()
}

/// Where the file goes that was found
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aside {
    /// Into the tin of the drawer
    Tin,
    /// Beside it with `.bak` behind its name. The first one stays there for ever.
    Bak,
}
struct Slot {
    content: Option<(u32, String)>,
    form: Form,
    /// The one that was found is safe.
    kept: bool,
    done: Option<(u32, Option<Error>)>,
}
struct Saving {
    slot: Arc<Try<Slot>>,
    path: String,
    aside: Aside,
}
/// For the worker alone: the page goes before it, holds the slot for a few instructions, and does not wait for it.
fn with<R>(slot: &Try<Slot>, f: impl FnOnce(&mut Slot) -> R) -> R {
    loop {
        if let Some(mut s) = slot.get() {
            return f(&mut s);
        }
        core::hint::spin_loop();
    }
}
fn there(card: &dyn Files, path: &str) -> Res<bool> {
    match card.size(path) {
        Ok(_) => Ok(true),
        Err(Error::Missing) => Ok(false),
        Err(e) => Err(e),
    }
}
fn go(card: &dyn Files, m: &mut Moves) -> Res<()> {
    while !m.step(card)? {}
    Ok(())
}
fn folders(card: &dyn Files) -> Res<()> {
    card.make_dir("/3ds")?;
    card.make_dir("/3ds/Fliptune")
}
impl Saving {
    fn save(&self, card: &dyn Files, today: Date, bytes: &[u8]) -> Res<()> {
        moves::recover(card)?;
        folders(card)?;
        let is = there(card, &self.path)?;
        if is && self.aside == Aside::Tin && !with(&self.slot, |s| s.kept) {
            let old = card.read(&self.path, FOUND)?;
            moves::clear(card, OLD)?;
            files::stage(card, OLD, &old)?;
            let note = tin::list(files::name(&self.path))?;
            let mut moves = tin::enter(card, (OLD, &self.path), note, false, today)?.1;
            let result = go(card, &mut moves);
            // Replay can finish the backup before we get another turn.
            if moves.published() {
                with(&self.slot, |s| s.kept = true);
            }
            result?;
        }
        with(&self.slot, |s| s.kept = true);
        moves::clear(card, NEW)?;
        files::stage(card, NEW, bytes)?;
        let to = || self.path.clone();
        let bak = format!("{}.bak", self.path);
        let ops = if !is {
            vec![Op::Move(NEW.into(), to())]
        } else if self.aside == Aside::Bak && !there(card, &bak)? {
            vec![Op::Move(to(), bak), Op::Move(NEW.into(), to())]
        } else {
            vec![Op::Swap(NEW.into(), to())]
        };
        go(card, &mut Moves::new(ops))
    }
}
impl Job for Saving {
    fn step(&mut self, b: &Bench) -> Go {
        if b.writing().is_none() {
            return Go::Wait(work::BUSY);
        }
        let Some(((n, text), mut form)) = with(&self.slot, |s| Some((s.content.take()?, s.form))) else {
            return Go::Over;
        };
        let bytes = write(&text, &mut form);
        let again = |s: &mut Slot| _ = s.content.get_or_insert((n, text));
        let Some(saved) = b.guarded(|card| self.save(card, b.date, &bytes)) else {
            with(&self.slot, again);
            return Go::Wait(work::BUSY);
        };
        let failed = saved.err();
        with(&self.slot, |s| {
            s.done = Some((n, failed));
            match failed {
                Some(_) => again(s),
                None => s.form = form,
            }
        });
        if failed.is_none() && files::ext(&self.path).eq_ignore_ascii_case("lrc") {
            ft_text::lyrics::changed();
        }
        match failed {
            Some(_) if !b.hurry => Go::Wait(work::AGAIN),
            _ => Go::Over,
        }
    }
}
/// Milliseconds after the last touch, and at the latest, until the file is written; how long a page waits for that when it goes
const CALM: u32 = 3000;
const LONGEST: u32 = 30_000;
const FAREWELL: u32 = 1500;

/// Keeps a text file saved like `work::Keeper` a thing of the drawer.
pub struct Filer {
    pub path: String,
    aside: Aside,
    slot: Arc<Try<Slot>>,
    /// How it was found, and how it lies there now
    pub form: Form,
    dirty: bool,
    calm: u32,
    long: u32,
    puts: u32,
    waits: bool,
    failed: Option<Error>,
    leaving: Option<u32>,
}
impl Filer {
    pub fn new(path: String, form: Form, aside: Aside) -> Filer {
        let slot = Arc::new(Try::new(Slot { content: None, form, kept: false, done: None }));
        Filer {
            path,
            aside,
            slot,
            form,
            dirty: false,
            calm: 0,
            long: 0,
            puts: 0,
            waits: false,
            failed: None,
            leaving: None,
        }
    }
    pub fn touched(&mut self) {
        (self.dirty, self.calm) = (true, 0);
    }
    /// The card did not take it.
    pub fn failed(&self) -> Option<Error> {
        self.failed
    }
    pub fn now(&mut self) {
        self.calm = CALM;
    }
    pub fn unsaved(&self) -> bool {
        self.dirty || self.waits
    }
    /// Something of it was written to the card.
    pub fn has_written(&self) -> bool {
        self.puts > 0 && !self.waits
    }
    pub fn leave(&mut self) {
        self.leaving.get_or_insert(0);
    }
    pub fn is_leaving(&self) -> bool {
        self.leaving.is_some()
    }
    pub fn is_gone(&self) -> bool {
        let known = self.failed.is_some() && !self.dirty;
        self.leaving.is_some_and(|ms| !self.unsaved() || known || ms >= FAREWELL && !self.dirty)
    }
    /// Every frame. `make`: the text as it is now, asked for only when it is time. True when something of what is shown has
    /// changed.
    pub fn step(&mut self, ms: u32, out: &mut Vec<Intent>, make: impl FnOnce() -> String) -> bool {
        let before = (self.failed, self.form.set);
        self.calm = self.calm.saturating_add(ms);
        self.long = if self.dirty { self.long.saturating_add(ms) } else { 0 };
        if let Some(l) = &mut self.leaving {
            *l += ms;
        }
        let Some(mut s) = (0..200).find_map(|_| self.slot.get()) else { return false };
        if let Some((n, failed)) = s.done.take() {
            self.form = s.form;
            if failed.is_none() {
                self.waits = n != self.puts;
            } else if self.failed.is_none() {
                // the first time the page stays, so that one sees it
                self.leaving = None;
            }
            self.failed = failed;
        }
        let due = self.dirty && (self.calm >= CALM || self.long >= LONGEST || self.leaving.is_some());
        if due {
            (self.dirty, self.waits, self.puts) = (false, true, self.puts.wrapping_add(1));
            s.content = Some((self.puts, make()));
        }
        if due || s.content.is_some() && Arc::strong_count(&self.slot) == 1 {
            let (slot, path) = (self.slot.clone(), self.path.clone());
            out.push(Intent::Work(Work::new(Saving { slot, path, aside: self.aside })));
        }
        before != (self.failed, self.form.set)
    }
}
/// Whether a file could be written beside `path`, asked before somebody has done all the work for it
pub fn can_write(out: &mut Vec<Intent>, path: String) -> Asked<Res<()>> {
    work::write(out, move |card, _| {
        // something inside an archive or a disc is not a file of the card
        card.size(&path)?;
        folders(card)?;
        // A stalled swap can still need text.new.
        const PROBE: &str = "/3ds/Fliptune/text.probe";
        card.write(PROBE, b"\n")?;
        moves::clear(card, PROBE)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::{Mem, Mortal};

    #[test]
    fn a_lost_save_is_sent_again_without_asking_for_the_text_twice() {
        let mut f = Filer::new("/a.txt".into(), Form::default(), Aside::Tin);
        let mut out = Vec::new();
        f.touched();
        f.step(CALM, &mut out, || "kept".into());
        assert_eq!(out.len(), 1);
        out.clear();
        f.step(1, &mut out, || panic!());
        f.step(1, &mut out, || panic!());
        assert_eq!(out.len(), 1);
        assert_eq!(f.slot.get().unwrap().content.as_ref().unwrap().1, "kept");
    }
    #[test]
    fn form_stays() {
        for (data, set, ends) in [
            (&b"one\r\ntwo\r\n"[..], Charset::Utf8, Ends::CrLf),
            (b"one\ntwo", Charset::Utf8, Ends::Lf),
            (b"one\rtwo\r", Charset::Utf8, Ends::Cr),
            (b"\xEF\xBB\xBF\xEA\xB0\x80\n", Charset::Utf8, Ends::Lf),
            (b"\xFF\xFE\x00\xAC\x0D\x00\x0A\x00", Charset::Utf16Le, Ends::CrLf),
            (b"\xBE\xC8\xB3\xE7\xC7\xCF\xBC\xBC\xBF\xE4\r\n", Charset::Cp949, Ends::CrLf),
        ] {
            let (text, mut form) = read(data).unwrap();
            assert_eq!((form.set, form.ends), (set, ends), "{data:?}");
            assert!(!text.contains('\r'));
            assert_eq!(write(&text, &mut form), data);
        }
        for bad in [&b"PK\x03\x04\x00\x00\x00"[..], b"\xFF\xFEa", b"text\0more"] {
            assert!(read(bad).is_err(), "{bad:?}");
        }
    }
    #[test]
    fn a_letter_that_is_not_there_makes_it_utf8() {
        let (_, mut form) = read(b"\xBE\xC8\xB3\xE7\xC7\xCF\xBC\xBC\xBF\xE4\r\n").unwrap();
        let bytes = write("안녕하세요 😀\n", &mut form);
        assert_eq!((form.set, form.ends), (Charset::Utf8, Ends::CrLf));
        assert_eq!(bytes, "안녕하세요 😀\r\n".as_bytes());
    }
    fn saving(path: &str, aside: Aside) -> Saving {
        let slot = Slot { content: None, form: Form::default(), kept: false, done: None };
        Saving { slot: Arc::new(Try::new(slot)), path: path.into(), aside }
    }
    /// Whenever the power goes, the file is the old one or the new one, and the old one can be found.
    #[test]
    fn a_cut_loses_nothing() {
        let today = Date { year: 2026, month: 12, day: 26, hour: 9, min: 0, sec: 0 };
        for aside in [Aside::Tin, Aside::Bak] {
            let mut whole = 0;
            for bytes in 0..3000 {
                let card = Mem::new();
                card.put("/music/a.lrc", b"old".to_vec());
                let m = Mortal::new(card, bytes);
                let done = saving("/music/a.lrc", aside).save(&m, today, b"new words").is_ok();
                whole += done as u32;
                moves::recover(&m.card).unwrap();
                let now = m.card.read("/music/a.lrc", 99).unwrap();
                assert!(now == b"old" || now == b"new words", "{bytes}");
                if now != b"old" {
                    let old = match aside {
                        Aside::Bak => m.card.read("/music/a.lrc.bak", 99),
                        Aside::Tin => m.card.read("/3ds/Fliptune/Drawer/Trash/list-1.lrc", 99),
                    };
                    assert_eq!(old.unwrap(), b"old", "{bytes}");
                }
                // and it works the next time
                saving("/music/a.lrc", aside).save(&m.card, today, b"third").unwrap();
                assert_eq!(m.card.read("/music/a.lrc", 99).unwrap(), b"third");
            }
            assert!(whole > 100, "{whole}");
        }
    }
    #[test]
    fn every_interruption_keeps_one_original_and_the_pending_replacement() {
        use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
        for at in 0..150 {
            let card = Mem::new();
            card.put("/a.txt", b"old");
            let s = saving("/a.txt", Aside::Tin);
            let calls = AtomicUsize::new(0);
            let fail = |_: &str, _: &str| calls.fetch_add(1, Relaxed) == at;
            let saved = s.save(&ft_base::Moody { card: &card, fails: fail }, Date::default(), b"new");
            // Someone opens another sheet and asks if it is writable.
            let mut out = Vec::new();
            card.put("/b.txt", b"other");
            let a = can_write(&mut out, "/b.txt".into());
            let Some(Intent::Work(w)) = out.pop() else { panic!() };
            w.step(&Bench::new(&card, (true, true), Date::default(), 0, false));
            assert_eq!(a.take(), Some(Ok(())));
            moves::recover(&card).unwrap();
            if saved.is_err() {
                s.save(&card, Date::default(), b"new").unwrap();
            }
            assert_eq!(card.read("/a.txt", 9).unwrap(), b"new", "{at}");
            let tin = ft_drawer::store::list(&card, "Trash").unwrap();
            assert_eq!(tin.len(), 1, "{at}");
            assert_eq!(card.read(&tin[0].path(), 9).unwrap(), b"old");
            if calls.load(Relaxed) <= at {
                return;
            }
        }
        panic!("not all calls covered");
    }
    #[test]
    fn the_first_bak_stays() {
        let card = Mem::new();
        card.put("/a.lrc", b"1".to_vec());
        for t in [b"2", b"3", b"4"] {
            saving("/a.lrc", Aside::Bak).save(&card, Date::default(), t).unwrap();
        }
        assert_eq!(
            (card.read("/a.lrc", 9).unwrap(), card.read("/a.lrc.bak", 9).unwrap()),
            (b"4".to_vec(), b"1".to_vec())
        );
    }
}
