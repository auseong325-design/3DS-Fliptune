// SPDX-License-Identifier: MIT
//! What was found last time, in one file: reading a month takes about a tenth of a second, and somebody who looks for a
//! picture should not wait for two years of them. It is only a memory. The card may have been in another console meanwhile, so
//! every month is read again afterwards, and a file that is broken counts as none.
use super::*;

const FILE: &str = "/3ds/Fliptune/Drawer/.ft-known";
/// Older months than fit into this are read as they always were.
const LARGEST: usize = 64 << 10;
const FIRST: &str = "FK1\n";

/// Months with everything that lies in them
pub type Months = Vec<(String, Vec<Note>)>;
/// The months that are known, as they were handed to `remember`
pub fn known(fs: &dyn Files) -> Months {
    fs.read(FILE, LARGEST).ok().and_then(|b| parse(&b)).unwrap_or_default()
}
/// Whole months, the most important first
pub fn remember<'a, N: Iterator<Item = &'a Note>>(
    fs: &dyn Files,
    months: impl Iterator<Item = (&'a str, N)>,
) -> Res<()> {
    let mut all = String::new();
    all.try_reserve(8 << 10).map_err(|_| Error::NoMemory)?;
    all.push_str(FIRST);
    for (month, notes) in months {
        let before = all.len();
        let _ = writeln!(all, "*{month}");
        for n in notes {
            let place = if n.place == Place::Dsi { 'D' } else { 'C' };
            let _ = write!(all, "+{place}{}\n{}", n.suffix, n.section()?);
        }
        if all.len() + 4 > LARGEST {
            all.truncate(before);
            break;
        }
    }
    let mut b = array(4 + all.len(), 0)?;
    b[..4].copy_from_slice(&ft_base::crc32(0, all.as_bytes()).to_le_bytes());
    b[4..].copy_from_slice(all.as_bytes());
    // there may only be things that the DSi has made
    fs.make_dir(ROOT)?;
    ft_base::files::stage(fs, FILE, &b)
}
/// Some months have been read again. `names`: all that there are. Writes only when something is new.
pub fn learn(fs: &dyn Files, names: &[String], read: &Months) -> Res<()> {
    let was = known(fs);
    let find = |name: &String| read.iter().chain(&was).find(|m| m.0 == *name);
    let now = || names.iter().filter_map(find);
    if now().eq(&was) {
        return Ok(());
    }
    remember(fs, now().map(|m| (&*m.0, m.1.iter())))
}
fn parse(b: &[u8]) -> Option<Months> {
    let (sum, all) = b.split_at_checked(4)?;
    let all = core::str::from_utf8(all).ok().filter(|_| sum == ft_base::crc32(0, all).to_le_bytes())?;
    let mut months = Months::new();
    let mut place = (Place::Ctr, "");
    for l in all.strip_prefix(FIRST)?.lines() {
        if let Some(m) = l.strip_prefix('*') {
            months.push((m.into(), Vec::new()));
        } else if let Some(p) = l.strip_prefix('+') {
            place = match p {
                "D" => (Place::Dsi, ""),
                "D.dsnew" => (Place::Dsi, ".dsnew"),
                "D.dsold" => (Place::Dsi, ".dsold"),
                _ => (Place::Ctr, ""),
            };
        } else if let Some(name) = header(l) {
            let (month, notes) = months.last_mut()?;
            let mut n = Note::new(place.0, &format!("{month}/{name}")).ok()?;
            n.suffix = place.1;
            notes.push(n);
        } else if let Some((k, v)) = l.split_once('=') {
            months.last_mut()?.1.last_mut()?.field(k, v);
        }
    }
    Some(months)
}
#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use ft_base::Mem;

    #[test]
    fn known_as_it_was() {
        let card = Mem::new();
        for (path, data) in [
            ("/Drawer/2026-11/1103-0900.png.dsnew", "p"),
            ("/Drawer/2026-11/1102-0900.png", "p"),
            ("/Drawer/2026-11/month.ini", "[1102-0900.png]\nkind=sticky\ncolor=3\nweather=2\n"),
            ("/3ds/Fliptune/Drawer/2026-12/x [1]=2.png", "p"),
            ("/3ds/Fliptune/Drawer/2026-12/1201-1000.txt", "p"),
            (
                "/3ds/Fliptune/Drawer/2026-12/month.ini",
                "[x [1]=2.png]\nkind=diary\ndate=2026-12-04 09:30\npin=song\nsong=a/b.mp3\ntitle=*+[비]=\nartist= W \n\
                 at=0\nlen=77\nfrom=q\n",
            ),
            ("/3ds/Fliptune/Drawer/undated/a.png", "p"),
        ] {
            card.put(path, data);
        }
        let all: Vec<_> = months(&card).unwrap().into_iter().map(|m| (list(&card, &m).unwrap(), m)).collect();
        assert_eq!(all.iter().map(|m| m.0.len()).sum::<usize>(), 5);
        let write = |card: &Mem| remember(card, all.iter().map(|(n, m)| (m.as_str(), n.iter())));
        assert!(known(&card).is_empty());
        write(&card).unwrap();
        assert!(known(&card).into_iter().map(|(m, n)| (n, m)).eq(all.iter().cloned()));
        // it is no thing and no month of the drawer
        assert_eq!(months(&card).unwrap().len(), all.len());

        // one month is read again, another one is gone
        let month = |name: &str| known(&card).into_iter().find(|m| m.0 == name).map(|m| m.1);
        let names: Vec<String> = all.iter().map(|m| m.1.clone()).filter(|m| m != "undated").collect();
        learn(&card, &names, &vec![("2026-12".into(), Vec::new())]).unwrap();
        assert_eq!((known(&card).len(), month("2026-12"), month("undated")), (2, Some(vec![]), None));
        assert_eq!(month("2026-11").as_ref(), all.iter().find(|m| m.1 == "2026-11").map(|m| &m.0));
        write(&card).unwrap();

        let b = card.read(FILE, LARGEST).unwrap();
        for i in 0..b.len() {
            let mut bad = b.clone();
            bad[i] ^= 4;
            card.put(FILE, bad);
            assert!(known(&card).is_empty());
            card.put(FILE, &b[..i]);
            assert!(known(&card).is_empty());
        }
    }
    #[test]
    fn whole_months_or_none() {
        let card = Mem::new();
        card.make_dir("/3ds").unwrap();
        card.make_dir("/3ds/Fliptune").unwrap();
        let notes: Vec<Note> = (0..80).map(|i| Note::new(Place::Ctr, &format!("2026-12/{i}.png")).unwrap()).collect();
        remember(&card, (0..90).map(|_| ("2026-12", notes.iter()))).unwrap();
        let all = known(&card);
        assert!(all.len() > 5 && all.iter().all(|m| m.1 == notes));
    }
}
