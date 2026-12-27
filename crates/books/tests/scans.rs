// SPDX-License-Identifier: MIT
use ft_books::{finish, open, Format, Kind};
use ft_image::Fit;
use std::sync::Arc;

fn pdf(contents: &[&str]) -> Arc<Vec<u8>> {
    let mut b = b"%PDF-1.7\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n".to_vec();
    let mut kids = String::new();
    for (i, s) in contents.iter().enumerate() {
        let id = 5 + i * 2;
        kids.push_str(&format!("{id} 0 R "));
        b.extend(format!("{id} 0 obj << /Parent 2 0 R /Contents {} 0 R /Resources << /Font << /F << /Type /Font >> >> /XObject << /A 3 0 R /B 4 0 R >> >> /Type /Page >> endobj\n",id+1).bytes());
        b.extend(format!("{} 0 obj << /Length {} >> stream\n{s}\nendstream endobj\n", id + 1, s.len()).bytes());
    }
    b.extend(format!("2 0 obj << /Type /Pages /MediaBox [0 0 4 2] /Kids [{kids}] >> endobj\n").bytes());
    for (id, values) in [(3, [0u8, 255]), (4, [48, 64])] {
        b.extend(format!("{id} 0 obj << /Subtype /Image /Width 2 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8 /Length 2 >> stream\n").bytes());
        b.extend(values);
        b.extend(b"\nendstream endobj\n");
    }
    Arc::new(b)
}
const SCAN: &str = "q 4 0 0 1 0 1 cm /A Do Q q 4 0 0 1 0 0 cm /B Do Q BT 3 Tr (ocr) Tj ET";
const WORDS: &str = "BT (read me) Tj ET q 2 0 0 1 0 1 cm /A Do Q";

#[test]
fn mixed_book() {
    let mut src = pdf(&[SCAN, WORDS, SCAN]);
    let book = open(&mut src, "mixed.pdf").unwrap();
    assert_eq!(book.format, Format::Comic);
    assert_eq!(book.chapters(), 3);
    let mut id = None;
    finish(book.chapter(&mut src, 0, |p| {
        assert!(!p.text.contains("ocr"));
        assert_eq!(p.paragraphs.len(), 1);
        if let Kind::Picture(i) = p.paragraphs[0].kind {
            id = Some(i)
        }
        Ok(())
    }))
    .unwrap();
    let id = id.unwrap();
    assert!(book.is_scan(id));
    assert_eq!(finish(book.scan_size(&mut src, id)).unwrap(), (4, 2));
    let p = finish(book.scan(src.clone(), id, Fit { w: 4, h: 2, fill: false })).unwrap();
    assert_eq!(p.rgb, [0, 0, 255, 255, 48, 48, 64, 64].map(|v| [v; 3]).as_flattened());
    finish(book.chapter(&mut src, 1, |p| {
        assert!(p.text.contains("read me"));
        assert!(matches!(p.paragraphs.last().unwrap().kind, Kind::Picture(_)));
        Ok(())
    }))
    .unwrap();
    assert_eq!(open(&mut pdf(&[SCAN, WORDS, WORDS]), "text.pdf").unwrap().format, Format::Pdf);
}
#[test]
fn coverage_ignores_overlaps_and_unpainted_resources() {
    for s in [
        "q 1 0 0 1 0 0 cm /A Do /A Do /A Do /A Do /A Do Q",
        "BT (words) Tj ET",
        "q 3 Tr Q BT (visible) Tj ET 4 0 0 2 0 0 cm /A Do",
    ] {
        assert_eq!(open(&mut pdf(&[s]), "text.pdf").unwrap().format, Format::Pdf);
    }
}

#[test]
fn fax_and_jbig_share_the_same_ink() {
    let mut expected = None;
    for bytes in [include_bytes!("data/scan-g4.pdf").as_slice(), include_bytes!("data/scan-generic.pdf").as_slice()] {
        let mut src = bytes;
        let book = open(&mut src, "score.pdf").unwrap();
        assert_eq!(book.format, Format::Comic);
        let mut id = None;
        finish(book.chapter(&mut src, 0, |p| {
            if let Kind::Picture(i) = p.paragraphs[0].kind {
                id = Some(i);
            }
            Ok(())
        }))
        .unwrap();
        let p = finish(book.scan(src, id.unwrap(), Fit { w: 129, h: 171, fill: false })).unwrap();
        assert!(p.rgb.contains(&0) && p.rgb.contains(&255));
        if let Some(ref reference) = expected {
            assert_eq!(&p.rgb, reference);
        }
        expected = Some(p.rgb);
    }
}
