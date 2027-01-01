// SPDX-License-Identifier: GPL-3.0-only
//! Offline verification on synthetic inputs. Use a scratch directory containing the test vector only.
use ft_base::{Error, Res, Source};
use ft_engine::Decoders;
use ft_media::render::{self, Beside};
use std::{
    env, fs,
    io::{BufWriter, Write},
    path::PathBuf,
    sync::Arc,
};
struct Folder {
    path: PathBuf,
    name: String,
    new: bool,
}
impl Beside for Folder {
    fn open(&self, name: &str) -> Res<Box<dyn Source>> {
        let name = if name == render::SELF { &self.name } else { name };
        let data = if name == render::BANK {
            fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/midi.bank"))
        } else {
            let mut f = self.path.clone();
            for part in name.split('/') {
                if part.contains(['\\', ':', '*', '\0']) || matches!(part, "." | ".." | "") {
                    return Err(Error::Bad("invalid companion"));
                }
                f.push(part);
                if f.is_symlink() {
                    return Err(Error::Bad("symlink"));
                }
            }
            fs::read(f)
        };
        Ok(Box::new(Arc::new(data.map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => Error::Missing,
            _ => Error::Io(e.raw_os_error().unwrap_or(-1)),
        })?)))
    }
    fn new_console(&self) -> bool {
        self.new
    }
}
fn run() -> Res<()> {
    let mut args = env::args().skip(1);
    let path = PathBuf::from(args.next().expect("input"));
    let filename = path.file_name().unwrap().to_str().unwrap();
    let (name, _) = render::split(filename).ok_or(Error::Bad("track"))?;
    let out = args.next().expect("output");
    let seek: u64 = args.next().unwrap_or_default().parse().unwrap_or(0);
    let max: u64 = args.next().unwrap_or_default().parse().unwrap_or(1 << 23);
    let new = env::var_os("OLD_3DS").is_none();
    let folder = Arc::new(Folder { path: path.parent().unwrap().into(), name: name.into(), new });
    let mut input = folder.open(name)?;
    let info = ft_media::probe_with(&mut *input, filename, &mut None, Some(&*folder))?;
    let mut song = ft_media::open_with(input, filename, Some(folder))?;
    let mut rounds = 0usize;
    while song.study()?.more {
        rounds += 1;
        if rounds > 100_000 {
            return Err(Error::TooBig);
        }
    }
    let s = song.stream();
    if s.too_heavy(new) {
        return Err(Error::TooHeavy);
    }
    let mut decoder = ft_codec::Libs.make(s)?;
    let mut packet = vec![0u8; s.packet_bytes as usize];
    let mut frame = vec![[0i32; 2]; decoder.piece().unwrap_or(s.packet_frames) as usize];
    let divisor = if matches!(
        s.codec,
        ft_media::Codec::DsdLsbfPlanar | ft_media::Codec::DsdMsbfPlanar | ft_media::Codec::DsdMsbf
    ) {
        s.rate as u64 / 88_200
    } else {
        1
    };
    let start = s.start as u64 / divisor;
    let target = start.saturating_add(seek);
    let length = s.frames.map(|f| f / divisor).or_else(|| decoder.frames());
    let stop = target.saturating_add(max).min(length.map_or(u64::MAX, |n| n.saturating_add(start)));
    eprintln!(
        "{:?} {} Hz {} ch frames={:?} delay={} probed={}ms cost={:?} new_only={}",
        s.codec,
        s.rate,
        s.channels,
        length,
        start,
        info.ms,
        s.work(),
        s.new_only()
    );
    let mut pcm = BufWriter::new(fs::OpenOptions::new().write(true).create_new(true).open(out).unwrap());
    if seek != 0 {
        song.seek(target.saturating_mul(divisor))?;
        decoder.restart(target.saturating_mul(divisor));
    }
    let mut count = 0u64;
    let mut done = 0;
    let mut emit = |at: u64, data: &[[i32; 2]]| {
        for (i, v) in data.iter().enumerate() {
            let sample = at + i as u64;
            if sample >= target && sample < stop {
                for x in v {
                    pcm.write_all(&x.to_le_bytes()).unwrap();
                }
                count += 1;
            }
        }
    };
    let mut packets = 0;
    while let Some(p) = song.next(&mut packet)? {
        if p.at / divisor >= stop {
            break;
        }
        let payload = &packet[..p.len];
        let mut steps = 0;
        while !decoder.ready(payload)? {
            steps += 1;
            if steps > 1_000_000 {
                return Err(Error::TooBig);
            }
        }
        let mut n = decoder.decode(payload, &mut frame)?;
        let mut at = p.at / divisor;
        loop {
            emit(at, &frame[..n]);
            at += n as u64;
            if decoder.piece().is_none() {
                break;
            }
            n = decoder.more(&mut frame)?;
            if n == 0 {
                break;
            }
        }
        done = at;
        packets += 1;
        if packets > 1_000_000 {
            return Err(Error::TooBig);
        }
        if done >= stop || n == 0 && song.stream().codec == ft_media::Codec::Render {
            break;
        }
    }
    for _ in 0..64 {
        let n = decoder.end(&mut frame)?;
        if n == 0 {
            break;
        }
        emit(done, &frame[..n]);
        done += n as u64;
    }
    pcm.flush().unwrap();
    eprintln!("written={count} packets={packets} decoder_rate={}", decoder.rate());
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e:?}");
        std::process::exit(1);
    }
}
