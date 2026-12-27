// SPDX-License-Identifier: GPL-3.0-only
//! A page that shows the whole stationery, leaf after leaf (R goes on): for the pictures of `examples/kit.rs` and for
//! `tests/kit.rs`.
use ft_base::Date;
use ft_draw::{Align, Font, List, Rect, Type};
use ft_table::{art, kit, work};
use ft_view::{scene::Moment, toy::Toy, Input, Intent, Keys};

pub struct Samples {
    pub leaf: usize,
    pub editor: kit::Editor,
    pub writing: kit::Writing,
    pub keep: work::Keeper,
    fresh: bool,
    hand: kit::Hand,
    bar: kit::Bar,
    tray: kit::Tray,
    press: kit::Press<usize>,
    chosen: kit::Chosen<usize>,
    board: kit::Board,
    noise: kit::Noise,
    sheet: Option<kit::Sheet>,
    /// The sheet with everything that can be on one
    full: bool,
    gap: usize,
}
pub const BUTTONS: [Rect; 4] = [
    Rect::new(16.0, 172.0, 48.0, kit::HIGH),
    Rect::new(70.0, 172.0, 64.0, kit::HIGH),
    Rect::new(140.0, 172.0, 88.0, kit::HIGH),
    Rect::new(234.0, 172.0, 64.0, kit::HIGH),
];
/// The leaves
pub const NOTE: usize = 0;
pub const LETTERS: usize = 1;
pub const PHONE: usize = 2;
pub const PAPER: usize = 3;
pub const THINGS: usize = 4;
pub const SQUARES: usize = 5;
pub const LEAVES: usize = 6;

impl Samples {
    pub fn new(korean: bool) -> Samples {
        let mut editor = kit::Editor::new(4000);
        editor.set(if korean {
            "장 볼 것\n[x] 우유 두 개\n[ ] 식빵, 귤 한 봉지\n[ ] AA 건전지 4개\n\n버스에서 들은 노래 제목 찾기. 비 오는 날에 나온 것 같은데 가사가 잘 기억나지 않는다."
        } else {
            "To buy\n[x] two bottles of milk\n[ ] bread, a bag of tangerines\n[ ] batteries (AA) x4\n\nFind the song from the bus. It came out on a rainy day, I think, but I do not remember the words."
        });
        Samples {
            leaf: 0,
            editor,
            writing: kit::Writing::lines(Rect::new(52.0, 30.0, 296.0, 180.0), Font::Body, 18.0),
            keep: work::Keeper::new(ft_drawer::store::Kind::Memo, "txt"),
            fresh: true,
            hand: Default::default(),
            bar: Default::default(),
            tray: Default::default(),
            press: Default::default(),
            chosen: kit::Chosen::new(Some(1)),
            board: kit::Board::new(!korean as usize),
            noise: Default::default(),
            sheet: None,
            full: false,
            gap: 1,
        }
    }
    fn choices(&self, korean: bool) -> Vec<kit::Choice> {
        if self.full {
            let names = if korean {
                "되돌리기,찾기,종이,사진 붙이기,휴대폰 글쇠,QR로 보기,노래에 맞춰 처음부터 끝까지 넘기기,정보,복사,버리기"
            } else {
                "Undo,Find,Paper,Stick a photo on it,Telephone keys,Show as a QR code,Turn the pages from the beginning to the end,About,Copy,Throw away"
            };
            let value = if korean { "원고지" } else { "squares" };
            let all = names.split(',').enumerate();
            return all.map(|(i, n)| kit::Choice::new(n).value(if i == 2 { value } else { "" }).on(i == 4)).collect();
        }
        let (names, gaps) = if korean {
            (["새로 쓰기", "찾기", "줄 간격", "글자", "버리기"], ["좁게", "보통", "넓게"])
        } else {
            (["New", "Find", "Line spacing", "Letters", "Throw away"], ["narrow", "normal", "wide"])
        };
        let value = |i: usize| ["", "", gaps[self.gap], "14", ""][i];
        (0..5).map(|i| kit::Choice::new(names[i]).value(value(i)).off(i == 1)).collect()
    }
    fn writes(&self) -> bool {
        matches!(self.leaf, LETTERS | PHONE)
    }
    fn note(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        // an eraser comes up again also under the sheet
        let rises = self.press.moves(m.dt) | self.chosen.moves(m.dt);
        if let Some(s) = &mut self.sheet {
            match s.step(m.dt, &self.hand) {
                kit::Picked::One(2) => {
                    self.gap = (self.gap + 1) % 3;
                    self.noise.make(m, i, out, kit::Sound::Pencil);
                }
                kit::Picked::One(_) => self.noise.make(m, i, out, kit::Sound::Pencil),
                kit::Picked::Gone => {
                    self.sheet = None;
                    return true;
                }
                kit::Picked::Nothing => {}
            }
            return rises | self.bar.waits(m) | self.sheet.as_ref().is_some_and(|s| s.moves());
        }
        match self.press.step(&self.hand.finger, |(x, y)| BUTTONS.iter().position(|r| r.has(x, y))) {
            kit::Did::Down(_) => self.noise.make(m, i, out, kit::Sound::Rubber),
            kit::Did::Tap(n @ (0 | 3)) => {
                self.full = n == 0;
                self.sheet = Some(kit::Sheet::new(BUTTONS[n], self.choices(m.model.words().korean)));
                self.noise.make(m, i, out, kit::Sound::Clip);
            }
            kit::Did::Tap(n) => {
                if self.chosen.set(Some(n)) {
                    self.noise.make(m, i, out, kit::Sound::Pencil);
                }
            }
            _ => {}
        }
        rises | self.press.moves(0.0) | self.chosen.moves(0.0) | self.bar.step(m, &self.hand, out)
    }
    fn write(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        self.board.kind = if self.leaf == LETTERS { kit::BoardKind::Letters } else { kit::BoardKind::Phone };
        let was = self.editor.changes();
        let mut draw = self.board.step(m, i, &self.hand, &mut self.noise, out, &mut self.editor);
        let k = self.hand.keys;
        for (key, way) in [
            (Keys::LEFT, kit::Way::Left),
            (Keys::RIGHT, kit::Way::Right),
            (Keys::UP, kit::Way::Up),
            (Keys::DOWN, kit::Way::Down),
        ] {
            if k.again.has(key) {
                self.editor.go(way, k.held.has(Keys::Y));
                self.board.rest();
                draw = true;
            }
        }
        if k.down.has(Keys::X) {
            draw |= self.editor.undo();
        }
        if self.editor.changes() != was {
            self.keep.touched();
            draw = true;
        }
        draw | self.bar.step(m, &self.hand, out)
    }
    /// The text lies on the lower screen, and the pen is on it.
    fn read(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let was = self.editor.changes();
        let draw = self.writing.touch(&mut self.editor, &self.hand.finger, i.now);
        if self.editor.changes() != was {
            self.noise.make(m, i, out, kit::Sound::Pencil);
            self.keep.touched();
        }
        draw | self.writing.moves(m.dt) | self.bar.step(m, &self.hand, out)
    }
    fn page(&mut self, p: &mut kit::Pen, page: Rect, cursor: bool) {
        self.writing.font = if self.leaf == SQUARES { Font::Body } else { p.font() };
        let (ruling, from) = self.writing.ruling(page);
        kit::paper(p, page, kit::Stock::Cream, ruling, from);
        kit::date_stamp(p, (page.x + page.w - 50.0, page.y + 11.0), &TODAY, -0.03, 5);
        self.writing.fit(p, &mut self.editor);
        self.writing.draw(p, &self.editor, kit::INK, cursor);
    }
    fn album(&mut self, p: &mut kit::Pen) {
        let page = Rect::new(16.0, 16.0, 208.0, 156.0);
        let mut w = kit::Writing::squares(Rect::new(24.0, 28.0, 192.0, 140.0), Font::Body, 16.0);
        let (ruling, from) = w.ruling(page);
        kit::paper(p, page, kit::Stock::White, ruling, from);
        let mut e = kit::Editor::new(1000);
        e.set("[x] 우유\n[ ] 귤 2kg\n\n아침 7시 30분에 일어났다. 비가 와서 버스를 탔다.");
        w.fit(p, &mut e);
        w.draw(p, &e, kit::INK, false);
        let on = kit::askew(p, (300.0, 80.0), (140.0, 96.0), 0.08, kit::Stock::Kraft, kit::Ruling::Plain, 0.0);
        let name = p.tr("여름 끝의 버스", "Last bus of summer");
        p.hand(on.at(-58.0, -26.0), 0.08, 116.0, kit::INK, name);
        let name = p.tr("등대지기 1부에서 12부까지", "The Lighthouse Keeper, parts 1 to 12");
        p.hand(on.at(-58.0, 6.0), 0.08, 116.0, kit::BLUE, name);
        kit::tape(p, on.at(0.0, -48.0), 0.05, 0);
        kit::askew(p, (292.0, 176.0), (150.0, 90.0), -0.05, kit::Stock::Black, kit::Ruling::Plain, 0.0);
        let photo = Rect::new(236.0, 146.0, 108.0, 62.0);
        kit::sheet_of(p, photo, kit::Stock::White, kit::Ruling::Plain, 0.0);
        p.l.rect(photo.inset(4.0), kit::BLUE, 0.0);
        kit::corners(p, photo);
        kit::date_stamp(p, (176.0, 159.0), &TODAY, 0.06, 9);
        kit::tape(p, (24.0, 20.0), -0.7, 1);
        kit::tape(p, (216.0, 18.0), 0.7, 2);
    }
}
const TODAY: Date = Date { year: 2025, month: 12, day: 25, hour: 0, min: 0, sec: 0 };
/// The page of the lower screen on which the pen writes
const LOW: Rect = Rect::new(6.0, 6.0, 308.0, 194.0);

impl Toy for Samples {
    fn group(&self) -> u16 {
        art::TABLE
    }
    fn also(&self) -> &'static [u16] {
        kit::ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        self.hand.step(i);
        let mut draw = core::mem::take(&mut self.fresh);
        if self.hand.keys.down.has(Keys::R) {
            (self.leaf, self.sheet, draw) = ((self.leaf + 1) % LEAVES, None, true);
            let paper = matches!(self.leaf, PAPER | SQUARES);
            (self.writing.at.x, self.writing.at.y) = if paper { (16.0, 24.0) } else { (52.0, 30.0) };
            let squares = kit::Writing::squares(Rect::new(16.0, 26.0, 288.0, 160.0), Font::Body, 16.0);
            if self.leaf == SQUARES {
                self.writing = squares;
            } else if self.leaf == NOTE {
                self.writing = kit::Writing::lines(Rect::new(52.0, 30.0, 296.0, 180.0), Font::Body, 18.0);
            }
        }
        draw |= match self.leaf {
            NOTE => self.note(m, i, out),
            LETTERS | PHONE => self.write(m, i, out),
            PAPER | SQUARES => self.read(m, i, out),
            _ => self.tray.step(m, &self.hand),
        };
        let text = &self.editor;
        draw | self.keep.step(i.dt, out, || (Box::new(text.text().as_bytes().to_vec()), None))
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut kit::Pen::new(m, l, t);
        kit::mat(p, kit::Side::Top);
        match self.leaf {
            NOTE | LETTERS | PHONE => self.page(p, Rect::new(36.0, 10.0, 328.0, 216.0), self.writes()),
            _ => self.album(p),
        }
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut kit::Pen::new(m, l, t);
        kit::mat(p, kit::Side::Bottom);
        match self.leaf {
            NOTE => {
                kit::paper(p, Rect::new(16.0, 40.0, 288.0, 120.0), kit::Stock::White, kit::Ruling::Grid(12.0), 12.0);
                kit::label(p, (110.0, 24.0), 280.0, p.tr("빈자리", "An evening walk"), -0.02);
                let names = if p.words.korean {
                    ["새로", "그림", "가사 맞추기", "더"]
                } else {
                    ["New", "Draw", "Fit lyrics", "More"]
                };
                for (i, r) in BUTTONS.into_iter().enumerate() {
                    kit::button_with(p, r, names[i], self.press.feel(i), self.chosen.round(i));
                }
                self.bar.draw(p);
                if let Some(s) = &mut self.sheet {
                    s.draw(p);
                }
            }
            LETTERS | PHONE => {
                let names =
                    if p.words.korean { ["", "날짜", "노래", "붙이기"] } else { ["", "Date", "Song", "Stick"] };
                let y = if self.leaf == LETTERS { 14.0 } else { 5.0 };
                for (i, n) in names.into_iter().enumerate() {
                    let off = i == 3 && self.leaf == PHONE;
                    let at = Rect::new(8.0 + 78.0 * i as f32, y, 64.0, kit::HIGH);
                    if i == 0 {
                        kit::box_button(p, at, kit::Feel::default());
                    } else {
                        kit::button(p, at, n, kit::Feel { off, ..kit::Feel::default() });
                    }
                }
                self.board.draw(p);
                self.bar.draw(p);
            }
            PAPER | SQUARES => {
                self.page(p, LOW, true);
                self.bar.draw(p);
            }
            _ => {
                kit::paper(p, Rect::new(10.0, 8.0, 300.0, 184.0), kit::Stock::Cream, kit::Ruling::Plain, 0.0);
                for i in 0..6 {
                    let r = Rect::new(20.0 + (i % 3) as f32 * 94.0, 20.0 + (i / 3) as f32 * 40.0, 82.0, 22.0);
                    p.t.label(p.l, Font::Body, r, Align::Middle, kit::INK, p.tr("여름 바다", "Seaside"));
                    kit::circle(p, r, i, 1.0);
                }
                kit::circle(p, Rect::new(30.0, 108.0, 70.0, 70.0), 0, 1.0);
                kit::circle(p, Rect::new(120.0, 108.0, 20.0, 20.0), 1, 1.0);
                kit::circle(p, Rect::new(160.0, 108.0, 130.0, 70.0), 4, 1.0);
                self.tray.draw(p);
            }
        }
    }
    fn back(&self) -> bool {
        self.bar.back || self.tray.back
    }
    fn leave(&mut self, _: &mut Vec<Intent>) {}
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        let text = &self.editor;
        self.keep.now();
        self.keep.step(0, out, || (Box::new(text.text().as_bytes().to_vec()), None));
    }
    fn unsaved(&self) -> bool {
        self.keep.unsaved()
    }
}
