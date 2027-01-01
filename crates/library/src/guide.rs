// SPDX-License-Identifier: MIT
//! Compare both guides with the actual file selectors. The selectors use matches! and packed keys,
//! so take candidate names from their sources and let the selectors decide which are endings.
use crate::{fake, lists, scan::Reader, Library, Scan};
use std::{collections::BTreeSet, sync::Arc};

type Names = BTreeSet<String>;

fn candidates(source: &str) -> impl Iterator<Item = String> + '_ {
    source
        .split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '_' | '+'))
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
}

fn films() -> Names {
    // Give every ambiguous ending a picture track. Ignore other songs.
    let reader = Reader { playable: |_| false, probe: |_, _| Ok(ft_media::Info { film: true, ..Default::default() }) };
    let card = fake::Card::default();
    for ext in candidates(include_str!("scan.rs")).collect::<Names>() {
        if !ft_media::holds(&ext) {
            card.mem.put(&format!("/Music/a.{ext}"), vec![1; 16]);
        }
    }
    let lib = fake::finish(Scan::with(Arc::new(Library::empty()), reader), &card).unwrap();
    lib.films().map(|(name, _)| ft_base::files::ext(name)).collect()
}

fn column<'a>(doc: &'a str, header: &str) -> impl Iterator<Item = &'a str> {
    doc.split_once(header)
        .unwrap()
        .1
        .lines()
        .skip(2)
        .take_while(|s| s.starts_with('|'))
        .map(|s| s.split('|').nth(2).unwrap().trim())
}

#[test]
fn both_guides_match_the_scanner() {
    let sources = [
        include_str!("../../media/src/lib.rs"),
        include_str!("../../media/src/second.rs"),
        include_str!("../../media/src/stream/bank.rs"),
        include_str!("../../media/src/render.rs"),
        include_str!("../../media/src/disc/mod.rs"),
        include_str!("../../media/src/packed.rs"),
    ];
    let words = sources.into_iter().flat_map(candidates).collect::<Names>();
    let audio: Names = words.iter().filter(|e| ft_media::playable(e)).cloned().collect();
    let albums: Names = words.into_iter().filter(|e| ft_media::holds(e) || e == "cue").collect();
    let pictures: Names = candidates(include_str!("../../image/src/lib.rs"))
        .filter(|e| ft_image::picture_kind(&format!("a.{e}")).is_some())
        .collect();
    let films = films();
    let lists: Names = lists::ENDINGS.map(String::from).into();
    let (ko, en) = include_str!("../../../docs/FORMATS.md").split_once("## English").unwrap();
    for (doc, songs, discs, index, added) in [
        (
            ko,
            "| 종류 | 확장자 |",
            "| 한 파일이 앨범 | 확장자들 |",
            "| 그 밖의 파일 | 확장자 |",
            "| 추가 음악 | 확장자 |",
        ),
        (
            en,
            "| Kind | Endings |",
            "| One file, one album | All endings |",
            "| Other files | Endings |",
            "| Additional audio | Endings |",
        ),
    ] {
        let mut rows = column(doc, index);
        let mut names = |n| rows.by_ref().take(n).flat_map(str::split_whitespace).map(String::from).collect::<Names>();
        let mut printed = names(2);
        printed.extend(column(doc, songs).flat_map(str::split_whitespace).map(String::from));
        printed.extend(column(doc, added).flat_map(str::split_whitespace).map(String::from));
        if ft_media::ALL_CODECS {
            printed.extend(["ec3", "eac3", "at9", "xma", "lc3", "lc3plus", "mha", "mhas"].map(String::from));
        }
        assert_eq!(audio, printed, "{songs}");
        assert!(doc.contains(&format!("**{}", audio.len())));
        assert_eq!(albums, column(doc, discs).flat_map(str::split_whitespace).map(String::from).collect(), "{discs}");
        assert_eq!(lists, names(1), "{index}");
        let mut shelf = names(1);
        // Even without the decoder the film still has a row explaining why it cannot play.
        shelf.extend(["moflex", "mods"].map(String::from));
        assert_eq!(films, shelf, "{index}");
        assert_eq!(pictures, names(2), "{index}");
    }
}
