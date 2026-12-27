// SPDX-License-Identifier: GPL-3.0-only
//! What a run was like, on one page for people and as JSON.
use crate::card::Traffic;
use crate::mem::Memory;
use crate::sim::{Ns, CORES, MS, SEC, THREADS};
use crate::trace::{time, who, Broken, Law};
use crate::world::{Tally, World};
use std::collections::BTreeMap;
use std::fmt::Write;

/// Pictures of each page: theme, page, page of the drawer
pub type Pages = BTreeMap<(i32, u32, Option<u8>), u64>;
pub fn add(to: &mut Pages, more: &Pages) {
    more.iter().for_each(|(p, n)| *to.entry(*p).or_default() += n);
}
/// Where the hands have been, a line for each theme
pub fn pages(all: &Pages) -> String {
    let mut s = String::from("pictures of each page, and of each page of the drawer (4)");
    let mut theme = -1;
    for ((t, page, toy), n) in all {
        if *t != theme {
            theme = *t;
            _ = write!(s, "\n  theme {t}:");
        }
        match toy {
            Some(toy) => _ = write!(s, " {page}/{toy}={n}"),
            None => _ = write!(s, " {page}={n}"),
        }
    }
    s
}
pub struct Report {
    pub console: &'static str,
    pub seed: u32,
    pub long: Ns,
    pub tally: Tally,
    pub card: Traffic,
    pub memory: Memory,
    /// Of all the memory there is
    pub limit: usize,
    /// Share of the time each core worked, in percent, and how often it was woken in a minute
    pub load: [f64; CORES],
    pub wakes: [f64; CORES],
    pub threads: Vec<Thread>,
    pub broken: Vec<Broken>,
    pub counts: BTreeMap<Law, u32>,
    pub history: Vec<String>,
    pub pages: Pages,
}
pub struct Thread {
    pub name: &'static str,
    /// Share of its core in percent
    pub load: f64,
    /// The longest it was kept from its core in one go, and its longest step with everything that came in between
    pub waited: Ns,
    pub step: Ns,
    pub wakes: f64,
}

impl Report {
    pub fn of(w: &World) -> Report {
        let long = w.sim.now().max(1);
        let (used, busy, wakes) = w.sim.used();
        let share = |n: Ns| n as f64 * 100.0 / long as f64;
        let per_minute = |n: u64| n as f64 * 60.0 * SEC as f64 / long as f64;
        let t = w.things();
        Report {
            console: w.setup.costs.name,
            seed: w.setup.seed,
            long,
            tally: t.tally,
            card: w.card.traffic(),
            memory: w.count.read(),
            limit: w.setup.costs.memory,
            load: busy.map(share),
            wakes: wakes.map(per_minute),
            threads: THREADS
                .iter()
                .map(|&t0| {
                    let u = used[t0 as usize];
                    let step = t.tally.longest_step[t0 as usize];
                    Thread { name: who(t0), load: share(u.work), waited: u.waited, step, wakes: per_minute(u.wakes) }
                })
                .collect(),
            broken: t.trace.broken.clone(),
            counts: t.trace.counts.clone(),
            pages: t.pages.clone(),
            history: t.trace.lines.iter().map(|l| l.to_string()).collect(),
        }
    }
    pub fn good(&self) -> bool {
        self.counts.is_empty()
    }
    /// The laws that were broken, each with how often and the first cases
    pub fn wrongs(&self) -> String {
        let mut s = String::new();
        for (law, n) in &self.counts {
            _ = writeln!(s, "{law}: {n} times");
            for b in self.broken.iter().filter(|b| b.law == *law) {
                _ = writeln!(s, "  {} {}", time(b.at), b.text);
            }
        }
        s
    }
    pub fn text(&self) -> String {
        let (t, c, m) = (&self.tally, &self.card, &self.memory);
        let ms = |n: Ns| n as f64 / MS as f64;
        let mut s = String::new();
        let good = if self.good() { "every law kept" } else { "LAWS BROKEN, see below" };
        _ = writeln!(s, "{}, {} of made-up time, seed {}: {good}", self.console, time(self.long), self.seed);
        _ = writeln!(
            s,
            "sound    {} songs heard, {} gaps, longest silence that nobody wanted {:.0} ms",
            t.songs,
            t.gaps,
            ms(t.worst_silence)
        );
        _ = writeln!(
            s,
            "         worst joint {:.3} ms, screens at most {:.0} ms beside the ear",
            t.worst_joint * 1000.0,
            t.worst_place * 1000.0
        );
        _ = writeln!(s, "answers  frame {:.1} ms, finger or button {:.1} ms, HOME {:.1} ms, wish to sound {:.0} ms, ending {:.0} ms (longest)", ms(t.slowest_frame), ms(t.slowest_answer), ms(t.slowest_home), ms(t.slowest_sound), ms(t.ending));
        let at = |n: Option<Ns>| n.map_or("never".into(), |n| format!("{:.0} ms", ms(n)));
        _ = writeln!(s, "start    first picture {}, first sound {}", at(t.first_picture), at(t.first_sound));
        _ = writeln!(s, "library  first songs in the lists {}, all titles {}; meanwhile the numbers stood still for at most {:.0} ms until {:.0} ms", at(t.first_list), at(t.all_titles), ms(t.still.0), ms(t.still.1));
        _ = writeln!(
            s,
            "screens  {} frames, {} drawn with {:.1} ms of work each, {} of them for nothing",
            t.frames,
            t.drawn,
            ms(t.drawing / t.drawn.max(1)),
            t.wasted
        );
        let (work, corners, orders) = t.heaviest;
        _ = writeln!(s, "         the heaviest one {:.1} ms with {corners} corners and {orders} orders", ms(work));
        _ = writeln!(
            s,
            "card     {} opens, {} reads ({:.1} MB), {} writes ({:.1} KB), longest wait {:.0} ms",
            c.opens,
            c.reads,
            c.read_bytes as f64 / 1048576.0,
            c.writes,
            c.written as f64 / 1024.0,
            ms(c.longest)
        );
        _ = writeln!(
            s,
            "memory   most {} KB of {}, never less than {} KB between large and small, largest piece {} KB, {} requests in one frame, {} in one that draws nothing",
            m.most >> 10,
            self.limit >> 10,
            m.least >> 10,
            m.largest >> 10,
            t.asked,
            t.asked_at_rest
        );
        for (i, (l, w)) in self.load.iter().zip(self.wakes).enumerate().filter(|(_, (l, _))| **l > 0.0) {
            _ = writeln!(s, "core {i}   {l:.1} % at work, woken {w:.0} times a minute");
        }
        for t in &self.threads {
            _ = writeln!(
                s,
                "  {:<7}{:5.1} %, kept waiting {:.1} ms, longest step {:.1} ms, {:.0} wake-ups a minute",
                t.name,
                t.load,
                ms(t.waited),
                ms(t.step),
                t.wakes
            );
        }
        if !self.good() {
            s += "\n";
            s += &self.wrongs();
        }
        s
    }
    pub fn json(&self) -> String {
        let (t, c, m) = (&self.tally, &self.card, &self.memory);
        let list = |v: Vec<String>| format!("[{}]", v.join(","));
        let opt = |n: Option<Ns>| n.map_or("null".into(), |n| n.to_string());
        let laws: Vec<_> = self.counts.iter().map(|(l, n)| format!("\"{l}\":{n}")).collect();
        let broken = self
            .broken
            .iter()
            .map(|b| format!("{{\"at_ns\":{},\"law\":\"{}\",\"text\":{}}}", b.at, b.law, quoted(&b.text)));
        let threads = self.threads.iter().map(|t| {
            format!(
                "{{\"name\":\"{}\",\"load_percent\":{:.3},\"waited_ns\":{},\"step_ns\":{},\"wakes_per_minute\":{:.1}}}",
                t.name, t.load, t.waited, t.step, t.wakes
            )
        });
        let cores = (0..CORES)
            .map(|i| format!("{{\"load_percent\":{:.3},\"wakes_per_minute\":{:.1}}}", self.load[i], self.wakes[i]));
        format!(
            "{{\"console\":\"{}\",\"seed\":{},\"long_ns\":{},\"songs\":{},\"gaps\":{},\"worst_silence_ns\":{},\
             \"worst_joint_ms\":{:.4},\"worst_place_ms\":{:.1},\"frame_ns\":{},\"answer_ns\":{},\"home_ns\":{},\
             \"sound_ns\":{},\"ending_ns\":{},\"first_picture_ns\":{},\"first_sound_ns\":{},\"frames\":{},\"drawn\":{},\
             \"wasted\":{},\"opens\":{},\"reads\":{},\"read_bytes\":{},\"writes\":{},\"written_bytes\":{},\"card_ns\":{},\
             \"memory\":{},\"memory_largest\":{},\"memory_limit\":{},\"requests_per_frame\":{},\"requests_at_rest\":{},\
             \"cores\":{},\"threads\":{},\"laws\":{{{}}},\"broken\":{},\"history\":{}}}\n",
            self.console,
            self.seed,
            self.long,
            t.songs,
            t.gaps,
            t.worst_silence,
            t.worst_joint * 1000.0,
            t.worst_place * 1000.0,
            t.slowest_frame,
            t.slowest_answer,
            t.slowest_home,
            t.slowest_sound,
            t.ending,
            opt(t.first_picture),
            opt(t.first_sound),
            t.frames,
            t.drawn,
            t.wasted,
            c.opens,
            c.reads,
            c.read_bytes,
            c.writes,
            c.written,
            c.longest,
            m.most,
            m.largest,
            self.limit,
            t.asked,
            t.asked_at_rest,
            list(cores.collect()),
            list(threads.collect()),
            laws.join(","),
            list(broken.collect()),
            list(self.history.iter().map(|l| quoted(l)).collect()),
        )
    }
}
fn quoted(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => o.extend(['\\', c]),
            c if c < ' ' => _ = write!(o, "\\u{:04x}", c as u32),
            c => o.push(c),
        }
    }
    o + "\""
}

#[cfg(test)]
mod tests {
    #[test]
    fn json_text() {
        assert_eq!(super::quoted("a \"b\"\\\n여름"), "\"a \\\"b\\\"\\\\\\u000a여름\"");
    }
}
