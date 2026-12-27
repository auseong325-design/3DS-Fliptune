// SPDX-License-Identifier: MIT
//! Several files get other names, and a cut in between leaves nothing half done: what is to be done is written down first,
//! and `recover` does the rest of it. Nothing is ever overwritten, except by `Swap`, whose new file is whole by then.
use crate::{crc32, Error, Files, Res};
use alloc::{format, string::String, vec::Vec};

const PLAN: &str = "/3ds/Fliptune/moves";
const OLD: &str = "/3ds/Fliptune/moves.old";
const HEAD: &str = "FM1";
const LIMIT: usize = 64 << 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// A file gets another name or goes into another folder of the card.
    Move(String, String),
    /// The first, which is whole, takes the place of the second.
    Swap(String, String),
}
/// Each step writes, removes or renames at most once. After an error the same step can be tried again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moves {
    ops: Vec<Op>,
    /// `None` until it is written down as a whole
    at: Option<usize>,
    written: bool,
}
impl Moves {
    pub fn new(ops: Vec<Op>) -> Moves {
        Moves { ops, at: None, written: false }
    }
    /// Recovery will carry out this plan even if the caller never runs again.
    pub fn published(&self) -> bool {
        self.at.is_some()
    }
    /// True when all of it is done.
    pub fn step(&mut self, files: &dyn Files) -> Res<bool> {
        let Some(at) = self.at else {
            let new = format!("{PLAN}.new");
            if self.written {
                // A card can be taken out between steps. Never publish another writer's instructions.
                if plan(&files.read(&new, LIMIT)?).as_ref() != Some(&self.ops) {
                    return Err(Error::Bad("move plan"));
                }
                files.rename(&new, PLAN)?;
                self.at = Some(0);
                return Ok(false);
            }
            recover(files)?;
            if self.ops.iter().any(|op| matches!(op, Op::Swap(..))) && there(files, OLD)? {
                return Err(Error::Bad("previous list"));
            }
            let mut body = String::new();
            for op in &self.ops {
                let (c, a, b) = match op {
                    Op::Move(a, b) => ('m', a, b),
                    Op::Swap(a, b) => ('s', a, b),
                };
                if [a, b].iter().any(|p| !p.starts_with('/') || p.contains(char::is_control)) {
                    return Err(Error::Bad("path"));
                }
                body += &format!("{c}\t{a}\t{b}\n");
            }
            if body.len() + 13 > LIMIT {
                return Err(Error::TooBig);
            }
            for dir in ["/3ds", "/3ds/Fliptune"] {
                files.make_dir(dir)?;
            }
            files.write(&new, format!("{HEAD} {:08X}\n{body}", crc32(0, body.as_bytes())).as_bytes())?;
            self.written = true;
            return Ok(false);
        };
        if plan(&files.read(PLAN, LIMIT)?).as_ref() != Some(&self.ops) {
            return Err(Error::Bad("move plan"));
        }
        let Some(op) = self.ops.get(at) else { return clear(files, PLAN).map(|_| true) };
        match op {
            Op::Move(a, b) => {
                if there(files, b)? {
                    // done before an answer got lost, or somebody else has that name
                    if there(files, a)? {
                        return Err(Error::Bad("name is taken"));
                    }
                } else {
                    files.rename(a, b)?;
                }
            }
            Op::Swap(a, b) if !swap(files, a, b)? => return Ok(false),
            Op::Swap(..) => {}
        }
        self.at = Some(at + 1);
        Ok(false)
    }
    /// Only an untouched move with our own journal can be cancelled. A swap may have put the original aside already.
    pub fn give_up(&self, files: &dyn Files) -> bool {
        self.at == Some(0)
            && matches!(self.ops.first(), Some(Op::Move(a, _)) if there(files, a) == Ok(true))
            && files.read(PLAN, LIMIT).ok().and_then(|p| plan(&p)).as_ref() == Some(&self.ops)
            && clear(files, PLAN).is_ok()
    }
}
/// Ends what a cut has left. Call it before the card is looked at.
pub fn recover(files: &dyn Files) -> Res<()> {
    let text = match files.read(PLAN, LIMIT) {
        Ok(text) => text,
        Err(Error::Missing) => return Ok(()),
        Err(Error::TooBig) => Vec::new(),
        Err(e) => return Err(e),
    };
    let ops = plan(&text).unwrap_or_default();
    // A renamed playlist replaces only the file it moved. If the name was
    // taken before the move, the two originals stay as they were.
    if let [Op::Move(from, to), Op::Swap(_, target)] = ops.as_slice() {
        if to == target && there(files, from)? && there(files, to)? {
            return clear(files, PLAN);
        }
    }
    for op in &ops {
        replay(files, op)?;
    }
    clear(files, PLAN)
}
fn plan(text: &[u8]) -> Option<Vec<Op>> {
    let (head, body) = core::str::from_utf8(text).ok()?.split_once('\n')?;
    let sum = u32::from_str_radix(head.strip_prefix(HEAD)?.trim(), 16).ok()?;
    if sum != crc32(0, body.as_bytes()) {
        return None;
    }
    let op = |l: &str| {
        let mut l = l.split('\t');
        let (c, a, b) = (l.next()?, l.next()?.into(), l.next()?.into());
        Some(if c == "s" { Op::Swap(a, b) } else { Op::Move(a, b) })
    };
    body.lines().map(op).collect()
}
fn replay(files: &dyn Files, op: &Op) -> Res<()> {
    match op {
        Op::Move(a, b) if there(files, a)? && !there(files, b)? => files.rename(a, b),
        Op::Swap(a, b) => {
            for _ in 0..3 {
                if swap(files, a, b)? {
                    return Ok(());
                }
            }
            Err(Error::Bad("list changed"))
        }
        _ => Ok(()),
    }
}
/// Each rename can fail even after the card took it. Keep the original until the replacement is in place.
fn swap(files: &dyn Files, a: &str, b: &str) -> Res<bool> {
    let (new, target, old) = (there(files, a)?, there(files, b)?, there(files, OLD)?);
    match (new, target, old) {
        (true, true, false) => files.rename(b, OLD).map(|_| false),
        (true, false, _) => files.rename(a, b).map(|_| !old),
        (false, true, true) => clear(files, OLD).map(|_| true),
        (false, true, false) => Ok(true),
        (false, false, true) => {
            files.rename(OLD, b)?;
            Err(Error::Missing)
        }
        (false, false, false) => Err(Error::Missing),
        (true, true, true) => Err(Error::Bad("name is taken")),
    }
}
fn there(files: &dyn Files, path: &str) -> Res<bool> {
    match files.size(path) {
        Ok(_) => Ok(true),
        Err(Error::Missing) => Ok(false),
        Err(e) => Err(e),
    }
}
/// Takes a file off the card if it is there.
pub fn clear(files: &dyn Files, path: &str) -> Res<()> {
    match files.remove(path) {
        Err(Error::Missing) => Ok(()),
        done => done,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Mem, Mortal};

    #[test]
    fn a_cut_at_any_moment_is_put_right() {
        let ops = [
            Op::Move("/a.mp3".into(), "/tin/b.mp3".into()),
            Op::Move("/a.lrc".into(), "/tin/b.lrc".into()),
            Op::Swap("/l.new".into(), "/l".into()),
        ];
        let files =
            |m: &Mem| ["/a.mp3", "/a.lrc", "/tin/b.mp3", "/tin/b.lrc", "/l", "/l.new", PLAN].map(|p| m.read(p, 9).ok());
        let some = |s: &str| Some(s.as_bytes().to_vec());
        let (mut early, mut late) = (0, 0);
        for bytes in 0..2_000 {
            let m = Mem::new();
            m.make_dir("/tin").unwrap();
            for (p, s) in [("/a.mp3", "song"), ("/a.lrc", "words"), ("/l", "old"), ("/l.new", "new")] {
                m.put(p, s.as_bytes());
            }
            let before = files(&m);
            let m = Mortal::new(m, bytes);
            let mut moves = Moves::new(ops.to_vec());
            let done = loop {
                match moves.step(&m) {
                    Ok(true) => break true,
                    Ok(false) => {}
                    Err(_) => break false,
                }
            };
            // a second cut while it is put right
            let again = Mortal::new(&m.card, bytes % 5);
            _ = recover(&again);
            recover(&m.card).unwrap();
            let now = files(&m.card);
            if now == before {
                early += 1;
                assert!(!done && late == 0);
            } else {
                late += 1;
                assert_eq!(now, [None, None, some("song"), some("words"), some("new"), None, None], "{bytes}");
            }
            if done {
                break;
            }
        }
        assert!(early > 20 && late > 4 && late < 99, "{early} {late}");
    }
    #[test]
    fn a_rename_cannot_swap_over_a_late_arrival() {
        let m = Mem::new();
        m.put("/old", *b"original");
        m.put("/pending", *b"edit");
        let mut w = Moves::new(alloc::vec![
            Op::Move("/old".into(), "/target".into()),
            Op::Swap("/pending".into(), "/target".into()),
        ]);
        while !w.published() {
            assert_eq!(w.step(&m), Ok(false));
        }
        m.put("/target", *b"stranger");
        assert!(w.step(&m).is_err());
        recover(&m).unwrap();
        assert_eq!(m.read("/old", 9).unwrap(), b"original");
        assert_eq!(m.read("/target", 9).unwrap(), b"stranger");
    }
    #[test]
    fn a_late_collision_or_another_writer_cannot_erase_a_stranded_swap() {
        let m = Mem::new();
        m.put("/list", *b"old");
        m.put("/new", *b"new");
        let mut w = Moves::new([Op::Swap("/new".into(), "/list".into())].into());
        for _ in 0..3 {
            assert_eq!(w.step(&m), Ok(false));
        }
        assert_eq!(m.read(OLD, 9).unwrap(), b"old");
        m.put("/list", *b"late");
        assert!(w.step(&m).is_err() && !w.give_up(&m));
        let mut other = Moves::new(Vec::new());
        assert!(other.step(&m).is_err() && !other.give_up(&m));
        assert_eq!(m.read("/list", 9).unwrap(), b"late");
        assert_eq!(m.read(OLD, 9).unwrap(), b"old");
        m.remove("/list").unwrap();
        recover(&m).unwrap();
        assert_eq!(m.read("/list", 9).unwrap(), b"new");
        assert_eq!((m.size(PLAN), m.size(OLD)), (Err(Error::Missing), Err(Error::Missing)));
    }
    #[test]
    fn nothing_is_overwritten() {
        let m = Mem::new();
        m.put("/a", *b"1");
        m.put("/b", *b"2");
        let mut moves = Moves::new([Op::Move("/a".into(), "/b".into())].to_vec());
        assert_eq!((moves.step(&m), moves.step(&m)), (Ok(false), Ok(false)));
        assert!(moves.step(&m).is_err() && moves.give_up(&m));
        assert_eq!(
            (m.read("/a", 9), m.read("/b", 9), m.size(PLAN)),
            (Ok(b"1".to_vec()), Ok(b"2".to_vec()), Err(Error::Missing))
        );
        for junk in [&b""[..], b"FM1 0\nx", b"FM1 00000000\n", &[0xFF; 90]] {
            m.put(PLAN, junk);
            recover(&m).unwrap();
            assert_eq!(m.size(PLAN), Err(Error::Missing));
        }
        assert!(Moves::new([Op::Move("/a\n".into(), "/c".into())].to_vec()).step(&m).is_err());
    }
}
