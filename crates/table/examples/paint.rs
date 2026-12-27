// SPDX-License-Identifier: GPL-3.0-only
//! The drawing pad with a drawing of a small town at the sea, in shots/paint/:
//!     cargo run --release -p ft-table --example paint [ko|en|ko-large-left|en-large] [name]
mod common;
use common::{Desk, Look};
use ft_base::Files;
use ft_view::{
    toy::{Given, Toy},
    Keys,
};

type Way = Vec<(f32, f32)>;
/// Tools by their place in the tray
const PENCIL: usize = 0;
const CRAYON: usize = 1;
const ERASER: usize = 2;
const BRUSH: usize = 3;
const MARKER: usize = 4;
const BUCKET: usize = 5;
const PASTEL: usize = 6;
const RULER: usize = 8;
const WORDS: usize = 9;
const STAMP: usize = 10;
const SCISSORS: usize = 11;

struct Artist {
    d: Desk,
    tool: usize,
    left: bool,
    /// How far the tray is pushed
    tray: f32,
}
impl Artist {
    fn new(d: Desk, look: &Look) -> Artist {
        Artist { d, tool: PENCIL, left: look.left, tray: 0.0 }
    }
    fn take(&mut self, tool: usize) {
        if tool == self.tool {
            return;
        }
        let to = (tool as f32 * 28.0 - 67.0).clamp(0.0, 17.0 * 28.0 - 162.0);
        while (to - self.tray).abs() > 1.0 {
            // the first points of a push are not counted by the hand
            let by = (to - self.tray).clamp(-140.0, 140.0);
            let from = if by > 0.0 { 190.0 } else { 40.0 };
            (0..=8).for_each(|i| _ = self.d.frame(Some((from - by * i as f32 / 8.0, 222.0)), Keys(0)));
            self.d.hold(from - by, 222.0, 160);
            self.d.wait(200);
            self.tray += by;
        }
        self.d.tap(34.0 + tool as f32 * 28.0 + 14.0 - self.tray, 224.0);
        self.tool = tool;
        // the shapes and the stamps open at once
        self.d.wait(150);
    }
    fn color(&mut self, n: usize) {
        self.d.press(Keys::X);
        self.d.wait(300);
        let (row, i) = (n / 12, n % 12);
        self.d.tap(24.0 + i as f32 * 24.6 + (1 - row) as f32 * 4.0, if row == 1 { 90.0 } else { 26.0 });
        self.d.wait(300);
    }
    fn width(&mut self, n: i32) {
        for _ in 0..n.abs() {
            self.d.press(if n > 0 { Keys::UP } else { Keys::DOWN });
        }
    }
    /// On the sheet of 256 x 192, which lies at 32, 4
    fn line(&mut self, way: &[(f32, f32)]) {
        // as fast as a hand goes
        for w in way.windows(2) {
            let n = ((w[1].0 - w[0].0).hypot(w[1].1 - w[0].1) / 9.0).ceil().max(1.0);
            for i in 0..n as usize {
                let k = i as f32 / n;
                let at = (w[0].0 + (w[1].0 - w[0].0) * k + 32.0, w[0].1 + (w[1].1 - w[0].1) * k + 4.0);
                self.d.frame(Some(at), Keys(0));
            }
        }
        let l = way[way.len() - 1];
        self.d.stroke(&[(l.0 + 32.0, l.1 + 4.0)], 16);
        self.d.wait(80);
    }
    /// To and fro, as a hand fills a place
    fn hatch(&mut self, x0: f32, x1: f32, y: impl Fn(f32) -> (f32, f32), step: f32) {
        let n = ((x1 - x0) / step) as usize;
        let way: Way = (0..=n)
            .map(|i| {
                let x = x0 + i as f32 * step;
                let (a, b) = y(x);
                (x, if i % 2 == 0 { a } else { b })
            })
            .collect();
        self.line(&way);
    }
    fn town(&mut self) {
        // sky, sea, sun
        self.take(PASTEL);
        self.color(7);
        for y in [10.0, 26.0, 42.0, 58.0] {
            self.line(&[(4.0, y), (90.0, y + 3.0), (170.0, y - 2.0), (252.0, y + 2.0)]);
        }
        self.color(19);
        for y in [104.0, 116.0, 128.0] {
            self.line(&[(4.0, y), (120.0, y + 1.0), (252.0, y - 1.0)]);
        }
        self.take(CRAYON);
        self.color(2);
        self.width(5);
        let sun: Way = (0..34)
            .map(|i| {
                let (a, r) = (i as f32 * 0.7, i as f32 * 0.5);
                (208.0 + r * a.cos(), 34.0 + r * a.sin())
            })
            .collect();
        self.line(&sun);
        // the hill and its houses
        self.color(21);
        self.hatch(0.0, 150.0, |x| (86.0 + (x - 60.0).abs() * 0.22, 142.0), 5.0);
        self.color(9);
        self.hatch(10.0, 256.0, |x| (150.0 - x * 0.03, 190.0), 6.0);
        self.take(MARKER);
        for (x, y, h, c) in [(30.0, 74.0, 34.0, 13), (62.0, 66.0, 40.0, 4), (96.0, 80.0, 30.0, 0)] {
            self.color(c);
            self.hatch(x, x + 24.0, |_| (y, y + h), 4.0);
        }
        self.take(BRUSH);
        self.color(18);
        for (x, y) in [(28.0, 74.0), (60.0, 66.0), (94.0, 80.0)] {
            self.line(&[(x - 2.0, y), (x + 14.0, y - 13.0), (x + 30.0, y)]);
        }
        self.take(PENCIL);
        self.color(12);
        for (x, y) in [(38.0, 86.0), (70.0, 80.0), (104.0, 92.0)] {
            self.line(&[(x, y), (x + 8.0, y), (x + 8.0, y + 9.0), (x, y + 9.0), (x, y)]);
        }
        self.line(&[(176.0, 112.0), (184.0, 120.0), (212.0, 120.0), (220.0, 111.0), (176.0, 112.0)]);
        self.line(&[(198.0, 110.0), (198.0, 84.0), (216.0, 106.0), (199.0, 107.0)]);
        for x in [150.0, 164.0, 232.0] {
            self.line(&[(x, 70.0), (x + 5.0, 65.0), (x + 9.0, 69.0), (x + 14.0, 64.0), (x + 19.0, 69.0)]);
        }
    }
    fn menu(&mut self, lines: usize) {
        if self.left {
            for _ in 0..40 {
                self.d.frame(None, Keys::X);
            }
            self.d.wait(32);
        } else {
            self.d.press(Keys::Y);
        }
        self.d.wait(250);
        for _ in 0..lines {
            self.d.press(Keys::DOWN);
        }
    }
    fn choose(&mut self, line: usize) {
        self.menu(line);
        self.d.press(Keys::A);
        self.d.wait(500);
    }
    /// In a note that came after another one
    fn next(&mut self, line: usize) {
        (0..line).for_each(|_| self.d.press(Keys::DOWN));
        self.d.press(Keys::A);
        self.d.wait(500);
    }
}

/// What the pen alone can do, and everything that can lie over a sheet
fn evening(look: &Look, open: &dyn Fn(Box<dyn Toy>) -> Desk) {
    let mut a = Artist::new(open(ft_table::page(ft_table::page::PAINT).unwrap()), look);
    a.town();
    a.d.hold(140.0, 60.0, 16);
    for i in 0..8 {
        a.d.frame(Some((140.0 + i as f32 * 5.0, 60.0 + (i % 3) as f32 * 4.0)), Keys(0));
    }
    a.d.shot("a-line");
    a.d.wait(500);
    a.d.strip("rests", 8, 60);
    a.d.wait(400);
    // the lens, carried over the sheet and put down
    let lens = [(304.0, 220.0), (290.0, 196.0), (250.0, 110.0)];
    a.d.hold(lens[0].0, lens[0].1, 64);
    lens.iter().for_each(|p| a.d.hold(p.0, p.1, 64));
    a.d.shot("a-lens");
    a.d.wait(400);
    a.d.hold(304.0, 220.0, 64);
    for i in 0..=10 {
        a.d.hold(304.0 - i as f32 * 14.0, 220.0 - i as f32 * 11.0, 32);
    }
    a.d.hold(164.0, 110.0, 300);
    a.d.shot("a-lens-near");
    a.d.wait(300);
    // the dish takes a colour of the sheet
    a.d.hold(242.0, 220.0, 64);
    for i in 0..=10 {
        a.d.hold(242.0 + i as f32 * 4.0, 220.0 - i as f32 * 14.0, 32);
    }
    a.d.hold(282.0, 80.0, 100);
    a.d.shot("a-dish");
    a.d.wait(300);
    for _ in 0..2 {
        a.d.tap(304.0, 220.0);
    }
    a.d.wait(500);
    a.choose(3);
    a.d.shot("a-grid-near");
    a.d.tap(304.0, 220.0);
    a.d.wait(500);
    a.d.shot("a-grid");
    a.choose(3);
    a.d.tap(211.0, 220.0);
    a.d.wait(300);
    a.d.shot("a-note");
    a.d.tap(20.0, 60.0);
    // a mirror, and lines along the ruler
    a.choose(2);
    a.take(MARKER);
    a.color(16);
    a.line(&[(20.0, 20.0), (60.0, 34.0), (40.0, 60.0)]);
    a.d.shot("a-mirror");
    a.choose(2);
    a.take(RULER);
    a.d.stroke(&[(60.0, 40.0), (200.0, 130.0)], 200);
    a.d.hold(80.0, 60.0, 64);
    a.d.hold(100.0, 70.0, 32);
    a.d.hold(120.0, 80.0, 64);
    a.d.shot("a-ruler");
    a.d.wait(200);
    // only one layer
    a.choose(1);
    a.next(2);
    a.d.shot("a-hidden");
    // colours are mixed, and crayons get shorter
    a.d.press(Keys::X);
    a.d.wait(300);
    for (n, to) in [(2, 0), (7, 0), (13, 1), (0, 1), (19, 2)] {
        let (row, i) = (n / 12, n % 12);
        let from = (24.0 + i as f32 * 24.6 + (1 - row) as f32 * 4.0, if row == 1 { 90.0 } else { 26.0 });
        a.d.stroke(&[from, (from.0, 120.0), (36.0 + to as f32 * 35.4, 178.0)], 100);
    }
    a.d.hold(24.0 + 7.0 * 24.6, 90.0, 50);
    a.d.hold(200.0, 120.0, 100);
    a.d.hold(180.0, 140.0, 100);
    a.d.shot("a-mixing");
    a.d.wait(300);
    a.d.tap(36.0, 178.0);
    // a GIF of it
    a.d.wait(300);
    a.choose(6);
    a.d.tap(140.0, 166.0);
    a.d.wait(500);
    a.d.shot("a-gif");
    a.d.wait(9000);
    a.d.shot("a-gif-done");
}
/// Every paper with the same few lines
fn papers(look: &Look, open: &dyn Fn(Box<dyn Toy>) -> Desk) {
    for (n, name) in ["white", "cream", "lines", "squares", "kraft", "black", "board"].into_iter().enumerate() {
        let mut a = Artist::new(open(ft_table::page(ft_table::page::PAINT).unwrap()), look);
        a.choose(0);
        a.next(n);
        for (tool, colour, y) in [(PENCIL, 11, 24.0), (CRAYON, 2, 52.0), (MARKER, 5, 84.0), (BRUSH, 7, 116.0)] {
            a.take(tool);
            a.color(colour);
            a.line(&[(20.0, y), (90.0, y + 12.0), (160.0, y - 6.0), (236.0, y + 8.0)]);
        }
        a.d.wait(1200);
        a.d.shot(&format!("p-{name}"));
    }
}
/// A photograph under the sheet and in the picture, a cover, stamps of one's own
fn photos(look: &Look, open: &dyn Fn(Box<dyn Toy>) -> Desk) {
    let mut a = Artist::new(open(ft_table::page(ft_table::page::PAINT).unwrap()), look);
    let photo = std::fs::read(common::root().join("tools/desk/drawer/3ds/Fliptune/Drawer/2026-12/1220-0947.png"));
    a.d.card.put("/photo.png", photo.unwrap());
    a.choose(4);
    a.d.shot("s-photo");
    a.next(0);
    a.d.page.given(Given::File("/photo.png".into()));
    a.d.wait(1500);
    a.line(&[(20.0, 24.0), (90.0, 36.0), (160.0, 18.0), (236.0, 30.0)]);
    a.d.wait(1200);
    a.d.shot("s-under");
    a.choose(4);
    a.next(1);
    a.d.page.given(Given::File("/photo.png".into()));
    a.d.wait(1500);
    a.d.shot("s-piece");
    // three stamps of it
    for n in 0..3 {
        a.d.press(Keys::Y);
        a.d.wait(300);
        a.d.press(Keys::DOWN);
        a.d.press(Keys::DOWN);
        a.d.press(Keys::A);
        a.d.wait(900);
        (n == 0).then(|| a.d.shot("s-kept"));
    }
    a.d.press(Keys::A);
    a.d.wait(300);
    a.choose(5);
    a.d.shot("s-cover");
    a.next(0);
    // the last kept one has put the stamp into the hand
    (a.tool, a.tray) = (STAMP, ((STAMP + 1) * 28) as f32 - 162.0);
    a.d.tap((STAMP * 28) as f32 - a.tray + 48.0, 224.0);
    a.d.wait(600);
    a.d.shot("s-stamps");
    a.d.press(Keys::B);
    a.d.wait(300);
    a.menu(0);
    a.d.shot("s-note");
}

fn main() {
    let began = std::time::Instant::now();
    common::looks("paint", |look, open| {
        // `ko s-`: only the pictures whose names begin like that
        match std::env::args().nth(2).as_deref() {
            Some("a-") => return evening(look, open),
            Some("p-") => return papers(look, open),
            Some("s-") => return photos(look, open),
            _ => {}
        }
        let paint = || ft_table::page(ft_table::page::PAINT).unwrap();
        let mut a = Artist::new(open(paint()), look);
        a.d.shot("empty");
        a.town();
        a.d.wait(200);
        a.d.shot("drawn");
        a.d.eyes("eyes");
        a.d.wait(4000);
        a.take(CRAYON);
        a.d.press(Keys::UP);
        a.d.wait(120);
        a.d.shot("width");
        a.d.wait(1500);
        a.d.frame(None, Keys::X);
        a.d.strip("box", 8, 32);
        a.d.wait(300);
        a.d.shot("colours");
        a.d.tap(60.0, 90.0);
        a.d.wait(300);
        a.d.hold(304.0, 220.0, 50);
        a.d.strip("lens", 8, 32);
        a.d.wait(500);
        a.d.shot("near");
        for _ in 0..3 {
            a.d.tap(304.0, 220.0);
        }
        a.d.wait(500);
        a.menu(0);
        a.d.shot("menu");
        a.d.press(Keys::DOWN);
        a.d.press(Keys::A);
        a.d.wait(500);
        a.d.shot("layers");
        a.next(1);
        a.d.wait(200);
        a.d.shot("back-layer");
        a.choose(1);
        // it begins at the present one
        a.d.press(Keys::UP);
        a.d.press(Keys::UP);
        a.d.press(Keys::A);
        a.d.wait(500);
        a.take(STAMP);
        a.d.wait(400);
        a.d.shot("stamps");
        a.d.tap(200.0, 30.0);
        a.d.wait(300);
        a.width(1);
        a.d.hold(240.0, 160.0, 100);
        a.d.shot("stamping");
        a.d.wait(300);
        a.take(WORDS);
        a.d.tap(150.0, 30.0);
        a.d.wait(200);
        // a word on either keyboard
        for (x, y) in [(23.0, 72.0), (243.0, 107.0), (85.0, 72.0), (243.0, 107.0)] {
            a.d.tap(x, y);
        }
        a.d.shot("letters");
        a.d.press(Keys::A);
        a.d.wait(200);
        a.d.shot("loose");
        a.d.press(Keys::A);
        a.take(SCISSORS);
        let round: Way =
            (0..=24).map(|i| i as f32 * 0.2618).map(|t| (230.0 + 36.0 * t.cos(), 112.0 + 26.0 * t.sin())).collect();
        a.d.stroke(&round[..20], 32);
        a.d.hold(round[20].0, round[20].1, 32);
        a.d.stroke(&round, 32);
        a.d.wait(100);
        a.d.stroke(&[(230.0, 112.0), (180.0, 140.0)], 200);
        a.d.shot("cut");
        a.d.press(Keys::Y);
        a.d.wait(300);
        a.d.shot("cut-menu");
        a.d.press(Keys::B);
        a.d.wait(300);
        a.d.press(Keys::B);
        a.take(RULER);
        a.d.tap(34.0 + 8.0 * 28.0 + 14.0 - a.tray, 224.0);
        a.d.wait(300);
        a.d.shot("shapes");
        a.d.press(Keys::B);
        a.d.wait(300);
        a.choose(6);
        a.d.wait(1600);
        a.d.shot("making");
        a.d.wait(7000);
        a.d.shot("made");
        a.d.press(Keys::B);
        a.d.wait(200);
        a.choose(7);
        a.d.shot("sizes");
        a.next(2);
        a.d.wait(300);
        a.choose(0);
        a.d.shot("papers");
        a.next(6);
        a.take(BUCKET);
        a.take(ERASER);
        a.d.shot("long");
        // two lines of the note are pale while nothing is drawn
        a.choose(6);
        a.next(3);
        a.d.shot("dots");
        evening(look, open);
        papers(look, open);
        photos(look, open);
        // the card does not take anything: a file lies where the drawer should be
        let mut a = Artist::new(open(paint()), look);
        a.d.card.make_dir("/3ds").unwrap();
        a.d.card.make_dir("/3ds/Fliptune").unwrap();
        a.d.card.write("/3ds/Fliptune/Drawer", b"-").unwrap();
        a.town();
        a.d.wait(4000);
        a.d.shot("card-out");
        let mut a = Artist::new(open(paint()), look);
        a.d.page.given(Given::File("/not/there.png".into()));
        a.d.wait(300);
        a.d.shot("unreadable");
    });
    println!("{} ms", began.elapsed().as_millis());
}
