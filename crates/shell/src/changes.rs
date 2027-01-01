// SPDX-License-Identifier: GPL-3.0-only
//! What the owner changes on the card: lists of songs are written anew, a file goes into the tin or gets another name. One
//! after the other, a few files at each step, and only while the music can do without the card.
use crate::books::Books;
use crate::trade::News;
use crate::worker::{Did, Patience, Turn};
use alloc::{boxed::Box, collections::VecDeque, format, string::String, sync::Arc, vec::Vec};
use ft_base::files::{folder, join, stem};
use ft_base::moves::{Moves, Op};
use ft_base::{Date, Error, Files, Res};
use ft_drawer::tin;
use ft_library::{lists, mark, Library, Lists, Scan};
use ft_view::model::Note;

/// A file that is being played cannot be moved. The engine lets go of it soon, so it is tried for so many milliseconds.
const HELD_FOR: u32 = 8_000;
const HELD_AGAIN: u32 = 200;
/// What cannot be written is tried so often.
const TRIES: u32 = 4;

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// A list as it is now. `List::key` says which one.
    List(Box<lists::Put>),
    /// Into the tin: key, path, name
    Unlist(u32, String, String),
    /// A song into the tin: its mark, title and artist
    Throw(u64, String, String),
    /// The file of a song gets this name.
    Rename(u64, String),
    /// Something has come back out of the tin.
    Look,
    /// All lists once more
    Relist,
}
enum Doing {
    /// The third: how the old one of a list from elsewhere gets into the tin
    List(Box<lists::Writing>, u32, Option<Moves>),
    /// The list `key` goes, or a song
    Moves(Moves, What),
    /// What is known about a song is written down under its new name first.
    Marks(Moves, What),
    /// The song is not in the list of all songs any more, or under another name.
    Index(Box<Scan>, Option<(u64, u64)>),
}
#[derive(Clone)]
enum What {
    List,
    Song { mark: u64, id: u32, name: Option<String>, new: u64 },
}
#[derive(Default)]
pub struct Changes {
    todo: VecDeque<Change>,
    doing: Option<Doing>,
    /// Where the lists that were written since the start really are, by key: the path that was asked for, and the one that was
    /// free
    paths: Vec<(u32, String, String)>,
    /// How many changes to lists have come. Lists that were read before the last one are old.
    pub heard: u32,
    /// Since when a file does not let itself be moved
    stuck: Option<u32>,
    patience: Patience,
    /// It will not be done: what was begun is put away in a step of its own, for the last one may have waited long for the card
    over: Option<Error>,
}
impl Changes {
    pub fn add(&mut self, c: Change) {
        match c {
            Change::List(put) => {
                self.heard = self.heard.wrapping_add(1);
                let key = put.list.key;
                let same = |c: &&mut Change| matches!(c, Change::List(p) if p.list.key == key);
                match self.todo.iter_mut().rev().find(same) {
                    Some(Change::List(before)) => before.then(*put),
                    _ => self.todo.push_back(Change::List(put)),
                }
            }
            Change::Unlist(key, mut path, name) => {
                self.heard = self.heard.wrapping_add(1);
                // A queued name has not been checked for collisions. Only the original path can be ours.
                self.todo.retain(|c| {
                    if let Change::List(p) = c {
                        if p.list.key == key {
                            path = p.from.clone().unwrap_or_default();
                            return false;
                        }
                    }
                    true
                });
                self.todo.push_back(Change::Unlist(key, path, name));
            }
            c => self.todo.push_back(c),
        }
    }
    pub fn moving(&self) -> bool {
        matches!(self.doing, Some(Doing::List(..) | Doing::Moves(..)))
    }
    pub fn idle(&self) -> bool {
        self.todo.is_empty() && self.doing.is_none() && self.over.is_none()
    }
    /// The other card has nothing to do with it.
    pub fn moved(self) -> Changes {
        Changes { heard: self.heard, ..Changes::default() }
    }
    /// Resolve a final save against confirmed names. A refused change or an
    /// untouched list keeps its previous identity.
    pub fn final_mark(&self, key: u32, old: u64) -> u64 {
        self.path(key).filter(|p| !p.2.is_empty()).map_or(old, |p| mark(&p.2))
    }
    /// Where the list with this key is, if it was written here
    fn path(&self, key: u32) -> Option<&(u32, String, String)> {
        self.paths.iter().find(|p| p.0 == key)
    }
}
/// The old one of a list that this player had not written goes into the tin. True when it is there
fn aside(card: &dyn Files, copy: &str, from: &str, now: Date, moves: &mut Option<Moves>) -> Res<bool> {
    if let Some(moves) = moves {
        return moves.step(card);
    }
    let note = tin::list(stem(ft_base::files::name(from)))?;
    *moves = Some(tin::enter(card, (copy, from), note, false, now)?.1);
    Ok(false)
}
/// Does the file with the words of a song go along? Not if another song beside it has the same name.
fn words(lib: &Library, id: u32) -> bool {
    let s = lib.song(id);
    let same = |&i: &u32| i != id && stem(lib.song(i).file).eq_ignore_ascii_case(stem(s.file));
    !lib.folder(s.folder).songs.iter().any(same)
}
/// How a file gets another name, and its words with it. Nothing may have that name.
fn rename(card: &dyn Files, lib: &Library, id: u32, name: &str) -> Res<Vec<Op>> {
    let from = lib.song(id).source();
    let to = join(folder(&from), name);
    let taken = |p: &str| match card.size(p) {
        Ok(_) => Ok(true),
        Err(Error::Missing) => Ok(false),
        Err(e) => Err(e),
    };
    let mut ops = Vec::new();
    let mut add = |a: &str, b: &str| -> Res<()> {
        if mark(a) != mark(b) {
            ops.push(Op::Move(a.into(), b.into()));
        } else if a != b {
            // only small letters instead of capitals: for the card it is the same name
            let way = lists::free(card, &format!("{}.moved", stem(a)))?;
            ops.extend([Op::Move(a.into(), way.clone()), Op::Move(way, b.into())]);
        }
        Ok(())
    };
    let [old, new] = [&from, &to].map(|p| format!("{}.lrc", stem(p)));
    if words(lib, id) && taken(&old)? && (mark(&old) == mark(&new) || !taken(&new)?) {
        add(&old, &new)?;
    }
    if mark(&from) != mark(&to) && taken(&to)? {
        return Err(Error::Bad("name is taken"));
    }
    add(&from, &to)?;
    Ok(ops)
}
impl Books {
    /// One step of what the owner has changed. `None`: there is nothing.
    pub fn change(&mut self, t: &mut Turn) -> Option<Did> {
        if self.changes.idle() {
            return None;
        }
        if let Some(ms) = self.changes.patience.left(t.now) {
            return Some(Did::Later(ms));
        }
        let computes = matches!(self.changes.doing, Some(Doing::Index(..)));
        if !(t.may_write() || computes && t.may_read()) {
            return Some(Did::HELD);
        }
        if let Some(Doing::Moves(_, What::Song { .. })) = self.changes.doing {
            self.ordered(t.os.rom());
        }
        let Some(done) = t.guarded(|card| self.piece(card, t.os.date(), t.now)) else {
            return Some(Did::HELD);
        };
        match done {
            Ok(news) => {
                self.changes.patience = Patience::default();
                news.into_iter().for_each(|n| t.out.tell(n));
            }
            Err(e) if self.held(e, t.now) => return Some(Did::Later(HELD_AGAIN)),
            Err(e) => {
                t.trouble("change", e);
                let more = matches!(e, Error::Io(_)) && self.changes.patience.fails < TRIES;
                self.changes.patience.failed(t.now);
                if !more {
                    (self.changes.patience, self.changes.over) = (Patience::default(), Some(e));
                }
            }
        }
        Some(Did::Something)
    }
    /// Somebody still has the file open.
    fn held(&mut self, e: Error, now: u32) -> bool {
        let Some(Doing::Moves(..)) = self.changes.doing else { return false };
        let since = *self.changes.stuck.get_or_insert(now);
        matches!(e, Error::Io(_)) && now.wrapping_sub(since) < HELD_FOR
    }
    fn piece(&mut self, card: &dyn Files, date: Date, now: u32) -> Res<Vec<News>> {
        // Closing calls this directly. Settle the failed edit before touching the next one.
        if let Some(e) = self.changes.over.take() {
            return Ok(self.give_up(card, e));
        }
        let mut news = Vec::new();
        let Some(doing) = &mut self.changes.doing else {
            if let Some(c) = self.changes.todo.pop_front() {
                match self.begin(card, &c, date, now) {
                    Ok(doing) => self.changes.doing = doing,
                    Err(e) => {
                        // the card may answer the next time
                        if matches!(e, Error::Io(_)) {
                            self.changes.todo.push_front(c);
                        } else if let Change::Throw(mark, ..) | Change::Rename(mark, _) = c {
                            self.failed = Some(mark);
                        }
                        return Err(e);
                    }
                }
            }
            return Ok(news);
        };
        match doing {
            Doing::List(w, key, moves) => {
                if w.step(card, &mut |card, copy, from| aside(card, copy, from, date, moves))? {
                    let (key, path) = (*key, String::from(w.path()));
                    if let Some(p) = self.changes.paths.iter_mut().find(|p| p.0 == key) {
                        p.2.clone_from(&path);
                    }
                    self.changes.doing = None;
                    news.push(News::Listed(key, path));
                }
            }
            Doing::Marks(moves, what) => {
                self.marks.hurry();
                if self.marks.step(card, now as u64)? {
                    self.changes.doing = Some(Doing::Moves(moves.clone(), what.clone()));
                }
            }
            Doing::Moves(moves, what) => {
                if !moves.step(card)? {
                    return Ok(news);
                }
                self.changes.stuck = None;
                match what.clone() {
                    What::List => self.changes.doing = None,
                    What::Song { mark, id, name, new } => {
                        if name.is_some() && mark != new {
                            self.marks.forget(mark);
                        }
                        let mut scan = Scan::new(self.lib.clone());
                        scan.sort_by(self.order.clone().unwrap_or_default());
                        let scan = scan.of_change(id, name.as_deref());
                        if scan.is_err() {
                            // no memory: the next look through the card finds it
                            news.push(News::Stays(mark));
                            self.again(now);
                        }
                        let renamed = name.map(|_| (mark, new));
                        self.changes.doing = scan.ok().map(|s| Doing::Index(Box::new(s), renamed));
                    }
                }
            }
            Doing::Index(scan, renamed) => {
                let renamed = *renamed;
                match scan.step(card) {
                    Ok(None) => {}
                    Ok(Some(lib)) => {
                        self.changes.doing = None;
                        self.told_change(lib, renamed);
                    }
                    Err(Error::Io(e)) => return Err(Error::Io(e)),
                    Err(_) => {
                        news.extend(renamed.map(|r| News::Stays(r.0)));
                        self.changes.doing = None;
                        self.again(now);
                    }
                }
            }
        }
        Ok(news)
    }
    fn begin(&mut self, card: &dyn Files, c: &Change, date: Date, now: u32) -> Res<Option<Doing>> {
        let lib: Arc<Library> = self.lib.clone();
        Ok(match c {
            Change::Look => {
                self.again(now);
                None
            }
            Change::Relist => {
                self.lists = Some(Lists::default());
                None
            }
            Change::List(put) => {
                let mut put = (**put).clone();
                let (key, wanted) = (put.list.key, put.list.path.clone());
                match self.changes.path(key) {
                    Some((_, _, is)) if is.is_empty() => return Err(Error::Missing),
                    Some((_, asked, is)) => {
                        if wanted == *asked {
                            put.list.path.clone_from(is);
                        }
                        (put.from, put.foreign) = (Some(is.clone()), false);
                    }
                    None => {
                        let is = put.from.clone().unwrap_or_default();
                        self.changes.paths.push((key, wanted.clone(), is));
                    }
                }
                let writing = lists::Writing::new(put);
                if let Some(p) = self.changes.paths.iter_mut().find(|p| p.0 == key) {
                    p.1 = wanted;
                    if writing.is_err() {
                        p.2.clear();
                    }
                }
                Some(Doing::List(Box::new(writing?), key, None))
            }
            Change::Unlist(key, path, name) => {
                let path = self.changes.path(*key).map_or(path, |p| &p.2).clone();
                let doing = if path.is_empty() {
                    None
                } else {
                    match card.size(&path) {
                        Err(Error::Missing) => None,
                        Err(e) => return Err(e),
                        Ok(_) => {
                            let (_, moves) = tin::enter(card, (&path, &path), tin::list(name)?, false, date)?;
                            Some(Doing::Moves(moves, What::List))
                        }
                    }
                };
                // After a transient failure the retry must still know the name that was actually free.
                self.changes.paths.retain(|p| p.0 != *key);
                doing
            }
            Change::Throw(mark, title, artist) => {
                let id = lib.by_mark(*mark).ok_or(Error::Missing)?;
                let path = lib.song(id).source();
                let note = tin::song(&path, title, artist)?;
                let (_, moves) = tin::enter(card, (&path, &path), note, words(&lib, id), date)?;
                self.stop();
                Some(Doing::Moves(moves, What::Song { mark: *mark, id, name: None, new: 0 }))
            }
            Change::Rename(old, name) => {
                let id = lib.by_mark(*old).ok_or(Error::Missing)?;
                let new = mark(&join(folder(&lib.song(id).source()), name));
                let moves = Moves::new(rename(card, &lib, id, name)?);
                self.marks.both(*old, new);
                // A full table of stars cannot hold the two names until the move commits.
                if self.marks.starred(*old) && !self.marks.starred(new) {
                    return Err(Error::TooBig);
                }
                self.stop();
                Some(Doing::Marks(moves, What::Song { mark: *old, id, name: Some(name.clone()), new }))
            }
        })
    }
    /// A scan that goes on would tell of a file where it is not any more. It begins again afterwards.
    fn stop(&mut self) {
        if self.scan.take().is_some() {
            self.scan_at = Some(0);
        }
    }
    /// The card is looked through once more, without a word about it, and all lists are read.
    fn again(&mut self, now: u32) {
        (self.scan, self.scan_at, self.lists) = (None, Some(now), Some(Lists::default()));
    }
    /// It cannot be done. What there is on the card is shown again.
    fn give_up(&mut self, card: &dyn Files, e: Error) -> Vec<News> {
        let mut news = Vec::new();
        (self.changes.patience, self.changes.stuck) = (Patience::default(), None);
        let mut lost = self.failed.take();
        match self.changes.doing.take() {
            Some(Doing::List(w, key, moves)) => {
                moves.iter().for_each(|m| _ = m.give_up(card));
                w.give_up(card);
                // More edits with this key may already refer to the requested name. Wait for a fresh scan.
                if let Some(p) = self.changes.paths.iter_mut().find(|p| p.0 == key) {
                    p.2.clear();
                }
                self.lists = Some(Lists::default());
            }
            Some(Doing::Marks(moves, what) | Doing::Moves(moves, what)) => {
                moves.give_up(card);
                if let What::Song { mark, new, name, .. } = what {
                    if name.is_some() && new != mark {
                        self.marks.forget(new);
                    }
                    lost = Some(mark);
                }
                // if a part of it was moved already, that is seen then
                self.scan_at = Some(self.scan_at.unwrap_or(0));
                self.lists = Some(Lists::default());
            }
            Some(Doing::Index(..)) => {
                (self.scan_at, self.lists) = (Some(0), Some(Lists::default()));
                return news;
            }
            None => {
                if let Some(Change::Throw(mark, ..) | Change::Rename(mark, _)) = self.changes.todo.front() {
                    lost = lost.or(Some(*mark));
                }
                // after an answer that never came it is still the first
                if matches!(e, Error::Io(_)) {
                    self.changes.todo.pop_front();
                }
                self.lists = Some(Lists::default());
            }
        }
        if let Some(mark) = lost {
            news.push(News::Stays(mark));
        }
        news.push(News::Say(match e {
            Error::Full => Note::CardFull,
            Error::Io(_) => Note::CardLocked,
            Error::NoMemory => Note::NoRoom,
            _ => Note::NotDone,
        }));
        news
    }
    /// The app ends: everything that was asked for is still done, for at most so many microseconds.
    pub fn finish_changes(&mut self, os: &dyn crate::Os) {
        let until = os.micros() + 4_000_000;
        while !self.changes.idle() && os.micros() < until {
            if self.changes.over.is_none() && matches!(self.changes.doing, Some(Doing::Index(..))) {
                // the next start finds it
                self.changes.doing = None;
                continue;
            }
            if let Err(e) = self.piece(os.card(), os.date(), u32::MAX) {
                os.log(&format!("change: {e}"));
                self.give_up(os.card(), e);
            }
        }
    }
}

#[test]
fn closing_between_failure_and_cleanup_does_not_retry_the_edit() {
    let mut books = Books::new(None);
    books.changes.over = Some(Error::Io(-1));
    books.changes.add(Change::Relist);
    assert!(!books.changes.idle());
    let news = books.piece(&ft_base::Mem::new(), Date::default(), u32::MAX).unwrap();
    assert!(matches!(news.last(), Some(News::Say(Note::CardLocked))));
    assert!(books.changes.idle());
}
