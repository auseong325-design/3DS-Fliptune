// SPDX-License-Identifier: MIT
//! The lists and sheet from tools/formats/more.py, through the actual scan.
use ft_base::Mem;
use ft_library::{lists::Lists, scan::Scan, Library};
use std::{fs, path::PathBuf, sync::Arc};

#[test]
#[ignore]
fn long_lists_and_sheet() {
    let Some(root) = std::env::var_os("FT_FORMATS_MORE").map(PathBuf::from).filter(|path| path.is_dir()) else {
        eprintln!("skipped: set FT_FORMATS_MORE to the synthetic card");
        return;
    };
    let card = Mem::new();
    for dir in ["Songs", "Lists", "Sheet"] {
        for file in fs::read_dir(root.join("Music").join(dir)).unwrap() {
            let file = file.unwrap();
            let path = format!("/Music/{dir}/{}", file.file_name().to_str().unwrap());
            card.put(&path, fs::read(file.path()).unwrap());
        }
    }
    let mut lib = Arc::new(Library::empty());
    let mut scan = Scan::new(lib.clone());
    for _ in 0..1000 {
        if let Some(next) = scan.step(&card).unwrap() {
            lib = next;
        }
        if scan.finished() {
            break;
        }
    }
    assert!(scan.finished());
    assert_eq!(lib.len(), 6);
    let mut tracks: Vec<_> = lib.songs().iter().map(|&id| lib.song(id)).filter(|s| s.part.is_some()).collect();
    tracks.sort_by_key(|s| s.track);
    assert_eq!(tracks.len(), 3);
    for (i, track) in tracks.iter().enumerate() {
        assert_eq!(track.title, format!("track {}", i + 1));
        assert_eq!(track.part, Some((i as u32 * 750, (i < 2).then_some((i as u32 + 1) * 750))));
    }
    let mut lists = Lists::default();
    assert!((0..1000).any(|_| lists.step(&card, &lib).unwrap()));
    assert_eq!(lists.all.len(), 5);
    for ext in ["m3u", "m3u8", "wpl", "asx", "pls"] {
        let list = lists.all.iter().find(|l| l.name == ext).unwrap();
        let titles: Vec<_> = list.songs.iter().map(|&id| lib.song(id).title).collect();
        let n = if ext == "m3u" { 2 } else { 3 };
        assert_eq!(titles, ["one", "두울", "trois é"][..n], "{ext}");
        assert_eq!(list.lost, 0, "{ext}");
    }
}
