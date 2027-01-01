// SPDX-License-Identifier: MIT
//! From the card to the ear. Four parts, each with a thread of its own, that meet only in queues without locks:
//!
//!   Control (main thread) ── wishes ──▶ Feeder (reads the card) ── packets ──▶ Cook (decodes, changes the rate)
//!        ▲                                                                       │ sound, about a second of it
//!        └────────────────────── events, clock ◀── Voice (volume, equalizer, 16 bits) ◀┘ ──▶ the output of the console
//!
//! Rules that hold everywhere: `Voice::fill` never allocates, never waits, never fails and always fills the whole buffer.
//! Nothing old is heard after a jump: every packet and every piece of sound carries the number of the wish it belongs to.
//! The parts are plain state machines, so a PC can run them in made-up time (`tools/desk`).
#![cfg_attr(not(test), no_std)]
extern crate alloc;
use alloc::{boxed::Box, sync::Arc, vec::Vec};
use core::sync::atomic::Ordering::Relaxed;
use ft_base::{sync::fifo, Error, Res};
use ft_dsp::{loud::Loudness, Rate};
use ft_media::{Demux, Stream};

/// Frames of sound in a packet that is decoded at once
const LONGEST: u32 = 1 << 17;

mod control;
mod cook;
mod feeder;
mod mixer;
mod packed;
mod shared;
mod sound;
mod speech;
#[cfg(test)]
mod tests;
mod voice;

pub use control::Control;
pub use cook::Cook;
pub use feeder::Feeder;
pub use speech::Speech;
pub use voice::Voice;

/// What to play, for parts that know nothing of libraries.
#[derive(Clone, Debug)]
pub struct Track {
    /// The caller's own number, comes back in events
    pub id: u32,
    pub path: Arc<str>,
    /// Only a piece of the file (one song out of an album in one file), in 1/75 of a second as CUE sheets count
    pub part: Option<(u32, Option<u32>)>,
    /// Loudness correction, 1.0 = as it is
    pub gain: f32,
    /// Find out how loud it is (`Event::Loud`), if it is played from beginning to end. An old console pays about 2 % of its time.
    pub measure: bool,
}

pub trait Opener: Send {
    fn open(&mut self, t: &Track) -> Res<Box<dyn Demux>>;
    /// Comes before everything else: for songs that take long to open.
    fn heed(&mut self, _: Patience) {}
    /// No song is meant any more. What was kept for the next one can go.
    fn forget(&mut self) {}
}
/// Is the song that is being opened, or sought in, still wanted? A packed one may take a minute.
#[derive(Clone)]
pub struct Patience(Arc<shared::Shared>);
impl Patience {
    /// Called from Cook, even while Feeder is already looking at the next song.
    pub fn decoder_cancelled(&self) -> bool {
        let turn = self.0.decoding.load(Relaxed);
        turn != 0 && self.0.dead(turn)
    }
    /// So much of a hundred is done, if that is worth telling. False: somebody has wished for something else; `Error::Stopped`
    /// is the answer then.
    pub fn tell(&self, part: Option<u8>) -> bool {
        let turn = self.0.opening.load(Relaxed);
        if turn == 0 {
            return true;
        }
        if let Some(part) = part {
            self.0.opened.store(part as u32, Relaxed);
        }
        !self.0.dead(turn)
    }
}
/// Turns packets into sound. Lives in the thread of `Cook`.
pub trait Decoder: Send {
    /// One whole packet; `out` has room for `Stream::packet_frames`, or for `piece` frames. Pairs of left and right, 32 bit, full
    /// scale at the top. An error means this packet is lost, not the song.
    fn decode(&mut self, packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize>;
    /// The sound of one packet comes in pieces of at most so many frames, to be fetched with `more`.
    fn piece(&self) -> Option<u32> {
        None
    }
    /// The next piece of the packet, 0 behind the last one
    fn more(&mut self, _out: &mut [[i32; 2]]) -> Res<usize> {
        Ok(0)
    }
    /// Behind the last packet of the file: what the decoder has held back. Asked until 0.
    fn end(&mut self, _out: &mut [[i32; 2]]) -> Res<usize> {
        Ok(0)
    }
    /// False: a jump of computed music is on its way, which can take seconds. To be asked again, before `decode`.
    fn ready(&mut self, _packet: &[u8]) -> Res<bool> {
        Ok(true)
    }
    /// How far it has got when `ready` said false, in frames of the song
    fn reached(&self) -> u64 {
        0
    }
    /// Known for certain after the first packet
    fn rate(&self) -> u32;
    /// Computed music learns its length only when it is opened here.
    fn frames(&self) -> Option<u64> {
        None
    }
    /// Reposition within the same open stream. The demuxer will still supply
    /// every preroll packet required before the target in stream frames.
    fn restart(&mut self, _target: u64) {
        self.flush();
    }
    /// Discard all history, including seek checkpoints.
    fn flush(&mut self);
}
pub trait Decoders: Send {
    fn make(&mut self, s: &Stream) -> Res<Box<dyn Decoder>>;
}
/// Wakes the thread of a part. Called from any thread, must not wait.
pub trait Wake: Send + Sync {
    fn feeder(&self);
    fn cook(&self);
    /// An event is waiting for `Control::poll`
    fn main(&self);
    /// The output has to run again, if it was resting because `Voice::fill` said false
    fn voice(&self) {}
}

#[derive(Clone, Debug)]
pub struct Config {
    /// Bytes read ahead of the decoder: 3 MB on an old 3DS, 10 MB on a New one. The card has been seen to stand still for 4.8 s.
    pub packed: usize,
    /// Finished sound kept ready
    pub ready_ms: u32,
    /// Enough to begin with; less means a faster start
    pub start_ms: u32,
    pub out: Rate,
}
pub struct Engine {
    pub control: Control,
    pub feeder: Feeder,
    pub cook: Cook,
    pub voice: Voice,
}
/// All memory is taken here, except what a song needs for itself when it is opened.
pub fn engine(c: &Config, o: Box<dyn Opener>, d: Box<dyn Decoders>, w: Arc<dyn Wake>) -> Res<Engine> {
    let sh = Arc::new(shared::Shared::new());
    let (packed_tx, packed_rx, packed) = packed::ring(c.packed)?;
    let (sound_tx, sound_rx, sound) = sound::ring(c.out.frames(c.ready_ms as u64) as usize)?;
    let (feeder_news, from_feeder) = fifo(64);
    let (cook_news, from_cook) = fifo(64);
    let (cues_tx, cues_rx) = fifo(16);
    let (old_tx, old_rx) = fifo(4);
    let (said_tx, said_rx) = fifo(4);
    // not more than half of the ring, because Cook rests when it is half full
    let start = (c.out.frames(c.start_ms as u64) as u32).clamp(sound_tx.cap() / 8, sound_tx.cap() / 2);
    Ok(Engine {
        control: Control::new(
            sh.clone(),
            w.clone(),
            [from_feeder, from_cook],
            packed,
            sound.clone(),
            c.out,
            cues_tx,
            old_rx,
            said_rx,
        ),
        feeder: Feeder::new(sh.clone(), w.clone(), o, packed_tx, feeder_news),
        cook: Cook::new(sh.clone(), w.clone(), d, packed_rx, sound_tx, start, cook_news, c.out),
        voice: Voice::new(sh, w, sound_rx, c.out, start, cues_rx, old_tx, said_tx),
    })
}

/// Which decoding path is actually active. A scan cannot predict every
/// companion file or the CPU budget of the console that reads its index.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AudioPath {
    #[default]
    Usual,
    Wv,
    Corrected,
    Xll,
    DtsCore,
    Dst,
    Lc3Hr,
}

/// What Feeder and Cook have to tell about a turn
pub(crate) enum News {
    /// Its length, and whether that is certain
    Length(u32, bool),
    Work(Option<u8>, bool, AudioPath),
    /// It is so many milliseconds further than Cook and Voice think
    Moved(i32),
    /// Nothing of it will be heard, known before its time comes
    Hopeless(Error),
    /// It breaks off there. To be told when the ear gets to it
    Breaks(Error, u32),
    Loud(Loudness),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// This song is what is heard from now on.
    Began { id: u32 },
    /// Its length turned out to be different from what `Now` said so far.
    Length { id: u32, ms: u32 },
    /// The last song is over and nothing follows.
    Finished { id: u32 },
    /// Cannot be played, or not beyond this point. If a next song is known it follows by itself.
    Failed { id: u32, why: Error, at_ms: u32 },
    /// How loud this song is, without the correction. Known shortly before its end.
    Loud { id: u32, is: Loudness },
    /// The sound ran dry and went on after `ms`.
    Dry { ms: u32 },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum State {
    /// Nothing loaded, or over
    #[default]
    Empty,
    /// On its way, nothing to hear yet
    Loading,
    Playing,
    Paused,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Now {
    pub state: State,
    pub id: u32,
    /// What the ear hears at this moment
    pub ms: u32,
    pub len_ms: u32,
    /// Seconds of music that would still play if the card stood still now, in milliseconds. Writing to the card needs plenty.
    pub safe_ms: u32,
    /// Computed music is on its way to `ms`, which can take a minute, and has got to this place.
    pub way: Option<u32>,
    /// The song is still being unpacked, and so much of a hundred is done.
    pub opened: Option<u8>,
    /// See `ft_media::Stream::work`
    pub work: Option<u8>,
    /// This program has loaded its banks. An empty packet queue is normal.
    pub resident: bool,
    pub audio: AudioPath,
}

/// Small sounds of buttons and toys, already at the rate of the output or not.
#[derive(Default)]
pub struct Bank {
    pub sounds: Vec<Sound>,
}
pub struct Sound {
    pub rate: u32,
    /// One value for each moment, both sides alike
    pub data: Vec<i16>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub sound: u16,
    pub gain: f32,
    /// -1 left, 1 right
    pub pan: f32,
    /// 1.0 = as recorded
    pub speed: f32,
}
