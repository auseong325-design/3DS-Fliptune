// SPDX-License-Identifier: GPL-3.0-only
//! The same script again and again, and each time something else goes wrong in the middle of it: every call of the card, every
//! write, every place that asks for memory has its turn.
use crate::card::Blow;
use crate::hand::{Do, Order};
use crate::mem;
use crate::report::Report;
use crate::runs::{play, read_all, Session};
use crate::shelf::Torn;
use crate::sim::{MS, SEC};
use crate::world::{Before, Setup};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// One way to go wrong, and how to see it again
pub struct Wrong {
    pub times: u32,
    pub first: u64,
    /// The one with the largest numbers in it
    pub said: String,
    pub script: Vec<Do>,
    /// The last things that happened before the first one: alone, the same script may go well
    pub history: Vec<String>,
}
type Wrongs = BTreeMap<String, Wrong>;

/// Whatever has happened: with a good card music plays again, and a restart brings back what was there.
const AFTER: &str = "card insert\nmemory enough\nwait 8s\nplug in\nplay songs\nexpect sound within 8s\nwait 40s\nagain\nwait 3s\nplay songs\nexpect sound within 8s";

pub fn run(setup: &Setup, script: &[Do], kind: &str, (from, step): (u32, u32)) -> Result<Wrongs, String> {
    let after = read_all(AFTER)?;
    let mut wrongs = Wrongs::new();
    let blow = match kind {
        "stall" => Blow::Stall(4800 * MS),
        "errors" => Blow::Errors(2),
        "gone" => Blow::Gone,
        "cuts" => {
            cuts(setup, script, (from, step), &mut wrongs)?;
            return Ok(wrongs);
        }
        "memory" => {
            memory(setup, script, &after, (from, step), &mut wrongs)?;
            return Ok(wrongs);
        }
        _ => return Err(format!("{kind}?")),
    };
    let calls = {
        let mut s = Session::new(setup.clone());
        script.iter().for_each(|d| s.act(d));
        s.m.w.card.calls()
    };
    eprintln!("the card is asked {calls} times");
    for n in (from..calls).step_by(step as usize) {
        let all = [&[Do::Card(Order::At(n, blow))], script, &after].concat();
        note(&mut wrongs, &play(setup.clone(), &all, PathBuf::new()), n as u64, all);
    }
    Ok(wrongs)
}
/// Sorts what went wrong by its first broken law. Numbers in it do not make it another one.
fn note(wrongs: &mut Wrongs, all: &[Report], n: u64, script: Vec<Do>) {
    let Some((r, b)) = all.iter().find_map(|r| Some((r, r.broken.first()?))) else { return };
    let said = b.text.split("{").next().unwrap_or("").to_string();
    let text: String = b.text.chars().map(|c| if c.is_ascii_digit() { '#' } else { c }).collect();
    let text = text.split("{").next().unwrap_or("").replace("##", "#").replace("##", "#");
    let w = wrongs.entry(format!("{}: {text}", b.law)).or_insert_with(|| Wrong {
        times: 0,
        first: n,
        said: said.clone(),
        script,
        history: r.history.clone(),
    });
    w.times += 1;
    if said.len() > w.said.len() {
        w.said = said;
    }
}
/// The power goes during every single write, early, in the middle and late, and in every way it can.
fn cuts(setup: &Setup, script: &[Do], (from, step): (u32, u32), wrongs: &mut Wrongs) -> Result<(), String> {
    let mut s = Session::new(setup.clone());
    s.m.w.card.keep_log();
    // what was so at any time before
    let mut kept = vec![];
    for d in script {
        s.act(d);
        let t = s.m.w.things();
        for k in &t.kept {
            if kept.last().is_none_or(|l: &(u64, _)| l.0 < k.0) {
                kept.push(k.clone());
            }
        }
    }
    if !s.before.is_empty() {
        return Err("no restart in a script for this".into());
    }
    let log = s.m.w.card.log();
    drop(s);
    eprintln!("{} writes", log.len());
    let look = read_all("wait 8s\nplay songs\nexpect sound within 8s\nagain\nwait 2s")?;
    let mut card = setup.shelf.clone();
    let edits = script.iter().any(|s| matches!(s, Do::Change(_)));
    for (i, (at, op)) in log.iter().enumerate() {
        if i as u32 % step == from {
            for how in [Torn::Short, Torn::Length, Torn::Junk] {
                for part in [0, op.bytes() / 2, op.bytes().saturating_sub(1), op.bytes()] {
                    let mut shelf = card.clone();
                    shelf.tear(op, part, how);
                    let first = kept.iter().rposition(|k| k.0 + 150 * SEC < *at).unwrap_or(0);
                    let any: Vec<_> = kept[first..].iter().filter(|k| k.0 <= *at).map(|k| k.1.clone()).collect();
                    let before = (!any.is_empty()).then_some(Before { any, proper: false, edits });
                    let all = play(Setup { shelf, before, ..setup.clone() }, &look, PathBuf::new());
                    let name = format!("{} {how:?} {part} of {}", op.path(), op.bytes());
                    if all.iter().any(|r| !r.good()) {
                        eprintln!("{name}: {}", all.iter().map(Report::wrongs).collect::<String>());
                    }
                    note(wrongs, &all, i as u64, look.clone());
                }
            }
        }
        _ = card.apply(op);
    }
    Ok(())
}
/// Refuses memory once at every place that asks for a large piece: there the first time, and there the last time.
fn memory(
    setup: &Setup,
    script: &[Do],
    after: &[Do],
    (from, step): (u32, u32),
    wrongs: &mut Wrongs,
) -> Result<(), String> {
    // the first run of all also makes what the others share (`LISTS` in tools/chip), and asks for more
    for on in [false, true] {
        mem::places(on);
        play(setup.clone(), script, PathBuf::new());
    }
    let mut all: Vec<u64> = mem::places(false).into_iter().flat_map(|p| [p.first, p.last]).collect();
    all.sort_unstable();
    all.dedup();
    eprintln!("{} requests to refuse", all.len());
    for &n in all.iter().skip(from as usize).step_by(step as usize) {
        let all = [&[Do::Refuse(n as u32)], script, after].concat();
        let reports = play(setup.clone(), &all, PathBuf::new());
        // with the first pieces refused it does not start and says so on the screen: `give_up` in `app/src/life.rs`
        if !reports.iter().flat_map(|r| &r.broken).any(|b| b.text.contains("does not start: no memory")) {
            note(wrongs, &reports, n, all);
        }
    }
    match mem::SMALL.load(std::sync::atomic::Ordering::Relaxed) {
        0 => Ok(()),
        n => Err(format!("{n} times a small piece was refused instead: the runs are not the same, or the script starts the player again")),
    }
}
