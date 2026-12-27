// SPDX-License-Identifier: MIT
//! The tunes of the music box: texts that people write on a computer as well (`ft_toys::phys::score`).
use super::*;
use store::Place;
use transaction::{leaf, recover, Tx};
pub const DIR: &str = "Musicbox";
/// More of them are not shown, the first by name are.
pub const MOST: usize = 48;
/// Letters of a name with `.txt`, and bytes of a text
const NAME: usize = 55;
pub const TEXT: usize = 12288;

/// By name
pub fn list(fs: &dyn Files, p: Place) -> Res<Vec<String>> {
    // the card has them in no order: look at more than are shown
    let mut v = super::names(fs, p, DIR, "txt", NAME, 512)?;
    v.reverse();
    v.truncate(MOST);
    Ok(v)
}
fn path(name: &str) -> Res<String> {
    if !leaf(name) || name.len() > NAME || ft_base::files::ext(name) != "txt" {
        return Err(BAD);
    }
    Ok(format!("{DIR}/{name}"))
}
pub fn read(fs: &dyn Files, p: Place, name: &str) -> Res<Vec<u8>> {
    recover(fs)?;
    fs.read(&format!("{}/{}", p.root(), path(name)?), TEXT)
}
pub fn save(fs: &dyn Files, name: &str, text: &[u8]) -> Res<()> {
    let mut tx = Tx::begin(fs)?;
    tx.write(&path(name)?, |s| s.put(text))?;
    tx.commit()
}
/// The name of the tune that this file of the drawer is
pub(crate) fn file(path: &str) -> Option<&str> {
    path.strip_prefix(DIR)?.strip_prefix('/').filter(|n| self::path(n).is_ok())
}
/// A file for a tune with this name that is not taken yet
pub(crate) fn free(fs: &dyn Files, name: &str) -> Res<String> {
    let there = |s: &str| fs.size(&format!("{}/{DIR}/{s}", store::ROOT)).is_ok();
    path(&self::name(ft_base::files::stem(name), 1, &there).0)
}
/// A name for the file of a tune with this title that is not among `taken`, and the number behind it if there is one.
/// `from`: the first number that is tried
pub fn name(title: &str, from: usize, taken: &dyn Fn(&str) -> bool) -> (String, usize) {
    let mut base: String =
        title.chars().map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { ' ' } else { c }).collect();
    while base.len() > 46 {
        base.pop();
    }
    let base = base.trim_matches(|c| c == ' ' || c == '.');
    let base = if base.is_empty() { "tune" } else { base };
    let mut n = from.max(1);
    loop {
        let s = if n == 1 { format!("{base}.txt") } else { format!("{base} {n}.txt") };
        if n >= 9999 || !taken(&s) {
            return (s, n);
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::files::Mem;
    #[test]
    fn a_tune_is_written_found_and_taken_away() {
        let fs = Mem::new();
        fs.put("/Drawer/Musicbox/b.TXT", "x");
        fs.put("/Drawer/Musicbox/A.txt", "y");
        assert_eq!(list(&fs, Place::Dsi).unwrap(), ["A.txt", "b.TXT"]);
        assert_eq!(list(&fs, Place::Ctr).unwrap(), Vec::<String>::new());
        let (n, k) = name("가락: 하나?", 1, &|_| false);
        assert_eq!((n.as_str(), k), ("가락  하나.txt", 1));
        save(&fs, &n, b"text").unwrap();
        save(&fs, &n, b"more").unwrap();
        assert_eq!(read(&fs, Place::Ctr, &n).unwrap(), b"more");
        assert_eq!(name("가락: 하나?", 1, &|s| s == n).0, "가락  하나 2.txt");
        let gone = store::trash_tune(&fs, &n, "가락: 하나?", ft_base::Date::default()).unwrap();
        assert!(gone.trash() && list(&fs, Place::Ctr).unwrap().is_empty());
        // another one has its name by now
        save(&fs, &n, b"new").unwrap();
        store::restore(&fs, &gone).unwrap();
        assert_eq!(list(&fs, Place::Ctr).unwrap(), ["가락  하나 2.txt", n.as_str()]);
        assert_eq!(read(&fs, Place::Ctr, "가락  하나 2.txt").unwrap(), b"more");
        assert_eq!(name(&"긴".repeat(40), 1, &|_| false).0.len(), 45 + 4);
        assert_eq!(name("...", 2, &|_| false).0, "tune 2.txt");
        assert!(save(&fs, "../a.txt", b"").is_err());
    }
}
