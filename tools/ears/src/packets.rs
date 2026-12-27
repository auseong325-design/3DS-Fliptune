// SPDX-License-Identifier: GPL-3.0-only
//! A few packets of every song from three places in it, for counting the instructions of the decoders (cost.sh).
use crate::song::{open, Reads};
use crate::Song;
use ft_media::Codec;
use std::sync::Arc;

const EACH: usize = 12;

pub fn run(songs: &[Song], to: &str) {
    for song in songs {
        if let Err(e) = one(song, to) {
            println!("{} {e}", song.n);
        }
    }
}
fn one(song: &Song, to: &str) -> Result<(), String> {
    let say = |e: ft_base::Error| e.to_string();
    let mut d = open(&song.path, &Arc::new(Reads::default())).map_err(say)?;
    let s = d.stream().clone();
    if s.codec == Codec::Pcm {
        return Ok(()); // no library has anything to do with it
    }
    let (mut buf, mut all, mut count, mut largest) = (vec![0; s.packet_bytes as usize], Vec::new(), 0u32, 0u32);
    for place in 1..=3u64 {
        d.seek(s.start as u64 + s.length() * place / 4).map_err(say)?;
        for _ in 0..EACH {
            let Some(p) = d.next(&mut buf).map_err(say)? else { break };
            all.extend_from_slice(&(p.len as u32).to_le_bytes());
            all.extend_from_slice(&buf[..p.len]);
            (count, largest) = (count + 1, largest.max(p.len as u32));
        }
    }
    let mut file = b"FPK1".to_vec();
    for n in [s.codec as u32, s.rate, s.channels as u32, count, 0, largest, s.extra.len() as u32] {
        file.extend_from_slice(&n.to_le_bytes());
    }
    file.extend_from_slice(&s.extra);
    file.resize(file.len().next_multiple_of(4), 0);
    file.extend_from_slice(&all);
    std::fs::write(format!("{to}/{}.fpk", song.n), file).map_err(|e| e.to_string())
}
