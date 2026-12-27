// SPDX-License-Identifier: GPL-3.0-only
//! What the player makes of a whole card: its library and covers in plain tables, and what each file asked of the card.
//! `row` is the place among all songs, empty for sounds and second copies, which only their folder shows.
//! Tabs between the columns, one line for each song or album, to be compared with what other programs read
//! (`tools/desk/others.py`).
use crate::card::{Card, Watch, What};
use crate::cost::Costs;
use crate::shelf::Shelf;
use crate::sim::{Ns, Sim, MS};
use ft_base::{Files, Res};
use ft_library::covers::{sources, Look, Origin, Seen, SIZE};
use ft_library::{Library, Scan};
use ft_soft::Image;
use std::collections::HashMap;
use std::fmt::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// How often a file was opened, read, and how much of it
type Asked = [u64; 3];
#[derive(Default)]
struct Clerk(Mutex<HashMap<String, Asked>>);
impl Clerk {
    fn of(&self, path: &str) -> Asked {
        self.0.lock().unwrap().get(path).copied().unwrap_or_default()
    }
}
impl Watch for Clerk {
    fn card(&self, what: What, path: &str, bytes: usize) {
        let mut all = self.0.lock().unwrap();
        let a = all.entry(path.into()).or_default();
        a[0] += (what == What::Open) as u64;
        a[1] += matches!(what, What::Read | What::Ends) as u64;
        a[2] += bytes as u64;
    }
    fn card_done(&self, _: What, _: Ns) {}
}
/// Memory for reading a picture, as in `ft_shell`
fn limit(new: bool) -> usize {
    if new {
        12 << 20
    } else {
        4 << 20
    }
}
fn scan(card: &dyn Files, old: &Arc<Library>) -> Res<Arc<Library>> {
    let mut scan = Scan::new(old.clone()).with_link();
    if old.is_empty() {
        scan = scan.in_parts();
    }
    loop {
        match scan.step(card)? {
            Some(lib) if scan.finished() => return Ok(lib),
            _ => {}
        }
    }
}

/// Writes `songs.tsv`, `albums.tsv`, `covers.tsv` and `covers.png` into `out`.
pub fn write(shelf: Shelf, costs: Costs, seed: u32, out: &Path) -> Result<(), String> {
    let sim = Arc::new(Sim::new(costs.cores));
    sim.sit();
    let card = Card::new(sim.clone(), costs.card, seed, shelf, Shelf::default()).0;
    let clerk = Arc::new(Clerk::default());
    let watch: Arc<dyn Watch> = clerk.clone();
    card.set_watch(Arc::downgrade(&watch));
    let wrong = |e: ft_base::Error| e.to_string();
    let spent = |what: &str, at: Ns| println!("{what}: the card is busy for {} ms", (sim.now() - at) / MS);

    let at = sim.now();
    let lib = scan(&card, &Arc::new(Library::empty())).map_err(wrong)?;
    spent("first look", at);
    let t = card.traffic();
    let n = lib.len().max(1) as u64;
    println!(
        "{n} songs, {} of them in the lists, for each {:.1} opens, {:.1} reads, {} KB",
        lib.songs().len(),
        t.opens as f64 / n as f64,
        t.reads as f64 / n as f64,
        t.read_bytes / n / 1024
    );
    let asked = clerk.0.lock().unwrap().clone();
    let at = sim.now();
    if !Arc::ptr_eq(&scan(&card, &lib).map_err(wrong)?, &lib) {
        println!("the second look found something new");
    }
    spent("second look", at);

    let mut songs = String::from(
        "path\ttitle\tartist\talbum\tof\ttrack\tdisc\tyear\tms\tcodec\trate\tbits\tchannels\tkbps\tbroken\tcover\tlyrics\topens\treads\tbytes\trow\n",
    );
    for id in 0..lib.len() as u32 {
        let s = lib.song(id);
        let [opens, reads, bytes] = asked.get(&s.path()).copied().unwrap_or_default();
        let row = lib.row(id).map_or(String::new(), |r| r.to_string());
        let codec = s.codec.map_or(String::new(), |c| format!("{c:?}"));
        _ = writeln!(
            songs,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{codec}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{opens}\t{reads}\t{bytes}\t{row}",
            s.address(),
            s.title,
            s.artist,
            lib.album(s.album).name,
            lib.artist(s.performer).name,
            s.track,
            s.disc,
            s.year,
            s.ms,
            s.rate,
            s.bits,
            s.channels,
            s.kbps,
            s.broken as u8,
            s.cover.len,
            s.lyrics.len
        );
    }
    let mut albums = String::from("name\tartist\tyear\tms\tsongs\tfolders\n");
    let mut covers = String::from("album\tplace\tkind\tw\th\tresult\tms\treads\tbytes\n");
    let mut pictures = vec![];
    for i in 0..lib.albums() as u32 {
        let a = lib.album(i);
        let mut dirs: Vec<_> = a.songs.iter().map(|&s| lib.song(s).dir).collect();
        dirs.dedup();
        _ = writeln!(albums, "{}\t{}\t{}\t{}\t{}\t{}", a.name, a.artist, a.year, a.ms, a.songs.len(), dirs.join("\t"));
        let mut first = None;
        for o in sources(&lib, i, &card) {
            let (path, place) = match &o {
                Origin::Song(s) => (lib.song(*s).path(), Some(lib.song(*s).cover)),
                Origin::File(p) => (p.clone(), None),
            };
            let what = card.open(&path).and_then(|f| match place {
                Some(p) => ft_media::at_place(f, p),
                None => Ok(f),
            });
            let (kind, w, h) = match what.and_then(|mut f| ft_image::look(&mut *f)) {
                Ok((k, w, h)) => (format!("{k:?}"), w, h),
                Err(e) => (e.to_string(), 0, 0),
            };
            let (at, was) = (sim.now(), clerk.of(&path));
            let mut look = Look::new(&lib, vec![o], SIZE as u16, limit(costs.new));
            let picture = loop {
                match look.step(&card).map_err(wrong)? {
                    Seen::Working => {}
                    Seen::Picture(p) => break Some(p),
                    Seen::Nothing => break None,
                }
            };
            let now = clerk.of(&path);
            let result = if picture.is_some() { "read" } else { "not read" };
            _ = writeln!(
                covers,
                "{}\t{path}\t{kind}\t{w}\t{h}\t{result}\t{}\t{}\t{}",
                a.name,
                (sim.now() - at) / MS,
                now[1] - was[1],
                now[2] - was[2]
            );
            first = first.or(picture);
        }
        let grey = || Image { w: SIZE, h: SIZE, rgb: vec![90; 3 * SIZE * SIZE] };
        pictures.push(first.map_or_else(grey, |p| Image { w: p.w as usize, h: p.h as usize, rgb: p.rgb }));
    }
    let rows: Vec<_> = pictures.chunks(12).map(|r| Image::beside(r, 4)).collect();
    let put = |name: &str, text: &str| {
        let path = out.join(name);
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
    };
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    put("songs.tsv", &songs)?;
    put("albums.tsv", &albums)?;
    put("covers.tsv", &covers)?;
    Image::below(&rows, 4).save_png(&out.join("covers.png")).map_err(|e| e.to_string())
}
