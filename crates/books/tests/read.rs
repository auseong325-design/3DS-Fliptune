// SPDX-License-Identifier: MIT
use ft_books::*;
fn read(mut src: &[u8], name: &str) -> (Book, Vec<String>) {
    let b = open(&mut src, name).unwrap();
    let mut chapters = Vec::new();
    for i in 0..b.chapters() {
        let mut s = String::new();
        finish(b.chapter(&mut src, i, |p| {
            assert_eq!(s.len(), p.start.offset as usize);
            s.push_str(&p.text);
            Ok(())
        }))
        .unwrap();
        chapters.push(s)
    }
    (b, chapters)
}
#[test]
fn spine() {
    for f in [include_bytes!("data/v2.epub").as_slice(), include_bytes!("data/v3.epub").as_slice()] {
        let (b, c) = read(f, "x.txt");
        assert_eq!(b.toc[0].title, "첫째");
        assert_eq!(b.toc[0].place.chapter, 1);
        assert_eq!(c, ["日本語\n".repeat(5000), "한글\n".into()]);
    }
    assert_eq!(read(include_bytes!("data/test.fbz"), "x.zip").1, ["한글\n"]);
}
#[test]
fn comics() {
    for mut f in [include_bytes!("data/test.cbz").as_slice(), include_bytes!("data/test.cbt").as_slice()] {
        let b = open(&mut f, "other.txt").unwrap();
        assert_eq!(b.chapters(), 3);
        for (i, v) in [1, 2, 10].into_iter().enumerate() {
            let mut id = None;
            finish(b.chapter(&mut f, i, |p| {
                if let Kind::Picture(x) = p.paragraphs[0].kind {
                    id = Some(x)
                }
                Ok(())
            }))
            .unwrap();
            let s = b.picture(f, id.unwrap()).unwrap();
            let mut l =
                ft_image::Loader::open(Box::new(s), ft_image::Fit { w: 1, h: 1, fill: false }, 256 * 1024).unwrap();
            while !l.step().unwrap() {}
            assert_eq!(l.take().unwrap().rgb, [v, 0, 0])
        }
    }
}
#[test]
fn office() {
    assert_eq!(read(include_bytes!("data/test.hwpx"), "x").1, ["장2\n", "장10\n"]);
    assert_eq!(read(include_bytes!("data/test.docx"), "x").1, ["나\t둘\n"]);
    assert_eq!(read(include_bytes!("data/test.odt"), "x").1, ["제목\n글\n"]);
    assert_eq!(read(include_bytes!("data/test.fodt"), "x").1, ["제목\n글\n"]);
    assert_eq!(read(include_bytes!("data/test.hml"), "x").1, ["봄\n"]);
}
#[test]
fn hangul() {
    for f in [include_bytes!("data/hwp-text.hwp").as_slice(), include_bytes!("data/hwp-plain.hwp").as_slice()] {
        let (_, c) = read(f, "x");
        assert!(c[0].contains("첫날\t바닷가\t12,000"), "{}", c[0]);
        assert!(c[0].contains("봄 여행 계획"));
    }
    assert_eq!(read(include_bytes!("data/hwp-parts.hwp"), "x").1[11], "11번째 구역\n");
    for (mut f, reason) in [
        (include_bytes!("data/hwp-copy.hwp").as_slice(), "distribution copy"),
        (include_bytes!("data/hwp-password.hwp").as_slice(), "password"),
    ] {
        assert_eq!(open(&mut f, "x").err(), Some(ft_base::Error::Unsupported(reason)));
    }
}
#[test]
fn palm() {
    for name in ["a.mobi", "a.azw3", "a.prc"] {
        assert_eq!(read(include_bytes!("data/test.mobi"), name).1, ["책\n여름\n"]);
    }
    assert_eq!(read(include_bytes!("data/test.pdb"), "x").1, ["하루\n"]);
}
#[test]
fn pdf() {
    for f in [
        include_bytes!("data/table.pdf").as_slice(),
        include_bytes!("data/stream.pdf"),
        include_bytes!("data/hybrid.pdf"),
        include_bytes!("data/linear.pdf"),
        include_bytes!("data/torn.pdf"),
        include_bytes!("data/cut.pdf"),
        include_bytes!("data/circle.pdf"),
        include_bytes!("data/packed.pdf"),
    ] {
        assert_eq!(read(f, "x").1, ["First page of the file.\n한글\n", "Second page.\n"]);
    }
    assert_eq!(read(include_bytes!("data/saved.pdf"), "x").1[2], "Third page.\n");
    let mut locked = include_bytes!("data/locked.pdf").as_slice();
    assert_eq!(open(&mut locked, "x").err(), Some(ft_base::Error::Unsupported("password")));
    assert!(read(include_bytes!("data/layout.pdf"), "x").1[0].contains("divided"));
}
#[test]
fn more() {
    assert_eq!(read(include_bytes!("data/test.tcr"), "x").1, ["겨울\n"]);
    assert_eq!(read(include_bytes!("data/test.rtf"), "x").1, ["Hello\n한글\n"]);
    let (_, c) = read(include_bytes!("data/slides.pptx"), "x");
    assert!(c[0].contains("봄 여행"));
    assert!(c[1].contains("바닷가\t12,000"));
    let (b, c) = read(include_bytes!("data/sheets.xlsx"), "x");
    assert_eq!(b.chapters(), 2);
    assert_eq!(b.toc[0].title, "1월 & 2월");
    assert!(c[0].contains("김봄\t2026-01-01\t12,001\t25.60%"), "{}", c[0]);
    assert!(c[0].contains("두 조각\tTRUE"));
}
#[test]
fn links() {
    let mut data = "결론[^a]\n\n[^a]: 근거\n".as_bytes();
    let b = open(&mut data, "x.md").unwrap();
    let mut link = String::new();
    finish(b.chapter(&mut data, 0, |p| {
        if let Some(l) = p.links.first() {
            link = l.1.clone()
        }
        Ok(())
    }))
    .unwrap();
    assert_eq!(finish(b.follow(&mut data, 0, &link)).unwrap().offset, "결론[^a]\n".len() as u32);
    let mut data = include_bytes!("data/v3.epub").as_slice();
    let b = open(&mut data, "x").unwrap();
    assert_eq!(finish(b.toc_place(&mut data, 0)).unwrap(), Place { chapter: 1, offset: 0 });
}
#[test]
fn charsets() {
    for (mut bytes, enc, want) in [
        (&b"\xd6\xdc\xbd\xdc\xc2\xd7"[..], ft_text::Charset::Gbk, "周杰伦"),
        (b"\xba\xbd\xb3\xaf", ft_text::Charset::Cp949, "봄날"),
        (b"\x89\x46\x91\xbd\x93\x63", ft_text::Charset::Cp932, "宇多田"),
        (b"caf\xe9", ft_text::Charset::Cp1252, "café"),
    ] {
        let b = finish(open_encoded(&mut bytes, "x.txt", Some(enc))).unwrap();
        let mut text = String::new();
        finish(b.chapter(&mut bytes, 0, |p| {
            text.push_str(&p.text);
            Ok(())
        }))
        .unwrap();
        assert_eq!(text.trim(), want);
    }
    for le in [true, false] {
        let bytes: Vec<u8> =
            "\u{feff}글とA😀".encode_utf16().flat_map(|u| if le { u.to_le_bytes() } else { u.to_be_bytes() }).collect();
        assert_eq!(read(&bytes, "x.txt").1, ["글とA😀\n"]);
    }
}

#[test]
fn wide_tables_and_work() {
    let mut data = "이름,값\n여러 줄로 나뉘는 아주 긴 이름,123\n".as_bytes();
    let b = open(&mut data, "x.csv").unwrap();
    finish(b.chapter(&mut data, 0, |p| {
        let mut pager = Pager::new(
            &p,
            &|s: &str| s.chars().count() as u16 * 8,
            Layout { width: 64, height: 32, line: 16, indent: 0 },
        );
        let mut pages = Vec::new();
        while let Some(pg) = pager.forward()? {
            for l in &pg.lines {
                assert!(l.x as usize + p.text[l.bytes.clone()].chars().count() * 8 <= 64);
            }
            pages.push(pg)
        }
        assert!(pages.len() > 1);
        for pg in pages.iter().rev() {
            assert_eq!(&pager.backward()?.unwrap(), pg)
        }
        Ok(())
    }))
    .unwrap();
    let data = "평범한 한글과 mixed English 문장. ".repeat(200);
    let mut src = data.as_bytes();
    let b = open(&mut src, "x.txt").unwrap();
    let calls = std::cell::Cell::new(0usize);
    let width = |s: &str| {
        calls.set(calls.get() + 1);
        if s.is_ascii() {
            6
        } else {
            12
        }
    };
    let mut max = 0;
    finish(b.chapter(&mut src, 0, |p| {
        let mut pager = Pager::new(&p, &width, Layout { width: 400, height: 240, line: 14, indent: 12 });
        loop {
            calls.set(0);
            if pager.forward()?.is_none() {
                break;
            }
            max = max.max(calls.get())
        }
        Ok(())
    }))
    .unwrap();
    println!("Maximum width calls per page {max}");
    assert!(max < 1500);
}
