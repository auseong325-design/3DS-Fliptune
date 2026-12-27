// SPDX-License-Identifier: GPL-3.0-only
//! The songs of a made card (tools/formats/card.py) through the engine, one after another and each once more from its middle on.
//! What is heard and when goes into files for tools/formats/check.py.
use ft_base::{Error, Res, Source, Step};
use ft_dsp::Rate;
use ft_engine::{engine, Config, Engine, Event, Now, Opener, State, Track, Wake};
use ft_media::{open_with, probe, render, Demux};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Arc;

/// Calls and bytes that were asked of the card
#[derive(Default)]
struct Asked(AtomicU64, AtomicU64);
struct OnDisk(File, Arc<Asked>);
impl Source for OnDisk {
    fn len(&self) -> u64 {
        self.0.metadata().map_or(0, |m| m.len())
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        self.1 .0.fetch_add(1, Relaxed);
        self.1 .1.fetch_add(buf.len() as u64, Relaxed);
        self.0.read_at(buf, at).map_err(|_| Error::Io(-1))
    }
}
struct Folder(PathBuf, Arc<Asked>);
impl render::Beside for Folder {
    fn open(&self, name: &str) -> Res<Box<dyn Source>> {
        let folder = self.0.parent().unwrap_or(Path::new(""));
        let path = match name {
            render::BANK => Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/midi.bank"),
            render::SELF => self.0.clone(),
            _ => folder.join(name),
        };
        Ok(Box::new(OnDisk(File::open(path).map_err(|_| Error::Missing)?, self.1.clone())))
    }
}
struct Card(PathBuf, Arc<Asked>);
impl Opener for Card {
    fn open(&mut self, t: &Track) -> Res<Box<dyn Demux>> {
        let path = self.0.join(render::split(&t.path).map_or(&*t.path, |s| s.0));
        let file = File::open(&path).map_err(|_| Error::Missing)?;
        let name = t.path.rsplit('/').next().unwrap_or(&t.path);
        open_with(Box::new(OnDisk(file, self.1.clone())), name, Some(Arc::new(Folder(path, self.1.clone()))))
    }
}
struct Nobody;
impl Wake for Nobody {
    fn feeder(&self) {}
    fn cook(&self) {}
    fn main(&self) {}
}

struct Player {
    e: Engine,
    asked: Arc<Asked>,
}
impl Player {
    fn new(card: &str) -> Result<Self, String> {
        let asked = Arc::<Asked>::default();
        let c = Config { packed: 3 << 20, ready_ms: 1500, start_ms: 200, out: Rate::NDSP };
        let opener = Box::new(Card(card.into(), asked.clone()));
        let e = engine(&c, opener, Box::new(ft_codec::Libs), Arc::new(Nobody)).map_err(|e| e.to_string())?;
        Ok(Player { e, asked })
    }
    /// 2 ms of the output, before them everything that there is to do
    fn step(&mut self, out: &mut impl Write) {
        while self.work() {}
        self.sound(out);
    }
    /// What is known, with the news of this moment
    fn now(&mut self) -> Now {
        while self.e.control.poll().is_some() {}
        self.e.control.now()
    }
    fn work(&mut self) -> bool {
        let fed = self.e.feeder.step() == Step::Did;
        self.e.cook.step() == Step::Did || fed
    }
    fn sound(&mut self, out: &mut impl Write) {
        let mut buf = [[0i16; 2]; 64];
        self.e.voice.fill(&mut buf);
        self.e.voice.late(0);
        out.write_all(buf.as_flattened().iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>().as_slice()).unwrap();
    }
}
fn track(i: usize, path: &str) -> Track {
    Track { id: i as u32, path: path.into(), part: None, gain: 1.0, measure: false }
}

pub fn heard(card: &str, out: &str, paths: &[&str]) -> Result<(), String> {
    let file = |name: String| File::create(Path::new(out).join(name)).map(BufWriter::new).map_err(|e| e.to_string());
    for (i, path) in paths.iter().enumerate() {
        let (plain, _) = render::split(path).ok_or("a name")?;
        let mut src =
            OnDisk(File::open(Path::new(card).join(plain)).map_err(|e| format!("{path}: {e}"))?, Arc::default());
        match probe(&mut src, plain.rsplit('/').next().unwrap_or(plain)) {
            Ok(k) => println!(
                "said\t{i}\t{}\t{}\t{}\t{}\t{:?}\t{}",
                k.ms,
                k.title,
                k.artist,
                k.cover.len,
                k.codec,
                src.1 .1.load(Relaxed)
            ),
            Err(e) => println!("unread\t{i}\t{e}"),
        }
    }
    let mut p = Player::new(card)?;
    let mut sound = file("evening.s16".into())?;
    p.e.control.play(track(0, paths[0]), 0, true);
    let (mut frame, mut now) = (0u64, 0);
    p.e.control.follow(paths.get(1).map(|n| track(1, n)));
    'evening: loop {
        p.step(&mut sound);
        frame += 64;
        // a computed song tells its length when it is opened
        let len = p.e.control.now().len_ms;
        if frame % (64 << 9) == 0 && len > 0 {
            println!("length\t{now}\t{len}");
        }
        while let Some(event) = p.e.control.poll() {
            match event {
                Event::Began { id } => {
                    println!("began\t{id}\t{frame}");
                    now = id as usize;
                    p.e.control.follow(paths.get(now + 1).map(|n| track(now + 1, n)));
                }
                Event::Failed { id, why, at_ms } => {
                    println!("failed\t{id}\t{at_ms}\t{why}");
                    // as the player does it
                    let next = id as usize + 1;
                    let after = paths.get(next).map(|n| track(next, n));
                    // one that was only looked at in advance leaves the song before it alone
                    if id as usize != now && frame > 0 {
                        p.e.control.follow(after);
                    } else if let Some(after) = after {
                        now = next;
                        p.e.control.play(after, 0, true);
                    } else {
                        break 'evening;
                    }
                }
                Event::Finished { .. } => break 'evening,
                Event::Dry { ms } => println!("dry\t{now}\t{ms}"),
                Event::Loud { .. } | Event::Length { .. } => {}
            }
        }
        if frame > 32_728 * 400 * paths.len() as u64 {
            println!("endless\t{now}");
            break;
        }
    }
    for (i, path) in paths.iter().enumerate() {
        let mut p = Player::new(card)?;
        p.e.control.play(track(i, path), 0, true);
        let mut none = std::io::sink();
        let mut waited = 0;
        while p.now().state == State::Loading && waited < 50_000 {
            // the least that has to be read before something is heard
            p.work();
            p.sound(&mut none);
            waited += 1;
        }
        let opened = (p.asked.0.load(Relaxed), p.asked.1.load(Relaxed));
        for _ in 0..500 {
            p.step(&mut none);
        }
        let len = p.now().len_ms;
        // where the length is a guess of some minutes the song is over long before its middle
        let to = (len / 2).min(12_000) + 137;
        p.e.control.seek(to);
        let mut sound = file(format!("jump-{i}.s16"))?;
        let mut at = None;
        for n in 0..3 * 32_728 / 64 {
            p.step(&mut sound);
            let now = p.now();
            // the place that the screen shows half a second after the jump, and which sound that is
            if n == 256 {
                at = Some(now.ms);
            }
        }
        println!("jumped\t{i}\t{to}\t{}\t{len}\t{}\t{}", at.unwrap_or(0), opened.0, opened.1);
    }
    Ok(())
}
