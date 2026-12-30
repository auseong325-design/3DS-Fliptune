// SPDX-License-Identifier: GPL-3.0-only
//! The PC link lives on Worker. Each trip through the loop does one page
//! operation or one ordinary worker step, including the usual watchdog pulse.
use crate::{
    card::{self, Card},
    crash::Watch,
    crew, gauge, os,
    sys::Who,
};
use alloc::string::ToString;
use core::net::Ipv4Addr;
use core::sync::atomic::{
    AtomicU32,
    Ordering::{AcqRel, Relaxed},
};
use ft_base::{Error, Files, Step};
use ft_link::{
    native::{Page, SetupPage},
    End, FirstPair, Pairing, Phase, SetupPhase, SetupRequest, View, FOLDERS,
};
use ft_table::pc::{
    disk::Disk,
    player::Device,
    port::{self, Cable, Stop},
};

struct Turns<'a> {
    worker: &'a mut ft_shell::Worker,
    watch: Watch,
    ended: bool,
}
// No address, name, or transfer contents in the log.
static COUNTS: [AtomicU32; 7] = [const { AtomicU32::new(0) }; 7];
static FAILURE: AtomicU32 = AtomicU32::new(0);
unsafe extern "C" {
    fn ft_net_report() -> u32;
}
pub fn network_failure() -> u32 {
    FAILURE.load(Relaxed)
}
pub fn counts() -> [u32; 7] {
    core::array::from_fn(|i| COUNTS[i].load(Relaxed))
}
impl Turns<'_> {
    fn one(&mut self, step: impl FnOnce() -> Step) {
        self.ended = !crew::round(Who::Worker, || {
            self.watch.look();
            gauge::works(step)
        });
        // Opening a service and dropping the session also issue synchronous requests between steps.
        crate::crash::begins(Who::Worker);
    }
    fn other(&mut self, limit: u32) {
        self.ended = !crew::round(Who::Worker, || {
            self.watch.look();
            match gauge::works(|| self.worker.step()) {
                Step::Wait(ms) => Step::Wait(ms.min(limit)),
                Step::Did => Step::Did,
            }
        });
        crate::crash::begins(Who::Worker);
    }
}
fn ms() -> u64 {
    os::micros() / 1000
}
fn failed(e: Error) -> Stop {
    match e {
        Error::Missing => Stop::End(End::Unpaired),
        Error::NoMemory => Stop::End(End::Memory),
        Error::Full => Stop::Full,
        Error::Io(_) => Stop::Card,
        _ => Stop::Damaged,
    }
}
pub fn run(worker: &mut ft_shell::Worker, new: bool) {
    let mut t = Turns { worker, watch: Watch::default(), ended: false };
    while !t.ended {
        let Some(w) = port::take() else {
            t.other(Watch::EVERY_MS);
            continue;
        };
        let c = w.cable.clone();
        COUNTS[0].fetch_add(1, Relaxed);
        let end = serve(&mut t, w, &c, new);
        if matches!(&end, Stop::End(End::Network | End::Timeout)) {
            // This worker is the sole user of the network adapter.
            FAILURE.store(unsafe { ft_net_report() }, Relaxed);
        }
        let i = match end {
            Stop::Home => 2,
            Stop::End(End::Lid) => 3,
            Stop::End(End::Network) => 4,
            Stop::End(End::Tls) => 5,
            _ => 6,
        };
        COUNTS[i].fetch_add(1, Relaxed);
        for _ in 0..12 {
            if t.ended || c.finish(end.clone()) {
                break;
            }
            t.other(1)
        }
    }
    crate::crash::rests(Who::Worker);
}
fn enroll(t: &mut Turns, request: SetupRequest, c: &Cable) -> Result<(Pairing, Ipv4Addr), Stop> {
    let mut page = SetupPage::open(request, ms()).map_err(Stop::End)?;
    let mut due = 0;
    let mut burst = 0;
    loop {
        if let Some(e) = c.interrupted() {
            return Err(e);
        }
        if t.ended {
            return Err(Stop::End(End::Closed));
        }
        let now = ms();
        if now < due || burst == 8 {
            t.other(due.saturating_sub(now).min(20) as u32);
            burst = 0;
            continue;
        }
        let mut result = Ok(Step::Did);
        t.one(|| {
            result = page.step(now, c.selection(), c.confirmation());
            c.enrolling(page.local(), page.peer(), page.view());
            Step::Did
        });
        burst += 1;
        if let Step::Wait(delay) = result.map_err(Stop::End)? {
            due = now.saturating_add(delay.into());
        }
        if page.view().phase == SetupPhase::Saving {
            break;
        }
    }
    let (local, peer) = (page.local(), page.peer());
    // Release the TLS stream and SOC before requesting any card writes.
    let mut first = FirstPair::new(page.finish().map_err(Stop::End)?);
    let until = ms() + 20_000;
    let window = t.worker.card_window();
    loop {
        let writable = window().1;
        let interrupted = c.interrupted().or_else(|| (t.ended || ms() >= until).then_some(Stop::End(End::Timeout)));
        if let Some(e) = interrupted {
            if !t.ended && writable {
                t.one(|| {
                    first.discard(&Card);
                    Step::Did
                });
            }
            return Err(e);
        }
        if !writable {
            t.other(30);
            continue;
        }
        let mut saved = Ok(false);
        t.one(|| {
            saved = first.step(&Card);
            Step::Did
        });
        match saved {
            Ok(true) => break,
            Ok(false) if !t.ended => t.other(1),
            Ok(false) => return Err(Stop::End(End::Closed)),
            Err(e) => {
                if !t.ended && window().1 {
                    t.one(|| {
                        first.discard(&Card);
                        Step::Did
                    });
                }
                return Err(failed(e));
            }
        }
    }
    c.show(&View::new(local), false);
    Ok((first.finish().map_err(failed)?, peer))
}
fn serve(t: &mut Turns, mut w: port::Worker, c: &Cable, new: bool) -> Stop {
    let request = w.setup.take();
    let window = t.worker.card_window();
    let until = ms() + 20000;
    let mut pair = None;
    let mut checked = false;
    let mut dirs = FOLDERS.into_iter().chain(["/3ds/Fliptune/link"]);
    let mut error = None;
    loop {
        if let Some(e) = c.interrupted().or(error.take()) {
            return e;
        }
        if t.ended || ms() >= until {
            return Stop::End(End::Timeout);
        }
        if !window().0 {
            t.other(40);
            continue;
        }
        if !checked {
            t.one(|| {
                match Pairing::read(&Card) {
                    Ok(v) => pair = Some(v),
                    Err(Error::Missing) if request.is_some() => (),
                    Err(e) => error = Some(failed(e)),
                }
                checked = true;
                Step::Did
            });
        } else if !window().1 {
            t.other(50)
        } else if let Some(dir) = dirs.next() {
            t.one(|| {
                if let Err(e) = Card.make_dir(dir) {
                    error = Some(failed(e))
                }
                Step::Did
            });
        } else {
            break;
        }
    }
    let (pair, initial_peer) = match (pair, request) {
        // An existing registration, even one inserted during discovery, always wins.
        (Some(p), _) => (p, None),
        (None, Some(request)) => match enroll(t, request, c) {
            Ok((p, peer)) => (p, Some(peer)),
            Err(e) => return e,
        },
        _ => return Stop::Damaged,
    };
    if let Some(e) = c.interrupted() {
        return e;
    }
    if t.ended {
        return Stop::End(End::Closed);
    }
    let allowed = || window().1 && c.interrupted().is_none();
    let disk = Disk { card: &Card, id: pair.origin(), allowed: &allowed };
    let mut player = match Device::open(w, &disk, new, os::date, card::modified) {
        Ok(p) => p,
        Err(e) => return failed(e),
    };
    let mut page = match Page::open(pair, &disk, &mut player) {
        Ok(p) => p,
        Err(Error::NoMemory) => return Stop::End(End::Memory),
        Err(_) => return Stop::End(End::Network),
    };
    if let Some(peer) = initial_peer {
        page.manual(&peer.to_string(), ms());
    }
    let mut due = 0;
    let mut check = ms() + 1500;
    let search = ms() + 60000;
    let mut burst = 0;
    let mut linked = false;
    while !t.ended {
        let now = ms();
        if let Some(e) = c.interrupted() {
            page.close(if e == Stop::End(End::Lid) { End::Lid } else { End::Closed });
            return e;
        }
        if page.view().phase == Phase::Discovery && now >= search {
            return Stop::End(End::Timeout);
        }
        if now >= check && window().0 {
            let mut out = false;
            t.one(|| {
                out = Card.free().is_err();
                Step::Did
            });
            if out {
                return Stop::Card;
            }
            check = now + 1500;
            continue;
        }
        if now < due || burst >= 8 {
            t.other(due.saturating_sub(now).min(20) as u32);
            burst = 0;
            continue;
        }
        burst += 1;
        t.one(|| {
            if c.cancel.swap(false, AcqRel) {
                page.cancel()
            }
            let address = c.address.get().and_then(|mut a| a.take());
            let wrong = address.is_some_and(|s| !page.manual(&s, now));
            let turn = page.step(now, false);
            if !linked && page.view().phase == Phase::Connected {
                COUNTS[1].fetch_add(1, Relaxed);
                linked = true;
            }
            c.show(page.view(), page.manual_only);
            if wrong && page.view().phase == Phase::Discovery {
                if let Some(mut s) = c.state.get() {
                    s.stop = Stop::Address
                }
            }
            if let Step::Wait(wait) = turn {
                due = now + u64::from(wait)
            }
            Step::Did
        });
        if let Some(e) = page.view().end {
            return Stop::End(e);
        }
    }
    Stop::End(End::Closed)
}
