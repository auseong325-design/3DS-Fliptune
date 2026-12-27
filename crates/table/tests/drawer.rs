// SPDX-License-Identifier: GPL-3.0-only
//! The drawer, the box, the glass and the tin in the hands of somebody who does everything at once, and with cards that are
//! full of things or not there
#[path = "../examples/common/mod.rs"]
mod common;
use common::{Desk, LOOKS};
use ft_base::{files::Mem, Date, Rng};
use ft_draw::{List, Type, Upload};
use ft_drawer::store::{self, Note};
use ft_table::{art, drawer::Drawer, kit, page};
use ft_view::{
    scene::Moment,
    toy::{Chest, Given, Toy},
    Input, Intent, Keys,
};
use std::sync::{Arc, Mutex};

const TODAY: Date = Date { year: 2026, month: 12, day: 25, hour: 21, min: 14, sec: 0 };

/// The drawer as if it were a page. What it hands out is put back at once.
#[derive(Clone)]
struct Open(Arc<Mutex<Drawer>>, Arc<Mutex<Vec<(u8, Given)>>>);
impl Open {
    fn new() -> Open {
        Open(Arc::new(Mutex::new(Drawer::new(|_| true))), Default::default())
    }
}
impl Toy for Open {
    fn group(&self) -> u16 {
        art::THINGS
    }
    fn also(&self) -> &'static [u16] {
        kit::ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut d = self.0.lock().unwrap();
        let (moved, taken) = d.step(m, i, out);
        if let Some(t) = taken {
            d.put(t.0);
            self.1.lock().unwrap().push(t);
        }
        moved
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.0.lock().unwrap().top(m, l, t);
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let mut d = self.0.lock().unwrap();
        d.bottom(m, l, t);
        d.over(m, l, t);
    }
    fn back(&self) -> bool {
        false
    }
    fn leave(&mut self, _: &mut Vec<Intent>) {}
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        self.0.lock().unwrap().uploads(out);
    }
}
fn desk(look: usize, p: Box<dyn Toy>, card: Mem) -> Desk {
    let mut d = Desk::with("drawer", LOOKS[look], p, "-", card);
    d.demo.status.date = TODAY;
    d
}
/// Memos, a hundred in every month from the beginning of 2025 on
fn many(months: usize) -> Mem {
    let card = Mem::new();
    for i in 0..months * 100 {
        let (year, month, day, min) = (2025 + i / 1200, 1 + i / 100 % 12, 1 + i % 28, i % 100);
        let name = format!("{}/{year}-{month:02}/{month:02}{day:02}-{:02}{:02}.txt", store::ROOT, min / 60, min % 60);
        card.put(&name, format!("thing {i}").into_bytes());
    }
    card
}
fn all(card: &Mem) -> Vec<Note> {
    let months = store::months(card).unwrap();
    months.iter().filter(|m| *m != "Trash").flat_map(|m| store::list(card, m).unwrap()).collect()
}
fn trash(card: &Mem) -> Vec<Note> {
    store::list(card, "Trash").unwrap_or_default()
}

/// Ten thousand things that a hand can do. Nothing breaks, nothing that was made is lost, no picture gets too dear.
#[test]
fn anything_goes() {
    let pages: [fn() -> Box<dyn Toy>; 4] = [
        || Box::new(Open::new()),
        || ft_table::page(page::HEAP).unwrap(),
        || ft_table::page(page::SEARCH).unwrap(),
        || ft_table::page(page::BIN).unwrap(),
    ];
    for (k, page) in pages.iter().enumerate() {
        let (mut d, mut rng) = (desk(k, page(), common::two_years()), Rng::new(k as u32 + 11));
        let (made, thrown) = (all(&d.card).len(), trash(&d.card).len());
        let keys = [Keys::LEFT, Keys::RIGHT, Keys::UP, Keys::DOWN, Keys::A, Keys::X, Keys::Y, Keys::B];
        let mut pen: Option<(f32, f32)> = None;
        for n in 0..1_000 {
            pen = match rng.below(12) {
                0 => None,
                1 => Some((rng.range(0.0, 320.0), rng.range(0.0, 208.0))),
                2..=5 => pen.map(|(x, y)| (x + rng.range(-12.0, 12.0), y + rng.range(-9.0, 9.0))),
                _ => pen,
            };
            // the card is busy for a while now and then
            d.may = (n / 90 % 3 != 1, n / 90 % 4 != 1);
            let k = if rng.below(4) == 0 { keys[rng.below(8) as usize] } else { Keys(0) };
            d.frame(pen, k);
            if d.want.take().is_some() {
                d.page.given(Given::Nothing);
            }
        }
        d.may = (true, true);
        d.wait(2_000);
        let [triangles, orders] = d.most;
        assert!(triangles < 6_000 && orders <= 60, "page {k}: {triangles} triangles, {orders} orders");
        if k < 3 {
            let now = (all(&d.card).len(), trash(&d.card).len());
            assert_eq!(now.0 + now.1, made + thrown, "page {k}");
        }
    }
}
/// Nobody does anything: nothing is drawn but the clock of the song.
#[test]
fn stillness() {
    for number in [0, page::HEAP, page::BIN] {
        let page = ft_table::page(number).unwrap_or_else(|| Box::new(Open::new()));
        let mut d = desk(0, page, common::two_years());
        d.wait(4_000);
        d.drawn = 0;
        d.wait(3_000);
        assert!(d.drawn <= 4 && d.busy() == 0, "{number}: {} pictures in three seconds", d.drawn);
        // nor under the slip, where the clock goes on
        if number != 0 {
            d.press(Keys::Y);
            d.wait(1_000);
            d.drawn = 0;
            d.wait(3_000);
            assert!((2..=4).contains(&d.drawn), "{number}, slip: {} pictures in three seconds", d.drawn);
        }
    }
}
/// Thrown away in the box, also when the card takes its time; found in the tin and taken back
#[test]
fn into_the_tin_and_back() {
    let mut d = desk(0, ft_table::page(page::HEAP).unwrap(), common::two_years());
    d.wait(1_500);
    let (made, thrown) = (all(&d.card).len(), trash(&d.card).len());
    d.may = (true, false);
    d.press(Keys::Y);
    d.wait(200);
    // over the song, which this one does not have
    d.press(Keys::DOWN);
    d.press(Keys::A);
    d.wait(1_500);
    assert_eq!(trash(&d.card).len(), thrown);
    d.may = (true, true);
    d.wait(500);
    assert_eq!((all(&d.card).len(), trash(&d.card).len()), (made - 1, thrown + 1));
    d.page = ft_table::page(page::BIN).unwrap();
    d.wait(1_000);
    d.tap(110.0, 186.0);
    d.wait(1_000);
    assert_eq!((all(&d.card).len(), trash(&d.card).len()), (made, thrown));
}
/// Two thousand things: the last one is a second away, and a picture costs as much as with forty.
#[test]
fn two_thousand() {
    let walk = |card| {
        let mut d = desk(1, ft_table::page(page::HEAP).unwrap(), card);
        d.wait(1_500);
        (d.took, d.drawn) = ([0; 2], 0);
        for _ in 0..60 {
            d.press(Keys::DOWN);
        }
        assert!(d.most[0] < 6_000 && d.most[1] <= 60, "{:?}", d.most);
        [d.took[0], d.took[1] / d.drawn.max(1) as u32]
    };
    let (few, lots) = (walk(common::two_years()), walk(many(20)));
    println!("40: {few:?} us, 2,000: {lots:?} us (all steps, one picture)");
    assert!(lots[0] < few[0] * 6 + 20_000 && lots[1] < few[1] * 4 + 2_000);

    let mut d = desk(1, ft_table::page(page::SEARCH).unwrap(), many(20));
    // one text in every picture
    d.wait(2_100 * 16);
    d.took = [0; 2];
    d.tap(120.0, 108.0);
    println!("search: one letter in {} us", d.took[0]);
    assert!(d.took[0] < 60_000);
}
/// The card is pulled out and comes back.
#[test]
fn without_a_card() {
    for number in [0, page::HEAP, page::SEARCH, page::BIN] {
        let page = ft_table::page(number).unwrap_or_else(|| Box::new(Open::new()));
        let mut d = desk(0, page, common::two_years());
        d.may = (false, false);
        d.wait(500);
        d.press(Keys::X);
        d.press(Keys::A);
        d.press(Keys::Y);
        d.press(Keys::B);
        d.may = (true, true);
        d.wait(4_000);
        d.image();
    }
}
/// Taken back quicker than the card can write: every press counts, and nothing comes back into the tin.
#[test]
fn quicker_than_the_tin() {
    let mut d = desk(0, ft_table::page(page::BIN).unwrap(), common::two_years());
    d.wait(1_000);
    let (made, thrown) = (all(&d.card).len(), trash(&d.card).len());
    assert!(thrown >= 3, "{thrown}");
    d.may = (true, false);
    d.press(Keys::A);
    d.press(Keys::A);
    // for good, and that is asked once more
    d.press(Keys::Y);
    d.wait(300);
    d.press(Keys::A);
    d.wait(2_000);
    d.may = (true, true);
    d.wait(1_000);
    assert_eq!((all(&d.card).len(), trash(&d.card).len()), (made + 2, thrown - 3));
}
