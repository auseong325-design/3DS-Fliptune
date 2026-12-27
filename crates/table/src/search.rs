// SPDX-License-Identifier: GPL-3.0-only
//! The magnifying glass: finds what was made by the song that was heard, by what is written in it, by day and
//! month (`2025.12`, `12월`), by first letters (`ㅇㄹㄲㅇ`), and by its kind, which is circled on the slip. The answers lie above
//! while somebody types; X or the return key lays them out below.
use crate::{
    art,
    browse::{self, Browse, News},
    heap,
    kit::{self, Bar, Board, Editor, Hand, Keys, Pen, Press, Ruling, Side, Sound, Stock},
    made::{self, Came, Everything},
    spread::Month,
    work::{self, Asked},
};
use alloc::{
    boxed::Box,
    collections::{BTreeMap, VecDeque},
    format,
    string::String,
    sync::Arc,
    vec::Vec,
};
use ft_base::{Date, Res};
use ft_draw::{Align, Font, List, Rect, Type, Upload};
use ft_drawer::store::{Kind, Note, Place};
use ft_text::{fold::fold, search::Query};
use ft_view::{
    model::Model,
    scene::Moment,
    toy::{Given, Toy, Want},
    words::{Pair, ENGLISH},
    Input, Intent,
};

pub fn new() -> Box<dyn Toy> {
    Box::new(Search {
        hand: Hand::default(),
        bar: Bar::default(),
        press: Press::default(),
        board: None,
        editor: Editor::new(120),
        kind: None,
        all: Everything::default(),
        words: BTreeMap::new(),
        unread: VecDeque::new(),
        reading: None,
        look: Browse::new(204.0),
        laid: false,
        asked: (u32::MAX, None),
        stale: 0,
        blink: 0,
        ends: row([0.0; KINDS.len()]).0,
        fresh: true,
        back: false,
    })
}
/// The slip over the keys: a line for the words, a line with the kinds
const SLIP: Rect = Rect::new(5.0, 3.0, 310.0, 54.0);
const KINDS: [(Kind, Pair); 7] = [
    (Kind::Memo, Pair("메모", "Note")),
    // tr: a sticky note; very short
    (Kind::Sticky, Pair("쪽지", "Sticky")),
    // tr: a drawing; very short
    (Kind::Paint, Pair("그림", "Draw")),
    (Kind::Diary, Pair("일기", "Diary")),
    // tr: a flip book; very short
    (Kind::Flip, Pair("플립북", "Flip")),
    (Kind::Voice, Pair("음성", "Voice")),
    (Kind::Photo, Pair("사진", "Photo")),
];
/// All kinds together, from `SLIP.x + 4`. `tools/words.py` keeps them short enough for `GAP` between them.
const WIDE: f32 = 301.0;
/// There is always so much between two of them.
const GAP: f32 = 6.0;
/// Where the place of each name ends, and the smallest gap between two names: places of one width, or for long names each as wide
/// as it needs
fn row(wide: [f32; KINDS.len()]) -> ([f32; KINDS.len()], f32) {
    const N: f32 = KINDS.len() as f32;
    let even = wide.windows(2).map(|w| (2.0 * WIDE / N - w[0] - w[1]) / 2.0).fold(f32::INFINITY, f32::min);
    if even >= GAP + 2.0 {
        return (core::array::from_fn(|k| (k + 1) as f32 * WIDE / N), even);
    }
    let (gap, mut end) = ((WIDE - wide.iter().sum::<f32>()) / N, 0.0);
    let ends = wide.map(|w| {
        end += w + gap;
        end
    });
    (ends, gap)
}
/// So much of a text is searched.
const TEXT: usize = 4 << 10;

/// What a thing can be found by, folded: its song, the artist, its day, what is written in it
type Words = [String; 4];
struct Search {
    hand: Hand,
    bar: Bar,
    press: Press<usize>,
    board: Option<Board>,
    editor: Editor,
    /// Only things of this kind
    kind: Option<usize>,
    all: Everything,
    words: BTreeMap<u32, Words>,
    /// Texts that have not been looked into, the newest first
    unread: VecDeque<Arc<Note>>,
    reading: Option<(u32, Asked<Res<String>>)>,
    look: Browse,
    /// The answers lie on the lower screen in place of the keys.
    laid: bool,
    /// What the answers belong to
    asked: (u32, Option<usize>),
    /// Milliseconds until answers are looked for again because more is known
    stale: u32,
    blink: u32,
    /// Where the name of each kind ends: short names give room to long ones
    ends: [f32; KINDS.len()],
    fresh: bool,
    back: bool,
}
fn kind_at((x, y): (f32, f32), ends: &[f32]) -> Option<usize> {
    let x = x - SLIP.x - 4.0;
    ends.iter().position(|&end| x < end).filter(|_| (28.0..58.0).contains(&y) && x >= 0.0)
}
/// What somebody may call a day: as the screens write it, its month alone, and the month in English
fn spoken(w: &ft_view::words::Words, d: &Date) -> String {
    let i = (d.month.clamp(1, 12) - 1) as usize;
    [&w.day(d), w.months[i], w.months_short[i], ENGLISH.months[i]].join(" ")
}
impl Search {
    /// Reads on, month by month, then what is written in the texts.
    fn read(&mut self, w: &'static ft_view::words::Words, ms: u32, out: &mut Vec<Intent>) {
        let came = match self.all.step(ms, 0, out) {
            Some(Came::Month(i)) => i..i + 1,
            Some(Came::Names) => 0..self.all.months.len(),
            _ => 0..0,
        };
        if !came.is_empty() {
            for n in self.all.months[came].iter().flat_map(|m| m.notes.iter().flatten()) {
                let day = format!(
                    "{0:04}.{1:02}.{2:02} {0:04}.{1} {1}.{2} {0}년 {1}월 {2}일 {3}",
                    n.date.year,
                    n.date.month,
                    n.date.day,
                    spoken(w, &n.date)
                );
                // what was written in it counts until it is read again
                let text = self.words.remove(&made::id(n)).map(|[.., text]| text).unwrap_or_default();
                let words = [fold(&n.song.title), fold(&n.song.artist), fold(&day), text];
                self.words.insert(made::id(n), words);
                if matches!(n.kind, Kind::Memo | Kind::Diary) {
                    self.unread.retain(|u| u != n);
                    self.unread.push_back(n.clone());
                }
            }
            // the first ones at once, the rest not with every month
            let ms = if self.look.spread.count() < 15 { 1 } else { 300 };
            self.stale = if self.stale == 0 { ms } else { self.stale.min(ms) };
        }
        if let Some((id, answer)) = self.reading.as_ref().and_then(|(id, a)| a.take().map(|a| (*id, a))) {
            self.reading = None;
            if let (Ok(text), Some(w)) = (answer, self.words.get_mut(&id)) {
                w[3] = fold(&text);
                self.stale = if self.stale == 0 { 300 } else { self.stale };
            }
        }
        // what there is and what it looks like comes before what is written in it
        if self.reading.is_none() && self.all.whole() && !self.look.spread.small().busy() {
            if let Some(n) = self.unread.pop_front() {
                let path = match n.second().filter(|_| n.kind == Kind::Diary) {
                    Some(text) => format!(
                        "{}/{text}",
                        if n.place == Place::Dsi { ft_drawer::store::DSI } else { ft_drawer::store::ROOT }
                    ),
                    None => n.path(),
                };
                let ask = move |c: &dyn ft_base::Files, _: &work::Bench| work::beginning(&mut *c.open(&path)?, TEXT);
                self.reading = Some((made::id(&n), work::read(out, ask)));
            }
        }
    }
    /// Everything has been looked into.
    fn done(&self) -> bool {
        self.all.done() && self.unread.is_empty() && self.reading.is_none()
    }
    /// True when there are other answers.
    fn find(&mut self, ms: u32) -> bool {
        let now = (self.editor.changes(), self.kind);
        let due = self.stale > 0 && self.stale <= ms;
        self.stale = self.stale.saturating_sub(ms);
        if self.asked == now && !due {
            return false;
        }
        self.asked = now;
        let query = Query::new(self.editor.text());
        let fits = |n: &&Arc<Note>| {
            self.kind.is_none_or(|k| KINDS[k].0 == n.kind)
                && (query.is_empty()
                    || self.words.get(&made::id(n)).is_some_and(|w| {
                        query.rank_any(&[w[0].as_str(), w[1].as_str(), w[2].as_str(), w[3].as_str()]).is_some()
                    }))
        };
        let months = self.all.months.iter().filter_map(|m| {
            let notes: Vec<_> = m.notes.iter().flatten().filter(fits).cloned().collect();
            (!notes.is_empty()).then(|| Month { name: m.name.clone(), notes: Some(notes) })
        });
        self.look.spread.set(months.collect());
        true
    }
    fn typing(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let board = self.board.get_or_insert_with(|| Board::new(kit::tongue(m)));
        let mut draw = board.step(m, i, &self.hand, &mut self.look.noise, out, &mut self.editor);
        // the return key: one line is enough
        if self.editor.text().contains('\n') {
            let line = self.editor.text().replace('\n', "");
            self.editor.set(&line);
            self.lay(m, i, out);
        }
        let ends = self.ends;
        // the first kind lies where a line begins
        let right = m.model.words().tongue.from_right();
        let across = |(x, y): (f32, f32)| (if right { 2.0 * SLIP.x + SLIP.w - x } else { x }, y);
        match self.press.step(&self.hand.finger, |at| kind_at(across(at), &ends)) {
            kit::Did::Down(_) => self.look.noise.make(m, i, out, Sound::Pencil),
            kit::Did::Tap(k) => self.kind = (self.kind != Some(k)).then_some(k),
            _ => {}
        }
        if self.hand.keys.down.has(Keys::Y) {
            self.kind = match self.kind {
                None => Some(0),
                Some(k) => Some(k + 1).filter(|&k| k < KINDS.len()),
            };
            self.look.noise.make(m, i, out, Sound::Pencil);
        }
        draw |= self.press.moves(m.dt);
        let blink = (i.now / 500) as u32;
        draw | (core::mem::replace(&mut self.blink, blink) != blink)
    }
    /// Keys away, answers out, or the other way round
    fn lay(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        if self.laid || self.look.spread.count() > 0 {
            self.laid = !self.laid;
            self.look.noise.make(m, i, out, Sound::Paper);
        }
    }
    fn slip(&mut self, p: &mut Pen) {
        kit::paper(p, SLIP, Stock::White, Ruling::Lines(27.0), 27.0);
        let f = Font::Title;
        p.turn(2.0 * SLIP.x + SLIP.w);
        // the end of what is typed is seen
        let at = Rect { x: SLIP.x + 9.0, w: SLIP.w - 24.0, ..SLIP };
        let typed = ft_view::build::typed(p.t, f, at, self.editor.text(), false);
        p.t.draw(p.l, f, at.x, SLIP.y + 4.0, kit::INK, typed.text);
        if self.blink % 2 == 0 {
            p.l.rect(Rect::new(typed.caret(2.0, 1.0), SLIP.y + 5.0, 1.0, 18.0), kit::INK, 0.0);
        }
        let names = KINDS.map(|k| p.say(k.1));
        // all in one size
        let wide = |f| names.map(|n| p.t.width(f, n) as f32);
        let f = if row(wide(Font::Body)).1 >= GAP { Font::Body } else { Font::Small };
        let ((ends, gap), wide) = (row(wide(f)), wide(f));
        self.ends = ends;
        for (k, name) in names.into_iter().enumerate() {
            let from = if k == 0 { 0.0 } else { ends[k - 1] };
            let at = Rect::new(SLIP.x + 4.0 + from, SLIP.y + 29.0, ends[k] - from, 22.0);
            let ink = if self.kind.is_none_or(|c| c == k) { kit::INK } else { kit::FAINT };
            p.t.label(p.l, f, at, Align::Middle, ink, name);
            if self.kind == Some(k) {
                // the pencil goes about three points beyond this, and not over the names beside it
                let w = wide[k] + (2.0 * gap - 10.0).clamp(2.0, 12.0);
                kit::circle(p, Rect::new(at.x + (at.w - w) / 2.0, at.y + 1.0, w, 19.0), k as u32, 1.0);
            }
        }
        p.turn_back();
    }
}
impl Toy for Search {
    fn group(&self) -> u16 {
        art::THINGS
    }
    fn also(&self) -> &'static [u16] {
        kit::ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut draw = core::mem::take(&mut self.fresh);
        if draw {
            self.hand.ignore(i.now);
        }
        self.hand.step(i);
        let was = self.done();
        self.read(m.model.words(), i.dt, out);
        draw |= was != self.done();
        let busy = self.look.busy();
        if !self.laid {
            draw |= self.typing(m, i, out);
        }
        draw |= self.find(i.dt);
        let (news, moves) = self.look.step(m, i, &self.hand, self.laid, out);
        draw |= moves;
        match news {
            News::Thrown(n) => self.all.throw(n, out),
            News::Changed(n) => self.all.again(heap::month_of(&n)),
            News::Nothing => {}
        }
        if !busy {
            draw |= self.bar.step(m, &self.hand, out);
            let keys = self.hand.keys.down;
            if keys.has(Keys::X) || self.laid && keys.has(Keys::B) || self.laid && self.look.spread.count() == 0 {
                self.lay(m, i, out);
                draw = true;
            } else {
                self.back |= keys.has(Keys::B);
            }
            self.back |= core::mem::take(&mut self.bar.back);
        } else {
            draw |= self.bar.waits(m);
        }
        draw
    }
    fn rest(&self) -> u32 {
        self.bar.rest()
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        if self.laid {
            return self.look.top(p, false);
        }
        kit::mat(p, Side::Top);
        if self.look.spread.count() > 0 {
            self.look.spread.draw_above(p, self.kind.is_none() && self.editor.text().trim().is_empty());
        } else if self.all.failed.is_some() {
            let s = p.tr("카드를 읽을 수 없음", "Can't read the card");
            kit::label(p, (200.0, 120.0), 300.0, s, 0.0);
        } else {
            let s = if self.done() { p.tr("없음", "No matches") } else { p.tr("찾는 중", "Searching") };
            kit::label(p, (200.0, 120.0), 200.0, s, 0.0);
        }
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        kit::mat(p, Side::Bottom);
        if self.laid {
            p.l.clip(Some(browse::SHEET));
            self.look.spread.draw(p);
            p.l.clip(None);
        } else {
            self.slip(p);
            if let Some(b) = &mut self.board {
                b.draw(p);
            }
        }
        self.bar.draw(p);
        self.look.slip_over(p);
    }
    fn back(&self) -> bool {
        self.back
    }
    fn leave(&mut self, out: &mut Vec<Intent>) {
        self.reading.take().iter().for_each(|a| a.1.stop());
        self.all.leave(out);
        self.look.leave();
    }
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        self.look.uploads(out);
    }
    fn covers(&self, m: &dyn Model, out: &mut Vec<u32>) {
        self.look.covers(m, out);
    }
    fn wants(&mut self) -> Option<Want> {
        self.look.wants()
    }
    fn given(&mut self, _: Given) {
        self.look.given();
        self.fresh = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_of_the_kinds_keep_apart() {
        let begins = |ends: &[f32; 7], wide: &[f32; 7], k: usize| {
            let from = if k == 0 { 0.0 } else { ends[k - 1] };
            (from + ends[k] - wide[k]) / 2.0
        };
        for wide in [
            [20.0, 21.0, 23.0, 22.0, 20.0, 24.0, 25.0],
            // no two of them have the same length, and together they are as long as `tools/words.py` lets them be
            [59.0, 32.0, 29.0, 68.0, 18.0, 24.0, 29.0],
            [37.0; 7],
        ] {
            let (ends, gap) = row(wide);
            assert!(gap >= GAP, "{gap}");
            assert!((ends[6] - WIDE).abs() < 0.01 && begins(&ends, &wide, 0) >= 0.0);
            for k in 1..7 {
                let between = begins(&ends, &wide, k) - begins(&ends, &wide, k - 1) - wide[k - 1];
                assert!(between >= gap - 0.01, "{k}: {between}, not {gap}");
            }
        }
    }
}
