use ft_drawer::qr::*;
fn render(q: &Code, w: usize, h: usize, rotate: bool, inv: bool) -> Vec<u8> {
    let scale = (h / (q.side + 8)).min(7);
    let mut gray = vec![0; w * h];
    for y in 0..h {
        for x in 0..w {
            let (a, b) = (x as i32 - w as i32 / 2, y as i32 - h as i32 / 2);
            let (u, v) = if rotate { ((a * 4 + b * 3) / 5, (b * 4 - a * 3) / 5) } else { (a, b) };
            let i = (u + scale as i32 * q.side as i32 / 2).div_euclid(scale as i32) as usize;
            let j = (v + scale as i32 * q.side as i32 / 2).div_euclid(scale as i32) as usize;
            let dark = i < q.side && j < q.side && q.modules[i + j * q.side] != 0;
            gray[y * w + x] = if dark ^ inv { 30 } else { 225 };
        }
    }
    gray
}
#[test]
fn all_versions() {
    for (index, len) in [17, 32, 53, 78, 106, 134, 154, 192, 230, 271].into_iter().enumerate() {
        let text = "x".repeat(len);
        let mut q = make(&text).unwrap();
        assert_eq!(q.side, 21 + index * 4);
        assert_eq!(decode(q.side, &q.modules).unwrap(), text);
        for (w, h) in [(400, 240), (640, 480)] {
            let gray = render(&q, w, h, false, index % 2 == 0);
            let mut work = Work::default();
            let answer = scan(&gray, w, h, &mut work);
            println!("v{} {w}x{h} {:?} cycles {}", index + 1, work, work.cycles());
            assert_eq!(answer.unwrap(), text);
            if w == 400 {
                assert!(work.cycles() <= 16_080_000)
            }
        }
        for i in 0..3 {
            let n = q.modules.len();
            q.modules[n - 1 - i * q.side * 4] ^= 1
        }
        assert_eq!(decode(q.side, &q.modules).unwrap(), text)
    }
    assert!(make(&"x".repeat(272)).is_err())
}
#[test]
fn camera() {
    let s = "바람개비";
    let q = make(s).unwrap();
    for (w, h) in [(400, 240), (640, 480)] {
        for inv in [true, false] {
            let mut gray = render(&q, w, h, true, inv);
            assert_eq!(read(&gray, w, h).unwrap(), s);
            for row in gray.chunks_exact_mut(w) {
                row.reverse()
            }
            assert_eq!(read(&gray, w, h).unwrap(), s);
        }
    }
    assert!(read(&[127; 400 * 240], 400, 240).is_err());
    assert!(read(&[], usize::MAX, 1).is_err())
}
#[test]
fn text() {
    let m = classify("https://mail@site.invalid/news").unwrap();
    assert_eq!(m.host, "site.invalid");
    assert_eq!(classify(r"WIFI:T:WPA;S:a\;b;;").unwrap().fields[1].1, "a;b");
    assert_eq!(classify("sms:123?body=one%20two").unwrap().fields[1].1, "one two");
    assert_eq!(classify("song:가").unwrap().form, Form::Song);
}
#[test]
fn dsi() {
    let Ok(d) = std::env::var("FT_EXCHANGE") else { return };
    let b = std::fs::read(format!("{d}/qr/modules")).unwrap();
    let mut r = ft_base::Rd::new(&b);
    let mut count = 0;
    while r.left() > 0 {
        let len = r.u32le().unwrap() as usize;
        let n = r.u32le().unwrap() as usize;
        let s = std::str::from_utf8(r.take(len).unwrap()).unwrap();
        let modules = r.take(n * n).unwrap();
        assert_eq!(decode(n, modules).unwrap(), s);
        count += 1
    }
    assert_eq!(count, 8);
    std::fs::write(format!("{d}/ctr.gray"), render(&make("paper windmill").unwrap(), 400, 240, false, false)).unwrap();
}

#[test]
fn uneven_light() {
    let s = "wind and rain ".repeat(8);
    let q = make(&s).unwrap();
    for (w, h) in [(400, 240), (640, 480)] {
        let mut gray = render(&q, w, h, true, false);
        for (i, b) in gray.iter_mut().enumerate() {
            let light = (i % w) * 100 / w;
            *b = (*b / 2) + (light as u8) + ((i * 17 % 11) as u8)
        }
        let mut work = Work::default();
        let ans = scan(&gray, w, h, &mut work);
        assert_eq!(ans.as_deref(), Ok(s.as_str()), "{work:?}");
    }
}
