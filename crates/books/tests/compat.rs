// SPDX-License-Identifier: MIT
//! Only run on disposable make_books.py and make_docs.py outputs.
use ft_books::*;
#[test]
#[ignore]
fn long_dsi_generators() {
    let mut failures = Vec::new();
    let mut count = 0;
    for folder in ["book-suite", "doc-suite"] {
        for entry in std::fs::read_dir(format!("../../target/{folder}")).unwrap() {
            let f = entry.unwrap().path();
            let name = f.file_name().unwrap().to_str().unwrap();
            if !f.is_file() || name.ends_with(".want") {
                continue;
            }
            let bytes = std::fs::read(&f).unwrap();
            let mut src = bytes.as_slice();
            let want = std::fs::read_to_string(format!("{}.want", f.display())).unwrap_or_default();
            count += 1;
            let reject = name.starts_with("broken")
                || name.starts_with("refuse")
                || name.starts_with("reject-")
                || want.starts_with('!');
            let mut text = String::new();
            let result = open(&mut src, name).and_then(|book| {
                for ch in 0..book.chapters() {
                    let r = finish(book.chapter(&mut src, ch, |p| {
                        text.push_str(&p.text);
                        Ok(())
                    }));
                    if name == "blank.pdf" && ch < 2 {
                        continue;
                    }
                    r?;
                }
                Ok(())
            });
            let good = result.is_err() == reject
                && !text.contains("HIDDEN")
                && (folder != "book-suite"
                    || reject
                    || name.starts_with("images")
                    || name.ends_with("cbz")
                    || name.ends_with("cbt")
                    || name.ends_with("tar")
                    || (text.contains("CHAPTER-ONE")
                        && text.contains("CHAPTER-TWO")
                        && text.contains("CHAPTER-THREE")
                        && text.chars().filter(|c| ('가'..='힣').contains(c)).count() > 6000));
            if !good {
                failures.push((name.to_owned(), result, text.len(), text.chars().take(20).collect::<String>()))
            }
        }
    }
    assert!(failures.is_empty(), "{count} files: {failures:?}");
    println!("{count} files");
}

#[test]
#[ignore]
fn long_languages() {
    let mut wrong = Vec::new();
    let mut count = 0;
    for dir in ["../../target/doc-suite", "../../target/doc-suite/mix"] {
        for item in std::fs::read_dir(dir).unwrap() {
            let path = item.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap();
            if !name.ends_with(".txt") {
                continue;
            }
            let want = std::fs::read_to_string(format!("{}.want", path.display())).unwrap();
            if want.is_empty() {
                continue;
            }
            let data = std::fs::read(&path).unwrap();
            let mut src = data.as_slice();
            let b = open(&mut src, name).unwrap();
            let mut got = String::new();
            finish(b.chapter(&mut src, 0, |p| {
                got.push_str(&p.text);
                Ok(())
            }))
            .unwrap();
            count += 1;
            if !got.contains(want.trim()) {
                wrong.push(format!(
                    "{} {:?} {:?}",
                    name,
                    got.chars().take(10).collect::<String>(),
                    want.chars().take(10).collect::<String>()
                ))
            }
        }
    }
    println!("{} of {count} ambiguous: {:?}", wrong.len(), &wrong[..wrong.len().min(30)]);
    assert!(wrong.is_empty())
}
