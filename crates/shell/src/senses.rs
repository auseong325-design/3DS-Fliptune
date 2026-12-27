// SPDX-License-Identifier: GPL-3.0-only
//! Microphone and cameras: when they are open, and what they have heard and seen. The console takes both away with HOME, sleep
//! and a closed lid, and gets nothing back from a page; they open again by themselves as long as the page wants them.
use alloc::{boxed::Box, vec::Vec};
use ft_base::sync::{fifo, Rx, Tx};
use ft_draw::Upload;
use ft_view::model::{Eye, Seeing, Shoot, Shot, EAR_RATE};

/// Belongs to the main thread, like the camera below: an answer is there at once.
pub trait Microphone {
    fn start(&mut self, now: u64) -> Result<(), i32>;
    fn poll(&mut self, now: u64, into: &mut Samples) -> Result<(), i32>;
    fn stop(&mut self);
}

const BLOCK: usize = 128;
enum Capture {
    Waiting,
    Receiving,
    Interrupted,
}
pub struct Samples {
    tx: Tx<[i16; BLOCK]>,
    rx: Rx<[i16; BLOCK]>,
    tail: [i16; BLOCK],
    n: usize,
    lost: u32,
    capture: Capture,
}
impl Default for Samples {
    fn default() -> Self {
        let (tx, rx) = fifo((2 * EAR_RATE as usize).div_ceil(BLOCK));
        Self { tx, rx, tail: [0; BLOCK], n: 0, lost: 0, capture: Capture::Waiting }
    }
}
impl Samples {
    pub fn missed(&mut self, count: u32) {
        self.lost = self.lost.saturating_add(count);
    }
    fn interrupt(&mut self) {
        // A failed start can still be retried. Once samples arrived, even silence is part of a take.
        if matches!(self.capture, Capture::Receiving) {
            self.capture = Capture::Interrupted;
        }
    }
    pub fn push(&mut self, mut data: &[i16]) {
        if matches!(self.capture, Capture::Interrupted) {
            // The recorder writes the tail before it stops. Never append a restarted stream to it.
            self.missed(data.len() as u32);
            return;
        }
        if !data.is_empty() {
            self.capture = Capture::Receiving;
        }
        while !data.is_empty() {
            let n = data.len().min(BLOCK - self.n);
            self.tail[self.n..self.n + n].copy_from_slice(&data[..n]);
            self.n += n;
            data = &data[n..];
            if self.n == BLOCK {
                if self.tx.is_full() {
                    self.rx.take();
                    self.missed(BLOCK as u32);
                }
                let _ = self.tx.put(self.tail);
                self.n = 0;
            }
        }
    }
    /// Returns the number of samples lost. After a restart, only a lower bound is known.
    pub fn take(&mut self, out: &mut Vec<i16>) -> u32 {
        while let Some(b) = self.rx.take() {
            if out.try_reserve(BLOCK).is_ok() {
                out.extend_from_slice(&b);
            } else {
                self.missed(BLOCK as u32);
            }
        }
        if out.try_reserve(self.n).is_ok() {
            out.extend_from_slice(&self.tail[..self.n]);
        } else {
            self.missed(self.n as u32);
        }
        self.n = 0;
        if matches!(self.capture, Capture::Interrupted) {
            self.capture = Capture::Waiting;
            self.lost = self.lost.max(1);
        }
        core::mem::take(&mut self.lost)
    }
}

pub trait Camera {
    /// Opening and closing go on in the background.
    /// Changing lenses cancels the previous order. A temporary loss of finder pictures does not.
    fn want(&mut self, eye: Eye);
    /// As `Eye::Off`, but everything has been given back when it returns. A photograph that was finished and not fetched yet.
    fn close(&mut self) -> Option<Shot>;
    fn seeing(&mut self) -> Seeing;
    fn shoot(&mut self, what: Shoot);
    /// What was taken last, once
    fn shot(&mut self) -> Option<Shot>;
    /// The pictures for `Tex::EYE`, where they do not go to the chip by themselves
    fn uploads(&mut self, _out: &mut Vec<Upload>) {}
}
#[derive(Default)]
pub(crate) struct Sight {
    wanted: Eye,
    open: Eye,
    camera: Option<Box<dyn Camera>>,
    pub seeing: Seeing,
    shot: Option<Shot>,
    /// Asked for, and not there yet
    waits: Option<Shoot>,
    asked: bool,
}
impl Sight {
    pub fn want(&mut self, eye: Eye) {
        self.wanted = eye;
        if eye == Eye::Off {
            let on = self.on();
            if let (Some(c), true) = (&mut self.camera, on) {
                c.want(eye);
            }
            (self.open, self.asked, self.seeing) = (eye, false, Seeing::Off);
            (self.shot, self.waits) = (None, None);
        }
    }
    pub fn on(&self) -> bool {
        self.open != Eye::Off
    }
    pub fn shoot(&mut self, what: Shoot) {
        // the first one goes on; a finger that comes twice wants one picture
        if self.waits.is_none() && self.wanted != Eye::Off {
            (self.waits, self.shot) = (Some(what), None);
        }
    }
    pub fn shot(&mut self) -> Option<Shot> {
        self.shot.take()
    }
    /// The console wants them back, or nobody can see them. A photograph on its way is taken again afterwards, a finished one
    /// stays.
    pub fn close(&mut self) {
        let last = self.camera.as_mut().and_then(|c| c.close());
        if let (Some(_), Some(shot @ (Shot::Grey(_) | Shot::Picture { .. }))) = (self.waits, last) {
            (self.shot, self.waits) = (Some(shot), None);
        }
        (self.camera, self.open, self.asked) = (None, Eye::Off, false);
        self.seeing = if self.wanted == Eye::Off { Seeing::Off } else { Seeing::Opening };
    }
    /// Once for every frame. True: there is something new to be seen.
    pub fn frame(&mut self, make: impl FnOnce() -> Option<Box<dyn Camera>>, out: &mut Vec<Upload>) -> bool {
        if self.wanted == Eye::Off {
            return false;
        }
        if self.camera.is_none() {
            self.camera = make();
        }
        let Some(c) = &mut self.camera else {
            return core::mem::replace(&mut self.seeing, Seeing::Failed(-1)) != Seeing::Failed(-1);
        };
        if self.open != self.wanted {
            self.open = self.wanted;
            c.want(self.open);
            self.asked = false;
        }
        let (was, seeing) = (self.seeing, c.seeing());
        self.seeing = seeing;
        // asked for only when there is something to be seen, and asked again when the camera was away meanwhile
        if let (Some(what), Seeing::Yes(_)) = (self.waits, seeing) {
            if !core::mem::replace(&mut self.asked, true) {
                c.shoot(what);
            }
        }
        if let Some(shot) = c.shot() {
            (self.shot, self.waits, self.asked) = (Some(shot), None, false);
        }
        c.uploads(out);
        was != seeing || self.shot.is_some()
    }
}
impl Drop for Sight {
    fn drop(&mut self) {
        self.want(Eye::Off);
    }
}

#[derive(Default)]
pub(crate) struct Ear {
    pub wanted: bool,
    mic: Option<Box<dyn Microphone>>,
    samples: Option<Samples>,
    retry: u64,
}
impl Ear {
    pub fn take(&mut self, out: &mut Vec<i16>) -> u32 {
        self.samples.as_mut().map_or(0, |s| s.take(out))
    }
    pub fn close(&mut self) {
        if let Some(mut mic) = self.mic.take() {
            mic.stop();
        }
        self.samples = None;
        self.retry = 0;
    }
    pub fn frame(&mut self, now: u64, on: bool, open: impl FnOnce() -> Option<Box<dyn Microphone>>) -> Result<(), i32> {
        if !on {
            self.close();
            return Ok(());
        }
        if now < self.retry {
            return Ok(());
        }
        if self.mic.is_none() {
            self.retry = now + 1000;
            let mut mic = open().ok_or(-1)?;
            mic.start(now)?;
            self.mic = Some(mic);
            self.retry = 0;
        }
        if let Some(mic) = self.mic.as_mut() {
            let samples = self.samples.get_or_insert_with(Samples::default);
            if let Err(e) = mic.poll(now, samples) {
                samples.interrupt();
                mic.stop();
                self.mic = None;
                self.retry = now + 500;
                return Err(e);
            }
        }
        Ok(())
    }
}
impl Drop for Ear {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::rc::Rc;
    use core::cell::Cell;
    /// Opens after three looks. How many are open, and shots asked for
    struct Lens(Rc<Cell<(i32, u32)>>, u32, bool);
    impl Camera for Lens {
        fn want(&mut self, eye: Eye) {
            let (n, shots) = self.0.get();
            let (is, was) = ((eye != Eye::Off) as i32, (self.1 > 0) as i32);
            self.0.set((n + is - was, shots));
            self.1 = is as u32;
        }
        fn close(&mut self) -> Option<Shot> {
            self.want(Eye::Off);
            core::mem::take(&mut self.2).then(|| Shot::Grey(Vec::new()))
        }
        fn seeing(&mut self) -> Seeing {
            self.1 += 1;
            if self.1 < 4 {
                Seeing::Opening
            } else {
                Seeing::Yes(self.1)
            }
        }
        fn shoot(&mut self, _: Shoot) {
            let (n, shots) = self.0.get();
            self.0.set((n, shots + 1));
            self.2 = true;
        }
        fn shot(&mut self) -> Option<Shot> {
            core::mem::take(&mut self.2).then_some(Shot::Failed(1))
        }
    }
    #[test]
    fn a_photograph_waits_for_the_camera_and_is_taken_once() {
        let said = Rc::new(Cell::new((0, 0)));
        let make = || Some(Box::new(Lens(said.clone(), 0, false)) as Box<dyn Camera>);
        let (mut s, mut out) = (Sight::default(), Vec::new());
        assert!(!s.frame(make, &mut out) && s.camera.is_none());
        for i in 1..=1_000 {
            s.want(if i % 2 == 0 { Eye::Both } else { Eye::Inner });
            s.shoot(Shoot::Grey);
            s.shoot(Shoot::Picture);
            s.frame(make, &mut out);
            assert_eq!((s.seeing, said.get()), (Seeing::Opening, (1, i - 1)));
            // HOME, and back
            s.close();
            assert_eq!((s.seeing, said.get().0), (Seeing::Opening, 0));
            while s.shot.is_none() {
                assert!(s.shot().is_none());
                s.frame(make, &mut out);
            }
            assert_eq!((s.shot(), s.shot()), (Some(Shot::Failed(1)), None));
            s.frame(make, &mut out);
            assert_eq!(said.get(), (1, i));
            s.want(Eye::Off);
            assert_eq!((s.seeing, said.get().0), (Seeing::Off, 0));
        }
        s.close();
        assert!(!s.frame(|| None, &mut out));
        s.want(Eye::Outer);
        assert!(s.frame(|| None, &mut out) && s.seeing == Seeing::Failed(-1));
    }
    #[test]
    fn home_right_after_a_photograph_keeps_it() {
        let said = Rc::new(Cell::new((0, 0)));
        let make = || Some(Box::new(Lens(said.clone(), 0, false)) as Box<dyn Camera>);
        let (mut s, mut out) = (Sight::default(), Vec::new());
        s.want(Eye::Both);
        for _ in 0..4 {
            s.frame(make, &mut out);
        }
        // finished between two frames, and HOME comes before the second one
        s.shoot(Shoot::Grey);
        s.camera.as_mut().unwrap().shoot(Shoot::Grey);
        s.close();
        assert!(s.frame(make, &mut out) && s.seeing == Seeing::Opening);
        assert_eq!((s.shot(), s.shot()), (Some(Shot::Grey(Vec::new())), None));
        for _ in 0..9 {
            s.frame(make, &mut out);
        }
        assert_eq!((s.shot(), said.get()), (None, (1, 1)), "taken once");
        // nobody waits for this one any more
        s.camera.as_mut().unwrap().shoot(Shoot::Grey);
        s.close();
        assert!(s.shot().is_none());
        s.want(Eye::Off);
    }
    /// The finder can restart while an order is still in the camera thread.
    struct SlowShot {
        ready: Rc<Cell<bool>>,
        orders: Rc<Cell<u32>>,
        pending: bool,
    }
    impl Camera for SlowShot {
        fn want(&mut self, _: Eye) {
            self.pending = false;
        }
        fn close(&mut self) -> Option<Shot> {
            None
        }
        fn seeing(&mut self) -> Seeing {
            if self.ready.get() {
                Seeing::Yes(1)
            } else {
                Seeing::Opening
            }
        }
        fn shoot(&mut self, _: Shoot) {
            self.orders.set(self.orders.get() + 1);
            self.pending = true;
            self.ready.set(false);
        }
        fn shot(&mut self) -> Option<Shot> {
            (self.ready.get() && core::mem::take(&mut self.pending)).then(|| Shot::Grey(Vec::new()))
        }
    }
    fn pending_shot(switch: bool) {
        let ready = Rc::new(Cell::new(true));
        let orders = Rc::new(Cell::new(0));
        let mut s = Sight::default();
        s.want(Eye::Outer);
        let mut out = Vec::new();
        s.frame(|| Some(Box::new(SlowShot { ready: ready.clone(), orders: orders.clone(), pending: false })), &mut out);
        s.shoot(Shoot::Grey);
        s.frame(|| None, &mut out);
        assert_eq!((orders.get(), s.shot()), (1, None));
        if switch {
            // The new lens is ready before the first poll. Switching cancels the old order.
            s.want(Eye::Inner);
        } else {
            // A temporary loss of finder pictures does not cancel the order.
            s.frame(|| None, &mut out);
        }
        for _ in 0..2 {
            ready.set(true);
            s.frame(|| None, &mut out);
        }
        assert_eq!(orders.get(), if switch { 2 } else { 1 });
        assert_eq!((s.shot(), s.shot()), (Some(Shot::Grey(Vec::new())), None));
    }
    #[test]
    fn a_finder_restart_keeps_the_pending_order() {
        pending_shot(false);
    }
    #[test]
    fn an_immediate_lens_switch_replaces_the_cancelled_order() {
        pending_shot(true);
    }
    struct Fake(Rc<Cell<i32>>);
    impl Microphone for Fake {
        fn start(&mut self, _: u64) -> Result<(), i32> {
            self.0.set(self.0.get() + 1);
            Ok(())
        }
        fn poll(&mut self, now: u64, into: &mut Samples) -> Result<(), i32> {
            if now == 1 {
                return Err(-3);
            }
            into.push(&[now as i16]);
            Ok(())
        }
        fn stop(&mut self) {
            self.0.set(self.0.get() - 1);
        }
    }
    #[test]
    fn a_mic_break_keeps_the_whole_tail_and_known_losses() {
        let data = [-3; BLOCK + 7];
        let mut samples = Samples::default();
        samples.push(&data);
        samples.missed(9);
        samples.interrupt();
        samples.interrupt();
        let mut v = Vec::new();
        assert_eq!(samples.take(&mut v), 9);
        assert_eq!(v, data);
        v.clear();
        assert_eq!(samples.take(&mut v), 0);
        assert!(v.is_empty());
    }
    #[test]
    fn a_mic_that_has_not_started_can_retry_without_a_gap() {
        let live = Rc::new(Cell::new(0));
        let open = || Some(Box::new(Fake(live.clone())) as Box<dyn Microphone>);
        let mut ear = Ear::default();
        let mut v = Vec::new();
        assert_eq!(ear.frame(1, true, open), Err(-3));
        assert_eq!(ear.take(&mut v), 0);
        ear.frame(501, true, open).unwrap();
        assert_eq!(ear.take(&mut v), 0);
        assert_eq!(v, [501]);
    }
    #[test]
    fn a_mic_restart_reports_the_break_even_after_a_read() {
        let live = Rc::new(Cell::new(0));
        let open = || Some(Box::new(Fake(live.clone())) as Box<dyn Microphone>);
        let mut ear = Ear::default();
        let mut v = Vec::new();
        ear.frame(0, true, open).unwrap();
        assert_eq!(ear.take(&mut v), 0);
        assert_eq!(v, [0]); // even a quiet sample belongs to the recording
        assert_eq!(ear.frame(1, true, open), Err(-3));
        assert!(ear.take(&mut v) > 0);
        assert_eq!(ear.take(&mut v), 0);
        ear.frame(500, true, open).unwrap();
        assert_eq!(live.get(), 0);
        ear.frame(501, true, open).unwrap();
        v.clear();
        assert_eq!(ear.take(&mut v), 0);
        assert_eq!(v, [501]);
    }
    #[test]
    fn a_late_reader_cannot_splice_two_recordings() {
        let live = Rc::new(Cell::new(0));
        let open = || Some(Box::new(Fake(live.clone())) as Box<dyn Microphone>);
        let mut ear = Ear::default();
        ear.frame(0, true, open).unwrap();
        assert_eq!(ear.frame(1, true, open), Err(-3));
        ear.frame(501, true, open).unwrap();
        let mut v = Vec::new();
        let lost = ear.take(&mut v);
        assert_eq!(v, [0]);
        assert!(lost > 0);
        ear.frame(520, true, open).unwrap();
        v.clear();
        assert_eq!(ear.take(&mut v), 0);
        assert_eq!(v, [520]);
    }
    #[test]
    fn restart_and_home() {
        let live = Rc::new(Cell::new(0));
        let open = || Some(Box::new(Fake(live.clone())) as Box<dyn Microphone>);
        let mut ear = Ear::default();
        for _ in 0..1000 {
            ear.frame(0, true, open).unwrap();
            assert_eq!(ear.frame(1, true, open), Err(-3));
            assert_eq!(live.get(), 0);
            ear.frame(501, true, open).unwrap();
            assert_eq!(live.get(), 1);
            ear.close();
            assert_eq!(live.get(), 0);
            let mut v = Vec::new();
            assert_eq!(ear.take(&mut v), 0);
            assert!(v.is_empty());
        }
    }
    #[test]
    fn late_reader_keeps_recent_samples() {
        let mut r = Samples::default();
        let input: Vec<_> = (0..70003).map(|i| i as i16).collect();
        let mut v = vec![9];
        let n = 2 * EAR_RATE as usize;
        for chunk in input[..n].chunks(273) {
            r.push(chunk);
        }
        assert_eq!(r.take(&mut v), 0);
        assert_eq!(&v[1..], &input[..n]);
        v.clear();
        r.push(&input);
        let lost = r.take(&mut v);
        assert!(lost > 0);
        assert_eq!(v, input[lost as usize..]);
        assert_eq!(r.take(&mut v), 0);
    }
}
