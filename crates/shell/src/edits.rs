// SPDX-License-Identifier: GPL-3.0-only
//! What the owner changes, on the screens: lists and names change at once, and the worker brings it to the card.
use crate::changes::Change;
use crate::model::Shown;
use crate::trade::Order;
use crate::ui::Ui;
use alloc::{boxed::Box, format, string::String, vec::Vec};
use ft_base::files;
use ft_library::lists::{List, Lists, Put};
use ft_library::{mark, Song};
use ft_play::{Act, Id};
use ft_view::model::{Kind, Note};
use ft_view::{Intent, Shelf};

/// FAT takes no longer names, in units of UTF-16.
const LONGEST: usize = 255;

/// Can a card bear this name for a file?
fn bearable(name: &str) -> bool {
    let plain = |c: char| !c.is_control() && !"\"*/:<>?\\|".contains(c);
    !name.starts_with('.')
        && !name.ends_with(['.', ' '])
        && name.chars().all(plain)
        && name.encode_utf16().count() <= LONGEST
}
fn same(a: &str, b: &str) -> bool {
    a.chars().flat_map(char::to_lowercase).eq(b.chars().flat_map(char::to_lowercase))
}
impl Shown {
    /// The file is on the card, and no other song is in it.
    pub fn whole_file(&self, id: Id) -> Option<Song<'_>> {
        if !self.loaded || self.lib.row(id).is_none() || self.leaving.contains(&id) {
            return None;
        }
        let s = self.lib.song(id);
        (s.part.is_none() && self.lib.beside_it(id).len() == 1).then_some(s)
    }
    /// Can the file of this song be called so? `name` is without the ending.
    pub fn can_be_called(&self, id: Id, name: &str) -> bool {
        let Some(s) = self.whole_file(id) else { return false };
        let new = format!("{name}{}", &s.file[files::stem(s.file).len()..]);
        let taken = |&i: &Id| i != id && same(self.lib.song(i).file, &new);
        !name.is_empty() && bearable(&new) && new != s.file && !self.lib.folder(s.folder).songs.iter().any(taken)
    }
    /// The songs of a folder without those that are on their way into the tin
    pub fn in_folder(&self, folder: u32) -> impl Iterator<Item = Id> + Clone + '_ {
        self.lib.folder(folder).songs.iter().copied().filter(|id| !self.leaving.contains(id))
    }
    /// Until the new index arrives a shelf or a tape can still name a file on its way to the tin.
    /// Keep the chosen song at its new row. A request for the file itself does nothing.
    pub fn available(&self, songs: &mut Vec<Id>, row: Option<usize>) -> Option<usize> {
        let mut at = row.unwrap_or(0);
        if !self.leaving.is_empty() {
            let gone = |id: &Id| self.leaving.contains(id);
            if let Some(id) = row.and_then(|i| songs.get(i)) {
                if gone(id) {
                    return None;
                }
                at -= songs[..at].iter().filter(|id| gone(id)).count();
            }
            songs.retain(|id| !gone(id));
        }
        (!songs.is_empty()).then_some(at)
    }
    /// A name that no other list has
    fn list_name(&self, name: &str, mine: Option<u32>) -> String {
        let taken = |n: &str| (0..).zip(&self.lists.all).any(|(i, l)| Some(i) != mine && same(&l.name, n));
        let more = (2..).map(|k| format!("{name} {k}"));
        core::iter::once(String::from(name)).chain(more).find(|n| !taken(n)).unwrap_or_default()
    }
}
impl Ui {
    pub(crate) fn edit(&mut self, now: u64, i: Intent) {
        match i {
            Intent::NewList(name, queue) => self.new_list(&name, queue, Vec::new()),
            Intent::SavePicked(name, songs) if !songs.is_empty() => self.new_list(&name, false, songs),
            Intent::Jacket(album, id, path) => self.send(Order::Jacket((album, id, path))),
            Intent::ListRemove(i, row) => self.change_list(i, |l| l.take_out(row as usize)),
            Intent::ListMove(i, from, to) => self.change_list(i, |l| l.shift(from as usize, to as usize)),
            Intent::ListAdd(i, songs) => {
                if let Some(l) = self.shown.lists.all.get(i as usize).filter(|l| l.whole && l.room() < songs.len()) {
                    self.shown.say(Note::NotAll((l.songs.len() + l.room()) as u32));
                }
                self.change_list(i, |l| l.add(&songs));
            }
            Intent::ListName(i, name) => {
                let name = self.shown.list_name(&name, Some(i));
                self.change_list(i, |l| l.call(&name));
            }
            Intent::ListThrow(i) => {
                if (i as usize) < self.shown.lists.all.len() {
                    let l = self.shown.lists.all.remove(i as usize);
                    self.tell_list(Change::Unlist(l.key, l.path, l.name));
                    self.move_lists(&|k| (k != i).then(|| k - (k > i) as u32));
                }
            }
            Intent::Throw(id) => self.throw(now, id),
            Intent::Rename(id, name) => self.rename(id, &name),
            _ => {}
        }
    }
    fn tell_list(&mut self, c: Change) {
        self.list_changes = self.list_changes.wrapping_add(1);
        self.send(Order::Change(c));
    }
    fn new_list(&mut self, name: &str, queue: bool, picked: Vec<u32>) {
        let m = &mut self.shown;
        if m.lists.room() == 0 {
            // A late write of the previous queue cannot confirm the one just refused.
            if queue {
                m.queue_save.0 = 0;
            }
            return m.say(Note::NotDone);
        }
        let q = &m.player.queue;
        let songs = if queue { (0..q.len()).filter_map(|i| q.row(i)).map(|r| r.id).collect() } else { picked };
        let mut list = List::made(&m.list_name(name, None), Vec::new());
        list.add(&songs);
        if list.songs.len() < songs.len() {
            m.say(Note::NotAll(list.songs.len() as u32));
        }
        self.list_keys += 1;
        list.key = self.list_keys;
        if queue {
            m.queue_save.0 = list.key;
        }
        let put = Put::new(&m.lib, &mut list, None);
        m.lists.all.push(list);
        self.tell_list(Change::List(Box::new(put)));
    }
    fn change_list(&mut self, i: u32, change: impl FnOnce(&mut List)) {
        let m = &mut self.shown;
        let Some(l) = m.lists.all.get_mut(i as usize).filter(|l| l.whole) else { return };
        if l.key == 0 {
            self.list_keys += 1;
            l.key = self.list_keys;
        }
        let before = l.clone();
        change(l);
        if *l != before {
            let put = Put::new(&m.lib, l, Some(&before));
            // The worker may have to choose a different path, or roll back.
            // Keep the old identity until its acknowledgement arrives.
            l.mark = before.mark;
            self.tell_list(Change::List(Box::new(put)));
        }
    }
    /// The lists have other numbers.
    fn move_lists(&mut self, to: &dyn Fn(u32) -> Option<u32>) {
        if let Some(view) = &mut self.view {
            view.moved(&|k| match k {
                Kind::List(i) => to(i).map(Kind::List),
                other => Some(other),
            });
        }
    }
    /// The worker has read all lists. `heard`: how many changes it knew of.
    pub(crate) fn lists_come(&mut self, lists: Lists, heard: u32) {
        if heard != self.list_changes {
            // they are from before the last change
            return self.send(Order::Change(Change::Relist));
        }
        let old = core::mem::replace(&mut self.shown.lists, lists);
        self.shown.listed = true;
        self.shown.resume_list = None;
        let new = &self.shown.lists.all;
        let to: Vec<_> = old.all.iter().map(|o| new.iter().position(|l| l.mark == o.mark).map(|i| i as u32)).collect();
        if to.iter().zip(0..).any(|(to, i)| *to != Some(i)) {
            self.move_lists(&|i| to.get(i as usize).copied().flatten());
        }
        self.shown.changed();
    }
    /// A list is on the card. If the name of the file was taken it has a number.
    pub(crate) fn list_lies(&mut self, key: u32, path: String) {
        if let Some(l) = self.shown.lists.all.iter_mut().find(|l| l.key == key) {
            let new = mark(&path);
            if self.shown.player.queue.renamed_list(l.mark, new) {
                self.save_at = Some(0);
            }
            (l.mark, l.path) = (new, path);
            if key == self.shown.queue_save.0 {
                self.shown.queue_save = (0, key);
                self.shown.repaint();
            }
        }
    }
    /// The song is gone from this moment on. If it plays, the next one begins.
    fn throw(&mut self, now: u64, id: Id) {
        let m = &mut self.shown;
        if m.whole_file(id).is_none() {
            return;
        }
        let (title, artist, ..) = m.names(id);
        let c = Change::Throw(m.lib.mark(id), title.into(), artist.into());
        m.leaving.push(id);
        let stays = |i: Id| (i != id).then_some(i);
        self.follow = self.follow.and_then(stays);
        self.tags.renumber(&stays);
        self.shown.player.renumber(now, &stays, &mut self.acts);
        self.run();
        self.send(Order::Change(c));
    }
    fn rename(&mut self, id: Id, name: &str) {
        let m = &self.shown;
        let Some(s) = m.whole_file(id).filter(|_| m.can_be_called(id, name)) else { return };
        let c = Change::Rename(m.lib.mark(id), format!("{name}{}", &s.file[files::stem(s.file).len()..]));
        if !m.cinema.has_engine() {
            // no file can be moved while somebody reads it
            let mark = m.lib.mark(id);
            if m.song() == Some(id) {
                self.control.stop();
                self.dead = true;
                self.let_go.push(mark);
            } else if self.follow == Some(id) {
                self.control.follow(None);
                self.let_go.push(mark);
            }
        }
        self.send(Order::Change(c));
    }
    /// The files are where they belong: what the engine had to let go of it gets back.
    pub(crate) fn take_up(&mut self, mark: u64) {
        let had = self.let_go.len();
        self.let_go.retain(|&m| m != mark);
        if self.let_go.is_empty() && had > 0 {
            match self.dead {
                true => self.reload(self.shown.player.playing()),
                false => self.order(Act::Follow(self.follow)),
            }
        }
    }
    /// A song could not be thrown away, or not get its name.
    pub(crate) fn stays(&mut self, mark: u64) {
        let lib = self.shown.lib.clone();
        self.shown.leaving.retain(|&id| lib.mark(id) != mark);
        self.take_up(mark);
        self.shown.changed();
    }
    /// The file of this song has a new name: the lists of this player get it as well.
    pub(crate) fn follow_lists(&mut self, id: Id) {
        for i in 0..self.shown.lists.all.len() {
            let m = &mut self.shown;
            let l = &mut m.lists.all[i];
            if !(l.ours && l.whole && l.songs.contains(&id)) {
                continue;
            }
            if l.key == 0 {
                self.list_keys += 1;
                l.key = self.list_keys;
            }
            let before = l.clone();
            let put = Put::new(&m.lib, l, Some(&before));
            self.tell_list(Change::List(Box::new(put)));
        }
    }
}
/// Where a song is at home, for the lines of its details
pub fn homes(m: &Shown, id: Id) -> [Option<Shelf>; 3] {
    if !m.loaded || m.lib.row(id).is_none() {
        return [None; 3];
    }
    let s = m.lib.song(id);
    let there = |i: u32, n: usize| (i as usize) < n;
    [
        there(s.performer, m.lib.artists()).then_some(Shelf::Artist(s.performer)),
        there(s.album, m.lib.albums()).then_some(Shelf::Album(s.album)),
        there(s.folder, m.lib.folders()).then_some(Shelf::Folder(s.folder)),
    ]
}
