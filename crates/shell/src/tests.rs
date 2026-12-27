// SPDX-License-Identifier: GPL-3.0-only
//! The whole player in made-up time, with a card in memory that is as slow as a real one, and a view that does what the test
//! wants. Every part is a thread that is busy as long as its last step would have taken; `Bench::run` lets time go by and
//! checks the laws at every moment.
use crate::*;
use ft_base::{Entry, Error, Mem, Source, Step};
use ft_draw::Upload;
use ft_engine::Decoder;
use ft_media::{pcm, Codec, Stream};
use ft_view::{Input, Intent, Keys, Model};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

mod books;
mod card;
mod edits;
pub mod film;
mod interruptions;
mod lid;
mod paper;
mod play;
mod screens;
mod start;
pub mod view;
mod voice;

/// What a real card does: 5 MB/s, 4 ms to begin; 200 KB/s and 20 ms to begin with a write
const READ: u64 = 5;
const WRITE: f64 = 0.2;
const TICK: u64 = 5_000;

/// A card and a console, both made up
pub struct Fake {
    pub mem: Arc<Mem>,
    pub rom: Mem,
    pub console: Mutex<Console>,
    pub power: Mutex<(u8, bool)>,
    pub mic: AtomicBool,
    pub camera: AtomicBool,
    pub shots: AtomicU32,
    pub now: AtomicU64,
    /// What the step that runs now has cost, and until when the card is busy
    cost: Arc<AtomicU64>,
    busy: Arc<AtomicU64>,
    /// The next write takes so many microseconds longer.
    pub stall: AtomicU64,
    pub gone: Arc<AtomicBool>,
    /// Microseconds that the decoder takes for a second of sound at the ordinary clock, and whether the fast one is on
    pub heavy: AtomicU64,
    /// So many steps are left on the way of a jump, each a tenth of a second long and as much of the song
    pub far: AtomicU64,
    fast: AtomicBool,
    /// So many writes fail
    pub errors: AtomicU32,
    /// The card is pulled out at the write before this many have happened; 0: it is not
    pub cut: AtomicU32,
    /// because the card is full
    pub full: AtomicBool,
    /// Files with this in their path cannot be opened, so many times.
    pub bad: Mutex<(&'static str, u32)>,
    /// Bytes left on the card
    pub free: AtomicU64,
    /// How often anybody asked for the size of a file
    pub sizes: AtomicU32,
    /// Milliseconds of the picture of a film that is seen, and how often its thread is not free yet
    pub film: AtomicU32,
    pub film_busy: AtomicU32,
    pub film_stuck: AtomicBool,
    pub film_refuse: AtomicBool,
    /// What was written, removed or renamed in the present step of the worker
    changes: AtomicU32,
    /// Happens once while the card looks for the size of a file.
    pub meanwhile: Mutex<Option<Box<dyn FnOnce(&Fake) + Send>>>,
    /// Milliseconds of music in hand, `MAX` when nothing plays
    pub safe: AtomicU32,
    pub log: Mutex<String>,
    /// Numbers about this run that the worker has not fetched yet
    pub page: Mutex<String>,
    /// Paths that were written, in order
    pub written: Mutex<Vec<String>>,
    pub opened: Mutex<Vec<String>>,
    /// Paths of the files that are open: they cannot be moved
    held: Mutex<Vec<std::sync::Weak<String>>>,
    /// Those too that are not there
    pub asked: Mutex<Vec<String>>,
    /// As on the console: the thread of the voice is at work before the call that woke it comes back. The highest value it
    /// has put out
    pub eager: Mutex<Option<(ft_engine::Voice, i16)>>,
    wakes: [AtomicBool; 5],
}
const FEEDER: usize = 0;
const COOK: usize = 1;
const MAIN: usize = 2;
const WORKER: usize = 3;
const VOICE: usize = 4;

impl Fake {
    fn spend(&self, us: u64) {
        spend(&self.cost, &self.busy, self.now.load(Relaxed), us);
    }
    fn there(&self) -> Res<()> {
        self.spend(500);
        if self.gone.load(Relaxed) {
            Err(Error::Io(-0x1234))
        } else {
            Ok(())
        }
    }
    /// Every additional change needs a fresh check, including within a single job.
    fn change(&self, path: &str) -> Res<()> {
        let books = path.starts_with("/3ds/Fliptune/Drawer/.ft-") || path.ends_with("/month.ini");
        let first = self.now.load(Relaxed) < 2_000_000;
        assert!(books || first || self.changes.fetch_add(1, Relaxed) != 1, "two writes in one step: {path}");
        if self.cut.load(Relaxed) == 1 {
            self.gone.store(true, Relaxed);
        }
        if self.gone.load(Relaxed) || self.errors.load(Relaxed) > 0 {
            self.changes.store(2, Relaxed);
        }
        _ = self.cut.try_update(Relaxed, Relaxed, |n| (n > 1).then(|| n - 1));
        self.there()
    }
    fn wrote(&self, path: &str, bytes: usize) -> Res<()> {
        self.change(path)?;
        assert!(path.starts_with("/3ds/") || path.ends_with(".m3u8.new"), "{path}");
        assert!(bytes <= 17 << 10, "{path}: {bytes} at once");
        assert!(self.safe.load(Relaxed) > 5_000, "{path}: {} ms in hand", self.safe.load(Relaxed));
        if self.errors.load(Relaxed) > 0 {
            self.errors.fetch_sub(1, Relaxed);
            return Err(if self.full.load(Relaxed) { Error::Full } else { Error::Io(-0x4321) });
        }
        self.spend(20_000 + (bytes as f64 / WRITE) as u64 + self.stall.swap(0, Relaxed));
        self.written.lock().unwrap().push(path.into());
        Ok(())
    }
}
/// The card does one thing after the other.
fn spend(cost: &AtomicU64, busy: &AtomicU64, now: u64, us: u64) {
    let end = busy.load(Relaxed).max(now + cost.load(Relaxed)) + us;
    busy.store(end, Relaxed);
    cost.store(end - now, Relaxed);
}
struct File {
    data: Box<dyn Source>,
    card: Arc<Fake>,
    /// Open as long as this is there
    _path: Arc<String>,
}
impl Source for File {
    fn len(&self) -> u64 {
        self.data.len()
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        self.card.there()?;
        let n = self.data.read_at(at, buf)?;
        self.card.spend(3_500 + n as u64 / READ);
        Ok(n)
    }
}
/// What `Os::card` gives
pub struct Slow(pub std::sync::OnceLock<std::sync::Weak<Fake>>);
impl Slow {
    fn fake(&self) -> Arc<Fake> {
        self.0.get().and_then(|w| w.upgrade()).unwrap()
    }
}
impl Files for Slow {
    fn open(&self, path: &str) -> Res<Box<dyn Source>> {
        let card = self.fake();
        card.there()?;
        card.asked.lock().unwrap().push(path.into());
        {
            let mut bad = card.bad.lock().unwrap();
            if bad.1 > 0 && path.contains(bad.0) {
                bad.1 -= 1;
                return Err(Error::Io(-0x4322));
            }
        }
        let data = card.mem.open(path)?;
        card.opened.lock().unwrap().push(path.into());
        let _path = Arc::new(String::from(path));
        let mut held = card.held.lock().unwrap();
        held.retain(|h| h.strong_count() > 0);
        held.push(Arc::downgrade(&_path));
        drop(held);
        Ok(Box::new(File { data, card, _path }))
    }
    fn list(&self, dir: &str, each: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
        self.fake().there()?;
        self.fake().spend(5_000);
        self.fake().mem.list(dir, each)
    }
    fn free(&self) -> Res<u64> {
        self.fake().there()?;
        Ok(self.fake().free.load(Relaxed))
    }
    fn size(&self, path: &str) -> Res<u64> {
        self.fake().there()?;
        self.fake().sizes.fetch_add(1, Relaxed);
        if let Some(f) = self.fake().meanwhile.lock().unwrap().take() {
            f(&self.fake());
        }
        self.fake().mem.size(path)
    }
    fn write(&self, path: &str, data: &[u8]) -> Res<()> {
        self.fake().wrote(path, data.len())?;
        self.fake().mem.write(path, data)
    }
    fn write_at(&self, path: &str, at: u64, data: &[u8]) -> Res<()> {
        self.fake().wrote(path, data.len())?;
        self.fake().mem.write_at(path, at, data)
    }
    fn remove(&self, path: &str) -> Res<()> {
        if self.fake().mem.size(path).is_ok() {
            self.fake().change(path)?;
        }
        self.fake().there()?;
        self.fake().mem.remove(path)
    }
    fn rename(&self, from: &str, to: &str) -> Res<()> {
        self.fake().change(from)?;
        if self.fake().held.lock().unwrap().iter().any(|h| h.upgrade().is_some_and(|p| *p == from)) {
            return Err(Error::Io(-0x4323));
        }
        self.fake().mem.rename(from, to)
    }
    fn make_dir(&self, path: &str) -> Res<()> {
        self.fake().there()?;
        self.fake().mem.make_dir(path)
    }
}
/// The console as the player sees it
pub struct Hand {
    pub fake: Arc<Fake>,
    slow: Slow,
}
struct Bells(Arc<Fake>);
impl Wake for Bells {
    fn feeder(&self) {
        self.0.wakes[FEEDER].store(true, Relaxed);
    }
    fn cook(&self) {
        self.0.wakes[COOK].store(true, Relaxed);
    }
    fn main(&self) {
        self.0.wakes[MAIN].store(true, Relaxed);
    }
    fn voice(&self) {
        self.0.wakes[VOICE].store(true, Relaxed);
        if let Some((voice, most)) = &mut *self.0.eager.lock().unwrap() {
            let mut out = [[0; 2]; 160];
            voice.fill(&mut out);
            *most = out.iter().fold(*most, |m, f| m.max(f[0].saturating_abs()));
        }
    }
}
impl Os for Hand {
    fn projector(&self) -> Option<Box<dyn crate::cinema::Projector>> {
        Some(Box::new(film::Hall::new(self.fake.clone())))
    }
    fn console(&self) -> Console {
        *self.fake.console.lock().unwrap()
    }
    fn card(&self) -> &dyn Files {
        &self.slow
    }
    fn rom(&self) -> &dyn Files {
        &self.fake.rom
    }
    fn write_checked(&self) {
        _ = self.fake.changes.compare_exchange(1, 0, Relaxed, Relaxed);
    }
    fn micros(&self) -> u64 {
        self.fake.now.load(Relaxed)
    }
    fn date(&self) -> Date {
        Date::from_seconds(1_800_000_000 + (self.micros() / 1_000_000) as i64)
    }
    fn battery(&self) -> (u8, bool) {
        *self.fake.power.lock().unwrap()
    }
    fn microphone(&self) -> Option<Box<dyn crate::senses::Microphone>> {
        Some(Box::new(interruptions::Device(self.fake.clone())))
    }
    fn camera(&self) -> Option<Box<dyn crate::senses::Camera>> {
        Some(Box::new(interruptions::Device(self.fake.clone())))
    }
    fn wake(&self) -> Arc<dyn Wake> {
        Arc::new(Bells(self.fake.clone()))
    }
    fn wake_worker(&self) {
        self.fake.wakes[WORKER].store(true, Relaxed);
    }
    fn log(&self, line: &str) {
        assert!(!line.contains('/') || !line.contains("Music"), "names do not belong into the log: {line}");
        let mut log = self.fake.log.lock().unwrap();
        log.push_str(line);
        log.push('\n');
    }
    fn logged(&self) -> String {
        std::mem::take(&mut *self.fake.log.lock().unwrap())
    }
    fn measured(&self) -> String {
        std::mem::take(&mut *self.fake.page.lock().unwrap())
    }
}
/// Songs on the made-up card are not packed, or DSD, of which nobody listens to what comes out.
struct Plain(Arc<Fake>);
struct Raw(pcm::Format, u32, Arc<Fake>);
impl Decoders for Plain {
    fn make(&mut self, s: &Stream) -> Res<Box<dyn Decoder>> {
        let bytes = pcm::Format { kind: pcm::Kind::Int, bytes: 1, big_endian: false, channels: 2 };
        let format = s.pcm.or((s.codec == Codec::DsdLsbfPlanar).then_some(bytes));
        Ok(Box::new(Raw(format.ok_or(Error::Unsupported("packed"))?, s.rate, self.0.clone())))
    }
}
impl Decoder for Raw {
    fn ready(&mut self, _packet: &[u8]) -> Res<bool> {
        let left = self.2.far.try_update(Relaxed, Relaxed, |n| n.checked_sub(1));
        self.2.cost.fetch_add(if left.is_ok() { 100_000 } else { 0 }, Relaxed);
        Ok(left.is_err())
    }
    fn reached(&self) -> u64 {
        (300 - self.2.far.load(Relaxed).min(300)) * self.1 as u64 / 10
    }
    fn decode(&mut self, packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
        let n = pcm::read(&self.0, packet, out);
        let us = self.2.heavy.load(Relaxed) * n as u64 / self.1 as u64;
        self.2.cost.fetch_add(if self.2.fast.load(Relaxed) { us * 3 / 10 } else { us }, Relaxed);
        Ok(n)
    }
    fn rate(&self) -> u32 {
        self.1
    }
    fn flush(&mut self) {}
}
/// A song: 8,000 values of one byte in a second, always the same one
pub fn song(ms: usize) -> Vec<u8> {
    au(ms * 8, [2, 8_000, 1])
}
/// Six seconds in a few bytes: enough to be music, and thousands of them have room in a test
pub fn small() -> Vec<u8> {
    au(600, [2, 100, 1])
}
/// A song as large as they get: 176 KB in a second
pub fn large(ms: usize) -> Vec<u8> {
    au(ms / 10 * 1_764, [3, 44_100, 2])
}
fn au(bytes: usize, what: [u32; 3]) -> Vec<u8> {
    let mut au = b".snd".to_vec();
    for v in [24, bytes as u32].into_iter().chain(what) {
        au.extend(v.to_be_bytes());
    }
    au.resize(24 + bytes, 40);
    au
}
/// A picture of one colour, 16 x 16, as a PNG file that is not packed
pub fn picture(rgb: [u8; 3]) -> Vec<u8> {
    let rows: Vec<u8> = (0..16).flat_map(|_| [0].into_iter().chain((0..16).flat_map(|_| rgb))).collect();
    let (a, b) = rows.iter().fold((1u32, 0u32), |(a, b), &v| ((a + v as u32) % 65_521, (a + b + v as u32) % 65_521));
    let n = rows.len() as u16;
    let mut zlib = vec![0x78, 1, 1];
    zlib.extend(n.to_le_bytes());
    zlib.extend((!n).to_le_bytes());
    zlib.extend(rows);
    zlib.extend((b << 16 | a).to_be_bytes());
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, data) in [(b"IHDR", vec![0, 0, 0, 16, 0, 0, 0, 16, 8, 2, 0, 0, 0]), (b"IDAT", zlib), (b"IEND", vec![])] {
        png.extend((data.len() as u32).to_be_bytes());
        let body = [&kind[..], &data].concat();
        png.extend(&body);
        png.extend(ft_base::crc32(0, &body).to_be_bytes());
    }
    png
}
/// A group of assets without anything in it but its size
pub fn group(bytes: usize) -> Vec<u8> {
    let mut w = ft_base::Wr::new();
    let rest = vec![7; bytes];
    w.bytes(b"FTG1").u16(0).u16(0).u32(16 + bytes as u32).u32(ft_base::crc32(0, &rest)).bytes(&rest);
    w.data
}
pub fn sounds(n: u16) -> Vec<u8> {
    let mut w = ft_base::Wr::new();
    w.bytes(b"FTS1").u16(n).u16(0);
    for i in 0..n as u32 {
        w.u32(32_000).u32(100).u32(8 + 12 * n as u32 + i * 200);
    }
    (0..n as usize * 100).for_each(|_| _ = w.i16(5_000));
    w.data
}
/// `albums` folders with `songs` songs of `ms` milliseconds each, and a cover in every folder that is not a multiple of 3
pub fn music(albums: usize, songs: usize, ms: usize) -> Mem {
    let m = Mem::new();
    for a in 0..albums {
        for s in 1..=songs {
            m.put(&format!("/Music/Album {a:03}/{s:02} Song {a}-{s}.au"), song(ms));
        }
        if a % 3 != 0 {
            m.put(&format!("/Music/Album {a:03}/cover.png"), picture([a as u8, 200, 90]));
        }
    }
    m
}

pub struct Bench {
    pub fake: Arc<Fake>,
    pub p: Player,
    pub keys: Keys,
    /// The slider
    pub depth: f32,
    pub tilt: (f32, f32),
    held: (Keys, f32),
    pub w: Wishes,
    /// Until when a thread is busy or sleeps
    until: [u64; 4],
    /// Sound that is not silence was heard in the last fill
    pub loud: bool,
    /// The highest value in it
    pub peak: i16,
    /// Milliseconds with sound since the start
    pub heard: u32,
    lid: bool,
    pub uploads: Vec<Upload>,
    pub groups: Vec<u16>,
    pub frames: u32,
}
impl Bench {
    pub fn on(mem: impl Into<Arc<Mem>>) -> Bench {
        Bench::with(mem, Console { new: false, lid: true, ..Console::default() })
    }
    pub fn with(mem: impl Into<Arc<Mem>>, console: Console) -> Bench {
        Self::fixture(mem, console, 1_000_000)
    }
    fn fixture(mem: impl Into<Arc<Mem>>, console: Console, size: usize) -> Bench {
        let rom = Mem::new();
        for f in ["small", "body", "bold", "title", "pen"] {
            rom.put(&format!("/fonts/{f}.ftf"), vec![1; 300_000]);
        }
        for f in ["small", "body", "title", "pen"] {
            let head = [b"FTM1".as_slice(), &5_000u32.to_le_bytes()].concat();
            let rest = (8..20_000).map(|i| (i / 7) as u8);
            rom.put(&format!("/fonts/more-{f}.ftf"), head.into_iter().chain(rest).collect::<Vec<_>>());
        }
        for (i, g) in ft_view::art::GROUPS.iter().chain(ft_table::art::GROUPS).enumerate() {
            rom.put(&format!("/assets/{g}.ftg"), group(size + i));
            rom.put(&format!("/assets/{g}.fts"), sounds(i as u16 + 1));
        }
        for name in ["han", "strokes", "kana"] {
            let file = format!("{}/../../assets/{name}.bin", env!("CARGO_MANIFEST_DIR"));
            rom.put(&format!("/assets/{name}.bin"), std::fs::read(file).unwrap());
        }
        let fake = Arc::new(Fake {
            mem: mem.into(),
            rom,
            console: Mutex::new(console),
            power: Mutex::new((4, false)),
            mic: false.into(),
            camera: false.into(),
            shots: 0.into(),
            now: 1_000_000.into(),
            cost: Arc::default(),
            busy: Arc::default(),
            stall: 0.into(),
            gone: Arc::default(),
            heavy: 0.into(),
            far: 0.into(),
            fast: false.into(),
            errors: 0.into(),
            full: false.into(),
            cut: 0.into(),
            bad: Mutex::default(),
            free: (1 << 30).into(),
            sizes: 0.into(),
            film: 0.into(),
            film_busy: 0.into(),
            film_stuck: false.into(),
            film_refuse: false.into(),
            safe: u32::MAX.into(),
            changes: 0.into(),
            meanwhile: Mutex::default(),
            log: Mutex::default(),
            page: Mutex::default(),
            written: Mutex::default(),
            opened: Mutex::default(),
            held: Mutex::default(),
            asked: Mutex::default(),
            eager: Mutex::default(),
            wakes: Default::default(),
        });
        let hand = Hand { fake: fake.clone(), slow: Slow(Default::default()) };
        _ = hand.slow.0.set(Arc::downgrade(&fake));
        let p = start(Arc::new(hand), Box::new(Plain(fake.clone())), ft_dsp::Rate::hz(32_000)).unwrap();
        let t = fake.now.load(Relaxed);
        Bench {
            fake,
            p,
            keys: Keys(0),
            depth: 1.0,
            tilt: (0., 0.),
            held: (Keys(0), 1.0),
            w: Wishes::default(),
            until: [t; 4],
            loud: false,
            peak: 0,
            heard: 0,
            lid: false,
            uploads: Vec::new(),
            groups: Vec::new(),
            frames: 0,
        }
    }
    pub fn now(&self) -> u64 {
        self.fake.now.load(Relaxed) / 1_000
    }
    fn due(&mut self, who: usize) -> bool {
        let now = self.fake.now.load(Relaxed);
        // who is at work does not hear the bell, but hears of it afterwards
        now >= self.until[who]
            || self.until[who] & 1 == 1 && self.fake.wakes[who].load(Relaxed) && {
                self.until[who] = now;
                true
            }
    }
    /// Lets one thread do its steps until it is busy or sleeps. Times when it sleeps are odd.
    fn thread(&mut self, who: usize) {
        for _ in 0..200 {
            if !self.due(who) {
                return;
            }
            let now = self.fake.now.load(Relaxed);
            self.fake.wakes[who].store(false, Relaxed);
            self.fake.cost.store(0, Relaxed);
            self.fake.changes.store(0, Relaxed);
            let step = match who {
                FEEDER => self.p.feeder.step(),
                COOK => self.p.cook.step(),
                _ => self.p.worker.step(),
            };
            let cost = self.fake.cost.load(Relaxed) + 300;
            match step {
                Step::Did => self.until[who] = (now + cost) & !1,
                Step::Wait(ms) => self.until[who] = (now + cost + (ms as u64).min(3_600_000) * 1_000) | 1,
            }
        }
        panic!("a thread that never rests: {who}");
    }
    fn main(&mut self) {
        if !self.due(MAIN) {
            return;
        }
        let now = self.fake.now.load(Relaxed);
        self.fake.wakes[MAIN].store(false, Relaxed);
        self.fake.cost.store(0, Relaxed);
        let touch = self.view().and_then(|v| v.touch);
        let input = Input {
            now: now / 1_000,
            dt: 16,
            keys: self.keys,
            depth: self.depth,
            tilt: self.tilt,
            touch,
            ..Input::default()
        };
        self.w = self.p.ui.frame(&input);
        self.fake.fast.store(self.w.fast, Relaxed);
        self.frames += 1;
        if self.w.draw.top || self.w.draw.bottom {
            self.uploads.extend(self.p.ui.uploads());
        }
        let (new, old) = self.p.ui.groups();
        self.groups.extend(new.into_iter().map(|g| g.0));
        self.groups.retain(|g| !old.contains(g));
        assert_eq!(self.fake.cost.load(Relaxed), 0, "the main thread was at the card");
        self.until[MAIN] = (now + (self.w.rest as u64).clamp(16, 3_600_000) * 1_000) | 1;
    }
    pub fn run(&mut self, ms: u64) {
        let end = self.now() + ms;
        // a hand that does something wakes the main thread
        if core::mem::replace(&mut self.held, (self.keys, self.depth)) != (self.keys, self.depth) {
            self.fake.wakes[MAIN].store(true, Relaxed);
        }
        while self.now() < end {
            self.fake.now.fetch_add(TICK, Relaxed);
            // an engine without a song needs no card
            let engine = self.p.ui.engine_now();
            let playing = self.p.ui.playing() && engine.state != ft_engine::State::Empty;
            let safe = engine.safe_ms;
            self.fake.safe.store(if playing { safe } else { u32::MAX }, Relaxed);
            let mut out = [[0; 2]; 160];
            self.p.voice.fill(&mut out);
            self.peak = out.iter().map(|f| f[0].saturating_abs()).max().unwrap();
            self.loud = self.peak > 50;
            self.heard += if self.loud { TICK as u32 / 1_000 } else { 0 };
            assert!(
                !(self.lid && self.loud && !self.shown().status().plug && self.shown().ringing().is_none()),
                "sound from the speakers, and the lid is closed"
            );
            for who in [FEEDER, COOK, WORKER] {
                self.thread(who);
            }
            self.main();
        }
        let heavy = self.fake.heavy.load(Relaxed) > 0;
        assert!(heavy || !self.fake.log.lock().unwrap().contains("gap"), "{}", self.trouble());
    }
    /// The trouble log, on the card and still in memory
    pub fn trouble(&self) -> String {
        let old = self.fake.mem.read("/3ds/Fliptune/trouble.log", 1 << 20).unwrap_or_default();
        String::from_utf8(old).unwrap() + &self.fake.log.lock().unwrap()
    }
    /// Until something is so, at most a minute
    pub fn until(&mut self, what: &str, mut f: impl FnMut(&mut Bench) -> bool) -> u64 {
        let start = self.now();
        while !f(self) {
            assert!(self.now() < start + 60_000, "a minute has gone by: {what}");
            self.run(TICK / 1_000);
        }
        self.now() - start
    }
    /// The player is there with everything it needs, and knows the names of all songs.
    pub fn ready(mem: impl Into<Arc<Mem>>) -> Bench {
        let mut b = Bench::on(mem);
        b.until("view", |b| b.view().is_some());
        b.whole();
        b
    }
    /// All folders have been looked at.
    pub fn whole(&mut self) {
        let of = |b: &Bench| (b.shown().loaded, b.shown().rows(ft_view::Shelf::Songs), b.shown().status().scan);
        self.until("library", |b| matches!(of(b), (true, n, scan) if scan.is_none_or(|s| s.0 > 0 && s.1 == n)));
    }
    pub fn view(&mut self) -> Option<&mut view::View> {
        self.p.ui.view_mut()
    }
    pub fn shown(&self) -> &crate::model::Shown {
        self.p.ui.shown()
    }
    /// What somebody touched on the screens
    pub fn wish(&mut self, i: Intent) {
        self.view().unwrap().wishes.push(i);
        self.fake.wakes[MAIN].store(true, Relaxed);
        self.run(TICK / 1_000);
        while !self.view().unwrap().wishes.is_empty() {
            self.run(TICK / 1_000);
        }
    }
    pub fn happens(&mut self, h: Happened) {
        if let Happened::Lid(closed) = h {
            self.lid = closed;
        }
        self.p.ui.happened(h);
        self.fake.wakes[MAIN].store(true, Relaxed);
        // a fade of 12 ms is allowed
        let lid = std::mem::take(&mut self.lid);
        self.run(20);
        self.lid = lid;
        self.run(5);
    }
    pub fn press(&mut self, k: Keys) {
        for keys in [k, Keys(0)] {
            self.keys = keys;
            self.run(100);
        }
    }
    /// The player is left in good order; what stays is the card.
    pub fn leave(mut self) -> Arc<Mem> {
        self.p.ui.happened(Happened::Closing);
        self.finish()
    }
    fn finish(mut self) -> Arc<Mem> {
        self.fake.safe.store(u32::MAX, Relaxed);
        self.fake.changes.store(2, Relaxed);
        self.p.worker.finish();
        self.fake.mem.clone()
    }
    pub fn title(&self) -> String {
        self.shown().now().title.into()
    }
}
