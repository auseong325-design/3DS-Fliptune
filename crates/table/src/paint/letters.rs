// SPDX-License-Identifier: GPL-3.0-only
//! Writing on a drawing: a keyboard below, the words above on the sheet where they will stand. What is done becomes a loose piece.
use super::piece::Piece;
use crate::kit::{self, Board, Did, Editor, Hand, Noise, Press};
use alloc::{vec, vec::Vec};
use ft_draw::{Font, Rect, Type};
use ft_view::{scene::Moment, Input, Intent, Keys};

const FACES: [Font; 3] = [Font::Pen, Font::Title, Font::Bold];
const DONE: Rect = Rect::new(8.0, 14.0, 64.0, kit::HIGH);
const FACE: [Rect; 3] = [
    Rect::new(104.0, 14.0, 64.0, kit::HIGH),
    Rect::new(174.0, 14.0, 64.0, kit::HIGH),
    Rect::new(244.0, 14.0, 64.0, kit::HIGH),
];
/// Letters that fit on a drawing
const MOST: usize = 300;

#[derive(Clone, Copy, PartialEq)]
enum On {
    Done,
    Face(usize),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ends {
    /// The words stay as a loose piece, when there are any.
    Done,
    Gone,
}
pub struct Letters {
    editor: Editor,
    board: Board,
    press: Press<On>,
    face: kit::Chosen<usize>,
    which: usize,
    /// Where they begin on the sheet, and how wide that is from there
    at: (f32, f32),
    room: f32,
    color: u16,
    /// What was written and in which letters when it was made into points
    done: Option<(u32, usize)>,
    pub piece: Option<Piece>,
}
impl Letters {
    pub fn new(tongue: usize, which: usize, at: (f32, f32), room: f32, color: u16) -> Letters {
        let which = which.min(FACES.len() - 1);
        Letters {
            editor: Editor::new(MOST),
            board: Board::new(tongue),
            press: Press::default(),
            face: kit::Chosen::new(Some(which)),
            which,
            at,
            room,
            color,
            done: None,
            piece: None,
        }
    }
    pub fn which(&self) -> usize {
        self.which
    }
    pub fn step(
        &mut self,
        m: &Moment,
        i: &Input,
        hand: &Hand,
        noise: &mut Noise,
        out: &mut Vec<Intent>,
    ) -> (Option<Ends>, bool) {
        let before = self.editor.changes();
        let mut draw = self.board.step(m, i, hand, noise, out, &mut self.editor);
        let hit = |(x, y)| {
            let face = (0..3).find(|&i| FACE[i].has(x, y)).map(On::Face);
            face.or(DONE.has(x, y).then_some(On::Done))
        };
        let did = self.press.step(&hand.finger, hit);
        draw |= self.press.moves(m.dt) | self.face.moves(m.dt) | (did != Did::Nothing);
        let mut ends = None;
        match did {
            Did::Down(_) => noise.make(m, i, out, kit::Sound::Rubber),
            Did::Tap(On::Face(i)) => {
                self.which = i;
                self.face.set(Some(i));
            }
            Did::Tap(On::Done) => ends = Some(Ends::Done),
            _ => {}
        }
        let k = &hand.keys;
        if k.down.has(Keys::A) {
            ends = Some(Ends::Done);
        } else if k.down.has(Keys::B) {
            ends = Some(Ends::Gone);
        } else if k.again.has(Keys::LEFT | Keys::RIGHT) {
            self.editor.go(if k.again.has(Keys::LEFT) { kit::Way::Left } else { kit::Way::Right }, false);
            self.board.rest();
            draw = true;
        }
        (ends, draw | (before != self.editor.changes()))
    }
    /// The words as points. Only while drawing is it known how letters look; a rare letter comes a moment later.
    pub fn make(&mut self, t: &Type) {
        let now = Some((self.editor.changes(), self.which));
        if self.done == now {
            return;
        }
        let room = if FACES[self.which] == Font::Pen { self.room / 2.0 } else { self.room };
        let (w, h, soft) = points(t, FACES[self.which], self.editor.text(), room);
        self.done = if t.waits() { None } else { now };
        self.piece = (w > 0).then(|| {
            let mut p = Piece::soft(w, h, soft, self.color, self.at);
            // handwriting is fine: on a drawing it is written larger
            if FACES[self.which] == Font::Pen && p.larger(true) && p.larger(true) {
                p.at = self.at;
            }
            p
        });
    }
    pub fn draw(&self, p: &mut kit::Pen) {
        self.board.draw(p);
        // tr: key: puts the letters down on the drawing
        let done = p.tr("놓기", "Place");
        kit::button(p, DONE, done, self.press.feel(On::Done));
        let names = [
            p.tr("손글씨", "Hand"), // tr: kind of letters: handwriting
            p.tr("인쇄", "Print"),  // tr: kind of letters: printed
            p.tr("굵게", "Bold"),
        ];
        for (i, name) in names.into_iter().enumerate() {
            kit::button_with(p, FACE[i], name, self.press.feel(On::Face(i)), self.face.round(i));
        }
    }
}
/// A text as covered points: how wide, how high, 0 to 255 for each. Lines that are longer than `room` go on below.
pub(crate) fn points(t: &Type, f: Font, text: &str, room: f32) -> (usize, usize, Vec<u8>) {
    let room = (room as i32).max(24);
    let mut lines: Vec<(usize, usize)> = Vec::new();
    for line in text.split('\n') {
        let from = line.as_ptr() as usize - text.as_ptr() as usize;
        let (mut begin, mut wide) = (from, 0);
        for (i, c) in line.char_indices() {
            let step = t.letter(f, c);
            if wide + step > room && begin < from + i {
                lines.push((begin, from + i));
                (begin, wide) = (from + i, 0);
            }
            wide += step;
        }
        lines.push((begin, from + line.len()));
    }
    if text.trim().is_empty() {
        return (0, 0, Vec::new());
    }
    let high = t.line(f).0.max(1) as usize;
    lines.truncate((super::canvas::MOST.1 / high).max(1));
    let wide = lines.iter().map(|l| t.width(f, &text[l.0..l.1])).max().unwrap_or(0);
    // marks and flourishes reach a little over the end
    let (w, h) = ((wide + 6).clamp(1, room + 32) as usize, lines.len() * high + 4);
    let mut soft = vec![0u8; w * h];
    for (n, l) in lines.iter().enumerate() {
        let line = &text[l.0..l.1];
        // what is read from the right begins there
        let aside = if ft_text::turn::from_right(line) { wide - t.width(f, line) } else { 0 };
        let (mut x, y) = (2 + aside, (n * high) as i32 + 1);
        for c in ft_text::turn::seen(line).chars() {
            x += t.soft(f, c, |i, j, v| {
                let (i, j) = (x + i, y + j);
                if (0..w as i32).contains(&i) && (0..h as i32).contains(&j) {
                    let p = &mut soft[j as usize * w + i as usize];
                    *p = v.max(*p);
                }
            });
        }
    }
    (w, h, soft)
}
