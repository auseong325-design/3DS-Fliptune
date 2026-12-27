// SPDX-License-Identifier: MIT
use super::*;
use ft_engine::{Control, State};
use ft_media::Stream;

/// The UI holds this while the movie uses the output. Leave the queue and prefetch intact.
#[must_use]
pub struct Music {
    song: u32,
    run: bool,
}
impl Music {
    pub fn pause(c: &mut Control) -> Self {
        let now = c.now();
        let run = matches!(now.state, State::Playing | State::Loading);
        if run {
            c.pause()
        }
        Self { song: now.id, run }
    }
    /// Also called on open failure. Never restart a song changed while the film was open.
    pub fn restore(self, c: &mut Control) {
        let now = c.now();
        if self.run && now.id == self.song && now.state == State::Paused {
            c.resume()
        }
    }
}
impl Track {
    /// For the Cook thread's existing Decoders::make. Use packet PTS, not rounded sample totals.
    pub fn audio_stream(&self) -> Res<Stream> {
        let Kind::Sound(codec) = self.kind else { return Err(BAD) };
        if !codec.available() {
            return Err(Error::Unsupported("sound of the film"));
        }
        if let Some(own) = &self.own {
            return Ok(own.stream.clone());
        }
        let channels = self.channels as u8;
        if !(1..=8).contains(&self.channels) || !(1..=384000).contains(&self.rate) {
            return Err(BAD);
        }
        let pcm = self.pcm.filter(|_| codec == Audio::Pcm);
        // Matroska has the head of a whole FLAC file; the first block of it is what counts
        let own = if codec == Audio::Flac { self.extra.get(8..42).ok_or(BAD)? } else { &self.extra };
        let mut extra = Vec::new();
        extra.try_reserve_exact(own.len()).map_err(|_| Error::NoMemory)?;
        extra.extend_from_slice(own);
        let block = if codec == Audio::Flac { be(&own[2..4]) as u32 } else { 0 };
        Ok(Stream {
            codec,
            rate: self.rate,
            channels,
            bits: pcm.map_or(0, |f| f.bytes * 8),
            extra,
            start: 0,
            frames: None,
            guess: 0,
            packet_frames: block.max(8192),
            packet_bytes: 65536,
            pcm,
            whole: None,
        })
    }
}
