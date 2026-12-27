// SPDX-License-Identifier: MIT
use ft_books::{finish, open, Format, Kind};
use ft_image::Fit;
use std::sync::Arc;

fn fixture(children: &[(&str, &[u8])], contents: &[u8]) -> Arc<Vec<u8>> {
    let mut pdf = b"%PDF-1.6\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
        2 0 obj << /Type /Pages /MediaBox [0 0 4 2] /Kids [3 0 R] >> endobj\n\
        3 0 obj << /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << /XObject << /X 5 0 R >> >> >> endobj\n"
        .to_vec();
    for (i, (dict, body)) in std::iter::once(("", contents)).chain(children.iter().copied()).enumerate() {
        pdf.extend(format!("{} 0 obj << {dict} /Length {} >> stream\n", i + 4, body.len()).bytes());
        pdf.extend(body);
        pdf.extend(b"\nendstream endobj\n");
    }
    Arc::new(pdf)
}

const FORM: &str = "/Subtype /Form /BBox [0 0 4 2]";
const RAW: &[u8] = b"4 0 0 2 0 0 cm BI/W 4/H 2/BPC 8/CS/G ID\r\n EI \x00\xff\n \nEI";
fn read(mut src: Arc<Vec<u8>>) -> (Format, String, Vec<Vec<u8>>) {
    let book = open(&mut src, "wrap.pdf").unwrap();
    let mut text = String::new();
    let mut ids = vec![];
    finish(book.chapter(&mut src, 0, |p| {
        text.push_str(&p.text);
        for row in p.paragraphs {
            if let Kind::Picture(id) = row.kind {
                ids.push(id);
            }
        }
        Ok(())
    }))
    .unwrap();
    let mut images = vec![];
    for id in ids {
        let (w, h) = finish(book.scan_size(&mut src, id)).unwrap();
        images.push(finish(book.scan(src.clone(), id, Fit { w, h, fill: false })).unwrap().rgb);
    }
    (book.format, text, images)
}

#[test]
fn false_end_and_form_text() {
    let bytes = b" EI \x00\xff\n ".map(|x| [x; 3]);
    let (format, _, page) = read(fixture(&[(FORM, RAW)], b"/X Do"));
    assert_eq!(format, Format::Comic);
    assert_eq!(page[0], bytes.as_flattened());
    let body = [b"BT (middle) Tj ET ".as_slice(), RAW].concat();
    let (format, text, images) = read(fixture(&[(FORM, &body)], b"BT (start) Tj ET /X Do BT (last) Tj ET"));
    assert_eq!(format, Format::Pdf);
    assert!(text.contains("start") && text.contains("middle") && text.contains("last"), "{text:?}");
    assert_eq!(images[0], bytes.as_flattened());
}

#[test]
fn local_font_and_inherited_form() {
    let form = "/Subtype /Form /BBox [0 0 4 2] /Resources << /Font << /F 7 0 R >> /XObject << /X 6 0 R >> >>";
    let (_, text, _) = read(fixture(
        &[
            (form, b"/X Do"),
            (FORM, b"BT /F 12 Tf <41> Tj ET"),
            ("/ToUnicode 8 0 R", b""),
            ("", b"1 beginbfchar <41> <0042> endbfchar"),
        ],
        b"/X Do",
    ));
    assert_eq!(text.trim(), "B");
}

#[test]
fn repeated_sibling_forms_are_clipped_separately() {
    let form = "/Subtype /Form /BBox [0 0 2 2] /Matrix [1 0 0 1 1 0]";
    let (format, _, images) = read(fixture(&[(form, RAW)], b"q 1 0 0 1 -1 0 cm /X Do Q q 1 0 0 1 1 0 cm /X Do Q"));
    assert_eq!(format, Format::Comic);
    assert_eq!(images[0], [32, b'E', 32, b'E', 0, 255, 0, 255].map(|x| [x; 3]).as_flattened());
}

#[test]
fn cycles_truncation_and_depth_limit() {
    let nested = "/Subtype /Form /BBox [0 0 4 2] /Resources << /XObject << /X 6 0 R >> >>";
    let defs: Vec<_> = (6..=12).map(|id| format!("{FORM} /Resources << /XObject << /X {id} 0 R >> >>")).collect();
    let mut levels: Vec<_> = defs.iter().map(|s| (s.as_str(), b"/X Do".as_slice())).collect();
    levels.push((FORM, RAW));
    for mut src in [
        fixture(&[(FORM, b"/X Do")], b"/X Do"),
        fixture(&[(nested, b"/X Do"), (FORM, b"/X Do")], b"/X Do"),
        fixture(&levels, b"/X Do"),
        fixture(&[(FORM, &RAW[..RAW.len() - 2])], b"/X Do"),
    ] {
        let book = open(&mut src, "broken.pdf").unwrap();
        assert!(finish(book.chapter(&mut src, 0, |_| Ok(()))).is_err());
    }
}

#[test]
fn hidden_form_and_visible_caption() {
    let body = [b"BT (OCR) Tj ET ".as_slice(), RAW].concat();
    let (format, text, images) = read(fixture(&[(FORM, &body)], b"q BT 3 Tr ET /X Do Q BT (caption) Tj ET"));
    assert_eq!(format, Format::Pdf);
    assert_eq!(text.trim(), "caption");
    assert_eq!(images.len(), 1);
}
