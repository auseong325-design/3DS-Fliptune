// SPDX-License-Identifier: GPL-3.0-only
//! Host-only adapter for check.py. Accept a real file or pre-demuxed packets.
use ft_engine::{Decoder, Decoders};
use ft_media::{Codec, Stream};
use std::io::{self, Read, Write};
use std::sync::Arc;

struct Sink {
    decoder: Box<dyn Decoder>,
    pcm: Vec<[i32; 2]>,
    output: io::BufWriter<io::Stdout>,
    rate: u32,
}

impl Sink {
    fn new(s: &Stream) -> Result<Self, String> {
        if s.packet_frames > 262144 || s.packet_bytes > 16 << 20 {
            return Err("packet limit".into());
        }
        Ok(Self {
            decoder: ft_codec::Libs.make(s).map_err(|e| e.to_string())?,
            pcm: vec![[0; 2]; s.packet_frames as usize],
            output: io::BufWriter::new(io::stdout()),
            rate: s.rate,
        })
    }

    fn push(&mut self, data: &[u8]) -> Result<(), String> {
        let n = self.decoder.decode(data, &mut self.pcm).map_err(|e| e.to_string())?;
        if n > 0 {
            self.rate = self.decoder.rate();
        }
        for frame in &self.pcm[..n] {
            for value in frame {
                self.output.write_all(&value.to_le_bytes()).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }
}

fn packet(input: &mut impl Read) -> Result<Vec<u8>, String> {
    let mut len = [0; 4];
    input.read_exact(&mut len).map_err(|e| e.to_string())?;
    let n = u32::from_le_bytes(len);
    if n > 16 << 20 {
        return Err("packet limit".into());
    }
    let mut data = vec![0; n as usize];
    input.read_exact(&mut data).map_err(|e| e.to_string())?;
    Ok(data)
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    let (mut sink, start, frames) = if let [_, path] = &args[..] {
        let src = Arc::new(std::fs::read(path).map_err(|e| e.to_string())?);
        let mut demux = ft_media::open(Box::new(src), path).map_err(|e| e.to_string())?;
        let s = demux.stream().clone();
        let mut sink = Sink::new(&s)?;
        let mut buf = vec![0; s.packet_bytes as usize];
        while let Some(p) = demux.next(&mut buf).map_err(|e| e.to_string())? {
            sink.push(buf.get(..p.len).ok_or("bad length")?)?;
        }
        (sink, s.start, s.frames.unwrap_or(0))
    } else if let [_, codec, rate, channels] = &args[..] {
        let mut input = io::stdin().lock();
        let s = Stream {
            codec: match codec.as_str() {
                "mp3" => Codec::Mp3,
                "aac" => Codec::Aac,
                "alac" => Codec::Alac,
                "opus" => Codec::Opus,
                "vorbis" => Codec::Vorbis,
                "flac" => Codec::Flac,
                _ => return Err("expected compressed input".into()),
            },
            rate: rate.parse().map_err(|_| "rate")?,
            channels: channels.parse().map_err(|_| "channels")?,
            extra: packet(&mut input)?,
            packet_frames: 65536,
            packet_bytes: 16 << 20,
            pcm: None,
            whole: None,
            start: 0,
            frames: None,
            guess: 0,
            bits: 0,
        };
        let mut sink = Sink::new(&s)?;
        loop {
            let data = packet(&mut input)?;
            if data.is_empty() {
                break;
            }
            sink.push(&data)?;
        }
        (sink, 0, 0)
    } else {
        return Err("expected file or codec rate channels".into());
    };
    sink.output.flush().map_err(|e| e.to_string())?;
    eprintln!("decoded {} {start} {frames}", sink.rate);
    Ok(())
}
