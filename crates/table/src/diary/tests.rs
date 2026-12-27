// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::hands::Hands;
use ft_base::{Files, Mem, Mortal, Rng};
use ft_drawer::{page, store};
use ft_text::tongue::Script;
use ft_view::Model;

fn open(card: &dyn Files) -> Hands<Diary> {
    let mut h = Hands::new(Diary::new());
    h.wait(card, 1200);
    h
}
fn line(h: &mut Hands<Diary>, card: &dyn Files, a: (f32, f32), b: (f32, f32)) {
    for i in 0..=8 {
        let k = i as f32 / 8.;
        h.frame(card, Some((a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)), Keys(0));
    }
    h.wait(card, 64);
}
fn choose(h: &mut Hands<Diary>, card: &dyn Files, n: usize) {
    (0..n).for_each(|_| h.press(card, Keys::DOWN));
    h.press(card, Keys::A);
}
fn day(h: &mut Hands<Diary>, card: &dyn Files, d: Date) {
    h.page.go(Turn::New(d));
    h.wait(card, 1200);
}
fn pages(card: &dyn Files) -> Vec<Note> {
    let months = made::months(card).unwrap_or_default();
    months.iter().flat_map(|m| made::list(card, m).unwrap_or_default()).collect()
}
fn copy(card: &Mem) -> Mem {
    let to = Mem::new();
    for p in card.paths() {
        to.put(&p, card.read(&p, 1 << 21).unwrap())
    }
    to
}
const LONG: u32 = 3600;

#[test]
fn one_book() {
    let card = Mem::new();
    let mut h = open(&card);
    assert!(h.page.leaf.is_some() && h.page.open == 1.);
    let count = h.pictures;
    h.wait(&card, 4000);
    assert_eq!(count, h.pictures, "nothing moves, nothing is drawn");
    assert!(pages(&card).is_empty());
    h.tap(&card, (120., 80.));
    assert!(!h.page.leaf.as_ref().unwrap().picture.canvas.is_empty());
    // the edge of the other half, a square, a key
    h.tap(&card, (310., 90.));
    h.wait(&card, 400);
    assert!(h.page.side == Side::Text && h.page.slide == 1.);
    h.tap(&card, (70., 40.));
    assert!(h.page.side == Side::Keys);
    h.tap(&card, (85., 116.));
    assert!(!h.page.writer.editor.is_empty());
    h.page.given(Given::Text("문을 열었다. 12시에".into()));
    h.wait(&card, 80);
    let text = h.page.writer.editor.text().to_owned();
    h.press(&card, Keys::Y);
    choose(&mut h, &card, 1);
    h.press(&card, Keys::A);
    assert_eq!(h.page.keep.note.weather, 1);
    h.press(&card, Keys::Y);
    choose(&mut h, &card, 2);
    h.press(&card, Keys::A);
    h.tap(&card, (234., 146.));
    h.wait(&card, 400);
    assert!(h.page.side == Side::Text && !h.page.leaf.as_ref().unwrap().ink.canvas.is_empty());
    h.wait(&card, LONG);
    assert!(!h.page.unsaved());
    let n = pages(&card).remove(0);
    assert_eq!((n.kind, n.weather), (Kind::Diary, 1));
    let png = page::read(&card.read(&n.path(), 1 << 20).unwrap()).unwrap();
    assert_eq!((png.w, png.h, png.layers.len()), (256, 384, 256 * 384 * 2));
    let mut r = Hands::new(Diary::new());
    r.page.given(Given::File(n.path()));
    r.wait(&card, 1200);
    assert_eq!(r.page.writer.editor.text(), text);
    let l = r.page.leaf.as_ref().unwrap();
    assert!(!l.picture.canvas.is_empty() && !l.ink.canvas.is_empty());
}
#[test]
fn a_day_has_one_page() {
    let card = Mem::new();
    let mut h = open(&card);
    let today = h.page.date;
    h.tap(&card, (120., 80.));
    h.wait(&card, LONG);
    let first = h.page.keep.note.path();
    // the whole way round: another day, forwards, back, before the first page, and the cover opens on it again
    day(&mut h, &card, Date { day: 10, ..today });
    assert!(h.page.keep.is_new());
    h.press(&card, Keys::LEFT);
    h.wait(&card, 1200);
    assert!(h.page.side == Side::Cover && h.page.open == 0. && h.page.leafing.is_none());
    h.press(&card, Keys::A);
    h.wait(&card, 800);
    assert!(h.page.side == Side::Picture && h.page.date.day == 10);
    h.press(&card, Keys::RIGHT);
    h.wait(&card, 1200);
    assert_eq!(h.page.keep.note.path(), first, "from a blank page the next one is by its day");
    h.press(&card, Keys::RIGHT);
    h.wait(&card, 1200);
    assert_eq!(h.page.keep.note.path(), first, "nothing comes after today");
    assert!(h.page.side == Side::Picture && h.page.leafing.is_none());
    day(&mut h, &card, Date { day: 10, ..today });
    h.tap(&card, (100., 70.));
    h.wait(&card, LONG);
    assert_eq!(h.page.keep.note.date.day, 10);
    day(&mut h, &card, today);
    assert_eq!(h.page.keep.note.path(), first);
    h.press(&card, Keys::LEFT);
    h.wait(&card, 1200);
    assert_eq!(h.page.keep.note.date.day, 10);
    // a day that is still to come: nothing lies behind it, and before it the last page
    day(&mut h, &card, Date { day: 30, ..today });
    assert!(h.page.keep.is_new());
    h.press(&card, Keys::RIGHT);
    h.wait(&card, 1200);
    assert_eq!((h.page.date.day, h.page.side == Side::Picture), (30, true));
    h.press(&card, Keys::LEFT);
    h.wait(&card, 1200);
    assert_eq!(h.page.keep.note.path(), first);
    h.press(&card, Keys::LEFT);
    h.wait(&card, 1200);
    // the calendar knows both, and another month has none
    let mut out = vec![];
    h.page.open_calendar(&mut out);
    h.page.marking = None;
    h.page.calendar = None;
    h.press(&card, Keys::Y);
    choose(&mut h, &card, 6);
    h.wait(&card, 200);
    assert_eq!(h.page.marks, 1 << 10 | 1 << today.day);
    h.press(&card, Keys::DOWN);
    h.press(&card, Keys::B);
    assert!(h.page.calendar.is_none() && h.page.turn.is_none());
    // a new book begins at the page of today, and what is thrown away lies in the tin
    let mut r = open(&card);
    assert_eq!(r.page.keep.note.path(), first);
    r.page.go(Turn::Trash);
    r.wait(&card, 800);
    assert_eq!((store::list(&card, "Trash").unwrap().len(), pages(&card).len()), (1, 1));
}
#[test]
fn the_page_is_full() {
    let card = Mem::new();
    let mut h = open(&card);
    h.press(&card, Keys::A);
    for _ in 0..90 {
        h.page.given(Given::Text("가".into()));
        h.wait(&card, 64);
    }
    assert_eq!(h.page.writer.editor.text().chars().count(), 72);
    assert_eq!(h.page.writer.editor.rows(), 6);
    h.press(&card, Keys::B);
    // longer than a page, from somewhere else: it keeps its end
    let file = "/3ds/Fliptune/Drawer/2026-11/1101-1000.png";
    let copy = card;
    h.wait(&copy, LONG);
    let png = copy.read(&h.page.keep.note.path(), 1 << 20).unwrap();
    copy.put(file, png);
    copy.put(&file.replace(".png", ".txt"), "나".repeat(100));
    copy.put("/3ds/Fliptune/Drawer/2026-11/month.ini", "[1101-1000.png]\nkind=diary\n");
    let mut r = Hands::new(Diary::new());
    r.page.given(Given::File(file.into()));
    r.wait(&copy, 1500);
    assert_eq!(r.page.writer.editor.text().chars().count(), 100);
}
#[test]
fn by_hand_on_the_squares() {
    let card = Mem::new();
    let mut h = open(&card);
    h.press(&card, Keys::X);
    h.wait(&card, 400);
    // the pencil out of the tray, a line, its undo, and the same line rubbed out
    h.tap(&card, (76., 222.));
    let ink = |h: &Hands<Diary>| h.page.leaf.as_ref().unwrap().ink.canvas.layer(1).iter().filter(|&&p| p != 0).count();
    line(&mut h, &card, (60., 100.), (200., 100.));
    let drawn = ink(&h);
    assert!(drawn > 60 && h.page.side == Side::Text && h.page.writer.editor.is_empty());
    h.tap(&card, (270., 220.));
    assert_eq!(ink(&h), 0);
    line(&mut h, &card, (60., 100.), (200., 100.));
    h.tap(&card, (105., 222.));
    line(&mut h, &card, (60., 100.), (200., 100.));
    assert!(ink(&h) < drawn / 4);
    // a trembling touch on the left edge is the way back, and leaves no point
    for x in [10., 12., 9., 11.] {
        h.frame(&card, Some((x, 90.)), Keys(0));
    }
    h.wait(&card, 400);
    assert!(h.page.side == Side::Picture);
}
#[test]
fn the_name_on_the_cover() {
    let card = Mem::new();
    let mut h = open(&card);
    h.press(&card, Keys::LEFT);
    h.wait(&card, 1200);
    h.tap(&card, (160., 150.));
    assert!(h.page.side == Side::Name);
    h.page.owner.editor.insert("민지\n");
    h.wait(&card, 100);
    assert!(h.page.side == Side::Cover);
    assert_eq!(h.demo.kept.last().unwrap(), &(crate::page::DIARY, "민지".as_bytes().to_vec()));
    h.press(&card, Keys::B);
    h.wait(&card, 100);
    assert!(h.page.back() && pages(&card).is_empty());
}
#[test]
fn scripts() {
    use book::Rows::*;
    let rows = |s| book::rows(s, Script::Latin);
    for (s, r) in
        [("2번", Squares), ("안녕 a", Squares), ("ㅋㅋ", Squares), ("東京", Kana), ("かな", Kana), ("ア", Kana)]
    {
        assert_eq!(rows(s), r, "{s}")
    }
    for s in ["", "123", "Friday", "بستان", "Привет", "café"] {
        assert_eq!(rows(s), Lines, "{s}")
    }
    assert_eq!((book::rows("12", Script::Hangul), book::rows("", Script::Kana)), (Squares, Kana));
}
/// Every stamp in every language keeps inside of its rim, and has letters.
#[test]
fn stamps() {
    let mut t = Type::new();
    for (f, name) in [(Font::Body, "body"), (Font::Title, "title")] {
        let file = format!("{}/../../assets/fonts/{name}.ftf", env!("CARGO_MANIFEST_DIR"));
        t.add(f, std::fs::read(file).unwrap()).unwrap();
    }
    for (kind, s) in
        ["참 잘했어요", "Weitermachen!", "Très bien fait", "よくできました", "Очень хорошо"].into_iter().enumerate()
    {
        let (rim, all) = (seal::rubber(&t, "", kind), seal::rubber(&t, s, kind));
        let more = rim.iter().zip(&all).filter(|(a, b)| **a < 60 && **b > 150).count();
        assert!(more > 100, "{s}: {more}");
        let inked = |seed| seal::print(&all, &mut { seed }).iter().filter(|&&p| p != 0).count();
        assert!(inked(1) > all.iter().filter(|&&p| p > 150).count() / 2);
        assert_ne!(seal::print(&all, &mut 1), seal::print(&all, &mut 2));
    }
}
/// The flat picture gets a row at a time, and what is saved has all of them, also when the page is left at once.
#[test]
fn the_flat_picture_is_whole() {
    let card = Mem::new();
    let mut h = open(&card);
    h.page.given(Given::Text("하나\n둘\n셋\n넷\n다섯\n여섯".into()));
    h.frame(&card, None, Keys(0));
    h.frame(&card, None, Keys(0));
    assert!(!h.page.print.whole(), "all in one picture of the screen");
    h.page.keep.now();
    h.wait(&card, 400);
    assert!(h.page.print.whole() && !h.page.unsaved());
    for row in 0..6 {
        let y = 192 + 24 + row * 24;
        assert!(h.page.print.letters[y * 64..(y + 16) * 64].iter().any(|&b| b != 0), "row {row}");
    }
    h.wait(&card, 1000);
    let drawn = h.pictures;
    h.wait(&card, 2000);
    assert_eq!(h.pictures, drawn, "it goes on drawing");
}
/// The power goes at any moment of the second saving: the page of before or the new one is there, never half of one.
#[test]
fn power_cuts() {
    let card = Mem::new();
    let mut h = open(&card);
    h.tap(&card, (120., 80.));
    h.page.given(Given::Text("하나".into()));
    h.wait(&card, LONG);
    let file = h.page.keep.note.path();
    let mut cut = 0;
    let (mut old, mut new) = (0, 0);
    loop {
        let copy = copy(&card);
        let mut r = Hands::new(Diary::new());
        r.page.given(Given::File(file.clone()));
        r.wait(&copy, 1200);
        r.page.given(Given::Text("둘".into()));
        r.tap(&copy, (200., 60.));
        let dies = Mortal::new(copy, cut);
        r.wait(&dies, LONG);
        let (dead, copy) = (dies.dead(), dies.card);
        let mut after = Hands::new(Diary::new());
        after.page.given(Given::File(file.clone()));
        after.wait(&copy, 1200);
        assert!(after.page.leaf.is_some(), "cut {cut}");
        match after.page.writer.editor.text() {
            "하나" => old += 1,
            "하나둘" => new += 1,
            t => panic!("cut {cut}: {t}"),
        }
        if !dead {
            break;
        }
        cut += if cut < 40 { 3 } else { cut / 4 };
    }
    assert!(old > 8 && new > 0, "{old} {new}");
}
#[test]
fn no_card_and_a_full_one() {
    let card = Mem::new();
    let mut h = open(&card);
    h.tap(&card, (120., 80.));
    let full = Mortal::new(card, 1);
    h.wait(&full, LONG);
    assert!(h.page.keep.failed().is_some() && h.page.unsaved());
    // it is not lost when another page is asked for, nor when the hand wants to go
    h.press(&full, Keys::LEFT);
    h.wait(&full, 600);
    assert!(h.page.turn.is_none() && !h.page.leaf.as_ref().unwrap().picture.canvas.is_empty());
    let card = full.card;
    h.wait(&card, 12000);
    assert_eq!(pages(&card).len(), 1);
}
/// Five thousand touches and buttons of somebody who does not look
#[test]
fn anything() {
    let card = Mem::new();
    let mut h = open(&card);
    let mut rng = Rng::new(20261227);
    let keys = [Keys::A, Keys::B, Keys::X, Keys::Y, Keys::LEFT, Keys::RIGHT, Keys::UP, Keys::DOWN];
    for n in 0..5000 {
        let at = (rng.below(320) as f32, rng.below(240) as f32);
        match rng.below(10) {
            0..=3 => {
                let k = keys[rng.below(8) as usize];
                h.frame(&card, None, k);
            }
            4..=6 => (0..3).for_each(|i| h.frame(&card, Some((at.0 + i as f32, at.1)), Keys(0))),
            7 => line(&mut h, &card, at, (rng.below(320) as f32, rng.below(240) as f32)),
            8 => h.page.given(Given::Text(["12", "가나 다", "q", "\n", "。"][n % 5].into())),
            _ => h.wait(&card, 100),
        }
        h.frame(&card, None, Keys(0));
        h.page.wants();
        h.page.uploads(&mut vec![]);
        if h.page.back() {
            h.page.leave(&mut vec![]);
            h.page = Diary::new();
            h.wait(&card, 300);
        }
    }
    h.page.menu = None;
    h.page.hand_in(&mut vec![]);
    let days: Vec<_> = pages(&card).iter().map(|n| (n.date.year, n.date.month, n.date.day)).collect();
    let mut once = days.clone();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), days.len(), "one page a day");
}

#[test]
fn dsi() {
    let Some(dir) = std::env::var_os("FT_DIARY").map(std::path::PathBuf::from) else { return };
    let card = Mem::new();
    let file = "/Drawer/2026-12/1222-2000.png";
    let src = std::fs::read(dir.join("dsi.png")).unwrap();
    card.put(file, src.clone());
    card.put("/Drawer/2026-12/1222-2000.txt.dsold", "안녕");
    card.put("/Drawer/2026-12/month.ini", "[1222-2000.png]\nkind=diary\nweather=5\n");
    let mut h = Hands::new(Diary::new());
    h.page.given(Given::File(file.into()));
    h.wait(&card, 1200);
    assert_eq!(h.page.keep.note.weather, 5);
    assert_eq!(h.page.writer.editor.text(), "안녕");
    let l = h.page.leaf.as_ref().unwrap();
    assert_eq!(l.picture.canvas.layer(0)[0], 0x83e0);
    assert_eq!(l.ink.canvas.layer(0)[33 * 256 + 57], 0x8001);
    assert_eq!(l.ink.canvas.layer(1)[150 * 256 + 221], 0x801f);
    h.page.given(Given::Text("하늘".into()));
    h.tap(&card, (96., 88.));
    h.wait(&card, 3600);
    assert_eq!(h.page.keep.note.place, Place::Ctr);
    assert_eq!(card.read(file, 1536 << 10).unwrap(), src);
    assert_eq!(card.read("/3ds/Fliptune/Drawer/2026-12/1222-2000.txt", 400).unwrap(), "안녕하늘".as_bytes());
    std::fs::write(dir.join("ctr.png"), card.read(&h.page.keep.note.path(), 1536 << 10).unwrap()).unwrap();
}
/// Today's page offers the song that plays. Another day has none before something is put on it, and what was heard stays.
#[test]
fn the_song_of_a_day() {
    let card = Mem::new();
    let mut h = open(&card);
    let (today, plays) = (h.page.date, h.demo.now().title.to_string());
    assert!(!plays.is_empty());
    assert_eq!(h.page.keep.note.song.title, plays);
    day(&mut h, &card, Date { day: 10, ..today });
    assert_eq!(h.page.keep.note.song.title, "");
    h.tap(&card, (120., 80.));
    assert_eq!(h.page.keep.note.song.title, plays);
    // the line rubbed out again: a blank page as before
    h.tap(&card, (270., 220.));
    h.wait(&card, LONG);
    assert_eq!(h.page.keep.note.song.title, "");
    h.tap(&card, (120., 80.));
    h.wait(&card, LONG);
    day(&mut h, &card, today);
    day(&mut h, &card, Date { day: 10, ..today });
    assert_eq!(h.page.keep.note.song.title, plays);
}
/// The next page is there before the last one is on the card, and nothing is lost on the way.
#[test]
fn the_hand_goes_on() {
    let card = Mem::new();
    let mut h = open(&card);
    let today = h.page.date;
    let far = Date { day: 10, ..today };
    h.page.given(Given::Text("하나".into()));
    h.wait(&card, 200);
    // the music needs the card: it can be read, but nothing can be saved
    h.may = (true, false);
    day(&mut h, &card, far);
    assert!(h.page.date.day == 10 && h.page.leafing.is_none() && h.page.unsaved());
    // back to the one that is still on its way: it waits half raised, and then it is the same page
    h.page.go(Turn::New(today));
    h.wait(&card, 800);
    assert!(h.page.date.day == 10 && h.page.leafing.is_some());
    h.may = (true, true);
    h.wait(&card, 1600);
    assert_eq!((h.page.date.day, h.page.writer.editor.text()), (today.day, "하나"));
    assert!(!h.page.unsaved() && pages(&card).len() == 1);
    // the lid is shut between the two
    h.page.given(Given::Text("둘".into()));
    h.wait(&card, 160);
    h.page.go(Turn::New(far));
    h.frame(&card, None, Keys(0));
    h.hand_in();
    h.wait(&card, 1600);
    day(&mut h, &card, today);
    assert_eq!(h.page.writer.editor.text(), "하나둘");
    assert!(!h.page.unsaved() && pages(&card).len() == 1);
    // no page comes before: the same one stays, and it is saved
    h.page.given(Given::Text("셋".into()));
    h.wait(&card, 160);
    h.press(&card, Keys::LEFT);
    h.wait(&card, 2000);
    assert!(h.page.side == Side::Cover && !h.page.unsaved() && !h.page.parting);
    assert!(!h.page.keep.is_new());
    // the card is full: whoever has gone on is told so, and it is saved as soon as there is room
    h.press(&card, Keys::A);
    h.page.given(Given::Text("넷".into()));
    h.wait(&card, 160);
    let full = Mortal::new(card, 0);
    h.page.go(Turn::Older);
    h.wait(&full, 1600);
    assert!(h.page.unkept() && h.page.unsaved());
    let card = full.card;
    h.wait(&card, 9000);
    assert!(!h.page.unkept() && !h.page.unsaved());
    let mut r = open(&card);
    r.wait(&card, 100);
    assert_eq!(r.page.writer.editor.text(), "하나둘셋넷");
}
/// A photograph is stuck in a row of tiles at a time. It is one step for undo, and whole when the lid is shut in the middle.
#[test]
fn a_photo_sticks() {
    let card = Mem::new();
    let mut h = open(&card);
    let dots = |v: u16| (W, H, (0..W * H).map(|i| 0x8000 | v ^ (i as u16 & 0x3ff)).collect::<Vec<_>>());
    for place in 0..3 {
        let stick = |h: &mut Hands<Diary>| {
            let c = &mut h.page.leaf.as_mut().unwrap().picture.canvas;
            h.page.sticking = book::Sticking::begin(c, dots(place as u16), place);
        };
        stick(&mut h);
        h.frame(&card, None, Keys(0));
        assert!(h.page.sticking.is_some() && h.page.unsaved());
        h.wait(&card, 200);
        assert!(h.page.sticking.is_none());
        let c = &mut h.page.leaf.as_mut().unwrap().picture.canvas;
        let whole = [c.layer(0).to_vec(), c.layer(1).to_vec()];
        let there = whole.iter().map(|l| l.iter().filter(|v| **v != 0).count()).collect::<Vec<_>>();
        assert_eq!(there, [[W * H, 0], [0, 108 * 87]][place.min(1)]);
        assert!(c.undo() && c.is_empty());
        stick(&mut h);
        h.frame(&card, None, Keys(0));
        h.hand_in();
        let c = &mut h.page.leaf.as_mut().unwrap().picture.canvas;
        assert!(whole[0] == c.layer(0) && whole[1] == c.layer(1) && !c.is_busy());
        h.wait(&card, 2000);
        assert!(!h.page.unsaved() && pages(&card).len() == 1);
        h.page.leaf.as_mut().unwrap().picture.canvas.undo();
        h.page.keep.touched();
    }
}
/// A tall photograph is read as wide as the picture, not as high as it and then made large.
#[test]
fn a_photo_is_as_fine_as_the_place() {
    let card = Mem::new();
    let mut h = open(&card);
    let flat = (0..W * 384).map(|i| 0x8000 | if i % W % 2 == 0 { 0x7fff } else { 0 }).collect();
    let mut tall = vec![];
    let p = page::Page { w: W, h: 384, flat, ..Default::default() };
    p.write(|b| Ok(tall.extend_from_slice(b))).unwrap();
    card.write("/tall.png", &tall).unwrap();
    h.page.place = Some(0);
    h.page.given(Given::File("/tall.png".into()));
    h.wait(&card, 2000);
    let row = &h.page.leaf.as_ref().unwrap().picture.canvas.layer(0)[W * 50..][..W];
    assert!(row.windows(2).all(|v| v[0] & 31 != v[1] & 31), "{row:x?}");
}

#[test]
fn an_unread_month_is_not_a_blank_day() {
    let card = Mem::new();
    let mut h = open(&card);
    h.tap(&card, (120., 80.));
    h.wait(&card, LONG);
    let path = h.page.keep.note.path();
    for fail in ["list", "open"] {
        let silent = ft_base::Moody {
            card: &card,
            fails: |call: &str, path: &str| call == fail && (call == "list" || path.ends_with("month.ini")),
        };
        let mut h = open(&silent);
        assert_eq!(h.page.error, Some(Error::Io(-2)));
        assert!(h.page.leaf.is_none());
        h.hand_in();
        h.press(&card, Keys::B);
        assert!(h.page.back() && !h.page.unsaved());
    }
    assert_eq!(open(&card).page.keep.note.path(), path);
    assert_eq!(pages(&card).len(), 1);
}
