// SPDX-License-Identifier: MIT
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Access {
    List,
    Read,
    Put,
    Match,
    Track,
}
const ROOTS: [&str; 7] = ["music", "photo", "video", "books", "documents", "inbox", "Drawer"];
pub const HEARD: &str = "_dsimusic/heard";
fn any(s: &str, names: &[&str]) -> bool {
    names.iter().any(|n| s.eq_ignore_ascii_case(n))
}
pub fn root(s: &str) -> bool {
    any(s, &ROOTS)
}
pub fn name(s: &str) -> bool {
    if s.len() > 240
        || s.trim().is_empty()
        || s.starts_with([' ', '.'])
        || s.ends_with([' ', '.'])
        || s.chars().any(|c| {
            c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}') || ":<>\"|?*/\\".contains(c)
        })
    {
        return false;
    }
    let stem = s.split('.').next().unwrap_or("").trim_end();
    !any(stem, &["con", "prn", "aux", "nul", "clock$", "conin$", "conout$"])
        && !stem.get(..3).is_some_and(|head| {
            any(head, &["com", "lpt"]) && stem[3..].chars().count() == 1 && "0123456789¹²³".contains(&stem[3..])
        })
}
pub fn month(s: &str) -> bool {
    s.len() == 7 && s.bytes().enumerate().all(|(i, c)| if i == 4 { c == b'-' } else { c.is_ascii_digit() })
}
pub fn heard(s: &str) -> bool {
    s.split_once('.').is_some_and(|(ym, ext)| month(ym) && matches!(ext, "dat" | "dat.tmp" | "dat.bak"))
}
pub fn allowed(path: &str, access: Access) -> bool {
    use Access::*;
    if path.len() > 460 {
        return false;
    }
    if path.is_empty() || path == HEARD {
        return access == List;
    }
    if let Some(file) = path.strip_prefix("_dsimusic/heard/") {
        return access == Read && heard(file);
    }
    let mut parts = path.split('/');
    let first = parts.next().unwrap_or("");
    if !root(first) || !parts.clone().all(name) {
        return false;
    }
    if access == List {
        return true;
    }
    let Some(file) = parts.next() else { return false };
    if access == Read {
        return true;
    }
    if access == Track {
        let ext = path.rsplit_once('.').map_or("", |x| x.1);
        let ext = ext.to_ascii_lowercase();
        // the image of a disc is several files
        return ft_media::playable(&ext) || ft_media::holds(&ext) || any(&ext, &["cue", "bin", "img", "mdf", "raw"]);
    }
    if !first.eq_ignore_ascii_case("drawer") {
        return parts.count() <= if access == Match { 6 } else { 0 };
    }
    let Some(leaf) = parts.next() else { return any(file, &["Todo.txt", "Days.txt"]) };
    parts.next().is_none()
        && (month(file) || any(file, &["undated", "Stickers", "Mixtapes", "GIF"]))
        && !leaf.rsplit_once('.').is_some_and(|(_, ext)| any(ext, &["dsnew", "dsold"]))
        && !(access == Match && leaf.eq_ignore_ascii_case("month.ini"))
}
#[test]
fn guard() {
    use Access::*;
    for p in [
        "music/..",
        "music//x",
        "music/a/../x",
        r"music/a\x",
        "music/x:",
        "music/COM³ .txt",
        "music/b\u{2067}a",
        "music/a.",
        "music/\0",
        "_dsimusic/wifi/pairing.dat",
        "/music/a",
        "music/.hidden",
        "inbox/aux",
    ] {
        for a in [Read, List, Match, Put, Track] {
            assert!(!allowed(p, a), "{p}")
        }
    }
    for (p, a) in [
        ("Music/곡.FLAC", Track),
        ("music/a/b.MPC", Track),
        ("music/old phone.awb", Track),
        ("music/Disc/a.chd", Track),
        ("music/Disc/a.CUE", Track),
        ("music/Disc/a.bin", Track),
        ("Drawer/2026-12/1.txt", Match),
        ("Drawer/GIF/a.gif", Put),
        ("_dsimusic/heard/2026-12.dat.bak", Read),
        ("", List),
    ] {
        assert!(allowed(p, a))
    }
    assert!(!allowed("music/cover.jpg", Track));
    for p in [
        "Drawer/2026-12/month.ini",
        "Drawer/GIF/t.dsnew",
        "Drawer/Trash/1",
        "music/a/b/c/d/e/f/g/h",
        "_dsimusic/heard/2026-12.dat",
    ] {
        assert!(!allowed(p, Match))
    }
}
