// SPDX-License-Identifier: MIT
//! Songs and lists of the owner in the tin. They may be large, so they are moved and never copied, and nothing makes room for
//! others by itself. First the tin learns where a file came from, then the file goes: a cut in between leaves it where it is.
use super::*;
use ft_base::files::{ext, folder, stem};
use ft_base::moves::{Moves, Op};
use store::{Kind, Note, Place, TRASH};
use transaction::{exists, Tx};

/// More of them would make the month of the tin too long to be read at once.
const MOST: usize = 2_000;

/// Writes down that the file `from`, which lies at `at` now, goes into the tin, and says how it gets there. With a song goes
/// the file of its words, called like the song, unless another song has the same name (`words`).
pub fn enter(fs: &dyn Files, (at, from): (&str, &str), mut n: Note, words: bool, now: Date) -> Res<(Note, Moves)> {
    store::settle(fs)?;
    let mut there = Vec::new();
    store::scan(fs, Place::Ctr, TRASH, &mut there)?;
    if there.len() >= MOST {
        return Err(Error::Full);
    }
    let called = if n.kind == Kind::Music { "song" } else { "list" };
    let taken = |n: usize| {
        let base = format!("{TRASH}/{called}-{n}");
        there.iter().any(|t| stem(&t.file).eq_ignore_ascii_case(&base))
    };
    let number = (1..=MOST + 1).find(|&n| !taken(n)).ok_or(Error::Full)?;
    let file = format!("{TRASH}/{called}-{number}.{}", ext(from));
    store::split(&file)?;
    (n.file, n.from, n.deleted, n.date) = (file, from.into(), now, now);
    // what is written about files that are not there: a move that was given up, or one that was taken back
    let ini = store::ini(fs, &format!("{}/{TRASH}", Place::Ctr.root()))?;
    let here = |h: &str| there.iter().any(|t| ft_base::files::name(&t.file).eq_ignore_ascii_case(h));
    let mut drop: Vec<&str> = ini.lines().filter_map(store::header).filter(|h| !here(h)).collect();
    drop.push(&n.file);
    let mut tx = Tx::begin(fs)?;
    fs.make_dir(&format!("{}/{TRASH}", Place::Ctr.root()))?;
    store::edit(fs, &mut tx, TRASH, &drop, Some(&n))?;
    tx.commit()?;
    // Do not start the separate moves journal until the tin index is visible.
    store::settle(fs)?;
    let mut ops = alloc::vec![Op::Move(at.into(), n.path())];
    let lrc = format!("{}.lrc", stem(at));
    if let Some(second) = n.second().filter(|_| words) {
        if exists(fs, &lrc)? {
            ops.push(Op::Move(lrc, format!("{}/{second}", Place::Ctr.root())));
        }
    }
    Ok((n, Moves::new(ops)))
}
/// A song with its words, from anywhere on the card
pub fn song(path: &str, title: &str, artist: &str) -> Res<Note> {
    let mut n = Note::new(Place::Ctr, "undated/song")?;
    n.kind = Kind::Music;
    (n.song.title, n.song.artist) = (line(title), line(artist));
    n.song.path = path.into();
    Ok(n)
}
pub fn list(title: &str) -> Res<Note> {
    let mut n = Note::new(Place::Ctr, "undated/list")?;
    n.song.title = line(title);
    Ok(n)
}
/// A title as the month can hold it
fn line(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(200).collect()
}
/// Back to where it was. Folders that are gone are made anew, and a name that is taken gets a number.
pub(crate) fn restore(fs: &dyn Files, n: &Note) -> Res<Note> {
    ft_base::moves::recover(fs)?;
    // A previous attempt may have finished the move during recovery.
    fs.size(&n.path())?;
    let (base, ending) = (stem(&n.from), &n.from[stem(&n.from).len()..]);
    let words = match n.second().map(|s| format!("{}/{s}", Place::Ctr.root())) {
        Some(w) if exists(fs, &w)? => Some(w),
        _ => None,
    };
    let mut back = None;
    for i in 1..10_000 {
        let base = if i == 1 { String::from(base) } else { format!("{base} {i}") };
        let (song, lrc) = (format!("{base}{ending}"), format!("{base}.lrc"));
        if !exists(fs, &song)? && (words.is_none() || !exists(fs, &lrc)?) {
            back = Some((song, lrc));
            break;
        }
    }
    let (song, lrc) = back.ok_or(Error::Full)?;
    let dir = folder(&song);
    for (i, _) in dir.match_indices('/').skip(1).chain([(dir.len(), "")]).filter(|d| d.0 > 1) {
        fs.make_dir(&dir[..i])?;
    }
    let mut ops: Vec<Op> = words.into_iter().map(|w| Op::Move(w, lrc.clone())).collect();
    ops.push(Op::Move(n.path(), song.clone()));
    let mut moves = Moves::new(ops);
    while !moves.step(fs)? {}
    let mut tx = Tx::begin(fs)?;
    store::edit(fs, &mut tx, TRASH, &[&n.file], None)?;
    tx.commit()?;
    let mut n = n.clone();
    (n.from, n.deleted) = (song, Date::default());
    Ok(n)
}
