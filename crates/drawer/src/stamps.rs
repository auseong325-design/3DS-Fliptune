// SPDX-License-Identifier: MIT
use super::*;
use page::Page;
use store::Place;
use transaction::{leaf, recover, Tx};
/// The folder of the stickers in the drawer
pub const DIR: &str = "Stickers";
pub fn list(fs: &dyn Files, p: Place) -> Res<Vec<String>> {
    super::names(fs, p, DIR, "png", 47, 256)
}
/// The name of the sticker that this file of the drawer is
pub(crate) fn file(path: &str) -> Option<&str> {
    path.strip_prefix(DIR)?.strip_prefix('/').filter(|n| self::path(n).is_ok())
}
/// A file for a sticker with this name that is not taken yet
pub(crate) fn free(fs: &dyn Files, name: &str) -> Res<String> {
    let base = ft_base::files::stem(name);
    for i in 1..1000 {
        let s = path(&if i == 1 { format!("{base}.png") } else { format!("{base}-{i}.png") })?;
        match fs.size(&format!("{}/{s}", store::ROOT)) {
            Err(Error::Missing) => return Ok(s),
            Err(e) => return Err(e),
            Ok(_) => {}
        }
    }
    Err(Error::Full)
}
fn path(name: &str) -> Res<String> {
    if !leaf(name) || name.len() >= 48 || ft_base::files::ext(name) != "png" {
        return Err(BAD);
    }
    Ok(format!("{DIR}/{name}"))
}
pub fn read(fs: &dyn Files, p: Place, name: &str) -> Res<Page> {
    recover(fs)?;
    let sheet = page::read(&fs.read(&format!("{}/{}", p.root(), path(name)?), 1536 * 1024)?)?;
    let size = sheet.w.max(sheet.h);
    if size <= 64 {
        return Ok(sheet);
    }
    let w = (sheet.w * 64 / size).max(1);
    let h = (sheet.h * 64 / size).max(1);
    let mut flat = array(w * h, 0)?;
    for y in 0..h {
        for x in 0..w {
            flat[y * w + x] = sheet.flat[((2 * y + 1) * sheet.h / (2 * h)) * sheet.w + (2 * x + 1) * sheet.w / (2 * w)];
        }
    }
    Ok(Page { w, h, flat, ..Page::default() })
}
pub fn save(fs: &dyn Files, name: Option<&str>, page: &Page) -> Res<String> {
    if page.w > 64 || page.h > 64 {
        return Err(Error::TooBig);
    }
    let mut tx = Tx::begin(fs)?;
    let name = if let Some(n) = name {
        n.into()
    } else {
        let names = list(fs, Place::Ctr)?;
        if names.len() >= 256 {
            return Err(Error::Full);
        }
        let n = names
            .iter()
            .filter_map(|s| ft_base::files::stem(s).to_ascii_lowercase().strip_prefix("stamp-")?.parse::<u16>().ok())
            .max()
            .unwrap_or(0);
        if n >= 9999 {
            return Err(Error::Full);
        }
        format!("stamp-{:03}.png", n + 1)
    };
    tx.write(&path(&name)?, |s| page.write(|b| s.put(b)))?;
    tx.commit()?;
    Ok(name)
}
