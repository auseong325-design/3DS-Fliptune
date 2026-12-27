// SPDX-License-Identifier: MIT
//! One sound track of a film as the engine wants a song. It reads the file for itself, apart from the pictures: so the sound is
//! read far ahead like every song, and whatever happens to the pictures, it goes on.
use super::*;
use alloc::boxed::Box;
use ft_media::{movie_frame, Demux, Stream};

/// Sound that begins so much earlier than it is wanted wakes the decoder up.
const EARLY: i64 = 60_000;
/// A jump in the times that no rounding explains: something is missing there.
const HOLE: i64 = 500_000;
/// No head of a frame needs more bytes than this.
const HEAD: usize = 12;
/// Values in one packet, at most
const MOST: usize = 4096;

/// How the bytes of the track become packets that the decoder takes
#[derive(Clone, Copy)]
enum Cut {
    /// They are packets already.
    Whole,
    /// Values, so many bytes for each moment. Some cameras write a second of them in one piece.
    Every(usize),
    /// ADPCM: the kind of Microsoft or that of IMA, and the bytes of a block
    Blocks(bool, usize),
    /// Pieces of so many bytes, and the frames that each of them becomes
    Even(usize, usize),
    /// Frames that say how long they are. AVI cuts them anywhere, phones put several into one packet.
    Frames(Audio),
}
enum Piece {
    /// So many bytes, and how many moments they are if somebody has to count them
    Take(usize, usize),
    Skip(usize),
    More,
}

pub struct Sound {
    film: Film<Box<dyn Source>>,
    stream: Stream,
    cut: Cut,
    /// The newest packet of the film, and what of all of them has not been handed out: `data` from `used` on
    packet: Vec<u8>,
    data: Vec<u8>,
    used: usize,
    /// Time of what stands there
    clock: i64,
    /// `packet` was read already while the place was searched
    next: Option<Packet>,
    /// A frame begins there for certain, not only something that looks like one.
    sure: bool,
}
impl Sound {
    /// `which`: 0 is the first sound track that can be played, 1 the second.
    pub fn open(src: Box<dyn Source>, name: &str, which: usize) -> Res<Box<dyn Demux>> {
        let mut film = Film::open(src, name)?;
        let (track, mut stream) = film.info.sounds().nth(which).ok_or(Error::Unsupported("sound of the film"))?;
        if film.info.tracks[track].lent {
            return ft_media::open(film.input.src, name);
        }
        film.want(1 << track);
        stream.guess = (film.info.duration.max(0) as u64).saturating_mul(stream.rate as u64) / 1_000_000;
        let track = &film.info.tracks[track];
        let cut = match (stream.codec, stream.pcm, track.blocks) {
            _ if track.own.as_ref().is_some_and(|s| s.block > 0) => {
                track.own.as_ref().map_or(Cut::Whole, |s| Cut::Even(s.block as usize, s.per as usize))
            }
            _ if track.own.is_some() => Cut::Whole,
            (_, _, Some((ms, n))) => Cut::Blocks(ms, n as usize),
            (_, Some(f), _) => Cut::Every(f.bytes as usize * f.channels as usize),
            (Audio::Mp3 | Audio::Ac3 | Audio::AmrNb | Audio::AmrWb, ..) => Cut::Frames(stream.codec),
            _ => Cut::Whole,
        };
        let (packet, data) = (Vec::new(), Vec::new());
        Ok(Box::new(Sound { film, stream, cut, packet, data, used: 0, clock: 0, next: None, sure: false }))
    }
    /// A little early: a place between two frames is no gap.
    fn at(&self, us: i64) -> u64 {
        let rate = self.stream.rate as u64;
        ((us.max(0) as u64).saturating_mul(rate) / 1_000_000).saturating_sub(rate / 500)
    }
    /// The next packet of the film behind what is left. False at the end.
    fn more(&mut self) -> Res<bool> {
        let p = match self.next.take() {
            Some(p) => p,
            None => match self.film.packet(&mut self.packet)? {
                Some(p) => p,
                None => return Ok(false),
            },
        };
        self.data.drain(..self.used);
        self.used = 0;
        if self.data.is_empty() || p.pts.abs_diff(self.clock) > HOLE as u64 {
            self.sure &= self.data.is_empty();
            self.clock = p.pts;
            core::mem::swap(&mut self.data, &mut self.packet);
        } else {
            self.data.try_reserve(self.packet.len()).map_err(|_| Error::NoMemory)?;
            self.data.extend_from_slice(&self.packet);
        }
        Ok(true)
    }
    fn piece(&self, room: usize, sure: bool) -> Piece {
        let rest = &self.data[self.used..];
        let whole = |n: usize, frames: usize| if n == 0 { Piece::Skip(rest.len()) } else { Piece::Take(n, frames) };
        match self.cut {
            _ if rest.is_empty() => Piece::More,
            Cut::Whole => whole(if rest.len() > room { 0 } else { rest.len() }, 0),
            Cut::Every(each) => {
                let n = (rest.len().min(room) / each).min(MOST);
                whole(n * each, n)
            }
            Cut::Blocks(_, size) => whole(rest.len().min(size), 0),
            Cut::Even(size, frames) if rest.len() >= size => whole(if size > room { 0 } else { size }, frames),
            Cut::Even(..) => Piece::More,
            Cut::Frames(codec) => frame(codec, rest, sure),
        }
    }
}
/// The frame at the beginning of these bytes, or what stands before the first one
fn frame(codec: Audio, b: &[u8], sure: bool) -> Piece {
    for i in 0..b.len() {
        let Some((n, frames)) = movie_frame(codec, &b[i..]) else {
            if b.len() - i < HEAD {
                return if i > 0 { Piece::Skip(i) } else { Piece::More };
            }
            continue;
        };
        // in the middle of a stream much looks like a frame: another one has to follow it
        let next = i + n as usize;
        let good = sure && i == 0 || next == b.len() || b.get(next..).is_some_and(|b| movie_frame(codec, b).is_some());
        if !good && next + HEAD <= b.len() {
            continue;
        }
        return match i {
            0 if good && next <= b.len() => Piece::Take(next, frames as usize),
            0 => Piece::More,
            _ => Piece::Skip(i),
        };
    }
    Piece::Skip(b.len())
}
impl Info {
    /// Sound tracks that can be played: place in `tracks`, and what the decoder has to know
    pub fn sounds(&self) -> impl Iterator<Item = (usize, Stream)> + '_ {
        self.tracks.iter().enumerate().filter_map(|(i, t)| Some((i, t.audio_stream().ok()?)))
    }
}
impl Demux for Sound {
    fn stream(&self) -> &Stream {
        &self.stream
    }
    fn next(&mut self, out: &mut [u8]) -> Res<Option<ft_media::Packet>> {
        let mut over = false;
        loop {
            let (n, mut frames) = match self.piece(out.len(), self.sure || over) {
                Piece::Take(n, frames) => (n, frames),
                Piece::Skip(n) => {
                    (self.used, self.sure) = (self.used + n, false);
                    continue;
                }
                Piece::More if over => return Ok(None),
                Piece::More => {
                    over = !self.more()?;
                    continue;
                }
            };
            let b = &self.data[self.used..self.used + n];
            self.used += n;
            let mut len = n;
            if let Cut::Blocks(ms, _) = self.cut {
                let channels = self.stream.channels as usize;
                let Ok(made) = ft_media::adpcm(ms, b, out, channels) else { continue };
                (frames, len) = (made, made * 2 * channels);
            } else if n <= out.len() {
                out[..n].copy_from_slice(b);
            } else {
                continue;
            }
            let at = self.at(self.clock);
            self.clock = self.clock.saturating_add(us(frames as u64, self.stream.rate));
            self.sure = true;
            return Ok(Some(ft_media::Packet { len, at, frames: 0, warm_up: false }));
        }
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        let us = (to.min(1 << 40) * 1_000_000 / self.stream.rate.max(1) as u64) as i64;
        self.film.seek(us)?;
        self.data.clear();
        (self.used, self.next, self.sure) = (0, None, false);
        // the film goes back to a whole picture, which may lie many seconds before
        while let Some(p) = self.film.packet(&mut self.packet)? {
            if p.pts.saturating_add(p.duration.max(0)) >= us - EARLY {
                self.next = Some(p);
                return Ok(self.at(p.pts).min(to));
            }
        }
        Ok(to)
    }
}
