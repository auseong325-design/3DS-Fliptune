// SPDX-License-Identifier: GPL-3.0-only
//! Every song from beginning to end beside FFmpeg: length, place and value of every frame.
use crate::song::{db, Linear};
use crate::Song;
use std::io::Read;
use std::process::{ChildStdout, Command, Stdio};

const BLOCK: usize = 1024;
const FAR: usize = 3000;
const FULL: f64 = 2_147_483_648.0;

struct Other {
    pipe: ChildStdout,
    channels: usize,
    over: bool,
}
impl Other {
    fn new(song: &Song, rate: u32, channels: usize) -> std::io::Result<Self> {
        let mut c = Command::new("ffmpeg");
        c.args(["-v", "quiet", "-nostdin", "-i"]).arg(&song.path);
        c.args(["-map", "0:a:0", "-f", "s32le", "-ar", &rate.to_string(), "-"]);
        let mut child = c.stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        Ok(Other { pipe: child.stdout.take().ok_or(std::io::ErrorKind::BrokenPipe)?, channels, over: false })
    }
    fn fill(&mut self, out: &mut Vec<[i32; 2]>, want: usize) {
        let size = self.channels * 4;
        let mut buf = vec![0; size * 4096];
        while !self.over && out.len() < want {
            let mut n = 0;
            while n < buf.len() {
                match self.pipe.read(&mut buf[n..]) {
                    Ok(0) | Err(_) => {
                        self.over = true;
                        break;
                    }
                    Ok(k) => n += k,
                }
            }
            for f in buf[..n / size * size].chunks_exact(size) {
                let v = |c: usize| i32::from_le_bytes([f[c * 4], f[c * 4 + 1], f[c * 4 + 2], f[c * 4 + 3]]);
                out.push([v(0), v(if self.channels > 1 { 1 } else { 0 })]);
            }
        }
    }
}
fn apart(a: &[[i32; 2]], b: &[[i32; 2]]) -> f64 {
    let d = |a: i32, b: i32| ((a as f64 - b as f64) / FULL).powi(2);
    a.iter().zip(b).map(|(a, b)| d(a[0], b[0]) + d(a[1], b[1])).sum()
}
/// So many frames of `b` lie before the first one of `a`.
fn lag(a: &[[i32; 2]], b: &[[i32; 2]]) -> i64 {
    let both = a.len().min(b.len());
    let far = FAR.min(both / 4);
    let loud = a.iter().position(|f| f[0].unsigned_abs().max(f[1].unsigned_abs()) > 1 << 24).unwrap_or(0);
    let loud = loud.clamp(far, both - far);
    let a = &a[loud..(loud + 8192).min(both - far)];
    let at = |lag: i64| apart(a, &b[(loud as i64 + lag) as usize..]);
    let best = (-(far as i64)..=far as i64).map(|l| (l, at(l))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0));
    if at(0) <= best.1 * 1.5 {
        0
    } else {
        best.0
    }
}
pub fn run(songs: &[Song]) {
    println!("song codec rate ch start frames | length lag | difference: all, worst block at s, first 50 ms, last 50 ms, largest step | equal bad holes reads KB/s");
    for song in songs {
        if let Err(e) = one(song) {
            println!("{:4} {e}", song.n);
        }
    }
}
fn one(song: &Song) -> Result<(), String> {
    let mut mine = Linear::new(song).map_err(|e| format!("cannot be opened: {e}"))?;
    let s = mine.s.clone();
    let mut other = Other::new(song, s.rate, s.channels as usize).map_err(|e| format!("ffmpeg: {e}"))?;
    let (mut a, mut b) = (Vec::new(), Vec::new());
    let mut more = |a: &mut Vec<_>, want: usize| while a.len() < want && mine.next(a) {};
    let head = 4 * s.rate as usize;
    more(&mut a, head);
    other.fill(&mut b, head);
    let lag = lag(&a, &b);
    // numbers of frames before what is in `a` and `b`
    let (mut gone_a, mut gone_b) = (0u64, 0u64);
    if lag > 0 {
        b.drain(..lag as usize);
        gone_b = lag as u64;
    } else {
        a.drain(..-lag as usize);
        gone_a = -lag as u64;
    }
    let edge = s.rate as usize / 20;
    let first = apart(&a[..edge.min(a.len())], &b[..edge.min(b.len())]);
    let (mut all, mut worst, mut n, mut most, mut tail) = (0.0, (0.0, 0u64), 0u64, 0u32, Vec::<f64>::new());
    loop {
        more(&mut a, BLOCK);
        other.fill(&mut b, BLOCK);
        let len = a.len().min(b.len()).min(BLOCK);
        if len == 0 {
            break;
        }
        for (a, b) in a[..len].iter().zip(&b[..len]) {
            let e = apart(std::slice::from_ref(a), std::slice::from_ref(b));
            tail.push(e);
            most = most.max(a[0].abs_diff(b[0])).max(a[1].abs_diff(b[1]));
        }
        let e = tail[tail.len() - len..].iter().sum::<f64>();
        if e > worst.0 {
            worst = (e, n);
        }
        if tail.len() > 1 << 16 {
            tail.drain(..tail.len() - edge);
        }
        (all, n) = (all + e, n + len as u64);
        a.drain(..len);
        b.drain(..len);
        (gone_a, gone_b) = (gone_a + len as u64, gone_b + len as u64);
    }
    // what only one of them has
    while more_of(&mut mine, &mut a, &mut gone_a) {}
    loop {
        gone_b += b.len() as u64;
        b.clear();
        other.fill(&mut b, BLOCK);
        if b.is_empty() {
            break;
        }
    }
    let last = &tail[tail.len().saturating_sub(edge)..];
    let (calls, bytes) = mine.reads.take();
    println!(
        "{:4} {:?} {} {} {} {} | {:+} {lag:+} | {:.1} {:.1}@{:.2} {:.1} {:.1} {:.5} | {} {} {} {calls} {}",
        song.n,
        s.codec,
        mine.rate(),
        s.channels,
        s.start,
        s.frames.map_or(format!("~{}", s.guess), |n| n.to_string()),
        gone_a as i64 - gone_b as i64,
        db(all, n * 2),
        db(worst.0, BLOCK as u64 * 2),
        worst.1 as f64 / s.rate as f64,
        db(first, edge as u64 * 2),
        db(last.iter().sum(), last.len() as u64 * 2),
        most as f64 / FULL,
        if most == 0 { "equal" } else { "-" },
        mine.bad,
        mine.holes,
        bytes * s.rate as u64 / gone_a.max(1) / 1024,
    );
    for w in &mine.said {
        println!("       {w}");
    }
    Ok(())
}
fn more_of(mine: &mut Linear, a: &mut Vec<[i32; 2]>, gone: &mut u64) -> bool {
    *gone += a.len() as u64;
    a.clear();
    mine.next(a)
}
