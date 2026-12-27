// SPDX-License-Identifier: GPL-3.0-only
//! What happened, and which laws were broken by it.
use crate::sim::{Ns, Who, MS, SEC};
use std::collections::{BTreeMap, VecDeque};
use std::fmt::{self, Display};

/// What must never happen (see docs/ARCHITECTURE.md and the lid tests in ft-shell)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Law {
    /// A thread of the player gave up
    Panic,
    /// The output wanted a piece and there was none
    Gap,
    /// The music stopped although nobody wanted that
    Silence,
    /// Frames missing or too many between two songs that belong together, or in the middle of one
    Joint,
    /// Sound from the speakers with the lid closed
    Speaker,
    /// Music began although nobody touched anything after a plug, the lid or waking up
    ByItself,
    /// HOME had to wait longer than 50 ms, or something was still held; with it, asleep or closed the microphone or a camera
    /// was still open
    Home,
    /// The main thread touched the card
    MainCard,
    /// A finger or a button got no answer within 50 ms
    Late,
    /// Drawn although nothing had changed, or changed and not drawn
    Drawn,
    /// Words for the picture chip that would stop it, or that nobody has seen a console take (only with --features chip)
    Chip,
    /// More memory than the console has
    Memory,
    /// The voice asked for memory
    VoiceMemory,
    /// Written to the card with less than 8 s of music in hand
    Early,
    /// Written outside of the player's own folder without the owner having changed a list or a file
    Owner,
    /// Another song or place on the screens than in the ear
    Place,
    /// Slept while music played through headphones, or stayed awake for nothing
    Sleep,
    /// Not the same after a restart: settings, song, place, queue or stars
    Lost,
    /// Something a script expected did not happen
    Expect,
}
impl Law {
    pub const ALL: [Law; 19] = [
        Law::Panic,
        Law::Gap,
        Law::Silence,
        Law::Joint,
        Law::Speaker,
        Law::ByItself,
        Law::Home,
        Law::MainCard,
        Law::Late,
        Law::Drawn,
        Law::Chip,
        Law::Memory,
        Law::VoiceMemory,
        Law::Early,
        Law::Owner,
        Law::Place,
        Law::Sleep,
        Law::Lost,
        Law::Expect,
    ];
}
impl Display for Law {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
pub fn who(w: Who) -> &'static str {
    match w {
        Who::Voice => "voice",
        Who::Feeder => "feeder",
        Who::Main => "main",
        Who::Cook => "cook",
        Who::Worker => "worker",
        Who::Output => "output",
        Who::Hand => "hand",
    }
}
#[derive(Clone, Debug)]
pub struct Line {
    pub at: Ns,
    pub who: Who,
    pub text: String,
}
impl Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} {:<7}{}", time(self.at), who(self.who), self.text)
    }
}
/// `1:02:03.456`
pub fn time(t: Ns) -> String {
    let (s, ms) = (t / SEC, t % SEC / MS);
    format!("{}:{:02}:{:02}.{ms:03}", s / 3600, s / 60 % 60, s % 60)
}
#[derive(Clone, Debug)]
pub struct Broken {
    pub at: Ns,
    pub law: Law,
    pub text: String,
}

pub struct Trace {
    pub lines: VecDeque<Line>,
    keep: usize,
    /// The first ones of each law, and how many there were
    pub broken: Vec<Broken>,
    pub counts: BTreeMap<Law, u32>,
}
impl Trace {
    pub fn new(keep: usize) -> Self {
        Trace { lines: VecDeque::new(), keep, broken: vec![], counts: BTreeMap::new() }
    }
    pub fn say(&mut self, at: Ns, who: Who, text: String) {
        if self.lines.len() >= self.keep {
            self.lines.pop_front();
        }
        self.lines.push_back(Line { at, who, text });
    }
    /// True for the first time of this law.
    pub fn broke(&mut self, at: Ns, who: Who, law: Law, text: String) -> bool {
        self.say(at, who, format!("** {law}: {text}"));
        let n = self.counts.entry(law).or_default();
        *n += 1;
        if *n <= 5 {
            self.broken.push(Broken { at, law, text });
        }
        *n == 1
    }
}
