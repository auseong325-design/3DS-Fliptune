// SPDX-License-Identifier: MIT
//! Single writer. Before the marker rename only temporary files change.
//! After it every operation is replayable, including a second power cut.
use super::*;
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
use store::ROOT;
const READY: &str = "/3ds/Fliptune/Drawer/.ft-ready";
const PLAN: &str = "/3ds/Fliptune/Drawer/.ft-plan";
pub(crate) fn leaf(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 240
        && !s.starts_with('.')
        && !s.ends_with([' ', '.'])
        && !s.chars().any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
}
fn valid(path: &str) -> bool {
    path.len() <= 300 && path.split('/').all(leaf) && path.split('/').count() <= 2
}
pub(crate) fn exists(fs: &dyn Files, p: &str) -> Res<bool> {
    match fs.size(p) {
        Ok(_) => Ok(true),
        Err(Error::Missing) => Ok(false),
        Err(e) => Err(e),
    }
}
fn remove(fs: &dyn Files, p: &str) -> Res<()> {
    if !exists(fs, p)? {
        return Ok(());
    }
    match fs.remove(p) {
        Err(Error::Missing) => Ok(()),
        r => r,
    }
}
fn temp(i: usize) -> String {
    format!("{ROOT}/.ft-{i}")
}
// A voice recording can be larger than the remaining free space. Only move local
// WAVs across the bin boundary, and never replace a file that appeared there.
fn voice_move(line: &str) -> Option<(&str, &str)> {
    let (a, b) = line.strip_prefix('>')?.split_once('\t')?;
    let wav =
        |s: &str| valid(s) && s.contains('/') && s.rsplit_once('.').is_some_and(|(_, e)| e.eq_ignore_ascii_case("wav"));
    (wav(a) && wav(b) && a.starts_with("Trash/") != b.starts_with("Trash/")).then_some((a, b))
}
/// The lines of a plan that is whole
fn plan(b: &[u8]) -> Option<&str> {
    let (sum, body) = b.split_at_checked(4)?;
    let body = core::str::from_utf8(body).ok().filter(|_| sum == ft_base::crc32(0, body).to_le_bytes())?;
    let body = body.strip_prefix("FT1\n")?;
    let good = |op: &str| (op.starts_with(['+', '-']) && valid(&op[1..])) || voice_move(op).is_some();
    (body.lines().count() <= 12 && body.lines().all(good)).then_some(body)
}
/// A plan may lie half carried out on the card: at every start, because of a power cut, and after a commit that has not come to
/// its end.
static TORN: AtomicBool = AtomicBool::new(true);
pub(crate) fn may_be_torn() -> bool {
    TORN.load(Relaxed)
}
pub(crate) fn doubt() {
    TORN.store(true, Relaxed)
}
pub(crate) fn is_torn(fs: &dyn Files) -> Res<bool> {
    let torn = exists(fs, READY)?;
    TORN.store(torn, Relaxed);
    Ok(torn)
}
/// Carries out what lies there. That writes, and every look at the drawer begins with it: on the console `ft_shell::worker` does
/// it before that, as soon as the music can spare the card.
pub(crate) fn recover(fs: &dyn Files) -> Res<()> {
    let b = match fs.read(READY, 4096) {
        Ok(b) => b,
        Err(Error::Missing) => {
            TORN.store(false, Relaxed);
            return Ok(());
        }
        Err(Error::TooBig) => Vec::new(),
        Err(e) => return Err(e),
    };
    // A plan that a dying card has damaged cannot be carried out. It must not lock the drawer: every page is where it was.
    for (i, op) in plan(&b).unwrap_or_default().lines().enumerate() {
        if let Some((from, to)) = voice_move(op) {
            let (src, dest) = (format!("{ROOT}/{from}"), format!("{ROOT}/{to}"));
            if exists(fs, &src)? && !exists(fs, &dest)? {
                fs.rename(&src, &dest)?;
            }
            continue;
        }
        let dest = format!("{ROOT}/{}", &op[1..]);
        if op.starts_with('-') {
            remove(fs, &dest)?
        } else if exists(fs, &temp(i))? {
            remove(fs, &dest)?;
            fs.rename(&temp(i), &dest)?;
        }
        // Neither there nor waiting: it was in its place before the cut, and somebody has taken it away since.
    }
    fs.remove(READY)?;
    TORN.store(false, Relaxed);
    Ok(())
}
pub struct Sink<'a> {
    fs: &'a dyn Files,
    path: String,
    pos: u64,
}
impl Sink<'_> {
    pub fn put(&mut self, b: &[u8]) -> Res<()> {
        for part in b.chunks(16384) {
            self.fs.write_at(&self.path, self.pos, part)?;
            self.pos += part.len() as u64;
        }
        Ok(())
    }
}
/// The drawer's own folder is there from now on.
pub(crate) fn folder(fs: &dyn Files) -> Res<()> {
    ["/3ds", "/3ds/Fliptune", ROOT].into_iter().try_for_each(|dir| fs.make_dir(dir))
}
pub(crate) struct Tx<'a> {
    fs: &'a dyn Files,
    body: String,
}
impl<'a> Tx<'a> {
    pub fn begin(fs: &'a dyn Files) -> Res<Self> {
        folder(fs)?;
        recover(fs)?;
        Ok(Self { fs, body: "FT1\n".into() })
    }
    fn op(&mut self, path: &str, code: char) -> Res<usize> {
        let i = self.body.lines().count() - 1;
        if !valid(path) || i >= 12 || self.body.lines().skip(1).any(|s| s[1..].eq_ignore_ascii_case(path)) {
            return Err(BAD);
        }
        self.body.push(code);
        self.body.push_str(path);
        self.body.push('\n');
        Ok(i)
    }
    pub fn delete(&mut self, path: &str) -> Res<()> {
        self.op(path, '-').map(|_| ())
    }
    pub fn write(&mut self, path: &str, emit: impl FnOnce(&mut Sink) -> Res<()>) -> Res<()> {
        let tmp = self.new(path)?;
        self.fs.write(&tmp, &[])?;
        emit(&mut Sink { fs: self.fs, path: tmp, pos: 0 })
    }
    /// What lies in the file `made` becomes the new contents.
    pub fn take(&mut self, path: &str, made: &str) -> Res<()> {
        let tmp = self.new(path)?;
        remove(self.fs, &tmp)?;
        self.fs.rename(made, &tmp)
    }
    fn new(&mut self, path: &str) -> Res<String> {
        let tmp = temp(self.op(path, '+')?);
        if let Some((dir, _)) = path.split_once('/') {
            self.fs.make_dir(&format!("{ROOT}/{dir}"))?
        }
        Ok(tmp)
    }
    pub fn move_voice(&mut self, from: &str, to: &str) -> Res<()> {
        let op = format!(">{from}\t{to}");
        if voice_move(&op).is_none() || self.body.lines().count() > 12 {
            return Err(BAD);
        }
        self.fs.size(&format!("{ROOT}/{from}"))?;
        let (dir, _) = to.split_once('/').ok_or(BAD)?;
        self.fs.make_dir(&format!("{ROOT}/{dir}"))?;
        self.body.push_str(&op);
        self.body.push('\n');
        Ok(())
    }
    pub fn copy(&mut self, path: &str, source: &str) -> Res<()> {
        let mut f = self.fs.open(source)?;
        if f.len() > 64 * 1024 * 1024 {
            return Err(Error::TooBig);
        }
        self.write(path, |s| {
            let mut buf = array(16384, 0)?;
            while s.pos < f.len() {
                let n = (f.len() - s.pos).min(16384) as usize;
                f.read_full(s.pos, &mut buf[..n])?;
                s.put(&buf[..n])?;
            }
            Ok(())
        })
    }
    pub fn commit(self) -> Res<()> {
        let b = self.body.as_bytes();
        self.fs.write(PLAN, &ft_base::crc32(0, b).to_le_bytes())?;
        self.fs.write_at(PLAN, 4, b)?;
        TORN.store(true, Relaxed);
        self.fs.rename(PLAN, READY)?;
        // READY owns the staged files and their final names. A refusal now
        // leaves replay to the mender. Repeating the request could make two.
        let _ = recover(self.fs);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use ft_base::Mem;

    #[test]
    fn a_plan_that_cannot_be_carried_out_does_not_lock_the_drawer() {
        let whole = |body: &str| [&ft_base::crc32(0, body.as_bytes()).to_le_bytes()[..], body.as_bytes()].concat();
        let mut cut = whole("FT1\n+2026-01/a.png\n");
        cut.truncate(9);
        for bad in
            [Vec::new(), vec![0; 200], vec![7; 5000], cut, whole("FT1\n+../a.png\n"), whole("FT1\n+2026-01/gone.png\n")]
        {
            let fs = Mem::new();
            fs.put(&format!("{ROOT}/2026-01/a.png"), *b"old");
            fs.put(READY, bad);
            assert_eq!(recover(&fs), Ok(()));
            let mut tx = Tx::begin(&fs).unwrap();
            tx.write("2026-01/a.png", |s| s.put(b"new")).unwrap();
            tx.commit().unwrap();
            assert_eq!(fs.read(&format!("{ROOT}/2026-01/a.png"), 9).unwrap(), b"new");
            assert_eq!(fs.paths().len(), 1);
        }
    }
}
