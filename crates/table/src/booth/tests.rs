// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::hands::Hands;
use ft_base::{Files, Mem};
use ft_drawer::{page, store};
fn snap(h: &mut Hands<Booth>, card: &dyn Files, c: u16) {
    h.demo.seeing = Seeing::Yes(7);
    for _ in 0..230 {
        if matches!(h.page.timer, Timer::Shot(_)) {
            break;
        }
        h.frame(card, None, Keys(0));
    }
    assert!(matches!(h.page.timer, Timer::Shot(_)), "{:?}", h.page.timer);
    *h.demo.shot.borrow_mut() = Some(Shot::Picture { w: 80, h: 60, left: vec![c; 4800], right: None });
    h.wait(card, 600);
}
fn start(card: &dyn Files) -> Hands<Booth> {
    let mut h = Hands::new(Booth::new());
    h.demo.seeing = Seeing::Yes(5);
    h.wait(card, 160);
    h.press(card, Keys::A);
    h
}
/// The first photograph finds its sheet ready.
#[test]
fn the_sheet_is_there_before_the_photograph() {
    let card = Mem::new();
    let mut h = start(&card);
    let ready = h.page.clear.as_ref().and_then(|c| c.take()).expect("made while the curtain opens").unwrap();
    assert_eq!((ready.w, ready.h), (W, H));
    snap(&mut h, &card, 31);
    assert!(h.page.easel.is_some() && h.page.print.count == 1);
}
#[test]
fn four_reopen_decorate_bin() {
    let card = Mem::new();
    let mut h = start(&card);
    for (i, c) in [0xf800, 0x7e0, 31, 0xffff].into_iter().enumerate() {
        snap(&mut h, &card, c);
        let notes = store::list(&card, "2026-12").unwrap();
        assert_eq!(notes.len(), 1);
        let note = &notes[0];
        assert_eq!(note.kind, Kind::Photo);
        let path = note.path();
        let p = page::read(&card.read(&path, 512 * 1024).unwrap()).unwrap();
        assert_eq!(p.layers.len(), W * H * 2);
        assert_eq!(p.layers[20 * W + 20], 0x801f);
        if i == 1 || i == 3 {
            h = Hands::new(Booth::new());
            h.page.given(Given::File(path));
            h.wait(&card, 400);
            if i == 1 {
                assert_eq!(h.page.print.count, 2);
                h.demo.seeing = Seeing::Yes(5);
                h.wait(&card, 80);
                h.press(&card, Keys::A);
            }
        }
    }
    assert!(h.page.print.full());
    h.tap(&card, (100., 80.));
    h.wait(&card, 3300);
    let path = h.page.keeper.note.path();
    let p = page::read(&card.read(&path, 512 * 1024).unwrap()).unwrap();
    assert!(p.layers[W * H..].iter().any(|&v| v != 0));
    h.press(&card, Keys::Y);
    h.press(&card, Keys::DOWN);
    h.press(&card, Keys::A);
    assert!(h.page.back());
    assert!(store::list(&card, "2026-12").unwrap().is_empty());
}
#[test]
fn one_shot_and_no_second_without_a_write() {
    let card = Mem::new();
    let mut h = start(&card);
    h.press(&card, Keys::B);
    h.press(&card, Keys::LEFT);
    h.press(&card, Keys::A);
    snap(&mut h, &card, 0xffff);
    assert!(h.page.print.full());
    assert_eq!(h.page.eye, Eye::Off);
    let mut h = start(&card);
    h.may = (true, false);
    snap(&mut h, &card, 31);
    h.wait(&card, 6000);
    assert_eq!(h.page.timer, Timer::Dry);
    assert_eq!(h.wishes.iter().filter(|w| matches!(w, Intent::Shoot(_))).count(), 1);
}

#[test]
fn exchange() {
    let Ok(dir) = std::env::var("FT_BOOTH") else { return };
    let card = Mem::new();
    let path = "/Drawer/2026-12/1225-0900.png";
    let original = std::fs::read(format!("{dir}/dsi.png")).unwrap();
    card.put(path, original.clone());
    card.put("/Drawer/2026-12/month.ini", b"[1225-0900.png]\nkind=photo\n".as_slice());
    let mut h = Hands::new(Booth::new());
    h.page.given(Given::File(path.into()));
    h.wait(&card, 560);
    assert!(h.page.print.full());
    h.tap(&card, (100., 80.));
    h.wait(&card, 3500);
    let published = h.page.keeper.note.path();
    assert!(published.starts_with(store::ROOT));
    assert_eq!(card.read(path, 512 * 1024).unwrap(), original);
    std::fs::write(format!("{dir}/ctr.png"), card.read(&published, 512 * 1024).unwrap()).unwrap();
}

#[test]
fn cut_at_every_seat() {
    use ft_base::Mortal;
    let card = Mem::new();
    let mut h = start(&card);
    let mut path = String::new();
    for seat in 1..=4 {
        if seat > 1 {
            let earlier =
                card.paths().into_iter().map(|p| (p.clone(), card.read(&p, 524288).unwrap())).collect::<Vec<_>>();
            // The previous exposure must still be present after an interrupted replacement.
            for cut in [0, 1, 2, 6, 20, 128, 700, 3000, 12800, 32768, 250000] {
                let copy = Mem::new();
                for (p, d) in &earlier {
                    copy.put(p, d.clone());
                }
                let mut booth = Hands::new(Booth::new());
                booth.page.given(Given::File(path.clone()));
                booth.wait(&copy, 500);
                booth.demo.seeing = Seeing::Yes(4);
                booth.wait(&copy, 120);
                booth.press(&copy, Keys::A);
                snap(&mut booth, &Mortal::new(&copy, cut), 0x001f);
                drop(booth);
                store::settle(&copy).unwrap();
                let p = page::read(&copy.read(&path, 524288).unwrap()).unwrap();
                assert!((seat - 1..=seat).contains(&(p.mark - 0xb0)), "seat {seat}, cut {cut}");
                assert_eq!(p.layers[20 * W + 20], 0x801f);
                assert_eq!(store::list(&copy, "2026-12").unwrap().len(), 1);
            }
        }
        snap(&mut h, &card, 0xf800);
        path = h.page.keeper.note.path();
        drop(h);
        store::settle(&card).unwrap();
        h = Hands::new(Booth::new());
        h.page.given(Given::File(path.clone()));
        h.wait(&card, 440);
        assert_eq!(h.page.print.count, seat as usize);
        if seat < 4 {
            h.demo.seeing = Seeing::Yes(4);
            h.wait(&card, 120);
            h.press(&card, Keys::A);
        }
    }
}
#[test]
fn card_picture_with_refused_eye() {
    let card = Mem::new();
    let mut bytes = Vec::new();
    page::Page { w: 32, h: 24, flat: vec![0x801f; 768], ..Default::default() }
        .write(|v| {
            bytes.extend_from_slice(v);
            Ok(())
        })
        .unwrap();
    card.put("/DCIM/red.png", bytes);
    let mut h = Hands::new(Booth::new());
    h.demo.seeing = Seeing::Failed(-1);
    h.wait(&card, 250);
    h.press(&card, Keys::LEFT);
    // the big button does not count for a camera that is not there: it opens the photographs
    h.press(&card, Keys::A);
    assert_eq!(h.page.timer, Timer::Still);
    assert!(matches!(h.page.wants(), Some(Want::Picture)));
    h.page.given(Given::Nothing);
    h.press(&card, Keys::X);
    assert!(matches!(h.page.wants(), Some(Want::Picture)));
    assert_eq!(h.page.eye, Eye::Off);
    h.page.given(Given::File("/DCIM/red.png".into()));
    h.wait(&card, 2000);
    assert!(h.page.print.full(), "{:?}", h.page.failure);
    assert_eq!(h.page.print.raw[W * 20 + 20], 0x801f);
    assert!(!h.page.unsaved());
}
struct Full(Mem);
impl Files for Full {
    fn open(&self, p: &str) -> Res<Box<dyn ft_base::Source>> {
        self.0.open(p)
    }
    fn size(&self, p: &str) -> Res<u64> {
        self.0.size(p)
    }
    fn list(&self, p: &str, each: &mut dyn FnMut(ft_base::Entry) -> bool) -> Res<()> {
        self.0.list(p, each)
    }
    fn make_dir(&self, p: &str) -> Res<()> {
        self.0.make_dir(p)
    }
    fn remove(&self, p: &str) -> Res<()> {
        self.0.remove(p)
    }
    fn rename(&self, p: &str, q: &str) -> Res<()> {
        self.0.rename(p, q)
    }
    fn write(&self, _: &str, _: &[u8]) -> Res<()> {
        Err(Error::Full)
    }
    fn write_at(&self, _: &str, _: u64, _: &[u8]) -> Res<()> {
        Err(Error::Full)
    }
    fn free(&self) -> Res<u64> {
        Ok(0)
    }
}
#[test]
fn full_card_and_no_card() {
    let card = Mem::new();
    let mut h = start(&card);
    snap(&mut h, &Full(Mem::new()), 31);
    assert_eq!(h.page.keeper.failed(), Some(Error::Full));
    assert_eq!(h.page.timer, Timer::Dry);
    h.wait(&card, 500);
    assert!(!h.page.unsaved());
    let mut h = start(&card);
    snap(&mut h, &ft_base::Mortal::new(&card, 0), 31);
    assert!(h.page.keeper.failed().is_some());
    assert_eq!(h.page.timer, Timer::Dry);
    h.wait(&card, 500);
    assert!(!h.page.unsaved());
}
fn one(card: &Mem) -> Hands<Booth> {
    let mut h = start(card);
    h.press(card, Keys::B);
    h.press(card, Keys::LEFT);
    h.press(card, Keys::A);
    snap(&mut h, card, 0x7e0);
    h
}
#[test]
fn tools_and_unsteady_hand() {
    let card = Mem::new();
    let mut h = one(&card);
    for _ in 0..5 {
        for x in [232., 234., 231.] {
            h.frame(&card, Some((x, 25.)), Keys(0))
        }
    }
    h.wait(&card, 200);
    h.press(&card, Keys::A);
    h.press(&card, Keys::B);
    let ink = |h: &Hands<Booth>| h.page.easel.as_ref().unwrap().canvas.layer(1).iter().filter(|&&p| p != 0).count();
    assert!(ink(&h) > 0);
    h.press(&card, Keys::X);
    assert_eq!(ink(&h), 0);
    h.tap(&card, (100., 178.));
    assert!(ink(&h) > 0);
    h.tap(&card, (156., 216.));
    for _ in 0..7 {
        h.tap(&card, (119., 24.));
    }
    h.press(&card, Keys::X);
    assert!(!h.page.edit.word.is_empty());
    h.tap(&card, (100., 86.));
    h.tap(&card, (192., 215.));
    for n in 0..12 {
        h.tap(&card, (232. + 32. * (n % 3) as f32, 25. + 32. * (n / 3) as f32));
        assert_eq!(h.page.print.frame, n);
    }
    h.tap(&card, (228., 215.));
    for n in 0..12 {
        h.tap(&card, (232. + 32. * (n % 3) as f32, 25. + 32. * (n / 3) as f32));
        assert_eq!(h.page.print.film, n);
    }
    let mut x = 77u32;
    for _ in 0..5000 {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
        let xy = match x % 13 {
            0 | 1 | 2 => None,
            3 => Some((48. + ((x >> 11) % 3) as f32 * 36., 216.)),
            _ => Some((8. + (x >> 19) as f32 % 303., 10. + (x >> 6) as f32 % 181.)),
        };
        h.frame(&card, xy, if x % 17 == 0 { Keys::X } else { Keys(0) });
        h.page.uploads(&mut vec![]);
    }
    h.wait(&card, 4500);
    assert!(!h.page.unsaved());
    let mut uploads = vec![];
    h.page.leave(&mut vec![]);
    h.page.uploads(&mut uploads);
    assert!(uploads.iter().all(|u| matches!(u.what, Fill::Drop)));
    assert!(uploads.len() >= 3);
}

#[test]
fn lid_while_it_counts() {
    let card = Mem::new();
    let mut h = start(&card);
    h.wait(&card, 1200);
    assert!(matches!(h.page.timer, Timer::Count(_)));
    h.page.hand_in(&mut vec![]);
    h.demo.seeing = Seeing::Opening;
    h.wait(&card, 700);
    h.demo.seeing = Seeing::Yes(9);
    h.wait(&card, 5000);
    // nobody is photographed who has just opened the lid
    assert_eq!((h.page.timer.lamp(), h.page.print.count), (0, 0));
    // the same when it was just being taken
    h.press(&card, Keys::A);
    for _ in 0..230 {
        if matches!(h.page.timer, Timer::Shot(_)) {
            break;
        }
        h.frame(&card, None, Keys(0));
    }
    assert!(matches!(h.page.timer, Timer::Shot(_)));
    h.page.hand_in(&mut vec![]);
    *h.demo.shot.borrow_mut() = Some(Shot::Picture { w: 80, h: 60, left: vec![31; 4800], right: None });
    h.wait(&card, 2000);
    assert_eq!((h.page.timer == Timer::Still, h.page.print.count), (true, 0));
    h.press(&card, Keys::A);
    snap(&mut h, &card, 0x7e0);
    assert_eq!((h.page.print.count, h.page.print.raw[20 * W + 20]), (1, 0x83e0));
    h.page.hand_in(&mut vec![]);
    h.wait(&card, 5000);
    assert_eq!((h.page.timer == Timer::Still, h.page.print.count, h.page.unsaved()), (true, 1, false));
}
#[test]
fn shutter_before_the_camera_sees() {
    let card = Mem::new();
    let mut h = Hands::new(Booth::new());
    h.demo.seeing = Seeing::Opening;
    h.wait(&card, 100);
    h.press(&card, Keys::A);
    h.wait(&card, 4000);
    assert_eq!(h.page.timer, Timer::Count(3000));
    h.demo.seeing = Seeing::Failed(-2);
    h.wait(&card, 50);
    assert_eq!(h.page.timer, Timer::Still);
}
#[test]
fn leaves_a_full_card() {
    let card = Mem::new();
    let full = Full(Mem::new());
    let mut h = start(&card);
    snap(&mut h, &full, 31);
    h.press(&full, Keys::B);
    h.press(&full, Keys::B);
    h.wait(&full, 6000);
    assert!(h.page.back(), "the way out is shut");
}
#[test]
fn paper_comes_out_once() {
    let card = Mem::new();
    let mut h = one(&card);
    for _ in 0..300 {
        h.frame(&card, None, Keys(0));
        h.page.uploads(&mut vec![]);
    }
    assert_eq!((h.page.pan, h.page.feed), (1., 1.));
    // a sticker prints the small copies anew without moving the paper
    h.tap(&card, (100., 80.));
    assert!(h.page.prints.pending());
    let mut n = 0;
    while h.page.prints.pending() {
        h.frame(&card, None, Keys(0));
        h.page.uploads(&mut vec![]);
        n += 1;
        assert!(n < 40);
    }
    assert_eq!(h.page.feed, 1.);
}

#[test]
fn stickers_of_ones_own() {
    let card = Mem::new();
    let p = page::Page { w: 48, h: 40, flat: vec![0x83ff; 48 * 40], ..Default::default() };
    ft_drawer::stamps::save(&card, None, &p).unwrap();
    let mut h = one(&card);
    h.wait(&card, 300);
    assert_eq!(h.page.edit.stamps.len(), 25);
    for _ in 0..2 {
        h.tap(&card, (265., 170.));
    }
    h.tap(&card, (232., 25.));
    h.tap(&card, (100., 80.));
    let ink = h.page.easel.as_ref().unwrap().canvas.layer(1).iter().filter(|&&p| p == 0x83ff).count();
    assert_eq!(ink, 48 * 40);
    // its place on the sheet is empty now, and the third sheet is the last
    h.tap(&card, (232., 25.));
    h.tap(&card, (60., 80.));
    assert_eq!(h.page.edit.pick(&h.page.print), None);
    h.tap(&card, (265., 170.));
    assert_eq!(h.page.edit.page, 0);
}
/// The words stay on their sheet: gone on with, rubbed out, taken back.
#[test]
fn words_stay() {
    let card = Mem::new();
    let mut h = one(&card);
    let text = |h: &Hands<Booth>| h.page.edit.draft.as_ref().unwrap().editor.text().to_string();
    h.tap(&card, (156., 216.));
    h.tap(&card, (119., 26.));
    let date = text(&h);
    assert!(!date.is_empty());
    h.press(&card, Keys::X);
    assert!(h.page.edit.draft.is_none());
    h.tap(&card, (100., 86.));
    h.tap(&card, (265., 170.));
    assert_eq!(text(&h), date);
    h.tap(&card, (119., 26.));
    assert_eq!(text(&h), [&*date, &date].concat());
    h.tap(&card, (271., 26.));
    assert_eq!(text(&h), date);
    // also when it was left without placing them
    h.tap(&card, (119., 26.));
    h.press(&card, Keys::B);
    h.tap(&card, (265., 170.));
    assert_eq!(text(&h), [&*date, &date].concat());
    h.press(&card, Keys::B);
    assert!(!h.page.back());
}
#[test]
fn another_strip() {
    let card = Mem::new();
    let mut h = one(&card);
    h.wait(&card, 3500);
    (0..40).for_each(|_| h.page.uploads(&mut vec![]));
    h.tap(&card, (100., 80.));
    assert_ne!(h.page.edit.used, 0);
    h.may = (true, false);
    h.press(&card, Keys::Y);
    h.press(&card, Keys::A);
    // the window is there again, while the first one still waits for the card
    h.wait(&card, 1500);
    let p = &h.page;
    assert_eq!((p.print.count, p.pan, p.feed, p.edit.used), (0, 0., 0., 0));
    assert!(p.unsaved() && p.live() && p.easel.is_none() && p.keeper.is_new());
    h.press(&card, Keys::A);
    h.wait(&card, 1000);
    assert_eq!(h.page.timer, Timer::Dry);
    h.may = (true, true);
    snap(&mut h, &card, 0xf800);
    h.wait(&card, 3500);
    assert!(h.page.print.full() && !h.page.unsaved());
    let notes = store::list(&card, "2026-12").unwrap();
    assert_eq!(notes.len(), 2);
    let ink = |n: &store::Note| {
        let p = page::read(&card.read(&n.path(), 512 * 1024).unwrap()).unwrap();
        p.layers[W * H..].iter().filter(|&&v| v != 0).count()
    };
    let mut inks: Vec<_> = notes.iter().map(ink).collect();
    inks.sort();
    assert!(inks[0] == 0 && inks[1] > 0);
    // left in the middle: the pictures of the chip are given back
    (0..40).for_each(|_| h.page.uploads(&mut vec![]));
    h.press(&card, Keys::Y);
    h.press(&card, Keys::A);
    h.wait(&card, 100);
    let (mut out, mut all) = (vec![], vec![]);
    h.page.uploads(&mut out);
    h.page.leave(&mut vec![]);
    h.page.uploads(&mut all);
    out.append(&mut all);
    for tex in 0..3 {
        assert!(out.iter().any(|u| u.tex == Tex::page(tex) && matches!(u.what, Fill::Drop)), "{tex}");
    }
}
#[test]
fn the_curtain_stays() {
    let card = Mem::new();
    let mut h = Hands::new(Booth::new());
    h.demo.seeing = Seeing::Yes(5);
    h.wait(&card, 160);
    assert!(h.demo.kept.is_empty());
    h.press(&card, Keys::DOWN);
    h.press(&card, Keys::DOWN);
    assert_eq!(h.demo.kept.last().unwrap(), &(crate::page::BOOTH, vec![2]));
    let kept = core::mem::take(&mut h.demo.kept);
    let mut h = Hands::new(Booth::new());
    h.demo.kept = kept;
    h.wait(&card, 160);
    assert_eq!((h.page.curtain, h.demo.kept.len()), (2, 2));
}
