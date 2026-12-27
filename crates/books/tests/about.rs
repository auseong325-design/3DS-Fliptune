// SPDX-License-Identifier: MIT
//! What a book says about itself, and pages that are only a picture
use ft_base::Source;
use ft_books::{finish, open, Format, Kind};

fn book(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
/// A ZIP without compression
fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut z, mut list) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let at = z.len() as u32;
        let mut same = vec![0u8; 8];
        same.extend(ft_base::crc32(0, data).to_le_bytes());
        same.extend([data.len() as u32; 2].iter().flat_map(|n| n.to_le_bytes()));
        same.extend((name.len() as u32).to_le_bytes());
        z.extend(b"PK\x03\x04\x0a\0");
        z.extend(&same);
        z.extend(name.as_bytes());
        z.extend(*data);
        list.extend(b"PK\x01\x02\x0a\0\x0a\0");
        list.extend(&same);
        list.extend([0; 10]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let (at, n) = (z.len() as u32, files.len() as u16);
    z.extend(&list);
    z.extend(b"PK\x05\x06\0\0\0\0");
    z.extend([n, n].iter().flat_map(|n| n.to_le_bytes()));
    z.extend((list.len() as u32).to_le_bytes());
    z.extend(at.to_le_bytes());
    z.extend([0, 0]);
    z
}
#[test]
fn title_and_cover() {
    const HOW: [(&str, &str); 3] = [
        ("<meta name=\"cover\" content=\"pic\"/>", "<item id=\"pic\" href=\"a.jpg\"/>"),
        ("", "<item id=\"x\" href=\"a.jpg\" properties=\"cover-image\"/>"),
        ("", "<item id=\"cover-1\" href=\"a.jpg\"/>"),
    ];
    for (meta, item) in HOW {
        let opf = format!(
            "<package><metadata><dc:title id='t'>비 &amp; 책</dc:title><dc:creator>한새벽</dc:creator>{meta}</metadata>\
             <manifest>{item}<item id='c' href='c.xhtml'/></manifest><spine><itemref idref='c'/></spine></package>"
        );
        let z = zip(&[
            ("META-INF/container.xml", b"<container><rootfile full-path='o/x.opf'/></container>"),
            ("o/x.opf", opf.as_bytes()),
            ("o/a.jpg", b"not a real one"),
            ("o/c.xhtml", b"<html><body><p>text</p></body></html>"),
        ]);
        let b = open(&mut &z[..], "x.epub").unwrap();
        assert_eq!((&*b.title, &*b.author, b.cover), ("비 & 책", "한새벽", Some(2)), "{item}");
        assert!(b.length(0) > 0);
    }
    let b = open(&mut &book("test.cbz")[..], "x.cbz").unwrap();
    assert!(b.format == Format::Comic && b.cover.is_some() && b.title.is_empty());
}
/// A page of a scanned document is the picture on it.
#[test]
fn a_scanned_page() {
    let jpeg = b"\xff\xd8 not a real one \xff\xd9";
    let mut d = b"%PDF-1.4\n".to_vec();
    for s in [
        "1 0 obj <</Type /Catalog /Pages 2 0 R>> endobj\n",
        "2 0 obj <</Type /Pages /Kids [3 0 R] /Count 1>> endobj\n",
        "3 0 obj <</Type /Page /Parent 2 0 R /Contents 4 0 R /Resources <</XObject <</Im0 5 0 R>> >> >> endobj\n",
        "4 0 obj <</Length 8>> stream\nq /Im0 Do Q endstream endobj\n",
    ] {
        d.extend(s.as_bytes());
    }
    d.extend(b"5 0 obj <</Subtype /Image /Width 600 /Height 800 /Filter /DCTDecode /Length 20>> stream\n");
    let at = d.len();
    d.extend(jpeg);
    d.extend(b"\nendstream endobj\ntrailer <</Root 1 0 R>>\n%%EOF\n");
    let b = open(&mut &d[..], "scan.pdf").unwrap();
    let mut seen = None;
    finish(b.chapter(&mut &d[..], 0, |p| {
        seen = p.paragraphs.first().map(|p| p.kind);
        Ok(())
    }))
    .unwrap();
    assert_eq!(seen, Some(Kind::Picture(at as u32)));
    let mut head = [0; 2];
    b.picture(&d[..], at as u32).unwrap().read_full(0, &mut head).unwrap();
    assert_eq!(head, [0xff, 0xd8]);
}

/// The text and kind of each paragraph
fn lines(name: &str, data: &[u8]) -> Vec<(ft_books::Kind, String)> {
    let mut src = data;
    let book = open(&mut src, name).unwrap();
    let mut all = vec![];
    ft_books::finish(book.chapter(&mut src, 0, |p| {
        all.extend(p.paragraphs.iter().map(|q| (q.kind, p.text[q.bytes.clone()].trim().to_string())));
        Ok(())
    }))
    .unwrap();
    all.retain(|l| !l.1.is_empty());
    all
}
/// A list keeps its numbers, and a point stays one when its text lies in a paragraph of its own.
#[test]
fn numbers_of_a_list() {
    use ft_books::Kind::{Body, List};
    let html = "<html><body><ol><li>a</li><li><p>b</p><p>c</p><ul><li>d</li></ul></li><li>e</li></ol></body></html>";
    let found = lines("a.html", html.as_bytes());
    let want = [(List(0), "1. a"), (List(0), "2. b"), (Body, "c"), (List(1), "d"), (List(0), "3. e")];
    assert_eq!(found, want.map(|(k, s)| (k, s.to_string())));
    let found = lines("a.md", b"1. a\n2. b\n- c\n");
    assert_eq!(found, [(List(0), "1. a"), (List(0), "2. b"), (List(0), "c")].map(|(k, s)| (k, s.to_string())));
}
/// What claims to be a packed book and is none is not shown as if it were a text.
#[test]
fn a_book_that_is_none() {
    for name in ["a.epub", "a.cbz", "a.pdf", "a.hwp"] {
        assert!(matches!(open(&mut &[7u8; 900][..], name), Err(ft_base::Error::Bad(_))), "{name}");
    }
    assert!(matches!(open(&mut &[7u8; 900][..], "a.cbr"), Err(ft_base::Error::Unsupported("archive type"))));
}
