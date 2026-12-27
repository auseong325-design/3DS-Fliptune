// SPDX-License-Identifier: GPL-3.0-only
//! Made-up time. The threads of the console are threads here too, but only one of them runs at any moment: whoever wants
//! time to go by hands over to the one that is due next, by the rules of the console: on each core the most important
//! thread that has something to do. The same seed gives the same run, to the nanosecond.
//!
//! Code itself takes no time; a thread says what a piece of work costs with `spend`. While it "works" more important ones
//! interrupt it, and what it does afterwards happens afterwards, as on the console.
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, Weak};

pub type Ns = u64;
pub const US: Ns = 1_000;
pub const MS: Ns = 1_000_000;
pub const SEC: Ns = 1_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Who {
    Voice,
    Feeder,
    Main,
    Cook,
    Worker,
    /// The sound output: takes its pieces on time, needs no core
    Output,
    /// Whoever holds the console: the script, the monkey, the test
    Hand,
}
pub const SEATS: usize = 7;
/// The five threads of the player
pub const THREADS: [Who; 5] = [Who::Voice, Who::Feeder, Who::Main, Who::Cook, Who::Worker];
pub const CORES: usize = 3;
/// Not a core: what goes on beside them
const BESIDE: usize = CORES;

/// Runs `Voice` and `Output`: they never wait in the middle of their work, so they need no thread of their own on the PC.
pub trait Quick: Send + Sync {
    /// Returns what the work cost and how long to sleep afterwards.
    fn quick(&self, who: Who) -> (Ns, Ns);
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Nothing,
    /// Wants its core for so long, then its code goes on
    Work(Ns),
    Sleep(Ns),
    /// Waits for the card or the next picture, nothing else wakes it
    Until(Ns),
}
#[derive(Clone, Copy, Debug)]
struct Seat {
    core: usize,
    rank: u8,
    does: Does,
    /// Was woken while it was at work: it will not fall asleep
    woken: bool,
    /// `quick` has run, this is how long it sleeps when the work is paid
    then: Option<Ns>,
    /// Has work but not its core, for so long now
    waited: Ns,
    used: Used,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Used {
    pub work: Ns,
    pub wakes: u64,
    /// The longest it was kept from its core in one go
    pub waited: Ns,
}
struct Inner {
    now: Ns,
    turn: Who,
    seats: [Seat; SEATS],
    /// Work is written down as an old console would need it; a core needs this many 256ths of it.
    pace: [u32; CORES],
    busy: [Ns; CORES],
    /// How often a core that had rested got something to do
    wakes: [u64; CORES],
    rested: [bool; CORES],
    /// The console sleeps, or HOME has it: since when, and who stands still
    still: Option<(Ns, bool)>,
    slept: Ns,
    over: bool,
}
pub struct Sim {
    m: Mutex<Inner>,
    /// Goes up whenever somebody gets the turn, for a watchman
    pub beats: AtomicU64,
    turns: [Condvar; SEATS],
    quick: OnceLock<Weak<dyn Quick>>,
}
/// Thrown through a thread when its console is switched off.
pub struct Off;

thread_local! { static ME: Cell<Option<Who>> = const { Cell::new(None) }; }
/// Whose code is running now
pub fn me() -> Option<Who> {
    ME.get()
}
/// Whoever runs here belongs to no console any more: what he does takes no time.
pub fn stand() {
    ME.set(None);
}

impl Sim {
    /// `cores`: where each of the five threads runs.
    pub fn new(cores: [usize; 5]) -> Self {
        let seat = |core, rank| Seat {
            core,
            rank,
            does: Does::Nothing,
            woken: false,
            then: None,
            waited: 0,
            used: Used::default(),
        };
        let [voice, feeder, main, cook, worker] = cores;
        Sim {
            m: Mutex::new(Inner {
                now: 0,
                turn: Who::Hand,
                seats: [
                    seat(voice, 9),
                    seat(feeder, 7),
                    seat(main, 4),
                    seat(cook, 2),
                    seat(worker, 1),
                    seat(BESIDE, 9),
                    seat(BESIDE, 0),
                ],
                pace: [256; CORES],
                busy: [0; CORES],
                wakes: [0; CORES],
                rested: [true; CORES],
                still: None,
                slept: 0,
                over: false,
            }),
            beats: AtomicU64::new(0),
            turns: Default::default(),
            quick: OnceLock::new(),
        }
    }
    pub fn set_quick(&self, q: Weak<dyn Quick>) {
        _ = self.quick.set(q);
    }
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.m.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn now(&self) -> Ns {
        self.lock().now
    }
    /// Whose code is running, without waiting for anything
    pub fn turn(&self) -> Option<Who> {
        self.m.try_lock().ok().map(|g| g.turn)
    }
    /// Time the console was awake
    pub fn awake(&self) -> Ns {
        let g = self.lock();
        g.now - g.slept - g.still.map_or(0, |(since, _)| g.now - since)
    }
    /// How much of its ordinary time work takes on a core, in 256ths
    pub fn set_pace(&self, core: usize, pace: u32) {
        self.lock().pace[core] = pace;
    }
    pub fn set_rank(&self, who: Who, rank: u8) {
        self.lock().seats[who as usize].rank = rank;
    }
    pub fn used(&self) -> ([Used; SEATS], [Ns; CORES], [u64; CORES]) {
        let g = self.lock();
        (g.seats.map(|s| s.used), g.busy, g.wakes)
    }

    /// The hand's thread takes its place; everything begins with it.
    pub fn sit(&self) {
        ME.set(Some(Who::Hand));
    }
    /// Lets somebody begin. For the ones with a thread of their own `enter` waits for that.
    pub fn begin(&self, who: Who) {
        self.lock().wake(who, true);
    }
    pub fn enter(&self, who: Who) {
        ME.set(Some(who));
        self.wait_turn(self.lock(), who);
    }
    /// The code of this thread is over.
    pub fn leave(&self) {
        let Some(me) = ME.replace(None) else { return };
        let mut g = self.lock();
        g.seats[me as usize].does = Does::Nothing;
        if !g.over {
            self.hand_over(g, me);
        }
    }
    /// Work for so long (on an old console).
    pub fn spend(&self, cost: Ns) {
        self.does(|g, me| match g.seats[me as usize].core {
            BESIDE => Does::Until(g.now + cost),
            core => Does::Work(cost * g.pace[core] as u64 / 256),
        })
    }
    /// Sleep until woken, at most so long. Returns at once if somebody called meanwhile.
    pub fn sleep(&self, most: Ns) {
        self.does(|g, me| {
            let s = &mut g.seats[me as usize];
            if std::mem::take(&mut s.woken) || most == 0 {
                Does::Work(0)
            } else {
                Does::Sleep(g.now.saturating_add(most))
            }
        })
    }
    /// Waits for the card or the picture; calls do not help.
    pub fn wait_until(&self, until: Ns) {
        self.does(|_, _| Does::Until(until))
    }
    fn does(&self, what: impl FnOnce(&mut Inner, Who) -> Does) {
        let Some(me) = me() else { return };
        let mut g = self.lock();
        if g.over {
            drop(g);
            return off();
        }
        let d = what(&mut g, me);
        g.set(me, d);
        self.pass(g, me);
    }
    pub fn wake(&self, who: Who) {
        self.lock().wake(who, false);
    }

    /// Everything but the hand stands still from now on. `asleep`: the clock of the console does too.
    pub fn halt(&self, asleep: bool) {
        let mut g = self.lock();
        let now = g.now;
        g.still.get_or_insert((now, asleep));
    }
    pub fn go_on(&self) {
        let mut g = self.lock();
        let Some((since, asleep)) = g.still.take() else { return };
        let gone = g.now - since;
        if asleep {
            g.slept += gone;
        }
        for s in &mut g.seats[..Who::Hand as usize] {
            if let Does::Sleep(t) | Does::Until(t) = &mut s.does {
                *t = t.saturating_add(gone);
            }
        }
    }
    /// Power off: every thread of the console ends where it stands. Only for the hand.
    pub fn end(&self) {
        self.lock().over = true;
        for t in &self.turns {
            t.notify_all();
        }
    }

    /// Switched off. A lock that is held means it still runs.
    pub fn over(&self) -> bool {
        self.m.try_lock().is_ok_and(|g| g.over)
    }

    /// Hands over and comes back when it is `me` again.
    fn pass(&self, g: MutexGuard<Inner>, me: Who) {
        if let Some(g) = self.hand_over(g, me) {
            self.wait_turn(g, me);
        }
    }
    /// Lets the next one run. `None` when that is `me`.
    fn hand_over<'a>(&'a self, mut g: MutexGuard<'a, Inner>, me: Who) -> Option<MutexGuard<'a, Inner>> {
        loop {
            let next = g.next();
            self.beats.fetch_add(1, Relaxed);
            if matches!(next, Who::Voice | Who::Output) {
                g = self.run_quick(g, next, me);
                continue;
            }
            g.turn = next;
            if next == me {
                return None;
            }
            self.turns[next as usize].notify_one();
            return Some(g);
        }
    }
    fn run_quick<'a>(&'a self, mut g: MutexGuard<'a, Inner>, who: Who, me: Who) -> MutexGuard<'a, Inner> {
        let s = &mut g.seats[who as usize];
        if let Some(rest) = s.then.take() {
            // the work is paid, now it sleeps
            let d = if std::mem::take(&mut s.woken) { Does::Work(0) } else { Does::Sleep(g.now.saturating_add(rest)) };
            g.set(who, d);
            return g;
        }
        g.turn = who;
        drop(g);
        ME.set(Some(who));
        let (cost, rest) = self.quick.get().and_then(Weak::upgrade).map_or((0, SEC), |q| q.quick(who));
        ME.set(Some(me));
        let mut g = self.lock();
        let core = g.seats[who as usize].core;
        let cost = if core == BESIDE { cost } else { cost * g.pace[core] as u64 / 256 };
        g.seats[who as usize].then = Some(rest);
        g.set(who, Does::Work(cost));
        g
    }
    fn wait_turn(&self, mut g: MutexGuard<Inner>, me: Who) {
        while g.turn != me && !g.over {
            g = self.turns[me as usize].wait(g).unwrap_or_else(|e| e.into_inner());
        }
        if g.over && me != Who::Hand {
            drop(g);
            off();
        }
    }
}
fn off() {
    // while a thread is being taken down its parts may still call here
    if !std::thread::panicking() {
        std::panic::resume_unwind(Box::new(Off));
    }
}

impl Inner {
    fn wake(&mut self, who: Who, first: bool) {
        let s = &self.seats[who as usize];
        match s.does {
            Does::Sleep(_) => self.set(who, Does::Work(0)),
            Does::Nothing if first => self.set(who, Does::Work(0)),
            Does::Nothing => {}
            _ => self.seats[who as usize].woken = true,
        }
    }
    fn set(&mut self, who: Who, d: Does) {
        let s = &mut self.seats[who as usize];
        if matches!(d, Does::Work(_)) && !matches!(s.does, Does::Work(_)) {
            s.waited = 0;
            s.used.wakes += 1;
        }
        s.does = d;
    }
    /// Lets time go by until the code of somebody has to run.
    fn next(&mut self) -> Who {
        loop {
            let still = self.still.is_some();
            let mut soon = Ns::MAX;
            for i in 0..SEATS {
                if still && i != Who::Hand as usize {
                    continue;
                }
                if let Does::Sleep(t) | Does::Until(t) = self.seats[i].does {
                    if t <= self.now {
                        self.set(ALL[i], Does::Work(0));
                    } else {
                        soon = soon.min(t - self.now);
                    }
                }
            }
            for w in [Who::Output, Who::Hand] {
                if self.seats[w as usize].does == Does::Work(0) && (!still || w == Who::Hand) {
                    return w;
                }
            }
            let mut runs = [None; CORES];
            if !still {
                for (i, s) in self.seats[..THREADS.len()].iter().enumerate() {
                    if matches!(s.does, Does::Work(_))
                        && runs[s.core].is_none_or(|r: usize| self.seats[r].rank < s.rank)
                    {
                        runs[s.core] = Some(i);
                    }
                }
            }
            for (core, r) in runs.iter().enumerate() {
                if r.is_some() && std::mem::take(&mut self.rested[core]) {
                    self.wakes[core] += 1;
                }
            }
            for r in runs.into_iter().flatten() {
                match self.seats[r].does {
                    Does::Work(0) => return ALL[r],
                    Does::Work(left) => soon = soon.min(left),
                    _ => {}
                }
            }
            assert!(soon < Ns::MAX, "nobody will ever do anything again");
            self.now += soon;
            for (core, r) in runs.iter().enumerate() {
                self.rested[core] = r.is_none();
            }
            if still {
                continue;
            }
            for i in 0..THREADS.len() {
                let s = &mut self.seats[i];
                if let Does::Work(left) = &mut s.does {
                    if runs[s.core] == Some(i) {
                        *left -= soon;
                        s.used.work += soon;
                        self.busy[s.core] += soon;
                        s.waited = 0;
                    } else {
                        s.waited += soon;
                        s.used.waited = s.used.waited.max(s.waited);
                    }
                }
            }
        }
    }
}
const ALL: [Who; SEATS] = [Who::Voice, Who::Feeder, Who::Main, Who::Cook, Who::Worker, Who::Output, Who::Hand];

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    type Log = Arc<Mutex<Vec<(Ns, &'static str)>>>;
    struct Tick(Arc<Sim>, Log);
    impl Quick for Tick {
        fn quick(&self, who: Who) -> (Ns, Ns) {
            assert_eq!(who, Who::Voice);
            self.1.lock().unwrap().push((self.0.now(), "voice"));
            (MS, SEC)
        }
    }
    fn on(sim: &Arc<Sim>, who: Who, f: impl FnOnce(&Sim) + Send + 'static) -> std::thread::JoinHandle<()> {
        let s = sim.clone();
        std::thread::spawn(move || {
            _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                s.enter(who);
                f(&s);
            }));
            s.leave();
        })
    }

    #[test]
    fn the_more_important_one_interrupts() {
        let sim = Arc::new(Sim::new([0, 0, 0, 0, 1]));
        sim.sit();
        let log = Log::default();
        let tick: Arc<dyn Quick> = Arc::new(Tick(sim.clone(), log.clone()));
        sim.set_quick(Arc::downgrade(&tick));
        let say = |s: &'static str| {
            let l = log.clone();
            move |sim: &Sim| l.lock().unwrap().push((sim.now(), s))
        };
        let (a, b, c) = (say("cook has worked 10 ms"), say("main at 3 ms"), say("worker, on its own core"));
        let t = [
            on(&sim, Who::Cook, move |s| {
                s.spend(10 * MS);
                a(s);
                s.sleep(SEC);
            }),
            on(&sim, Who::Main, move |s| {
                s.sleep(3 * MS);
                b(s);
                s.spend(2 * MS);
                s.sleep(SEC);
            }),
            on(&sim, Who::Worker, move |s| {
                s.spend(12 * MS);
                c(s);
                s.sleep(SEC);
            }),
        ];
        for w in THREADS {
            if w != Who::Feeder {
                sim.begin(w);
            }
        }
        sim.set_pace(1, 512);
        sim.sleep(100 * MS);
        assert_eq!(
            *log.lock().unwrap(),
            [
                (0, "voice"),
                (4 * MS, "main at 3 ms"),
                (13 * MS, "cook has worked 10 ms"),
                (24 * MS, "worker, on its own core")
            ]
        );
        let (used, busy, wakes) = sim.used();
        assert_eq!((busy[0], busy[1], busy[2]), (13 * MS, 24 * MS, 0));
        assert_eq!((used[Who::Cook as usize].work, used[Who::Cook as usize].waited), (10 * MS, 2 * MS));
        assert_eq!(wakes, [1, 1, 0]);
        sim.end();
        for t in t {
            t.join().unwrap();
        }
    }
    #[test]
    fn asleep_nothing_moves_on() {
        let sim = Arc::new(Sim::new([0; 5]));
        sim.sit();
        let at = Arc::new(Mutex::new(vec![]));
        let to = at.clone();
        let t = on(&sim, Who::Main, move |s| {
            for _ in 0..3 {
                s.sleep(10 * MS);
                to.lock().unwrap().push((s.now() / MS, s.awake() / MS));
            }
            s.sleep(SEC);
        });
        sim.begin(Who::Main);
        sim.sleep(15 * MS);
        sim.halt(true);
        sim.sleep(100 * MS);
        assert_eq!(sim.awake(), 15 * MS);
        sim.go_on();
        sim.sleep(50 * MS);
        assert_eq!(*at.lock().unwrap(), [(10, 10), (120, 20), (130, 30)]);
        sim.end();
        t.join().unwrap();
    }
    #[test]
    fn a_call_is_not_lost() {
        let sim = Arc::new(Sim::new([0; 5]));
        sim.sit();
        let t = on(&sim, Who::Feeder, |s| {
            s.spend(5 * MS);
            s.sleep(SEC); // woken before it fell asleep
            assert_eq!(s.now(), 5 * MS);
            s.sleep(7 * MS);
            assert_eq!(s.now(), 12 * MS);
            s.wait_until(20 * MS); // a call does not help here
            assert_eq!(s.now(), 20 * MS);
            s.sleep(SEC);
        });
        sim.begin(Who::Feeder);
        sim.sleep(MS);
        sim.wake(Who::Feeder);
        sim.sleep(14 * MS);
        sim.wake(Who::Feeder);
        sim.sleep(MS);
        sim.end();
        t.join().unwrap();
    }
}
