// SPDX-License-Identifier: MIT
//! Each row holds the shared album and artist, then ten titles. Count exact text,
//! even for ASCII and names which are identical in several encodings.
use ft_text::charset::{decode, guess};
use std::{collections::BTreeMap, process::Command};
static LANGUAGE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
#[ignore = "needs python3 and its codecs"]
fn long_names() {
    let _language = LANGUAGE.lock().unwrap();
    let out = Command::new("python3").args(["-X", "utf8", "tests/names.py"]).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let data = String::from_utf8(out.stdout).unwrap();
    let mut stats = BTreeMap::new();
    for row in data.lines() {
        let mut fields = row.split('\t');
        let codec = fields.next().unwrap();
        let hex = fields.next().unwrap();
        let raw: Vec<_> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
        let words: Vec<_> = fields.collect();
        let parts: Vec<_> = raw.split(|b| *b == 10).collect();
        assert_eq!((words.len(), parts.len()), (12, 12));
        let counts = stats.entry(codec).or_insert([0; 3]);
        for i in 0..12 {
            counts[0] += usize::from(decode(parts[i], guess(parts[i])) == words[i]);
            if i >= 2 {
                let song = [parts[i], parts[1], parts[0]].join(&10);
                counts[1] += usize::from(decode(&song, guess(&song)) == [words[i], words[1], words[0]].join("\n"));
            }
        }
        counts[2] += usize::from(decode(&raw, guess(&raw)) == words.join("\n"));
    }
    // Reference scores at the introduction of these pages. Keep improvements possible.
    // Since Korean titles in Chinese characters are read (`charset::tests::hanja`), 34 to 78 lone words of gbk, cp1253, cp1255 and
    // cp1256 are taken for such; none that has an artist or an album beside it.
    let expected = [
        ("cp949", [3600, 3000, 300]),
        ("cp932", [3600, 3000, 300]),
        ("gbk", [3463, 3000, 300]),
        ("cp1252", [3600, 3000, 300]),
        ("big5", [3328, 3000, 300]),
        ("cp1250", [3330, 2946, 300]),
        ("cp1251", [3546, 2998, 300]),
        ("cp1253", [3527, 3000, 300]),
        ("cp1254", [3345, 2947, 300]),
        ("cp1255", [3498, 3000, 300]),
        ("cp1256", [3411, 3000, 300]),
        ("cp1257", [2935, 2718, 300]),
        ("cp874", [3509, 3000, 300]),
    ];
    assert_eq!(stats.len(), expected.len());
    let mut below = Vec::new();
    for (codec, floor) in expected {
        let score = stats[codec];
        println!("{codec} {score:?} of [3600, 3000, 300], at least {floor:?}");
        if score.into_iter().zip(floor).any(|(n, min)| n < min) {
            below.push(codec);
        }
    }
    assert!(below.is_empty(), "{below:?}");
}

#[test]
fn korean_menus_change_only_the_weight_of_hanja() {
    let _language = LANGUAGE.lock().unwrap();
    use ft_text::charset::{console_language, encode, reads_korean, Charset::*};
    for (console, korean, set, title) in [
        (10, true, Cp1251, "берег\nЯсный свет\nлес"),
        (6, true, Gbk, "城堡"),
        (1, true, Cp949, "靑春"),
        (7, false, Cp1253, "κύμα"),
    ] {
        console_language(console);
        reads_korean(korean);
        let bytes = encode(title, set).unwrap();
        assert_eq!(decode(&bytes, guess(&bytes)), title);
    }
    console_language(255);
    reads_korean(false);
}
