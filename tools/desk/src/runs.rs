// SPDX-License-Identifier: GPL-3.0-only
//! What the desk can do with a console: play a script, let the monkey have it, look for the shortest way to a fault.
use crate::cost::{Costs, NEW, OLD};
use crate::hand::{read, Do, Machine};
use crate::made::Tunes;
use crate::monkey::Monkey;
use crate::report::Report;
use crate::shelf::Shelf;
use crate::sim::{Ns, SEC};
use crate::trace::Law;
use crate::world::Setup;
use ft_dsp::Rate;
use std::fmt::Write;
use std::path::PathBuf;
use std::sync::Arc;

/// Everything that makes a run what it is: the same options and the same script give the same run.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub new: bool,
    pub seed: u32,
    /// Made-up songs on the card, and the seconds of the shortest
    pub songs: u32,
    pub least: f64,
    /// With names from everywhere, long ones, and files without tags
    pub odd: bool,
    /// Use the original arrangement for tours that navigate by the direction pad.
    pub empty_drawer: bool,
    /// The folder of `songs.py`: real files of every kind instead
    pub coded: Option<PathBuf>,
    /// A folder of this PC as the card
    pub card: Option<PathBuf>,
    /// A folder whose files lie on the card, too, and one to which the files of the player go whenever the app is left
    pub over: Option<PathBuf>,
    pub leave: Option<PathBuf>,
    /// Without screens and library
    pub bare: bool,
    pub plug: bool,
}
impl Default for Options {
    fn default() -> Self {
        Options {
            new: false,
            seed: 1,
            songs: 60,
            least: 20.0,
            odd: false,
            empty_drawer: false,
            coded: None,
            card: None,
            over: None,
            leave: None,
            bare: false,
            plug: true,
        }
    }
}
impl Options {
    /// Takes one word of the command line, and its value from the rest if it has one.
    pub fn take(&mut self, word: &str, rest: &mut dyn Iterator<Item = String>) -> Result<bool, String> {
        let mut value = || rest.next().ok_or(format!("{word} what?"));
        let bad = |v: &str| format!("{word} {v}?");
        match word {
            "--old" => self.new = false,
            "--new" => self.new = true,
            "--odd" => self.odd = true,
            "--empty-drawer" => self.empty_drawer = true,
            "--bare" => self.bare = true,
            "--no-plug" => self.plug = false,
            "--seed" => self.seed = value().and_then(|v| v.parse().map_err(|_| bad(&v)))?,
            "--songs" => self.songs = value().and_then(|v| v.parse().map_err(|_| bad(&v)))?,
            "--least" => self.least = value().and_then(|v| v.parse().map_err(|_| bad(&v)))?,
            "--coded" => self.coded = Some(value()?.into()),
            "--card" => self.card = Some(value()?.into()),
            "--over" => self.over = Some(value()?.into()),
            "--leave" => self.leave = Some(value()?.into()),
            _ => return Ok(false),
        }
        Ok(true)
    }
    /// The first line of a script that was written by the desk
    pub fn line(&self) -> String {
        let mut s = format!("# desk {} --seed {}", if self.new { "--new" } else { "--old" }, self.seed);
        match (&self.card, &self.coded) {
            (Some(p), _) => _ = write!(s, " --card {}", p.display()),
            (_, Some(p)) => _ = write!(s, " --songs {} --coded {}", self.songs, p.display()),
            _ => _ = write!(s, " --songs {} --least {}", self.songs, self.least),
        }
        if let Some(p) = &self.over {
            _ = write!(s, " --over {}", p.display());
        }
        s += if self.odd { " --odd" } else { "" };
        s += if self.empty_drawer { " --empty-drawer" } else { "" };
        s += if self.bare { " --bare" } else { "" };
        s + if self.plug { "" } else { " --no-plug" }
    }
    pub fn from_line(line: &str) -> Result<Options, String> {
        let mut o = Options::default();
        let mut words = line.strip_prefix("# desk ").unwrap_or("").split(' ').map(String::from);
        while let Some(w) = words.next() {
            if !w.is_empty() && !o.take(&w, &mut words)? {
                return Err(format!("{w}?"));
            }
        }
        Ok(o)
    }
    fn costs(&self) -> Costs {
        if self.new {
            NEW
        } else {
            OLD
        }
    }
    pub fn setup(&self) -> Result<Setup, String> {
        let (tunes, shelf) = match (&self.card, &self.coded) {
            (Some(p), _) => (None, Shelf::folder(p).map_err(|e| format!("{}: {e}", p.display()))?),
            (_, Some(p)) => Tunes::coded(self.songs, self.odd, p).map(|(t, s)| (Some(t), s))?,
            _ => {
                let (t, s) = Tunes::plain(self.songs, self.least, self.odd, Rate::NDSP);
                (Some(t), s)
            }
        };
        // what somebody has made in two years: `tools/desk/drawer.py`
        let drawer = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/drawer"));
        let mut shelf = match (&self.card, self.empty_drawer) {
            (None, false) => shelf.with(Shelf::folder(&drawer).map_err(|e| format!("{}: {e}", drawer.display()))?),
            _ => shelf,
        };
        if let Some(p) = &self.over {
            shelf = shelf.with(Shelf::folder(p).map_err(|e| format!("{}: {e}", p.display()))?);
        }
        let make = if self.bare {
            // without a library nobody tells recordings from songs
            let music = |p: &&str| self.card.is_some() || p.starts_with("/Music/");
            let songs = shelf.paths().filter(|p| ft_media::playable(&ft_base::files::ext(p))).filter(music);
            crate::bare::make(songs.map(Arc::from).collect(), true)
        } else {
            crate::real::make()
        };
        Ok(Setup {
            costs: self.costs(),
            seed: self.seed,
            shelf,
            rom: crate::real::rom()?,
            plug: self.plug,
            tunes: tunes.map(Arc::new),
            tape: false,
            pictures: false,
            apart: false,
            memory: None,
            keep: 200,
            leave: self.leave.clone(),
            before: None,
            damaged: false,
            make,
        })
    }
}

/// A console that may be switched off and on again on the way
pub struct Session {
    setup: Setup,
    pub m: Machine,
    /// Those of the starts before this one
    pub before: Vec<Report>,
    gone: Ns,
    pub shots: PathBuf,
}
impl Session {
    pub fn new(setup: Setup) -> Session {
        let m = Machine::boot(setup.clone());
        Session { setup, m, before: vec![], gone: 0, shots: "shots".into() }
    }
    pub fn act(&mut self, d: &Do) {
        let Some(shelf) = self.m.act(d) else { return };
        if let Some(Err(e)) = self.setup.leave.as_ref().map(|p| shelf.save("/3ds/", p)) {
            eprintln!("nothing kept: {e}");
        }
        self.before.push(Report::of(&self.m.w));
        self.gone += self.m.w.sim.now();
        let plug = self.m.w.things().plug;
        let before = self.m.before(*d == Do::Again);
        let damaged = self.setup.damaged || self.m.w.things().rough == Ns::MAX;
        let seed = self.setup.seed.wrapping_add(1);
        self.setup = Setup { shelf, plug, before, damaged, seed, ..self.setup.clone() };
        self.m = Machine::boot(self.setup.clone());
        self.m.shots = self.shots.clone();
    }
    pub fn long(&self) -> Ns {
        self.gone + self.m.w.sim.now()
    }
    pub fn good(&self) -> bool {
        self.before.iter().all(Report::good) && self.m.w.things().trace.counts.is_empty()
    }
    /// One for each start
    pub fn reports(mut self) -> Vec<Report> {
        self.before.push(Report::of(&self.m.w));
        self.before
    }
}

pub fn read_all(script: &str) -> Result<Vec<Do>, String> {
    script.lines().take_while(|l| l.trim() != "close").filter_map(|l| read(l).transpose()).collect()
}
pub fn play(mut setup: Setup, script: &[Do], shots: PathBuf) -> Vec<Report> {
    setup.pictures = script.iter().any(|d| matches!(d, Do::Shot(_)));
    let mut s = Session::new(setup);
    _ = std::fs::create_dir_all(&shots);
    s.m.shots = shots.clone();
    s.shots = shots;
    for d in script {
        s.act(d);
        if s.m.dead() {
            break;
        }
    }
    s.reports()
}

/// Plays a script and says after every line what it needed of the ordinary memory and what stays, one line each.
pub fn memory(setup: Setup, script: &[Do], tell: &mut dyn FnMut(String)) -> Vec<Report> {
    let mut s = Session::new(setup);
    let mut at = s.m.w.count.read();
    tell("   most    stays   change   pieces  requests  after".into());
    for d in script {
        let count = s.m.w.count;
        s.act(d);
        if !std::ptr::eq(count, s.m.w.count) {
            at = Default::default(); // started again, with all memory there is
        }
        let (now, (most, pieces)) = (s.m.w.count.read(), s.m.w.count.since());
        let change = (now.now as i64 - at.now as i64) >> 10;
        let (stays, asked) = (now.now >> 10, now.asked - at.asked);
        tell(format!("{:7}  {stays:7}  {change:+7}  {pieces:7}  {asked:8}  {d}", most >> 10));
        at = now;
        if s.m.dead() {
            break;
        }
    }
    s.reports()
}

/// Lets the monkey have it for so long, or until a law is broken. Returns what it did too.
pub fn monkey(setup: Setup, hours: f64, (rough, cuts, storm): (bool, bool, bool)) -> (Vec<Report>, Vec<Do>) {
    let mut m = Monkey::new(setup.seed, setup.plug);
    if rough {
        m.songs = setup.shelf.paths().filter(|p| p.starts_with("/Music/")).map(String::from).collect();
    }
    (m.cuts, m.storm) = (cuts, storm);
    let mut s = Session::new(setup);
    let mut done = vec![];
    while s.good() && s.long() < (hours * 3600.0) as Ns * SEC {
        let d = m.next();
        s.act(&d);
        done.push(d);
    }
    if s.good() {
        s.m.end();
    }
    (s.reports(), done)
}

/// Six hours as an owner may spend them: all songs mixed, another theme every quarter of an hour, mostly closed and in a
/// pocket, now and then looked at, HOME, a jump, the plug.
pub fn six_hours() -> Vec<Do> {
    let mut script = String::from("wait 60s\nplay mixed\nexpect sound within 5s\n");
    for i in 0..72 {
        script += match i % 6 {
            0 => "lid close\nwait 290s\nexpect sound\nlid open\nwait 10s\n",
            1 => "touch 96 14\npad 1 0 for 2s\nwait 20s\npress DOWN\npress DOWN\nwait 270s\n",
            2 => "touch 32 14\nwait 100s\npress R\nwait 100s\nhome\nwait 5s\nback\nwait 90s\nexpect sound\n",
            3 => "lid close\nwait 100s\npress R for 90ms\nwait 200s\nexpect sound\nlid open\n",
            4 => "touch 160 14\nwait 5s\ndrag 100 160 to 100 60 for 200ms\nwait 200s\ntouch 200 70\nwait 90s\n",
            _ => "plug out\nwait 10s\nexpect silence\nplug in\nwait 10s\npress START\nwait 1s\npress START\nplay mixed\nwait 280s\n",
        };
        if i % 3 == 0 {
            _ = writeln!(script, "set Theme {}", i / 3 % 3);
        }
    }
    read_all(&script).unwrap_or_default()
}

/// Looks for a shorter script that still breaks the same law.
pub fn shorten(options: &Options, mut script: Vec<Do>, law: Law) -> Result<Vec<Do>, String> {
    let setup = options.setup()?;
    let breaks = |s: &[Do]| play(setup.clone(), s, PathBuf::new()).iter().any(|r| r.counts.contains_key(&law));
    if !breaks(&script) {
        return Err(format!("{law} is not broken by this script"));
    }
    let mut size = script.len();
    while size > 0 {
        let mut at = 0;
        while at < script.len() {
            let mut less = script.clone();
            less.drain(at..(at + size).min(script.len()));
            if breaks(&less) {
                script = less;
            } else {
                at += size;
            }
        }
        eprintln!("{} lines left", script.len());
        size /= 2;
    }
    for i in 0..script.len() {
        while let Do::Wait(ms @ 2..) = script[i] {
            let mut less = script.clone();
            less[i] = Do::Wait(ms / 2);
            if !breaks(&less) {
                break;
            }
            script = less;
        }
    }
    Ok(script)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shelf::Torn;
    fn good(options: Options, script: &str) -> Report {
        let all = play(options.setup().unwrap(), &read_all(script).unwrap(), PathBuf::new());
        for r in &all {
            assert!(r.good(), "{}\n{script}\n{}\n{}", options.line(), r.wrongs(), r.history.join("\n"));
        }
        all.into_iter().next_back().unwrap()
    }
    fn bare() -> Options {
        Options { songs: 40, bare: true, ..Options::default() }
    }
    /// On both consoles, with two seeds
    fn both(script: &str) {
        for seed in 0..4 {
            good(Options { new: seed % 2 == 1, seed, ..bare() }, script);
        }
    }

    #[test]
    fn options_as_a_line() {
        let o = Options { new: true, seed: 7, least: 4.5, bare: true, plug: false, ..Options::default() };
        assert_eq!(Options::from_line(&o.line()), Ok(o));
        let o = Options { card: Some("/a/b".into()), ..Options::default() };
        assert_eq!(Options::from_line(&o.line()), Ok(o));
        let o = Options { odd: true, empty_drawer: true, plug: false, ..Options::default() };
        assert_eq!(Options::from_line(&o.line()), Ok(o));
        assert!(Options::from_line("# desk --seed").is_err() && Options::from_line("# desk --sed 4").is_err());
    }
    #[test]
    fn an_album_through_the_whole_engine() {
        for new in [false, true] {
            let r = good(Options { new, songs: 30, least: 4.0, ..bare() }, "wait 200s\nexpect playing\nexpect sound");
            assert!(r.tally.songs > 15 && r.tally.worst_joint < 0.00003, "{}", r.text());
        }
    }
    /// A console that is switched off leaves nothing behind: many of them follow each other in one run.
    #[test]
    fn a_console_goes_completely() {
        for (seconds, proper) in [(0, true), (0, false), (3, true), (3, false)] {
            let mut m = Machine::boot(Options::default().setup().unwrap());
            m.run(seconds * 1000);
            if proper {
                m.end();
            }
            let w = Arc::downgrade(&m.w);
            drop(m);
            assert!(w.upgrade().is_none(), "after {seconds} s, proper end: {proper}");
        }
    }
    #[test]
    fn the_same_run_twice() {
        let o = Options { seed: 3, ..bare() };
        let setup = || Setup { keep: 100_000, ..o.setup().unwrap() };
        let (a, script) = monkey(setup(), 0.2, (true, false, true));
        let text = script.iter().map(|d| format!("{d}\n")).collect::<String>() + "again";
        let b = play(setup(), &read_all(&text).unwrap(), PathBuf::new());
        assert!(a[0].long > 700 * SEC);
        // the end differs: the app is closed in one, left in the other
        let both = a[0].history.iter().zip(&b[0].history).take(a[0].history.len() - 5);
        for (i, (x, y)) in both.enumerate() {
            assert_eq!(x, y, "line {i} after {:#?}", &a[0].history[i.saturating_sub(10)..i]);
        }
    }
    #[test]
    fn lid_and_plug() {
        for script in [
            // through headphones the music goes on; without them it stops, and opening the lid does not start it
            "wait 3s\nlid close\nwait 30s\nexpect sound\nexpect awake\nlid open\nwait 2s\nexpect sound",
            "wait 3s\nplug out\nwait 500ms\nexpect silence\nexpect paused\npress A\nwait 1s\nexpect sound\nlid close\nwait 200ms\nexpect silence\nwait 5s\nexpect asleep\nwait 60s\nlid open\nwait 5s\nexpect silence\npress A\nexpect sound within 500ms",
            // out while the lid is closed: at once
            "wait 3s\nlid close\nwait 5s\nplug out\nwait 100ms\nexpect silence\nwait 5s\nexpect asleep\nplug in\nwait 3s\nlid open\nwait 3s\nexpect silence",
            "wait 3s\nplug out\nplug in\nwait 5s\nexpect silence\npress A\nwait 2s\nexpect sound",
        ] {
            both(script);
        }
    }
    #[test]
    fn home_and_back() {
        for script in [
            "wait 3s\nhome\nwait 20s\nexpect silence\nback\nexpect sound within 500ms\nwait 10s\nexpect playing",
            "wait 3s\nhome\nwait 2s\nplug out\nwait 2s\nback\nwait 3s\nexpect silence",
            "wait 3s\nhome\nwait 1s\nlid close\nwait 60s\nlid open\nwait 1s\nback\nwait 3s",
            "wait 3s\npress A\nwait 1s\nhome\nwait 1s\nback\nwait 3s\nexpect silence",
            "wait 3s\nhome\nback\nhome\nback\nhome\nback\nwait 1s\nexpect sound\nagain",
        ] {
            both(script);
        }
    }
    #[test]
    fn microphone_and_cameras() {
        for script in [
            // both open again by themselves, and stay closed when nobody wants them
            "wait 12s\nplay songs\nwait 3s\nsees code http://192.168.0.7/a\nhears blow\ncamera both\nmicrophone on\nwait 3s\nexpect looking\nexpect listening\nexpect sound\nhome\nexpect resting\nwait 5s\nback\nexpect looking within 200ms\nexpect listening within 200ms\ncamera off\nmicrophone off\nwait 200ms\nexpect resting\nhome\nwait 1s\nback\nwait 1s\nexpect resting",
            "wait 12s\nplay songs\nwait 3s\ncamera inner\nmicrophone on\nwait 2s\nlid close\nwait 2s\nexpect resting\nexpect sound\nplug out\nwait 5s\nexpect asleep\nlid open\nexpect looking within 500ms\nexpect listening\ncamera outer\nwait 1s\nagain",
            // in the middle of opening
            "wait 12s\nplay songs\nwait 3s\ncamera both\nwait 50ms\nhome\nexpect resting\nback\nwait 20ms\nhome\nback\nwait 2s\nexpect looking\nlid close\nwait 200ms\nlid open\nwait 1s\nexpect looking",
            "sees nothing\nhears nothing\nwait 12s\nplay songs\nwait 3s\ncamera both\nmicrophone on\nwait 5s\nexpect sound\nhome\nwait 1s\nback\nsees dark\nhears hum\nexpect listening within 3s",
        ] {
            for new in [false, true] {
                good(Options { new, songs: 40, ..Options::default() }, script);
            }
        }
    }
    #[test]
    fn the_bell() {
        for script in [
            // the song waits for it, and comes back also from the HOME menu
            "wait 12s\nplay songs\nwait 3s\ntimer 2s\nwait 5s\nexpect sound\npress A\nwait 2s\nexpect playing\ntimer 1s\nwait 4s\nhome\nwait 1s\nback\nwait 3s\nexpect playing\nexpect sound\ntimer 1s\nwait 70s\nexpect playing",
            // a song wakes, and nobody comes; then somebody does
            "wait 12s\nplay songs\nwait 3s\npress A\nwait 1s\nexpect paused\ntimer 2s song\nwait 6s\nexpect playing\nexpect sound\nwait 60s\nexpect paused\nexpect silence\ntimer 2s song\nwait 6s\npress B\nwait 1s\nexpect silence\nhome\nwait 1s\nback\nwait 3s\nexpect silence",
            // the lid is closed, and what should wake is on a card that is gone
            "wait 12s\nplay songs\nwait 3s\npress A\ntimer 20s song\nlid close\nwait 25s\nexpect awake\nexpect sound within 2s\nlid open\nwait 1s\nexpect silence\ncard pull\ntimer 1s song\nwait 12s\nexpect sound within 2s\npress A\nwait 1s\nexpect silence",
        ] {
            for new in [false, true] {
                good(Options { new, songs: 40, ..Options::default() }, script);
            }
        }
    }
    #[test]
    fn songs_and_places() {
        for script in [
            "wait 3s\npress R\nwait 2s\nexpect title 02 노래 0001\nexpect sound\npress R\npress R\npress R\nwait 3s\nexpect title 05 노래 0004\npress L\nwait 2s\nexpect title 05 노래 0004\npress L\npress L\nwait 1s\nexpect title 03 노래 0002",
            "wait 3s\ntouch 160 100\nwait 1s\nexpect sound\ntouch 310 100\nwait 10s\nexpect playing\ntouch 5 100\nwait 10s",
            "press R\nwait 20ms\npress R\nwait 20ms\npress A\nwait 20ms\npress A\nwait 300ms\npress A\nwait 1s\nexpect silence\nexpect paused\npress A\nwait 1s\nexpect sound",
            "wait 1s\npress Y\npress Y\nwait 90s\nexpect title 01 노래 0000\nexpect sound",
            "press X\nwait 3min\nexpect sound",
        ] {
            both(script);
        }
    }
    #[test]
    fn a_bad_card() {
        for script in [
            // long enough for the longest stall that was measured, and nobody hears it
            "wait 20s\ncard stall 4800ms\nwait 60s\nexpect sound",
            "wait 20s\ncard pull\nwait 10s\ncard insert\nwait 60s",
            "wait 20s\ncard one in 20\nwait 5min",
            "wait 10s\ncard shorts 200\nwait 60s\nexpect sound",
            "wait 5s\ncard remove /Music/가수 000/앨범 000/02 노래 0001.wav\nwait 2min\nexpect sound",
            "wait 5s\ncard damage /Music/가수 000/앨범 000/02 노래 0001.wav\nwait 2min\nexpect sound",
        ] {
            both(script);
        }
    }

    // The whole player, with screens and library

    fn real(script: &str) {
        for new in [false, true] {
            good(Options { new, songs: 30, ..Options::default() }, script);
        }
    }
    /// Names whose letters come from the second files of the fonts, a piece at a time, on a card that stands still now and then
    #[test]
    fn names_from_everywhere() {
        let list = "drag 100 180 to 100 60 for 200ms\nwait 1s\n".repeat(6);
        let script = format!("wait 6s\nplay songs\nwait 3s\n{list}card stall 4800ms\n{list}wait 6s\nexpect sound\nhome\nwait 1s\nback\nwait 20s\nexpect sound");
        for new in [false, true] {
            good(Options { new, songs: 96, odd: true, ..Options::default() }, &script);
        }
    }
    #[test]
    fn the_player_in_a_pocket() {
        real(
            "wait 10s\nplay songs\nexpect sound within 1s\nwait 5s\nlid close\nwait 2min\nexpect sound\npress R\nwait 2s\n\
             expect sound\nplug out\nwait 200ms\nexpect silence\nwait 5s\nexpect asleep\nwait 10min\nlid open\nwait 2s\n\
             expect silence\npress A\nexpect sound within 1s\nhome\nwait 30s\nback\nwait 3s\nplug in\nwait 1s",
        );
    }
    #[test]
    fn the_player_and_a_bad_card() {
        real(
            "wait 10s\nplay mixed\nwait 20s\ncard stall 4800ms\nwait 60s\nexpect sound\ncard shorts 100\nwait 30s\n\
             expect sound\ncard full\nwait 40s\nexpect sound\ncard room\nwait 5s\ncard pull\nwait 60s\ncard insert\nwait 40s",
        );
    }
    /// The bass of another tone moves the slow waves of the made-up songs; that is no wrong joint.
    #[test]
    fn the_player_with_another_tone() {
        real("wait 10s\nset Eq 2\nplay songs\nwait 3min\nset Eq 0\nwait 2min\nexpect sound");
    }
    /// Nothing is left of these slow waves in a small radio, and that is no silence that nobody wanted.
    #[test]
    fn the_player_as_another_thing() {
        real(
            "wait 10s\nplay songs\nwait 3s\nset Guise 1\nwait 40s\nexpect silence\nset Guise 2\nwait 40s\nexpect sound\n\
             set Guise 3\nwait 40s\nexpect sound\nset Guise 4\nwait 40s\nexpect sound\nset Guise 0\nwait 40s\nexpect sound",
        );
    }
    /// Opened in every moment of falling asleep, it is awake afterwards.
    #[test]
    fn the_lid_goes_up_while_the_console_falls_asleep() {
        for ms in (300..620).step_by(16) {
            real(&format!(
                "wait 3s\nplay songs\nwait 2s\nplug out\nwait 1s\nlid close\nwait {ms}ms\nlid open\nwait 1s\nexpect awake\nplay songs\nexpect sound within 2s"
            ));
        }
    }
    #[test]
    fn the_player_with_one_song_and_with_none() {
        for songs in [0, 1] {
            let script = "wait 10s\nplay songs\nwait 90s\npress R\npress L\npress A\nwait 3s\nplay mixed\nwait 5s";
            good(Options { songs, ..Options::default() }, script);
        }
    }
    /// The power goes in the middle of each write of a busy minute. Whatever was finished before is there after it.
    fn cuts(every: usize, kinds: &[Torn]) {
        let o = Options { songs: 12, least: 5.0, ..Options::default() };
        let start = o.setup().unwrap();
        let mut m = Machine::boot(start.clone());
        m.w.card.keep_log();
        let script =
            "wait 10s\nplay songs\nwait 8s\nset Theme 2\nwait 3s\npress R\nwait 2s\npress L\nwait 2s\nhome\nback\n\
             wait 20s\nset Theme 1\nwait 30s\nlid close\nwait 3s\nlid open\nwait 1s\nplay mixed\nwait 9s";
        for d in read_all(script).unwrap() {
            m.act(&d);
        }
        m.end();
        let ops = m.w.card.log().into_iter().map(|(_, op)| op).collect::<Vec<_>>();
        drop(m);
        // what a start from this card shows
        let begin = |shelf: &Shelf, what: &str| {
            let mut m = Machine::boot(Setup { shelf: shelf.clone(), ..start.clone() });
            m.run(1500);
            let r = Report::of(&m.w);
            assert!(r.good(), "{what}: {}", r.text());
            let title = m.w.things().shown.title.clone();
            title
        };
        let mut card = start.shelf.clone();
        let mut titles = vec![];
        for (i, op) in ops.iter().enumerate() {
            let before = card.clone();
            card.apply(op).unwrap();
            if i % every != 0 {
                continue;
            }
            let either = [&before, &card].map(|c| begin(c, op.path()));
            for &how in kinds {
                let mut torn = before.clone();
                torn.tear(op, op.bytes() / 2, how);
                let what = format!("write {i} of {}, {how:?}", op.path());
                let title = begin(&torn, &what);
                assert!(either.contains(&title), "{what}: {title}, not one of {either:?}");
            }
            titles.extend(either);
        }
        titles.sort();
        titles.dedup();
        let paths: Vec<_> = ops.iter().map(|o| o.path()).collect();
        assert!(ops.len() > 10 && titles.len() > 2, "{titles:?} {paths:?}");
    }
    #[test]
    fn the_power_goes() {
        cuts(2, &[Torn::Junk]);
    }
    #[test]
    #[ignore = "a minute"]
    fn long_power_goes_in_every_write() {
        cuts(1, &[Torn::Short, Torn::Length, Torn::Junk]);
    }
}
