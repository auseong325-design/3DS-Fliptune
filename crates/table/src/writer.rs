// SPDX-License-Identifier: GPL-3.0-only
//! Somebody writes a text: the keys on the lower screen, by the pen or with the circle pad and A, and the cursor with the cross.
use crate::kit::{self, Board, BoardKind, Editor, Hand, Keys, Noise, Pen, Way, Writing};
use alloc::vec::Vec;
use ft_draw::{Font, Rect, Rgba};
use ft_view::{scene::Moment, Input, Intent};

/// The pad goes from key to key: milliseconds until the second one, and between those after it
const PAD: (u32, u32) = (280, 110);
/// How far it has to be pushed
const PUSHED: f32 = 0.55;
/// The pencil round a key that was chosen without the pen
const ROUND_KEY: Rgba = Rgba::hex(0xFFDF8A);

pub struct Writer {
    pub editor: Editor,
    pub writing: Writing,
    pub board: Board,
    /// The key that the pad has gone to
    key: Option<Rect>,
    /// A presses it as a pen would.
    presses: Hand,
    pushed: u32,
}
impl Writer {
    pub fn new(tongue: usize, limit: usize) -> Writer {
        Writer {
            editor: Editor::new(limit),
            writing: Writing::lines(Rect::new(0.0, 0.0, 280.0, 180.0), Font::Body, 18.0),
            board: Board::new(tongue),
            key: None,
            presses: Hand::default(),
            pushed: 0,
        }
    }
    /// The keys, the pad and A: a new line without a key, or the key. True when something has to be drawn again.
    pub fn keys(&mut self, m: &Moment, i: &Input, hand: &Hand, noise: &mut Noise, out: &mut Vec<Intent>) -> bool {
        let before = (self.editor.changes(), self.editor.at(), self.key);
        if i.touch.is_some() {
            self.key = None;
        }
        self.pad(i);
        let a = i.keys.has(Keys::A);
        let pen = self.key.filter(|_| a).map(|r| r.middle());
        self.presses.step(&Input { touch: pen, ..*i });
        let hand_of = if self.key.is_some() && i.touch.is_none() { &self.presses } else { hand };
        let mut draw = self.board.step(m, i, hand_of, noise, out, &mut self.editor);
        if self.key.is_none() && hand.keys.down.has(Keys::A) {
            self.editor.enter();
        }
        draw |= self.cross(hand, false);
        draw | (before != (self.editor.changes(), self.editor.at(), self.key))
    }
    /// The cross moves the cursor, and marks what it goes over.
    pub fn cross(&mut self, hand: &Hand, mark: bool) -> bool {
        let way = |k| hand.keys.again.has(k);
        let ways = [(Keys::LEFT, Way::Left), (Keys::RIGHT, Way::Right), (Keys::UP, Way::Up), (Keys::DOWN, Way::Down)];
        let Some((_, way)) = ways.into_iter().find(|w| way(w.0)) else { return false };
        self.editor.go(way, mark);
        self.board.rest();
        true
    }
    fn pad(&mut self, i: &Input) {
        let (x, y) = i.pad;
        if x.abs().max(y.abs()) < PUSHED {
            self.pushed = 0;
            return;
        }
        let was = self.pushed;
        self.pushed += i.dt.max(1);
        let turns = |ms: u32| if ms <= PAD.0 { 0 } else { (ms - PAD.0) / PAD.1 + 1 };
        if was > 0 && turns(was) == turns(self.pushed) {
            return;
        }
        let keys = self.board.places();
        let Some(from) = self.key else {
            // in the middle of the plate, whatever keys there are
            let (mx, my) = self.board.plate().middle();
            let far = |r: &Rect| {
                let (x, y) = r.middle();
                (x - mx).abs() + (y - my).abs() * 2.0
            };
            self.key = keys.into_iter().min_by(|a, b| far(a).total_cmp(&far(b)));
            return;
        };
        let (fx, fy) = from.middle();
        // along the way that is pushed more; at the edge it goes on at the other side
        let (along, side) = if x.abs() > y.abs() { ((x.signum(), 0.0), 1.0) } else { ((0.0, -y.signum()), 0.35) };
        let cost = |r: &Rect| {
            let (dx, dy) = (r.middle().0 - fx, r.middle().1 - fy);
            let (on, off) = if along.0 != 0.0 { (dx * along.0, dy.abs()) } else { (dy * along.1, dx.abs()) };
            let round = if along.0 != 0.0 { 330.0 } else { 220.0 };
            let on = if on > 6.0 { on } else { on + round };
            // sideways it stays in its row
            on + off * if side == 1.0 { 40.0 } else { side }
        };
        self.key = keys.into_iter().filter(|r| *r != from).min_by(|a, b| cost(a).total_cmp(&cost(b)));
    }
    /// The keyboards change places.
    pub fn set_kind(&mut self, kind: BoardKind) {
        self.board.kind = kind;
        self.key = None;
    }
    pub fn moves(&mut self, dt: f32) -> bool {
        self.board.moves(dt) | self.writing.moves(dt)
    }
    pub fn draw_keys(&self, p: &mut Pen) {
        self.board.draw(p);
        if let Some(r) = self.key {
            kit::circle_with(p, r.inset(1.0), 2, 1.0, ROUND_KEY);
        }
    }
}
