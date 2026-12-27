//! Many themes to choose from
use super::*;

/// The sheet is open, with twenty themes on three pages.
fn open(now: i32) -> Rig {
    const NAMES: [&str; 20] = [
        "가", "나", "다", "라", "마", "바", "사", "아", "자", "차", "카", "타", "파", "하", "거", "너", "더", "러",
        "머", "버",
    ];
    let mut r = rig();
    r.view.screens.offers = || (0..).zip(NAMES.map(|n| [n; 2])).collect();
    r.demo.settings[Setting::Theme as usize] = now;
    r.tap_on(at::TABS[4]);
    r.press(Keys::DOWN);
    r.press(Keys::UP);
    r.press(Keys::A);
    r.wait(400);
    r.wishes();
    r
}
fn wide() -> [f32; 2] {
    [10.0, 310.0]
}
/// Names on the page that is seen
fn seen(r: &mut Rig) -> String {
    let [from, to] = wide();
    r.seen("choice").into_iter().filter(|c| c.1.x >= from && c.1.x + c.1.w <= to).map(|c| c.0).collect()
}
#[test]
fn nine_to_a_page() {
    let mut r = open(0);
    assert_eq!(seen(&mut r), "가나다라마바사아자");
    // to the left goes on, once for each push, and nobody is put on by it
    r.drag((250.0, 100.0), (100.0, 104.0), 150);
    r.wait(700);
    assert_eq!(seen(&mut r), "차카타파하거너더러");
    // from the edge of the sheet as well; a small way springs back
    r.drag((160.0, 200.0), (130.0, 200.0), 600);
    r.wait(700);
    assert_eq!(seen(&mut r), "차카타파하거너더러");
    r.press(Keys::R);
    assert_eq!(seen(&mut r), "머버");
    r.press(Keys::R);
    r.press(Keys::ZL);
    r.press(Keys::L);
    r.press(Keys::L);
    assert_eq!(seen(&mut r), "가나다라마바사아자");
    assert_eq!(r.wishes(), [], "L and R turn pages and leave the song alone");
    r.demo.status.date.sec = 0;
    assert_eq!(r.idle(20_000), (0, 0));
}
/// Every name of a theme stands whole below its picture
#[test]
fn names_have_room() {
    let r = open(0);
    let wide = r.view.screens.sheet.as_ref().unwrap().line(0).w - 4.0;
    for names in crate::themes::ALL.iter().map(|t| t.name) {
        for n in names {
            let w = r.view.letters.width(Font::Body, n) as f32;
            assert!(w <= wide, "{n} {w} {wide}");
        }
    }
}
#[test]
fn nine_prints_share_their_orders() {
    use ft_draw::Cmd;
    for theme in [skin::SHOP, skin::LAGOON, skin::BOOK] {
        for language in [1, 2] {
            let mut r = rig();
            r.demo.settings[Setting::Theme as usize] = theme;
            r.demo.settings[Setting::Language as usize] = language;
            r.demo.settings[Setting::Letters as usize] = 1;
            r.view = View::new(fonts()).unwrap();
            r.view.screens.offers = || (0..12).map(|n| (n, ["음반 가게", "Record Shop"])).collect();
            r.wait(400);
            r.tap_on(at::TABS[4]);
            r.press(Keys::DOWN);
            r.press(Keys::UP);
            r.press(Keys::A);
            r.wait(400);
            let mut prints = Vec::new();
            let mut orders = 0;
            for cmd in &r.view.bottom.cmds {
                if let Cmd::Tris { tex, count, .. } = cmd {
                    orders += 1;
                    if *tex == crate::art::thumbs::ALL {
                        prints.push(*count);
                    }
                }
            }
            assert_eq!(prints.iter().sum::<u32>(), 9 * 6);
            assert!(prints.len() <= 4 && orders <= 40, "{theme} {language}: {prints:?}, {orders} orders");
        }
    }
}
#[test]
fn a_touch_puts_it_on_and_the_sheet_stays() {
    let mut r = open(19);
    assert_eq!(seen(&mut r), "머버");
    assert_eq!(r.on("choice"), ["버"]);
    // a place without a theme does nothing
    r.tap(250.0, 150.0);
    r.press(Keys::L);
    for name in ["거", "차"] {
        r.tap_name("choice", name);
        assert_eq!(r.on("choice"), [name]);
    }
    assert_eq!(r.wishes(), [Intent::Set(Setting::Theme, 14), Intent::Set(Setting::Theme, 9)]);
    r.tap(160.0, 220.0);
    assert!(r.names("choice").is_empty());
}
#[test]
fn buttons_go_from_picture_to_picture() {
    let mut r = open(0);
    for (k, name) in [
        (Keys::RIGHT, "나"),
        (Keys::DOWN, "마"),
        (Keys::DOWN, "아"),
        (Keys::DOWN, "카"),
        (Keys::LEFT, "차"),
        (Keys::LEFT, "자"),
        (Keys::UP, "바"),
    ] {
        r.press(k);
        assert_eq!(r.chosen("choice"), name);
        assert!(seen(&mut r).contains(name));
    }
    r.press(Keys::A);
    assert_eq!(r.wishes(), [Intent::Set(Setting::Theme, 5)]);
    // the last page has two
    r.press(Keys::R);
    r.press(Keys::R);
    assert_eq!(r.chosen("choice"), "버");
    r.press(Keys::RIGHT);
    r.press(Keys::DOWN);
    assert_eq!(r.chosen("choice"), "버");
}
/// All languages, twelve to a page, each by its own name
#[test]
fn languages_are_chosen_from_pages() {
    let mut r = rig();
    r.demo.languages = (1..=58).collect();
    r.tap_on(at::TABS[4]);
    r.press(Keys::DOWN);
    r.press(Keys::A);
    r.wait(400);
    r.wishes();
    assert_eq!(r.on("choice"), ["본체 언어"]);
    let names = |r: &mut Rig| -> Vec<String> {
        let [from, to] = wide();
        r.seen("choice").into_iter().filter(|c| c.1.x >= from && c.1.x + c.1.w <= to).map(|c| c.0).collect()
    };
    let mut all = Vec::new();
    for _ in 0..5 {
        all.extend(names(&mut r));
        r.press(Keys::R);
        r.wait(400);
    }
    assert_eq!(all.len(), 59);
    assert!(ft_text::tongue::ALL.iter().zip(&all[1..]).all(|(t, name)| t.name == name));
    // put on at once, and the sheet stays
    r.press(Keys::L);
    r.press(Keys::L);
    r.press(Keys::L);
    r.press(Keys::L);
    r.wait(400);
    r.tap_name("choice", "English");
    assert_eq!(r.wishes(), [Intent::Set(Setting::Language, 2)]);
    assert_eq!(r.on("choice"), ["English"]);
}
/// A language needs more room for a setting than its line has: the line shows the present value, and that opens all of them.
#[test]
fn values_without_room_are_in_a_sheet() {
    use crate::words::{Words, ENGLISH};
    use ft_text::{
        tongue,
        words::{file, Pair},
    };
    let n = tongue::by_code("fi").unwrap();
    let long = file(&[(Pair(KOREAN.dim, ENGLISH.dim), "Näytöt sammuvat itsestään tämän ajan jälkeen")]);
    // nobody else in these tests speaks Finnish
    crate::words::keep(Words::load(&tongue::ALL[n], &long).unwrap());
    let mut r = rig();
    r.demo.settings[Setting::Language as usize] = n as i32 + 1;
    r.demo.settings[Setting::Dim as usize] = 60;
    r.tap_on(at::TABS[4]);
    r.wait(100);
    let narrow = |r: &Rig| r.view.screens.lines.iter().filter(|l| matches!(l, Line::Few(..))).count();
    assert_eq!(narrow(&r), 1);
    let i = r.view.screens.lines.iter().position(|l| matches!(l, Line::Few(Setting::Dim, _, "1m")));
    r.view.screens.set.choose(i.unwrap() as u32, true);
    r.press(Keys::A);
    r.wait(400);
    assert_eq!((r.seen("choice").len(), r.on("choice")), (4, vec!["1m".to_string()]));
    r.tap_name("choice", "3m");
    assert_eq!(r.wishes(), [Intent::Set(Setting::Dim, 180)]);
    r.demo.settings[Setting::Language as usize] = 2;
    r.wait(100);
    assert_eq!(narrow(&r), 0);
}
