// SPDX-License-Identifier: GPL-3.0-only
//! First registration. The page never owns a socket or a stored invitation.
use super::*;
use ft_link::{SetupPhase, SetupRequest, SetupView};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Scan,
    Sd,
    Choose(Ipv4Addr),
    Pad(usize),
    Retry,
    Back,
}
use Action::*;

pub(super) const QR: Rect = Rect::new(16., 156., 64., 36.);
pub(super) const SD: Rect = Rect::new(94., 156., 64., 36.);
pub(super) const MAIN: Rect = Rect::new(184., 156., 120., 36.);
pub(super) const CANCEL: Rect = Rect::new(100., 156., 120., 36.);
pub(super) fn cell(n: usize) -> Rect {
    Rect::new(23. + 139. * (n % 2) as f32, 39. + 35. * (n / 2) as f32, 135., 32.)
}

pub(super) const PAD: [&str; 12] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "X  <", "0", "OK"];
pub(super) fn pad(i: usize) -> Rect {
    Rect::new(23. + 94. * (i % 3) as f32, 42. + 39. * (i / 3) as f32, 86., 35.)
}

#[derive(Default)]
pub(super) struct Code {
    pub(super) focus: usize,
    pub(super) digits: [u8; 6],
    pub(super) len: usize,
    pub(super) errors: u8,
}

impl Code {
    fn navigate(&mut self, k: Keys) -> bool {
        let i = self.focus;
        self.focus = if k.has(Keys::LEFT) {
            i / 3 * 3 + (i + 2) % 3
        } else if k.has(Keys::RIGHT) {
            i / 3 * 3 + (i + 1) % 3
        } else if k.has(Keys::UP) {
            (i + 9) % 12
        } else if k.has(Keys::DOWN) {
            (i + 3) % 12
        } else {
            return false;
        };
        true
    }
    // Only an explicit OK after six digits can signal the worker. Zero
    // is a valid code, so zero-filled slots must never count as input.
    fn edit(&mut self, i: usize) -> Option<u32> {
        if i == 11 && self.len != 6 {
            return None;
        }
        self.focus = i;
        match i {
            9 => {
                self.len = self.len.saturating_sub(1);
                self.digits[self.len] = 0;
            }
            11 if self.len == 6 => {
                let value = self.digits.iter().fold(0, |n, d| n * 10 + u32::from(*d));
                self.digits.fill(0);
                self.len = 0;
                self.focus = 0;
                return Some(value);
            }
            0..=8 | 10 if self.len < 6 => {
                self.digits[self.len] = if i == 10 { 0 } else { i as u8 + 1 };
                self.len += 1;
                if self.len == 6 {
                    self.focus = 11;
                }
            }
            _ => {}
        }
        None
    }
}

#[derive(Default)]
pub(super) struct Controls {
    pub(super) code: Code,
    pub(super) press: kit::Press<Action>,
    pub(super) selected: Option<Ipv4Addr>,
    sent_until: u64,
}
impl Controls {
    /// The pen can preview a different computer before it is lifted.
    /// Never rely on the label as an identity, including during a refresh.
    pub(super) fn focus(&self, view: &SetupView) -> Option<Ipv4Addr> {
        view.peers.iter().copied().find(|&ip| self.press.feel(Choose(ip)).down).or(self.selected)
    }
    pub(super) fn changed(&mut self, state: &State) {
        self.press.forget();
        self.code = Code::default();
        let Some(view) = &state.setup else {
            *self = Self::default();
            return;
        };
        if view.phase != SetupPhase::Searching || !self.selected.is_some_and(|ip| view.peers.contains(&ip)) {
            // An advertisement can expire in the time between choosing it
            // and the worker taking the command. Never choose its replacement.
            self.sent_until = 0;
        }
        self.selected = self.selected.filter(|ip| view.peers.contains(ip)).or_else(|| view.peers.first().copied());
    }
    pub(super) fn browsing(&self, state: &State, view: &SetupView) -> bool {
        state.phase == Phase::Ended || (!view.qr && self.sent_until == 0 && view.phase == SetupPhase::Searching)
    }
    pub(super) fn entering(&self, state: &State, view: &SetupView) -> bool {
        state.phase != Phase::Ended && !view.qr && self.sent_until == 0
            && matches!(view.phase, SetupPhase::Compare(0..=999_999))
    }
    pub(super) fn primary(&self, state: &State, view: &SetupView) -> Option<Action> {
        if state.phase == Phase::Ended {
            return Some(Retry);
        }
        match view.phase {
            SetupPhase::Saving => None,
            _ if self.entering(state, view) => Some(Pad(self.code.focus)),
            SetupPhase::Searching if self.browsing(state, view) => Some(self.selected.map_or(Back, Choose)),
            _ => Some(Back),
        }
    }
    fn navigate(&mut self, view: &SetupView, k: Keys) -> bool {
        let n = view.peers.len();
        if n < 2 {
            return false;
        }
        let j = view.peers.iter().position(|&ip| Some(ip) == self.selected).unwrap_or(0);
        let to = if k.has(Keys::LEFT) {
            (j + n - 1) % n
        } else if k.has(Keys::RIGHT) {
            (j + 1) % n
        } else if k.has(Keys::UP | Keys::DOWN) {
            let rows = n.div_ceil(2);
            let step = if k.has(Keys::UP) { rows - 1 } else { 1 };
            let row = (j / 2 + step) % rows;
            if rows == 1 {
                1 - j
            } else {
                (row * 2 + j % 2).min(n - 1)
            }
        } else {
            return false;
        };
        self.selected = Some(view.peers[to]);
        self.press.forget();
        j != to
    }
}

impl Page {
    pub(super) fn enroll(&mut self, request: SetupRequest, out: &mut Vec<Intent>) {
        self.close(out);
        let (ui, mut worker) = cable();
        let peer = match &request {
            SetupRequest::Search => Ipv4Addr::UNSPECIFIED,
            SetupRequest::Qr(ticket) => ticket.ip(),
        };
        let setup = SetupView { qr: !peer.is_unspecified(), ..SetupView::default() };
        // Set this before queuing the job so even early Wi-Fi or card
        // failures can offer Retry, QR and the old SD instructions.
        ui.cable.enrolling(Ipv4Addr::UNSPECIFIED, peer, &setup);
        self.state =
            State { phase: Phase::Discovery, peer, setup: Some(setup), stop: Stop::Waiting, ..State::default() };
        self.timeout = 0;
        self.again = false;
        self.desk = Some(ui);
        worker.setup = Some(request);
        out.push(Intent::Work(Work::new(Start(Some(worker)))));
    }
    pub(super) fn scan_invitation(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some(reader) = self.reader.as_mut() else { return false };
        let request = match reader.step(m, i, out) {
            scanner::Event::Waiting => return reader.dirty(),
            scanner::Event::Cancel => SetupRequest::Search,
            scanner::Event::Read(ticket) => SetupRequest::Qr(ticket),
        };
        self.hand.ignore(i.now);
        self.enroll(request, out);
        true
    }
    pub(super) fn pair_step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some(view) = &self.state.setup else { return false };
        let mut dirty = self.bar.step(m, &self.hand, out);
        // A disappearance and a fresh offer can occur between two draws.
        // Re-enable explicit selection if the worker stayed in discovery.
        if view.phase == SetupPhase::Searching && self.pairing.sent_until != 0 && i.now >= self.pairing.sent_until {
            self.pairing.sent_until = 0;
            self.pairing.press.forget();
            if i.any() {
                self.hand.ignore(i.now);
            }
            dirty = true;
        }
        let browse = self.pairing.browsing(&self.state, view);
        let list = browse && self.state.phase != Phase::Ended;
        if list && self.pairing.navigate(view, self.hand.keys.again) {
            self.noise.make(m, i, out, kit::Sound::Rubber);
            dirty = true;
        }
        let entering = self.pairing.entering(&self.state, view);
        if entering && self.pairing.code.navigate(self.hand.keys.again) {
            self.pairing.press.forget();
            self.noise.make(m, i, out, kit::Sound::Rubber);
            dirty = true;
        }
        let primary = self.pairing.primary(&self.state, view);
        let mut finger = self.hand.finger;
        finger.ms = finger.ms.min(kit::LONG - 1);
        let hit = self.pairing.press.step(&finger, |(x, y)| {
            if browse && QR.has(x, y) {
                Some(Scan)
            } else if browse && SD.has(x, y) {
                Some(Sd)
            } else if browse && MAIN.has(x, y) {
                primary
            } else if list {
                view.peers.iter().take(6).enumerate().find(|(j, _)| cell(*j).has(x, y)).map(|(_, ip)| Choose(*ip))
            } else if entering {
                (0..PAD.len()).find(|&j| pad(j).has(x, y)).map(Pad)
            } else if !browse && primary == Some(Back) && CANCEL.has(x, y) {
                Some(Back)
            } else {
                None
            }
        });
        let k = self.hand.keys.down;
        let key = if primary.is_some() && (self.bar.back || k.has(Keys::B)) {
            Some(Back)
        } else if entering && k.has(Keys::X) {
            Some(Pad(9))
        } else if entering && k.has(Keys::START) {
            Some(Pad(11))
        } else if browse && k.has(Keys::X) {
            Some(Scan)
        } else if browse && k.has(Keys::Y) {
            Some(Sd)
        } else if k.has(Keys::A) && primary != Some(Back) {
            primary
        } else {
            None
        };
        if key.is_some() || matches!(hit, kit::Did::Down(_)) {
            self.noise.make(m, i, out, kit::Sound::Rubber);
        }
        dirty |= self.pairing.press.moves(m.dt);
        let action = if let Some(key) = key {
            self.pairing.press.forget();
            key
        } else if let kit::Did::Tap(t) = hit {
            t
        } else {
            return dirty;
        };
        match action {
            Scan => {
                self.close(out);
                self.reader = Some(scanner::Scanner::default());
            }
            Sd => {
                self.close(out);
                self.sd_guide = true;
                self.again = false;
                self.state = State { stop: Stop::End(End::Unpaired), ..State::default() };
            }
            Choose(ip) => {
                if self.desk.as_ref().is_some_and(|d| d.cable.choose(ip)) {
                    self.pairing.selected = Some(ip);
                    self.pairing.sent_until = i.now.saturating_add(2000);
                }
            }
            Pad(index) => {
                if let (SetupPhase::Compare(expected), true) = (view.phase, entering) {
                    if let Some(value) = self.pairing.code.edit(index) {
                        if value != expected {
                            self.pairing.code.errors += 1;
                            if self.pairing.code.errors >= 3 {
                                self.enroll(SetupRequest::Search, out);
                            }
                        } else if self.desk.as_ref().is_some_and(|d| d.cable.confirm(value)) {
                            self.pairing.sent_until = u64::MAX;
                        }
                    }
                }
            }
            Retry => {
                // A worker may have written the card just before losing the
                // link. Check again before asking to register a different PC.
                self.close(out);
                self.begun = false;
                self.again = false;
            }
            Back if browse => {
                self.close(out);
                self.back = true;
            }
            Back => self.enroll(SetupRequest::Search, out),
        }
        if i.any() {
            self.hand.ignore(i.now);
        }
        true
    }
}
