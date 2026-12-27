// SPDX-License-Identifier: GPL-3.0-only
//! Lyrics timing: the words lie on a clipboard, and a stamp gives every line the time at which it is sung. Above one sees how it
//! will be: the line that is sung, and the last seconds of the sound with the times in it.
use crate::{
    art,
    kit::{self, Choice, Did, Keys, Pen, Picked, Press, Sheet, Sound},
    qr,
    texts::{self, Aside, Filer, Form},
    work::{self, Asked},
    writer::Writer,
};
use alloc::{boxed::Box, format, string::String, vec, vec::Vec};
use ft_base::{files, Error, Files, Res};
use ft_draw::{List, Rect, Type};
use ft_text::lyrics::{moved, plain, Line, Raw};
use ft_view::{
    input::Phase,
    model::{Kind, Playing, Shelf},
    scene::Moment,
    toy::{Given, Toy, Want},
    words::Pair,
    Input, Intent,
};

mod draw;
#[cfg(test)]
mod tests;

pub fn new() -> Box<dyn Toy> {
    // tr: page: gives every line of the lyrics its time
    const _: Pair = Pair("가사 맞추기", "Lyrics timing");
    Box::<Timing>::default()
}

/// A tenth of a second for the arrows, five seconds back, and how long before a line one wants to hear it
const LITTLE: u32 = 100;
const BACK: u32 = 5000;
const BEFORE: u32 = 2000;
/// Whoever stamps a line anew does it at most so many milliseconds after its old time.
const LATE: u32 = 1500;
const SAID: u32 = 3000;
/// The shape of the sound is remembered in pieces of so many milliseconds, for an hour at most.
const PIECE: u32 = 50;
const PIECES: usize = 72_000;
const UNDOS: usize = 200;
/// Seconds that the stamp stays down
const STAMPED: f32 = 0.22;
/// Points that the pen has to rub over a time
const RUBBED: f32 = 44.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Keyboard,
    Earlier,
    Later,
    Back,
    More,
    Stamp,
    Paste,
    Done,
}
/// Which line the stamp waits for when the song has gone past it
#[derive(Clone, Copy, PartialEq)]
enum Follows {
    /// The one that is sung next
    Song,
    /// The one behind the last stamp, for a while: the hand may be stamping everything anew.
    Hand,
    /// The one that was chosen
    Nothing,
}
/// This song plays now, and what waits goes on behind it.
fn play(id: u32, m: &Moment, out: &mut Vec<Intent>) {
    let kind = Kind::Song(id);
    let now = m.model.find(Shelf::Queue, Kind::Song(m.model.now().id)).unwrap_or(0);
    let rows = m.model.rows(Shelf::Queue);
    let near = now.saturating_sub(NEAR)..rows.min(now + NEAR);
    // the song that has just ended is the row before
    let row = near
        .filter(|&i| m.model.row(Shelf::Queue, i).is_some_and(|r| r.kind == kind))
        .min_by_key(|i| (i.abs_diff(now), *i));
    if let Some(row) = row {
        out.push(Intent::Play(Shelf::Queue, row));
    } else if m.model.now().state != Playing::Nothing && rows > 0 {
        // it comes behind the others that were pushed in, and is taken from there
        let pushed = (now + 1..rows).take_while(|&i| m.model.row(Shelf::Queue, i).is_some_and(|r| r.pushed));
        out.extend([Intent::Push(id, true), Intent::Play(Shelf::Queue, now + 1 + pushed.count() as u32)]);
    } else {
        out.push(Intent::PlaySide(vec![id], 0));
    }
}
/// So many rows of the queue are looked through on both sides
const NEAR: u32 = 48;
/// The stamp under the hand that holds the pen
const STAMP: Rect = Rect::new(243.0, 143.0, 72.0, 56.0);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Edit,
    Hear,
    Rub,
    RubAll,
    Undo,
    Redo,
    Song,
}
/// The song whose words these are
#[derive(Clone, Default)]
struct Song {
    id: u32,
    title: String,
    artist: String,
    /// Its file, and where it begins and ends in that, in milliseconds
    file: String,
    part: Option<(u32, Option<u32>)>,
}
impl Song {
    fn of(m: &Moment) -> Option<Song> {
        let n = m.model.now();
        if n.title.is_empty() || n.state == Playing::Nothing {
            return None;
        }
        let (mut file, part) = m.model.file_of(n.id);
        // the sign for a tune inside of a file
        if let Some((name, tail)) = file.rsplit_once('*') {
            if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) {
                file = name.into();
            }
        }
        let ms = |at: u32| (at as u64 * 40 / 3) as u32;
        let part = part.map(|(from, to)| (ms(from), (to > 0).then(|| ms(to))));
        Some(Song { id: n.id, title: n.title.into(), artist: n.artist.into(), file, part })
    }
    fn beside(&self, ext: &str) -> String {
        files::join(files::folder(&self.file), &format!("{}.{ext}", files::stem(files::name(&self.file))))
    }
    /// The words of this song, and those of the others that lie in the same file
    fn share(&self, lines: Vec<Line>) -> (Vec<Line>, Vec<Line>) {
        let Some((from, to)) = self.part else { return (lines, Vec::new()) };
        let (mut own, mut others, mut mine) = (Vec::new(), Vec::new(), true);
        for mut l in lines {
            if let Some(ms) = l.ms {
                mine = ms >= from && to.is_none_or(|to| ms < to);
                l.ms = Some(if mine { ms - from } else { ms });
            }
            if mine { &mut own } else { &mut others }.push(l);
        }
        (own, others)
    }
}
struct Read {
    text: Option<String>,
    form: Form,
}
fn read(card: &dyn Files, song: &Song) -> Res<Read> {
    let of = |ext: &str| match card.read(&song.beside(ext), texts::LIMIT) {
        Ok(data) => texts::read(&data).map(Some),
        Err(Error::Missing) => Ok(None),
        Err(e) => Err(e),
    };
    if let Some((text, form)) = of("lrc")? {
        return Ok(Read { text: Some(text), form });
    }
    // words without times often lie there as a text
    Ok(Read { text: of("txt")?.map(|t| t.0), form: Form::default() })
}
enum State {
    /// No song plays: one has to be chosen.
    None,
    Reading(Asked<Res<Read>>),
    Here,
    Shut(Error),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum After {
    Close,
    Other,
}
/// What can be taken back: some times as they were, or all lines
enum Undo {
    Times(Vec<(usize, Option<u32>)>),
    Lines(Vec<Line>),
}
struct Timing {
    hand: kit::Hand,
    bar: kit::Bar,
    press: Press<Key>,
    /// Where the erasers and the stamp lie
    row: [Rect; 4],
    block: Rect,
    noise: kit::Noise,
    sheet: Option<(Sheet, Vec<Act>)>,
    song: Song,
    state: State,
    raw: Raw,
    others: Vec<Line>,
    /// The page has not found any words yet and takes those that lie inside of the song when they come.
    open: bool,
    keep: Option<Filer>,
    may: Option<Asked<Res<()>>>,
    /// The card cannot take the times, which is said before somebody has stamped them.
    locked: bool,
    /// The line that gets its time next, and the one that the arrows move
    next: usize,
    /// While somebody only listens the stamp goes on over lines that have a time.
    follows: Follows,
    last: Option<usize>,
    undo: Vec<Undo>,
    redo: Vec<Undo>,
    /// The arrows go on with the same line: one step to take back
    nudged: Option<usize>,
    /// The paper on the board: where it is, in points, and the pen that pushes it
    roll: f32,
    pushed: bool,
    push: Option<(f32, f32)>,
    rub: Option<(usize, f32, f32)>,
    stamp: f32,
    writer: Option<Writer>,
    /// The lines as they were before they were corrected, how much of the text they have taken over, and for how long it rests
    before: Vec<Line>,
    taken: u32,
    calm: u32,
    want: Option<Want>,
    asks: bool,
    /// This song was chosen; it is on its way.
    chosen: Option<u32>,
    comes: Option<u32>,
    after: Option<After>,
    shape: Vec<u8>,
    said: Option<(Pair, u32)>,
    waited: u32,
    blink: u32,
    fresh: bool,
    large: bool,
}
impl Default for Timing {
    fn default() -> Timing {
        Timing {
            hand: Default::default(),
            bar: Default::default(),
            press: Default::default(),
            row: Default::default(),
            block: Default::default(),
            noise: Default::default(),
            sheet: None,
            song: Song::default(),
            state: State::None,
            raw: Raw::default(),
            others: Vec::new(),
            open: false,
            keep: None,
            may: None,
            locked: false,
            next: 0,
            follows: Follows::Song,
            last: None,
            undo: Vec::new(),
            redo: Vec::new(),
            nudged: None,
            roll: 0.0,
            pushed: false,
            push: None,
            rub: None,
            stamp: 0.0,
            writer: None,
            before: Vec::new(),
            taken: 0,
            calm: 0,
            want: None,
            asks: false,
            chosen: None,
            comes: None,
            after: None,
            shape: Vec::new(),
            said: None,
            waited: 0,
            blink: 0,
            fresh: true,
            large: false,
        }
    }
}
/// The lines of a corrected text get the times that they had: those that are the same, and those between them one by one.
fn matched(old: &[Line], text: &str) -> Vec<Line> {
    let mut new: Vec<Line> = text.lines().map(|l| Line { ms: None, text: l.trim().into() }).collect();
    while new.last().is_some_and(|l| l.text.is_empty()) {
        new.pop();
    }
    let same = |a: &Line, b: &Line| plain(&a.text) == b.text;
    let take = |new: &mut [Line], i: usize, j: usize| {
        new[j].ms = old[i].ms;
        // the marks inside of a line stay with it as long as its words do
        if same(&old[i], &new[j]) {
            new[j].text = old[i].text.clone();
        }
    };
    let (mut i, mut j) = (0, 0);
    while i < old.len() && j < new.len() {
        if same(&old[i], &new[j]) {
            take(&mut new, i, j);
            (i, j) = (i + 1, j + 1);
            continue;
        }
        // the nearest place where both go on together
        let near = (1..200).find_map(|d| {
            (0..=d)
                .map(|a| (i + a, j + d - a))
                .find(|&(a, b)| a < old.len() && b < new.len() && !new[b].text.is_empty() && same(&old[a], &new[b]))
        });
        let (a, b) = near.unwrap_or((old.len(), new.len()));
        // as many lines as before: they were corrected; more or fewer: some came or went
        if a - i == b - j {
            (0..a - i).for_each(|k| take(&mut new, i + k, j + k));
        }
        (i, j) = (a, b);
    }
    new
}
impl Timing {
    fn begin(&mut self, song: Song, out: &mut Vec<Intent>) {
        let of = song.clone();
        self.state = State::Reading(work::read(out, move |card, _| read(card, &of)));
        self.may = Some(texts::can_write(out, song.file.clone()));
        self.song = song;
    }
    fn loaded(&mut self, m: &Moment) -> bool {
        let State::Reading(asked) = &self.state else { return false };
        self.waited += (m.dt * 1000.0) as u32;
        let answer = match asked.take() {
            Some(a) => a,
            None if asked.is_over() => Err(Error::Stopped),
            None => return false,
        };
        match answer {
            Ok(r) => {
                self.raw = Raw::read(r.text.as_deref().unwrap_or_default());
                self.open = self.raw.lines.is_empty();
                (self.raw.lines, self.others) = self.song.share(core::mem::take(&mut self.raw.lines));
                self.keep = Some(Filer::new(self.song.beside("lrc"), r.form, Aside::Bak));
                self.state = State::Here;
                self.go_to_time(m.model.now().ms);
            }
            Err(e) => self.state = State::Shut(e),
        }
        true
    }
    /// Words that lie inside of the song
    fn inner(&mut self, m: &Moment) -> bool {
        if !self.open || self.is_other(m) {
            return false;
        }
        let Some(all) = m.model.lyrics() else {
            self.waited += (m.dt * 1000.0) as u32;
            if self.sheet.is_some() || self.hand.finger.is_down() || self.hand.keys.held != Keys(0) {
                self.waited = 0;
            }
            // nobody has any: then somebody writes them. The keys do not come up under a hand that is at something else.
            if self.waited > 1500 && self.writer.is_none() {
                self.edit(m);
            }
            return self.writer.is_some();
        };
        self.open = false;
        if self.writer.as_ref().is_some_and(|w| !w.editor.is_empty()) {
            return false;
        }
        self.writer = None;
        for l in all {
            self.raw.lines.extend(l.text.split('\n').map(|t| Line { ms: l.ms, text: t.trim().into() }));
        }
        self.go_to_time(m.model.now().ms);
        true
    }
    fn is_other(&self, m: &Moment) -> bool {
        m.model.now().id != self.song.id
    }
    fn is_sung(&self, i: usize) -> bool {
        self.raw.lines.get(i).is_some_and(|l| !l.text.is_empty())
    }
    /// The first line from here on that somebody sings
    fn sung_from(&self, i: usize) -> usize {
        (i..self.raw.lines.len()).find(|&i| self.is_sung(i)).unwrap_or(self.raw.lines.len())
    }
    /// The stamp goes on behind the lines that have been sung by then.
    fn go_to_time(&mut self, ms: u32) {
        self.last = self.raw.lines.iter().rposition(|l| l.ms.is_some_and(|t| t <= ms));
        self.next = self.sung_from(self.last.map_or(0, |i| i + 1));
        (self.nudged, self.pushed, self.follows) = (None, false, Follows::Song);
    }
    /// Somebody hears the lines that have a time already, up to the first one without: that is the one for the next stamp. If it
    /// stayed behind, that stamp would take a line from the beginning, and rub out all times up to here.
    fn heard(&mut self, ms: u32) {
        let time = |i: usize| self.raw.lines.get(i).and_then(|l| l.ms);
        let late = match self.follows {
            Follows::Nothing => return,
            Follows::Song if time(self.sung_from(self.next + 1)).is_none() => 0,
            _ => LATE,
        };
        if time(self.next).is_some_and(|t| ms >= t + late) {
            self.last = self.at(ms);
            self.next = self.sung_from(self.last.map_or(0, |i| i + 1));
            (self.nudged, self.follows) = (None, Follows::Song);
        }
    }
    fn choose(&mut self, i: usize) {
        self.next = i;
        self.last = self.raw.lines.get(i).is_some_and(|l| l.ms.is_some()).then_some(i);
        (self.nudged, self.pushed, self.follows) = (None, false, Follows::Nothing);
    }
    /// Which line is sung at a time
    fn at(&self, ms: u32) -> Option<usize> {
        self.raw.lines.iter().rposition(|l| l.ms.is_some_and(|t| t <= ms))
    }
    fn changed(&mut self) {
        if let Some(k) = &mut self.keep {
            k.touched();
        }
    }
    fn times(&mut self, new: Vec<(usize, Option<u32>)>) {
        let old = self.swap(Undo::Times(new));
        self.undo.push(old);
        if self.undo.len() > UNDOS {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.changed();
    }
    /// Puts something in the place of what is there, and gives that back.
    fn swap(&mut self, u: Undo) -> Undo {
        match u {
            Undo::Times(mut all) => {
                for (i, ms) in &mut all {
                    if let Some(l) = self.raw.lines.get_mut(*i) {
                        let old = l.ms;
                        moved(l, *ms);
                        *ms = old;
                    }
                }
                Undo::Times(all)
            }
            Undo::Lines(all) => Undo::Lines(core::mem::replace(&mut self.raw.lines, all)),
        }
    }
    fn step_back(&mut self, forth: bool) {
        let from = if forth { &mut self.redo } else { &mut self.undo };
        let Some(u) = from.pop() else { return };
        let at = match &u {
            Undo::Times(t) => t.first().map(|t| t.0),
            Undo::Lines(_) => None,
        };
        let old = self.swap(u);
        if forth { &mut self.undo } else { &mut self.redo }.push(old);
        self.choose(self.sung_from(at.unwrap_or(0)));
        self.changed();
    }
    /// The next line begins now.
    fn give(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        if self.locked || !matches!(self.state, State::Here) {
            return;
        }
        if self.is_other(m) {
            // its song is needed for that
            return play(self.song.id, m, out);
        }
        let now = m.model.now();
        if !self.is_sung(self.next) || now.state == Playing::Loading {
            return;
        }
        let ms = now.ms / 10 * 10;
        let n = self.next;
        let mut new = vec![(n, Some(ms))];
        // times that this one has overtaken were wrong
        for (k, l) in self.raw.lines.iter().enumerate() {
            if l.ms.is_some_and(|t| if k < n { t > ms } else { k > n && t <= ms }) {
                new.push((k, None));
            }
        }
        self.times(new);
        (self.last, self.next) = (Some(n), self.sung_from(n + 1));
        (self.nudged, self.pushed, self.stamp, self.follows) = (None, false, 1.0, Follows::Hand);
        self.noise.make(m, i, out, Sound::Stamp);
    }
    fn nudge(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, later: bool) {
        let Some((n, ms)) = self.last.and_then(|n| Some((n, self.raw.lines.get(n)?.ms?))) else { return };
        let before = self.raw.lines[..n].iter().rev().find_map(|l| l.ms).unwrap_or(0);
        let after = self.raw.lines[n + 1..].iter().find_map(|l| l.ms).unwrap_or(m.model.now().len_ms.max(ms));
        let to = if later { ms + LITTLE } else { ms.saturating_sub(LITTLE) }.clamp(before, after.max(before));
        if to == ms {
            return;
        }
        if self.nudged == Some(n) {
            moved(&mut self.raw.lines[n], Some(to));
            self.changed();
        } else {
            self.times(vec![(n, Some(to))]);
            self.nudged = Some(n);
        }
        self.noise.make(m, i, out, Sound::Key);
    }
    fn rub(&mut self, n: usize) {
        if self.raw.lines.get(n).is_some_and(|l| l.ms.is_some()) {
            self.times(vec![(n, None)]);
            self.choose(n);
        }
    }
    fn seek(&mut self, ms: u32, out: &mut Vec<Intent>) {
        out.push(Intent::Seek(ms));
        self.go_to_time(ms);
    }
    /// The song goes on from a little before a line.
    fn hear(&mut self, n: usize, m: &Moment, out: &mut Vec<Intent>) {
        let Some(ms) = self.raw.lines.get(n).and_then(|l| l.ms) else { return };
        if self.is_other(m) {
            return play(self.song.id, m, out);
        }
        self.seek(ms.saturating_sub(BEFORE), out);
        if m.model.now().state == Playing::Paused {
            out.push(Intent::Toggle);
        }
    }
    fn edit(&mut self, m: &Moment) {
        let mut w = Writer::new(kit::tongue(m), kit::LIMIT);
        w.writing.pages = true;
        let lines: Vec<_> = self.raw.lines.iter().map(|l| plain(&l.text)).collect();
        w.editor.set(&lines.join("\n"));
        let at = lines.iter().take(self.next.min(lines.len().saturating_sub(1))).map(|l| l.len() + 1).sum();
        w.editor.go_to(at, false);
        (self.taken, self.calm) = (w.editor.changes(), 0);
        self.before = self.raw.lines.clone();
        self.writer = Some(w);
        self.press.forget();
    }
    /// The lines become what was written so far.
    fn take_text(&mut self) {
        let Some(w) = &self.writer else { return };
        if core::mem::replace(&mut self.taken, w.editor.changes()) == w.editor.changes() {
            return;
        }
        let new = matched(&self.before, w.editor.text());
        if new != self.raw.lines {
            self.open = false;
            self.raw.lines = new;
            self.changed();
        }
    }
    /// The text is as it should be: back to its times.
    fn written(&mut self) {
        self.take_text();
        self.writer = None;
        let before = core::mem::take(&mut self.before);
        if before != self.raw.lines {
            self.undo.push(Undo::Lines(before));
            self.redo.clear();
        }
        let ready = self.raw.lines.iter().rposition(|l| l.ms.is_some());
        self.last = ready;
        self.next = self.sung_from(ready.map_or(0, |i| i + 1));
        (self.nudged, self.pushed) = (None, false);
    }
    fn whole(&self) -> String {
        let mut raw = self.raw.clone();
        if let Some((from, _)) = self.song.part {
            raw.lines.iter_mut().for_each(|l| l.ms = l.ms.map(|ms| ms + from));
            // the songs of a record lie one behind the other
            let after = self.others.iter().position(|l| l.ms.is_some_and(|ms| ms >= from)).unwrap_or(self.others.len());
            let mut all = self.others[..after].to_vec();
            all.append(&mut raw.lines);
            all.extend_from_slice(&self.others[after..]);
            raw.lines = all;
        }
        let text = raw.write();
        // a file cannot be empty
        if text.is_empty() {
            "\n".into()
        } else {
            text
        }
    }
    fn board_keys(&self) -> &'static [Key] {
        if self.raw.lines.is_empty() && matches!(self.state, State::Here) && !self.locked {
            &[Key::Keyboard, Key::Back, Key::More]
        } else {
            &[Key::Earlier, Key::Later, Key::Back, Key::More]
        }
    }
    fn menu(&mut self, m: &Moment, by_buttons: bool) {
        let w = m.model.words();
        let tr = |ko, en| w.tr(ko, en);
        let timed = self.last.or(Some(self.next)).filter(|n| self.raw.lines.get(*n).is_some_and(|l| l.ms.is_some()));
        let any = self.raw.lines.iter().any(|l| l.ms.is_some());
        let here = matches!(self.state, State::Here) && !self.locked;
        let all = vec![
            (Act::Edit, Choice::new(tr("고치기", "Edit")).off(!here)),
            (Act::Hear, Choice::new(tr("여기부터 재생", "Play from here")).off(timed.is_none())),
            // tr: rubs out the time that was given to a line of the lyrics
            (Act::Rub, Choice::new(tr("시간 지우기", "Erase the time")).off(!here || timed.is_none())),
            // tr: rubs out the times of all lines of the lyrics
            (Act::RubAll, Choice::new(tr("시간 모두 지우기", "Erase all times")).off(!here || !any)),
            (Act::Undo, Choice::new(tr("되돌리기", "Undo")).off(self.undo.is_empty())),
            (Act::Redo, Choice::new(tr("다시 하기", "Redo")).off(self.redo.is_empty())),
            (Act::Song, Choice::new(tr("곡", "Song")).value(&self.song.title)),
        ];
        let (acts, choices): (Vec<_>, Vec<_>) = all.into_iter().unzip();
        let sheet = Sheet::new(self.row[self.board_keys().len() - 1], choices);
        self.sheet = Some((if by_buttons { sheet.by_buttons() } else { sheet }, acts));
    }
    fn act(&mut self, a: Act, m: &Moment, out: &mut Vec<Intent>) {
        let n = self.last.unwrap_or(self.next);
        match a {
            Act::Edit => self.edit(m),
            Act::Hear => self.hear(n, m, out),
            Act::Rub => self.rub(n),
            Act::RubAll => {
                let all = self.raw.lines.iter().enumerate().filter(|l| l.1.ms.is_some());
                let all = all.map(|l| (l.0, None)).collect();
                self.times(all);
                self.choose(self.sung_from(0));
            }
            Act::Undo => self.step_back(false),
            Act::Redo => self.step_back(true),
            Act::Song => (self.want, self.asks) = (Some(Want::Songs), true),
        }
    }
    fn on_sheet(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some((mut sheet, acts)) = self.sheet.take() else { return false };
        let picked = sheet.step(m.dt, &self.hand);
        if picked == Picked::Gone {
            return true;
        }
        if let Picked::One(n) = picked {
            self.noise.make(m, i, out, Sound::Pencil);
            self.act(acts[n], m, out);
        }
        let moves = sheet.moves();
        self.sheet = Some((sheet, acts));
        moves
    }
    fn on_text(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let k = self.hand.keys.down;
        if core::mem::take(&mut self.bar.back) || k.has(Keys::B) || k.has(Keys::X) {
            self.written();
            // blanks alone are no words
            self.open = false;
            let empty = self.raw.lines.is_empty();
            self.noise.make(m, i, out, Sound::Paper);
            if empty && !k.has(Keys::X) {
                self.close();
            }
            return true;
        }
        let places = draw::above_keys();
        let did =
            self.press.step(&self.hand.finger, |(x, y)| places.iter().find(|p| p.1.inset(-3.0).has(x, y)).map(|p| p.0));
        let mut draw = self.press.moves(m.dt) | (did != Did::Nothing);
        let Some(w) = &mut self.writer else { return true };
        match did {
            Did::Down(_) => self.noise.make(m, i, out, Sound::Rubber),
            Did::Tap(Key::Paste) => _ = w.editor.insert(&qr::copied()),
            Did::Tap(Key::Back) => _ = w.editor.undo(),
            Did::Tap(_) => self.written(),
            _ if self.press.held().is_none() => draw |= w.keys(m, i, &self.hand, &mut self.noise, out),
            _ => {}
        }
        draw | self.writer.as_mut().is_some_and(|w| w.moves(m.dt))
    }
    fn close(&mut self) {
        if let Some(k) = &mut self.keep {
            k.leave();
        }
        self.after = Some(After::Close);
    }
    fn on_board(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let k = self.hand.keys;
        if core::mem::take(&mut self.bar.back) || k.down.has(Keys::B) {
            self.close();
            return true;
        }
        if !matches!(self.state, State::Here) {
            return false;
        }
        if k.down.has(Keys::A) {
            self.press.push(Key::Stamp);
            self.give(m, i, out);
        }
        if k.down.has(Keys::X) {
            self.press.push(Key::Back);
            self.tool(Key::Back, m, i, out);
        }
        // what else there is, as on every other page
        if k.down.has(Keys::Y) {
            self.menu(m, true);
            return true;
        }
        for (key, later) in [(Keys::LEFT, false), (Keys::RIGHT, true)] {
            if k.again.has(key) {
                self.nudge(m, i, out, later);
            }
        }
        if k.again.has(Keys::UP) {
            if let Some(n) = (0..self.next.min(self.raw.lines.len())).rev().find(|&n| self.is_sung(n)) {
                self.choose(n);
            }
        } else if k.again.has(Keys::DOWN) {
            let n = self.sung_from(self.next + 1);
            if n < self.raw.lines.len() {
                self.choose(n);
            }
        }
        let on = |r: Rect, (x, y)| r.w > 0.0 && r.inset(-2.0).has(x, y);
        let keys = self.board_keys();
        let tool = |at| keys.iter().copied().zip(self.row).find(|t| on(t.1, at)).map(|t| t.0);
        let hit = |at| tool(at).or(on(self.block, at).then_some(Key::Stamp));
        let did = self.press.step(&self.hand.finger, hit);
        match did {
            // the moment counts in which it comes down
            Did::Down(Key::Stamp) => self.give(m, i, out),
            Did::Down(_) => self.noise.make(m, i, out, Sound::Rubber),
            Did::Tap(key) => self.tool(key, m, i, out),
            _ if self.press.held().is_none() => self.on_paper(m, i, out),
            _ => {}
        }
        self.press.moves(m.dt) | (did != Did::Nothing) | (k.down.0 | k.again.0 != 0) | self.hand.finger.is_down()
    }
    fn tool(&mut self, key: Key, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        match key {
            Key::Keyboard => self.edit(m),
            Key::Earlier | Key::Later => self.nudge(m, i, out, key == Key::Later),
            Key::Back if self.is_other(m) => play(self.song.id, m, out),
            Key::Back => self.seek(m.model.now().ms.saturating_sub(BACK), out),
            Key::More => self.menu(m, false),
            _ => {}
        }
    }
    /// The pen on the lines: it chooses one, hears it from its time, rubs that out, pushes the paper.
    fn on_paper(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        let f = self.hand.finger;
        let high = draw::high(self.large);
        let line = |y: f32| ((y - draw::ROWS.y + self.roll) / high).max(0.0) as usize;
        match f.phase {
            Phase::Down if draw::ROWS.has(f.at.0, f.at.1) => {
                let n = line(f.at.1);
                let x = if m.model.words().tongue.from_right() { 320.0 - f.at.0 } else { f.at.0 };
                if x < draw::TIMES && self.raw.lines.get(n).is_some_and(|l| l.ms.is_some()) {
                    self.rub = Some((n, 0.0, f.at.0));
                } else {
                    self.push = Some((f.at.1, self.roll));
                }
            }
            Phase::Held => {
                if let Some((n, way, x)) = &mut self.rub {
                    *way += (f.at.0 - *x).abs();
                    *x = f.at.0;
                    if (f.at.1 - f.from.1).abs() > 14.0 {
                        // it goes along the paper: that is pushed
                        (self.rub, self.push) = (None, Some((f.from.1, self.roll)));
                    } else if *way > RUBBED && !self.locked {
                        let n = *n;
                        self.rub = None;
                        self.rub(n);
                        self.noise.make(m, i, out, Sound::Rubber);
                    }
                }
                if let Some((from, roll)) = self.push.filter(|_| f.far >= 6.0) {
                    let most = (self.raw.lines.len() as f32 - 1.0) * high;
                    self.roll = (roll + from - f.at.1).clamp(0.0, most.max(0.0));
                    self.pushed = true;
                }
            }
            Phase::Up => {
                if let Some((n, ..)) = self.rub.take() {
                    self.hear(n, m, out);
                } else if self.push.take().is_some() && f.far < 6.0 {
                    let n = line(f.at.1);
                    if self.is_sung(n) {
                        self.choose(n);
                        self.noise.make(m, i, out, Sound::Pencil);
                    }
                }
            }
            _ => {}
        }
    }
    /// The song goes on: its shape is drawn, the paper follows.
    fn moves(&mut self, m: &Moment) -> bool {
        let mut draw = kit::toward(&mut self.stamp, 0.0, m.dt, STAMPED);
        let now = m.model.now();
        if !self.is_other(m) && now.state == Playing::Yes {
            self.heard(now.ms);
            let at = ((now.ms / PIECE) as usize).min(PIECES);
            if self.shape.len() <= at {
                self.shape.resize(at + 1, 0);
            }
            // where voices are; the drum would hide them
            let b = m.model.bands();
            let loud = b[7..19].iter().sum::<f32>() / 12.0;
            self.shape[at] = 1 + (loud.clamp(0.0, 1.0) * 254.0) as u8;
            draw = true;
        }
        if !self.pushed && self.push.is_none() {
            let to = self.rests();
            let far = to - self.roll;
            if far != 0.0 {
                self.roll = if far.abs() < 0.5 { to } else { self.roll + far * (m.dt * 14.0).min(1.0) };
                draw = true;
            }
        }
        draw
    }
    /// Where the paper lies when nobody pushes it: the line that comes next stands in the middle
    fn rests(&self) -> f32 {
        let high = draw::high(self.large);
        let seen = draw::ROWS.h / high;
        let most = (self.raw.lines.len() as f32 - seen + 1.0).max(0.0);
        libm::roundf((self.next as f32 - 1.0).clamp(0.0, most) * high)
    }
    /// The song is chosen, comes, or another one has taken its place.
    fn follow(&mut self, m: &Moment, out: &mut Vec<Intent>) -> bool {
        let id = m.model.now().id;
        if let Some(new) = self.chosen.take() {
            if new != id {
                play(new, m, out);
            }
            self.comes = Some(new);
        }
        if self.comes == Some(id) {
            self.comes = None;
            if id == self.song.id && !matches!(self.state, State::None) {
                return true;
            }
            if let Some(k) = &mut self.keep {
                k.leave();
            }
            self.after = Some(After::Other);
        }
        if matches!(self.state, State::None) && self.after.is_none() && self.comes.is_none() {
            match Song::of(m) {
                Some(song) => self.begin(song, out),
                None if !self.asks => (self.want, self.asks) = (Some(Want::Songs), true),
                None => return false,
            }
            return true;
        }
        if self.after == Some(After::Other) && self.keep.as_ref().is_none_or(|k| k.is_gone()) {
            let mut new = Timing::default();
            (new.bar, new.noise, new.hand) =
                (core::mem::take(&mut self.bar), core::mem::take(&mut self.noise), self.hand);
            *self = new;
            return true;
        }
        false
    }
}
impl Toy for Timing {
    fn group(&self) -> u16 {
        art::NOTE
    }
    fn also(&self) -> &'static [u16] {
        kit::ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        self.hand.step(i);
        let mut draw = core::mem::take(&mut self.fresh);
        draw |= self.follow(m, out) | self.loaded(m) | self.inner(m);
        if let Some(answer) = self.may.as_ref().and_then(|a| a.take()) {
            (self.may, self.locked, draw) = (None, answer.is_err(), true);
        }
        if let Some((_, ms)) = &mut self.said {
            *ms = ms.saturating_sub(i.dt);
            if *ms == 0 {
                (self.said, draw) = (None, true);
            }
        }
        if self.sheet.is_some() {
            draw |= self.on_sheet(m, i, out) | self.bar.waits(m) | self.press.moves(m.dt);
        } else if self.after.is_some() {
            draw |= self.bar.waits(m);
        } else {
            draw |= self.bar.step(m, &self.hand, out);
            draw |= if self.writer.is_some() { self.on_text(m, i, out) } else { self.on_board(m, i, out) };
        }
        if self.writer.as_ref().is_some_and(|w| w.editor.changes() != self.taken) {
            self.calm += i.dt;
            if self.calm > 3000 {
                self.calm = 0;
                self.take_text();
            }
        }
        if let Some(mut k) = self.keep.take() {
            let before = k.form.set;
            draw |= k.step(i.dt, out, || self.whole());
            if before != k.form.set {
                self.said = Some((Pair("UTF-8로 저장함", "Saved as UTF-8"), SAID));
            }
            if self.after.is_some() && !k.is_leaving() {
                // it could not be saved: that is said first
                self.after = None;
            }
            self.keep = Some(k);
        }
        draw |= self.moves(m);
        let blink = (i.now / 500) as u32;
        draw | (self.writer.is_some() && core::mem::replace(&mut self.blink, blink) != blink)
    }
    fn rest(&self) -> u32 {
        if matches!(self.state, State::Here) && self.writer.is_none() {
            16
        } else {
            self.bar.rest().min(100)
        }
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.above(&mut Pen::new(m, l, t));
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.beneath(&mut Pen::new(m, l, t));
    }
    fn back(&self) -> bool {
        self.after == Some(After::Close) && self.keep.as_ref().is_none_or(|k| k.is_gone())
    }
    fn leave(&mut self, _: &mut Vec<Intent>) {
        if let State::Reading(a) = &self.state {
            a.stop();
        }
    }
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        // what is written at the moment is not lost either
        self.take_text();
        if let Some(mut k) = self.keep.take() {
            k.now();
            k.step(0, out, || self.whole());
            self.keep = Some(k);
        }
    }
    fn unsaved(&self) -> bool {
        self.keep.as_ref().is_some_and(|k| k.unsaved())
            || self.writer.as_ref().is_some_and(|w| w.editor.changes() != self.taken)
    }
    fn wants(&mut self) -> Option<Want> {
        self.want.take()
    }
    fn given(&mut self, g: Given) {
        self.fresh = true;
        if !core::mem::take(&mut self.asks) {
            return;
        }
        match g {
            Given::Songs(all) if !all.is_empty() => self.chosen = all.first().copied(),
            _ if matches!(self.state, State::None) => self.after = Some(After::Close),
            _ => {}
        }
    }
    fn may_dim(&self) -> bool {
        // the song has to be heard to its end, and nobody touches anything between two lines
        self.writer.is_some() || self.raw.lines.is_empty()
    }
}
