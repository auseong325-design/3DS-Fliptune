// SPDX-License-Identifier: GPL-3.0-only
//! Books, in shots/reader/:
//!     cargo run --release -p ft-table --example reader [ko|en|ko-large-left|en-large] [name]
//!     … reader ko odd|none|states|sent     books that cannot be read; none; what is seldom seen
//! The books are invented (`art/reader/samples.py`).
mod common;
use common::Desk;
use ft_base::Mem;
use ft_view::{
    keys::{self, Key},
    toy::Given,
    Keys,
};

fn sample(name: &str) -> Vec<u8> {
    std::fs::read(common::root().join("tools/desk/books").join(name)).unwrap()
}
fn card(ko: bool) -> Mem {
    let m = Mem::new();
    let some = |n: usize| vec![b'x'; n];
    if ko {
        m.put("/Books/소설/등대로 가는 길.epub", sample("ko/story.epub"));
        for (n, k) in
            [("겨울 정원 1", 300), ("겨울 정원 2", 320), ("겨울 정원 3", 310), ("바람이 부는 쪽으로 걸었다", 900)]
        {
            m.put(&format!("/Books/소설/{n}.epub"), some(k << 10));
        }
        m.put("/Books/소설/세계의 끝에서 보내는 아주 긴 제목의 편지와 그 답장들 상.pdf", some(5 << 20));
        m.put("/Books/소설/비 오는 날의 기록.txt", sample("ko/text.txt"));
        m.put("/Books/소설/The Long Way Round.mobi", some(700 << 10));
        m.put("/Books/적어 둔 것/짐 싸기.md", sample("ko/list.md"));
        m.put("/Books/적어 둔 것/2025 가계부.xlsx", some(80 << 10));
        m.put("/Books/적어 둔 것/회의록.hwp", some(90 << 10));
    } else {
        m.put("/Books/Novels/The Road to the Lighthouse.epub", sample("en/story.epub"));
        for (n, k) in
            [("Winter Garden 1", 300), ("Winter Garden 2", 320), ("Winter Garden 3", 310), ("Where the Wind Goes", 900)]
        {
            m.put(&format!("/Books/Novels/{n}.epub"), some(k << 10));
        }
        m.put("/Books/Novels/Letters from the Far End of the World, with All the Answers.pdf", some(13 << 20));
        m.put("/Books/Novels/Notes on a rainy day.txt", sample("en/text.txt"));
        m.put("/Books/Novels/The Long Way Round.mobi", some(700 << 10));
        m.put("/Books/Kept/Packing.md", sample("en/list.md"));
        m.put("/Books/Kept/Accounts 2025.xlsx", some(80 << 10));
    }
    let comics = if ko { "만화/고양이와 우산" } else { "Comics/The Cat and the Umbrella" };
    for i in 1..=6 {
        m.put(&format!("/Books/{comics} {i:02}.cbz"), sample("cat.cbz"));
    }
    m.put(&format!("/Books/{comics} 07.cbr"), some(1 << 20));
    m
}
/// Steps the cross down to a line of the sheet (Y) and takes it, so many times.
fn choose(d: &mut Desk, line: usize, times: usize) {
    d.press(Keys::Y);
    d.wait(300);
    for _ in 0..line {
        d.press(Keys::DOWN);
    }
    for _ in 0..times {
        d.press(Keys::A);
        d.wait(100);
    }
    d.wait(300);
}
fn close(d: &mut Desk) {
    d.press(Keys::B);
    d.wait(700);
}
fn crate_(d: &mut Desk, ko: bool) {
    d.wait(50);
    d.shot("first");
    d.wait(1500);
    d.shot("crate");
    for _ in 0..2 - ko as u32 {
        d.press(Keys::DOWN);
    }
    d.wait(1200);
    d.shot("novels");
    // the story is the fourth
    for _ in 0..3 {
        d.press(Keys::RIGHT);
    }
    d.wait(1500);
    d.shot("story");
    d.stroke(&[(250.0, 100.0), (120.0, 100.0), (30.0, 100.0)], 160);
    d.wait(1500);
    d.shot("thrown");
}
fn text(d: &mut Desk, ko: bool) {
    d.press(Keys::A);
    d.strip("opening", 6, 60);
    d.wait(1200);
    d.shot("page");
    d.press(Keys::A);
    d.strip("turning", 8, 40);
    d.wait(600);
    d.shot("page2");
    d.press(Keys::DOWN);
    d.wait(900);
    d.shot("chapter");
    d.press(Keys::X);
    d.wait(500);
    d.shot("large");
    d.press(Keys::X);
    d.tap(300.0, 190.0);
    d.wait(300);
    d.press(Keys::Y);
    d.wait(400);
    d.shot("sheet");
    close(d);
    choose(d, 1, 1);
    d.wait(300);
    d.shot("contents");
    close(d);
    choose(d, 3, 2);
    d.press(Keys::DOWN);
    d.press(Keys::A);
    d.wait(300);
    d.shot("sheet-stays");
    close(d);
    d.shot("cream-wide");
    choose(d, 4, 1);
    close(d);
    d.shot("night");
    choose(d, 2, 1);
    d.wait(300);
    // a word that stands in both stories
    for c in if ko { "tlrP" } else { "clock" }.chars() {
        const ROWS: &str = "qwertyuiopasdfghjklzxcvbnm";
        if c.is_uppercase() {
            d.tap(20.0, 130.0);
        }
        let key = Key::Letter(ROWS.find(c.to_ascii_lowercase()).unwrap() as u8);
        let at = keys::Face::LATIN.places().find(|k| k.0 == key).unwrap().1.middle();
        d.hold(at.0, at.1, 50);
        d.wait(80);
    }
    d.shot("find");
    d.press(Keys::A);
    d.wait(1500);
    d.shot("found");
    close(d);
    choose(d, 4, 1);
    close(d);
    choose(d, 5, 1);
    close(d);
    d.shot("side");
    d.press(Keys::A);
    d.strip("side-turning", 6, 50);
    d.wait(600);
    choose(d, 5, 1);
    close(d);
    d.shot("side-right");
    choose(d, 5, 1);
    close(d);
    d.press(Keys::B);
    d.wait(900);
    d.shot("put-back");
}
fn comic(d: &mut Desk) {
    for _ in 0..4 {
        d.press(Keys::UP);
    }
    d.wait(1000);
    d.press(Keys::A);
    d.wait(2500);
    d.shot("comic");
    d.press(Keys::X);
    d.wait(1500);
    d.shot("comic-large");
    d.press(Keys::B);
    d.wait(300);
    for _ in 0..4 {
        d.press(Keys::A);
        d.wait(900);
    }
    d.shot("comic-wide");
}
/// Books that nobody can open, or hardly: why stands on the slip.
fn odd(d: &mut Desk) {
    d.wait(1500);
    for name in ["long", "locked", "copy", "broken", "rar", "text", "notes", "far"] {
        d.wait(1200);
        d.shot(&format!("odd-{name}"));
        if matches!(name, "long" | "text" | "notes" | "far") {
            d.press(Keys::A);
            d.wait(1500);
            d.shot(&format!("odd-{name}-open"));
            d.press(Keys::B);
            d.wait(800);
        }
        d.press(Keys::RIGHT);
    }
}
fn odd_card() -> Mem {
    let m = Mem::new();
    let data = |n: &str| std::fs::read(common::root().join("crates/books/tests/data").join(n)).unwrap();
    let long = "아주 아주 긴 이름을 가진 책 그리고 그 뒤에 붙은 부제목과 또 하나의 부제목, 출판사 이름까지 모두 적힌 파일 (완결) [개정판] 12";
    let line = "띄어쓰기도없이계속이어지는글은어디에서끊어야할지모른다".repeat(300);
    m.put(&format!("/1/{long}.txt"), line.into_bytes());
    m.put("/2/암호.hwp", data("hwp-password.hwp"));
    m.put("/3/배포용.hwp", data("hwp-copy.hwp"));
    m.put("/4/깨진 책.epub", vec![7; 9000]);
    m.put("/5/묶음.rar", vec![7; 9000]);
    m.put("/5/묶음.cbr", vec![7; 9000]);
    m.put("/6/빈 글.txt", vec![]);
    m.put("/7/비 오는 날의 기록.txt", sample("ko/text.txt"));
    m.put("/8/짐 싸기.md", sample("ko/list.md"));
    // letters from the second font files, some from the right to the left
    let far = "# الباب الأول\n\nكان القطار يقف عند الشاطئ كل صباح، ثم يمضي ببطء نحو المدينة القديمة.\n\n## פרק שני\n\nהרכבת עצרה ליד הים והמשיכה לאט אל העיר.\n\n- Поезд стоял у моря.\n- Το τρένο στάθηκε.\n- รถไฟหยุดที่ทะเล\n";
    m.put("/9/قطار البحر.md", far.as_bytes().to_vec());
    m
}
/// A list of chapters without an end, everything that a text can have in it, and comics with a page that is damaged
fn states_card() -> Mem {
    let m = Mem::new();
    let mut long = String::from("# 앞머리에 적는 말\n\n");
    for i in 1..=280 {
        long += &format!("## {i}장. 비가 그친 뒤에 역 앞에서 만난 사람과 오래 나눈 이야기 그 {i}\n\n");
        long += &"역 앞에는 아무도 없었다. 우산을 접고 시계를 보니 아직 이른 시각이었다. ".repeat(12);
        long += "\n\n";
        if i % 3 == 0 {
            long += "| 날 | 간 곳 | 쓴 돈 |\n|---|---|---|\n| 3 | 바닷가 | 12,000 |\n| 4 | 오래된 등대와 그 옆의 작은 찻집 | 8,500 |\n\n";
        }
        if i % 4 == 0 {
            long += "- 우산\n- **따뜻한 옷** 두 벌\n- 작은 불빛 하나\n\n> 바람이 부는 쪽으로 걸었다.\n\n";
        }
    }
    m.put("/Books/긴 이야기.md", long.into_bytes());
    m.put("/Books/빈 글.txt", b"\n\n \n".to_vec());
    let line = |i| {
        format!("{i}번째 날에도 비가 왔다. 역 앞에는 아무도 없었다. 우산을 접고 시계를 보니 아직 이른 시각이었다.\n")
    };
    m.put("/Books/이어지는 글.txt", (1..3000).map(line).collect::<String>().into_bytes());
    let mut cat = sample("cat.cbz");
    // the second page
    cat[24_900..50_000].fill(0x55);
    m.put("/Comics/고양이와 우산.cbz", cat);
    m
}
fn states(d: &mut Desk) {
    let pages = |d: &mut Desk, n: usize| {
        for _ in 0..n {
            d.press(Keys::A);
            d.wait(500);
        }
    };
    // the music has the card
    d.may = (false, false);
    d.wait(600);
    d.shot("states-searching");
    d.may = (true, true);
    d.wait(1500);
    d.shot("states-crate");
    d.press(Keys::A);
    d.wait(1200);
    pages(d, 1);
    // eight corners, and the hand that wants a ninth
    for _ in 0..8 {
        d.tap(300.0, 190.0);
        pages(d, 2);
    }
    d.shot("states-table");
    d.tap(300.0, 190.0);
    d.wait(500);
    d.shot("states-nine-corners");
    d.press(Keys::B);
    d.wait(300);
    choose(d, 1, 1);
    d.shot("states-contents");
    d.stroke(&[(160.0, 150.0), (160.0, 20.0)], 100);
    d.wait(300);
    d.shot("states-contents-low");
    d.hold(200.0, 186.0, 300);
    d.frame(Some((262.0, 186.0)), Keys(0));
    d.shot("states-ruler");
    d.wait(900);
    d.shot("states-from-ruler");
    d.press(Keys::DOWN);
    d.strip("states-chapter", 8, 50);
    choose(d, 4, 1);
    d.shot("states-night-sheet");
    d.press(Keys::B);
    d.wait(300);
    choose(d, 5, 1);
    d.shot("states-side-sheet");
    d.press(Keys::B);
    d.wait(300);
    d.shot("states-side");
    choose(d, 5, 2);
    d.press(Keys::B);
    d.wait(300);
    d.press(Keys::B);
    d.wait(900);
    d.press(Keys::RIGHT);
    d.wait(900);
    d.press(Keys::A);
    d.wait(900);
    d.shot("states-empty");
    d.press(Keys::B);
    d.wait(900);
    d.press(Keys::RIGHT);
    d.wait(900);
    // no chapters: ten pages
    d.press(Keys::A);
    d.wait(900);
    d.press(Keys::DOWN);
    d.strip("states-ten-pages", 10, 48);
    d.press(Keys::B);
    d.wait(900);
    // the card is pulled out
    d.pulled = true;
    d.press(Keys::RIGHT);
    d.wait(900);
    d.shot("states-card-away");
    d.press(Keys::A);
    d.wait(900);
    d.shot("states-card-away-open");
    d.press(Keys::B);
    d.wait(900);
    d.pulled = false;
    d.wait(5000);
    d.shot("states-card-back");
    d.press(Keys::A);
    d.wait(30);
    d.shot("states-comic-loads");
    d.wait(1200);
    pages(d, 1);
    d.shot("states-damaged");
    d.press(Keys::X);
    d.wait(500);
    d.shot("states-damaged-large");
    d.press(Keys::A);
    d.shot("states-large-next");
    d.wait(900);
    d.press(Keys::B);
    d.wait(300);
    pages(d, 3);
    d.wait(500);
    d.shot("states-comic-wide");
    d.press(Keys::X);
    d.wait(700);
    d.shot("states-comic-wide-large");
    d.press(Keys::B);
    d.wait(300);
    choose(d, 4, 1);
    d.press(Keys::B);
    d.wait(300);
    d.wait(900);
    d.shot("states-comic-side-wide");
    d.press(Keys::X);
    d.wait(700);
    d.shot("states-comic-side-large");
    d.press(Keys::B);
    d.wait(300);
    d.press(Keys::A);
    d.strip("states-comic-side-turning", 6, 48);
    d.wait(900);
    d.shot("states-comic-side");
    d.press(Keys::X);
    d.wait(700);
    d.shot("states-comic-side-page-large");
}
/// Sticky notes on the first pages of a book, one drawn and two typed, in all three ways to hold it
fn notes(d: &mut Desk) {
    d.wait(1500);
    d.shot("notes-strips");
    d.tap(307.0, 48.0);
    d.strip("notes-unfolds", 5, 48);
    d.wait(400);
    d.shot("notes-drawn");
    d.tap(307.0, 22.0);
    d.wait(600);
    d.shot("notes-typed");
    d.press(Keys::B);
    d.wait(300);
    d.press(Keys::A);
    d.strip("notes-turns", 5, 60);
    d.wait(400);
    for name in ["left", "right"] {
        d.press(Keys::Y);
        d.wait(300);
        d.shot(&format!("notes-{name}-slip"));
        (0..5).for_each(|_| d.press(Keys::DOWN));
        d.press(Keys::A);
        close(d);
        d.press(if name == "left" { Keys::UP } else { Keys::DOWN });
        d.wait(700);
        // the strip at the outer edge of the page on the lower screen
        let at = if name == "left" { (272.0, 227.0) } else { (48.0, 227.0) };
        d.shot(&format!("notes-{name}"));
        d.tap(at.0, at.1);
        d.wait(500);
        d.shot(&format!("notes-{name}-open"));
        d.press(Keys::B);
        d.wait(300);
        if name == "left" {
            d.press(Keys::DOWN);
            d.wait(700);
        }
    }
}
fn notes_card() -> Mem {
    let card = card(true);
    let one = |name: &str, more: &str| {
        format!(
            "[{name}]\nkind=sticky\ndate=2026-12-20 09:00\npin=page\nsong=/Books/소설/비 오는 날의 기록.txt\n{more}\n"
        )
    };
    // an umbrella in the rain
    let (w, h) = ft_drawer::sticky::SIZE;
    let mut layers = vec![0u16; 2 * w * h];
    for i in 0..w * h {
        let (x, y) = ((i % w) as f32 - 96.0, (i / w) as f32 - 70.0);
        let roof = (x.hypot(y) - 44.0).abs() < 1.6 && y < 0.0 || y.abs() < 1.4 && x.abs() < 44.0;
        let stick =
            x.abs() < 1.4 && (0.0..46.0).contains(&y) || ((x - 7.0).hypot(y - 46.0) - 7.0).abs() < 1.4 && y > 46.0;
        let rain = (i / w) % 23 < 9
            && (i % w + (i / w) / 23 * 17 + (i / w) % 23 / 3) % 41 < 2
            && x.hypot(y) > 52.0
            && y < 40.0;
        layers[w * h + i] =
            if roof || stick { 0x8000 | 6 << 10 | 5 << 5 | 7 } else { rain as u16 * (0x8000 | 20 << 10 | 10 << 5 | 5) };
    }
    let mut png = vec![];
    let page =
        ft_drawer::page::Page { w, h, layers, flat: vec![0xFFFF; w * h], active: 1, paper: 7, ..Default::default() };
    page.write(|b| Ok(png.extend_from_slice(b))).unwrap();
    let dir = "/3ds/Fliptune/Drawer/2026-12";
    card.put(&format!("{dir}/1220-0900.txt"), "비 오는 날\n버스 창가 자리".as_bytes().to_vec());
    card.put(&format!("{dir}/1220-0901.png"), png);
    card.put(&format!("{dir}/1220-0902.txt"), "사전에서 찾아볼 낱말 여러 개".as_bytes().to_vec());
    let ini = one("1220-0900.txt", "color=1\nat=0")
        + &one("1220-0901.png", "color=0\nat=120").replace("09:00", "09:01")
        + &one("1220-0902.txt", "color=3\nat=300").replace("09:00", "09:02");
    card.put(&format!("{dir}/month.ini"), ini.into_bytes());
    card
}
/// A book that another page has sent, and one that is not there any more
fn sent(d: &mut Desk, name: &str) {
    d.wait(900);
    d.shot(name);
}
fn main() {
    if std::env::args().nth(2).as_deref() == Some("states") {
        return common::looks_with("reader/states", states_card, |_, open| {
            states(&mut open(ft_table::page(ft_table::page::BOOK).unwrap()));
        });
    }
    if std::env::args().nth(2).as_deref() == Some("sent") {
        let books = [("sent", "/Comics/고양이와 우산.cbz"), ("sent-gone", "/Books/없는 책.epub")];
        return books.into_iter().for_each(|(name, path)| {
            common::looks_with(&format!("reader/{name}"), states_card, |_, open| {
                let mut page = ft_table::page(ft_table::page::BOOK).unwrap();
                page.given(Given::File(path.into()));
                sent(&mut open(page), name);
            });
        });
    }
    if std::env::args().nth(2).as_deref() == Some("notes") {
        return common::looks_with("reader/notes", notes_card, |_, open| {
            let mut page = ft_table::page(ft_table::page::BOOK).unwrap();
            page.given(Given::File("/Books/소설/비 오는 날의 기록.txt".into()));
            notes(&mut open(page));
        });
    }
    if std::env::args().nth(2).as_deref() == Some("odd") {
        return common::looks_with("reader/odd", odd_card, |_, open| {
            let mut d = open(ft_table::page(ft_table::page::BOOK).unwrap());
            odd(&mut d);
        });
    }
    if std::env::args().nth(2).as_deref() == Some("none") {
        return common::looks_with("reader/none", Mem::new, |_, open| {
            let mut d = open(ft_table::page(ft_table::page::BOOK).unwrap());
            d.wait(1000);
            d.shot("none");
        });
    }
    for ko in [true, false] {
        common::looks_with(
            "reader",
            || card(ko),
            |look, open| {
                if look.korean == ko {
                    let d = &mut open(ft_table::page(ft_table::page::BOOK).unwrap());
                    crate_(d, ko);
                    println!("crate {:?}", d.most);
                    text(d, ko);
                    println!("text {:?}", d.most);
                    comic(d);
                }
            },
        );
    }
}
