// SPDX-License-Identifier: GPL-3.0-only
//! Files as they should not be: damages good ones and sends them through the readers, the real decoders and the engine.
//!
//!   hostile songs FOLDER...   [--seed 1] [--count 1000] [--only .mp3] [--new] [--poor] [--out DIR]
//!                             --poor: now and then there is no memory for the decoders
//!   hostile films FOLDER...   the same for films, without decoders
//!   hostile holes FOLDER...   long songs with a large piece lost, as a dying card or a copy that was cut off leaves them
//!   hostile shaky FOLDER...   undamaged ones on a card that says no now and then
//!   hostile try FILE...       damaged ones that were kept, as they are
//!
//! A crash of the C libraries ends only a child; the file is kept as crash-*, one that breaks a law as bad-*.
//! With the libraries of `codec/build.sh asan` in FT_CODEC_LIB every wrong access of theirs is a crash.
mod film;
mod harm;
mod meter;
mod shaky;
mod song;

use ft_base::Rng;
use song::{Case, Costs};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[global_allocator]
static MEMORY: meter::Counting = meter::Counting;

#[derive(Clone)]
struct Args {
    words: Vec<String>,
    seed: u32,
    count: u32,
    from: u32,
    child: bool,
    only: Vec<String>,
    new: bool,
    out: PathBuf,
}
fn args() -> Option<Args> {
    let mut a = Args {
        words: vec![],
        seed: 1,
        count: 1000,
        from: 0,
        child: false,
        only: vec![],
        new: false,
        out: std::env::temp_dir().join("hostile"),
    };
    let mut w = std::env::args().skip(1);
    while let Some(x) = w.next() {
        match &x[..] {
            "--seed" => a.seed = w.next()?.parse().ok()?,
            "--count" => a.count = w.next()?.parse().ok()?,
            "--from" => a.from = w.next()?.parse().ok()?,
            "--only" => a.only.push(w.next()?),
            "--out" => a.out = w.next()?.into(),
            "--child" => a.child = true,
            "--new" => a.new = true,
            "--poor" => song::POOR.store(true, Relaxed),
            _ => a.words.push(x),
        }
    }
    Some(a)
}
/// The sound that follows every damaged song: a quarter of a second of PCM
fn good() -> Arc<Vec<u8>> {
    let pcm: Vec<u8> = (0..22_050u32).flat_map(|i| ((i * 80 % 8000) as i16 - 4000).to_le_bytes()).collect();
    let mut b = b"RIFF".to_vec();
    b.extend((36 + pcm.len() as u32).to_le_bytes());
    b.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0\x44\xAC\0\0\x10\xB1\x02\0\x04\0\x10\0data");
    b.extend((pcm.len() as u32).to_le_bytes());
    b.extend(pcm);
    b.into()
}
fn films(a: &Args) -> bool {
    a.words[0] == "films"
}
fn songs(folders: &[String], only: &[String], size: std::ops::Range<u64>, films: bool) -> Vec<(String, Vec<u8>)> {
    let mut all = vec![];
    for f in folders {
        for e in std::fs::read_dir(f).unwrap_or_else(|e| panic!("{f}: {e}")).flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let ext = ft_base::files::ext(&name);
            let wanted = only.is_empty() || only.iter().any(|o| name.contains(o.as_str()));
            let film = [
                "avi", "divx", "xvid", "dpg", "m4v", "mkv", "mov", "mp4", "mpg", "mpeg", "srt", "ts", "webm", "wmv",
                "asf", "rm", "rmvb", "rv", "ogv", "ogm", "flv", "smk", "bik", "thp", "moflex", "mods", "roq", "cin",
                "cdxl", "xl", "fli", "flc", "flx", "amv", "vob", "mts", "m2ts", "3gp", "3g2", "f4v", "ivf", "qt",
            ]
            .contains(&&ext[..]);
            if wanted
                && (if films { film } else { ft_media::playable(&ext) })
                && e.metadata().is_ok_and(|m| size.contains(&m.len()))
            {
                all.push((name, std::fs::read(e.path()).unwrap()));
            }
        }
    }
    all.sort();
    all
}
/// When the present case began, in milliseconds of this process. 0: none
static SINCE: AtomicU64 = AtomicU64::new(0);
static WHERE: Mutex<String> = Mutex::new(String::new());
fn watch(out: PathBuf) {
    let start = std::time::Instant::now();
    std::thread::spawn(move || {
        let mut last = (0, 0u32);
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let now = SINCE.load(Relaxed);
            last = if now == last.0 { (now, last.1 + 1) } else { (now, 0) };
            if now > 0 && last.1 > 60 {
                let _ = std::fs::write(out.join("hang"), "");
                eprintln!("HANG after {} s", start.elapsed().as_secs());
                std::process::abort();
            }
        }
    });
}
fn one(c: &Case, costs: &mut Costs, films: bool) -> Result<u32, String> {
    SINCE.fetch_add(1, Relaxed);
    let r = catch_unwind(AssertUnwindSafe(|| match films {
        true => film::run(c, costs),
        false => song::honest(c).and_then(|_| song::run(c, costs)),
    }));
    r.unwrap_or_else(|_| Err(format!("panic at {}", WHERE.lock().map(|w| w.clone()).unwrap_or_default())))
}
fn child(a: &Args) -> bool {
    let all = songs(&a.words[1..], &a.only, 0..700_000, films(a));
    if all.is_empty() {
        eprintln!("no songs");
        return false;
    }
    watch(a.out.clone());
    let (good, mut costs, mut clean) = (good(), Costs::new(), true);
    let mut worst: Vec<(String, String)> = vec![];
    for i in a.from..a.count {
        let seed = a.seed.wrapping_mul(1_000_003).wrapping_add(i);
        let mut r = Rng::new(seed);
        let (name, bytes) = &all[i as usize % all.len()];
        let other = &all[r.below(all.len() as u32) as usize].1;
        let data = Arc::new(if i < all.len() as u32 { bytes.clone() } else { harm::harm(&mut r, bytes, other) });
        let _ = std::fs::write(a.out.join("now"), &data[..]);
        let _ = std::fs::write(a.out.join("now.name"), format!("{i}\n{name}\n"));
        let c = Case { data: data.clone(), name: name.clone(), good: good.clone(), seed, new: a.new };
        let mut mine = Costs::new();
        if let Err(why) = one(&c, &mut mine, films(a)) {
            clean = false;
            println!("{i} {name}: {why}");
            let _ = std::fs::write(a.out.join(format!("bad-{:08x}-{name}", harm::sum(&data))), &data[..]);
        }
        for (k, w) in mine {
            let all = costs.entry(k).or_default();
            // the case that costs most is worth a look
            if w.bytes > all.bytes + all.bytes / 4 && w.bytes > 1 << 20
                || w.reads > all.reads * 5 / 4 && w.reads > 60
                || w.us > 2 * all.us && w.us > 30_000
                || w.most > all.most * 5 / 4 && w.most > 1 << 20
            {
                let file = format!("cost-{}-{:08x}-{name}", k.replace(' ', "-"), harm::sum(&data));
                let _ = std::fs::write(a.out.join(&file), &data[..]);
                worst.push((k.into(), format!("{file} {w:?}")));
            }
            all.max(&w);
        }
        if i % 500 == 499 {
            let _ = std::fs::write(a.out.join("costs"), format!("{costs:#?}\n{worst:#?}"));
        }
    }
    println!("{} cases of {} songs", a.count - a.from, all.len());
    for (k, w) in &costs {
        println!(
            "  {k:14} {:6} ms {:5} reads {:9} bytes, memory {:9}, one piece {:9}",
            w.us / 1000,
            w.reads,
            w.bytes,
            w.most,
            w.largest
        );
    }
    let mut last = std::collections::BTreeMap::new();
    worst.into_iter().for_each(|(k, w)| drop(last.insert(k, w)));
    last.values().for_each(|w| println!("  {w}"));
    clean
}
fn parent(a: &Args) -> bool {
    let (mut from, mut clean) = (0, true);
    while from < a.count {
        let _ = std::fs::remove_file(a.out.join("hang"));
        let mut c = Command::new(std::env::current_exe().expect("own name"));
        c.args(std::env::args().skip(1)).args(["--child", "--from", &from.to_string()]);
        let s = c.status().expect("a child");
        match s.code() {
            Some(0) => return clean,
            Some(2) => return false,
            _ => {}
        }
        clean = false;
        let at = std::fs::read_to_string(a.out.join("now.name")).unwrap_or_default();
        let mut at = at.lines();
        let (i, name) = (at.next().and_then(|i| i.parse().ok()).unwrap_or(from), at.next().unwrap_or("?"));
        let data = std::fs::read(a.out.join("now")).unwrap_or_default();
        let kind = if a.out.join("hang").exists() { "hang" } else { "crash" };
        let file = a.out.join(format!("{kind}-{:08x}-{name}", harm::sum(&data)));
        let _ = std::fs::write(&file, data);
        println!("{i} {name}: {kind}, {s}, kept as {}", file.display());
        from = i + 1;
    }
    clean
}
fn again(a: &Args) -> bool {
    let mut clean = true;
    watch(a.out.clone());
    for f in &a.words[1..] {
        let path = Path::new(f);
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        // bad-01234567-name, cost-next-01234567-name
        let name = name.rsplit_once('-').map_or(&*name, |n| n.1).to_owned();
        let data = Arc::new(std::fs::read(path).unwrap_or_else(|e| panic!("{f}: {e}")));
        for seed in 0..=8 {
            let mut costs = Costs::new();
            let c = Case { data: data.clone(), name: name.clone(), good: good(), seed, new: a.new };
            let r = one(&c, &mut costs, false);
            clean &= r.is_ok();
            if seed == 0 || r.is_err() {
                println!("{f}: {r:?} ms");
            }
            if seed == 0 {
                println!(
                    "  probe {:?}",
                    ft_media::probe(&mut data.clone(), &name)
                        .map(|i| (i.codec, i.rate, i.channels, i.ms, i.kbps, i.cover, i.lyrics))
                );
                println!(
                    "  open {:?}",
                    ft_media::open(Box::new(data.clone()), &name)
                        .map(|d| ft_media::Stream { extra: vec![], ..d.stream().clone() })
                );
                costs.iter().for_each(|(k, w)| println!("  {k:14} {w:?}"));
            }
        }
    }
    clean
}
fn holes(a: &Args) -> bool {
    let (good, mut clean) = (good(), true);
    watch(a.out.clone());
    for (name, bytes) in songs(&a.words[1..], &a.only, 200_000..1 << 28, films(a)) {
        for (from, to) in [(30, 90), (50, 100), (2, 98), (10, 12)] {
            for kind in ["zeros", "ones", "noise", "itself", "cut"] {
                let mut b = bytes.clone();
                let hole = b.len() / 100 * from..b.len() / 100 * to;
                let mut r = Rng::new(from as u32);
                match kind {
                    "zeros" => b[hole].fill(0),
                    "ones" => b[hole].fill(0xFF),
                    "noise" => b[hole].iter_mut().for_each(|b| *b = r.next() as u8),
                    // clusters of the card that got into the wrong order
                    "itself" => {
                        for at in hole.step_by(32 << 10).filter(|at| at + (32 << 10) < bytes.len()) {
                            let other = r.below(bytes.len() as u32 >> 15) as usize * (32 << 10);
                            b[at..at + (32 << 10)].copy_from_slice(&bytes[other..other + (32 << 10)]);
                        }
                    }
                    _ => b.truncate(hole.start),
                }
                let c = Case { data: b.into(), name: name.clone(), good: good.clone(), seed: 0, new: a.new };
                let mut costs = Costs::new();
                let r = one(&c, &mut costs, false);
                clean &= r.is_ok();
                let many: Vec<_> = costs.iter().filter(|(_, w)| w.bytes > 1 << 20).collect();
                let open =
                    ft_media::open(Box::new(c.data.clone()), &name).err().map_or(String::new(), |e| format!(" ({e})"));
                println!("{name} {from}-{to} {kind}: {}{open}", r.map_or_else(|e| e, |ms| format!("{} s", ms / 1000)));
                for (k, w) in many {
                    println!("  {k:8} {:4} reads {:6} KB, {:4} ms here", w.reads, w.bytes >> 10, w.us / 1000);
                }
            }
        }
    }
    clean
}
fn shaky(a: &Args) -> bool {
    watch(a.out.clone());
    let mut clean = true;
    for (name, bytes) in songs(&a.words[1..], &a.only, 0..3_000_000, films(a)) {
        SINCE.fetch_add(1, Relaxed);
        let c = Case { data: bytes.into(), name, good: good(), seed: 0, new: a.new };
        for why in shaky::run(&c) {
            clean = false;
            println!("{}: {why}", c.name);
        }
    }
    clean
}
fn main() -> ExitCode {
    let Some(a) = args().filter(|a| a.words.len() > 1) else {
        eprintln!("hostile songs|films|holes|shaky FOLDER... | hostile try FILE...");
        return ExitCode::FAILURE;
    };
    std::fs::create_dir_all(&a.out).expect("the folder for results");
    std::panic::set_hook(Box::new(|p| {
        let at = p.location().map_or(String::new(), |l| format!("{}:{} ", l.file(), l.line()));
        let what = p.payload().downcast_ref::<String>().cloned();
        let what = what.or_else(|| p.payload().downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
        *WHERE.lock().unwrap() = at + &what;
    }));
    let clean = match &a.words[0][..] {
        "songs" | "films" if a.child => child(&a),
        "songs" | "films" => parent(&a),
        "holes" => holes(&a),
        "shaky" => shaky(&a),
        _ => again(&a),
    };
    if clean {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(2)
    }
}
