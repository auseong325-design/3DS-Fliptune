use ft_base::{Date, Files, Mem, Mortal};
use ft_drawer::{days, page::Page, stamps, store::*, tape::Tape, todo};
fn day() -> Date {
    Date { year: 2026, month: 12, day: 25, ..Date::default() }
}
#[test]
fn lists() {
    let mut l = days::List::read("hello\n02-29 birthday\n2026년 12월 26일: 눈\n".into(), day(), false).unwrap();
    let e: Vec<_> = l.entries().collect();
    assert_eq!(e[0].date.unwrap().day, 28);
    assert!(e[0].yearly);
    assert_eq!(e[1].text, "눈");
    l.remove(1).unwrap();
    assert!(l.text().starts_with("hello\n"));
    let t =
        Tape::read(b"\xef\xbb\xbf#EXTM3U\r\n#EXTINF:10.6,a\r\n#DSI-CUE:3\r\n/one\r\n#DSI-SIDE:B\r\n/two\r\n").unwrap();
    assert_eq!(t.time(false), (11, 0));
    assert_eq!(t.time(true), (0, 1));
    assert_eq!(Tape::read(t.encode().unwrap().as_bytes()).unwrap(), t);
    let m = Mem::new();
    let p = Page { w: 2, h: 1, flat: vec![0xffff, 0], ..Page::default() };
    let name = stamps::save(&m, None, &p).unwrap();
    assert_eq!(stamps::read(&m, Place::Ctr, &name).unwrap().flat, p.flat);
    assert_eq!(stamps::list(&m, Place::Ctr).unwrap(), [name]);
    for i in 0..300 {
        let m = Mem::new();
        m.put(&format!("{ROOT}/Days.txt"), b"01-01 old\n");
        let c = Mortal::new(m, i);
        let result = l.save(&c);
        let b = days::open(&c.card, Place::Ctr, day()).unwrap();
        assert!(b.text() == l.text() || b.text() == "01-01 old\n");
        if !c.dead() {
            result.unwrap();
            break;
        }
    }
}
#[test]
fn exchange() {
    let Ok(d) = std::env::var("FT_EXCHANGE") else { return };
    let m = Mem::new();
    let get = |name: &str| std::fs::read(format!("{d}/{name}")).unwrap();
    let put = |name: &str, b: &[u8]| std::fs::write(format!("{d}/{name}"), b).unwrap();
    for n in ["Drawer/2026-12/month.ini", "Drawer/2026-12/1225-0900.txt"] {
        m.put(&format!("/{n}"), get(n))
    }
    let mut n = list(&m, "2026-12").unwrap().pop().unwrap();
    assert_eq!(n.at, Some(555));
    n.at = Some(556);
    save(&m, &n, None, |s| s.put(b"abc")).unwrap();
    put("Drawer/2026-12/month.ini", &m.read(&format!("{ROOT}/2026-12/month.ini"), 4096).unwrap());
    for name in ["Todo.txt", "Days.txt"] {
        m.put(&format!("/Drawer/{name}"), get(name));
        let mut l =
            if name == "Todo.txt" { todo::open(&m, Place::Dsi, day()) } else { days::open(&m, Place::Dsi, day()) }
                .unwrap();
        let mut e = l.entries().next().unwrap();
        assert_eq!(e.text, "Snow");
        e.done = true;
        l.set(Some(0), &e).unwrap();
        l.save(&m).unwrap();
        put(name, l.text().as_bytes());
    }
    let mut t = Tape::read(&get("sample.m3u8")).unwrap();
    assert_eq!(t.time(false), (10, 0));
    t.tracks[0].seconds = Some(11);
    t.save(&m, "a.m3u8").unwrap();
    put("sample.m3u8", t.encode().unwrap().as_bytes());
}
/// A tape is called like its title, goes into the tin and comes back.
#[test]
fn a_tape_is_filed() {
    let fs = Mem::new();
    let day = Date { year: 2026, month: 12, day: 26, hour: 9, min: 0, sec: 0 };
    let mut t = Tape::default();
    let first = t.keep(&fs, None, day).unwrap();
    assert_eq!(first, "2026-12-26.m3u8");
    t.title = "가는 길: 3/4?".into();
    let second = t.keep(&fs, Some(&first), day).unwrap();
    assert_eq!(second, "가는 길 3 4.m3u8");
    assert_eq!(t.keep(&fs, Some(&second), day).unwrap(), second);
    let other = t.keep(&fs, None, day).unwrap();
    assert_eq!(other, "가는 길 3 4 2.m3u8");
    assert_eq!(t.keep(&fs, Some(&other), day).unwrap(), other);
    let tapes = |fs| ft_drawer::tape::list(fs, Place::Ctr).unwrap().len();
    let gone = trash_tape(&fs, &second, &t.title, day).unwrap();
    assert_eq!((tapes(&fs), gone.trash()), (1, true));
    assert_eq!(list(&fs, "Trash").unwrap(), [gone.clone()]);
    let back = restore(&fs, &list(&fs, "Trash").unwrap()[0]).unwrap();
    assert_eq!((back.file.as_str(), tapes(&fs)), ("Mixtapes/가는 길 3 4.m3u8", 2));
    assert!(list(&fs, "Trash").unwrap().is_empty());
}
