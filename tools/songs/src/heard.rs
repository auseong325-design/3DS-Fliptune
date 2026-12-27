// SPDX-License-Identifier: GPL-3.0-only
//! The whole way to the output, at the song's own rate so that nothing is changed on it but the last step to 16 bits.
use crate::{apart, db, shift, Frame};
use ft_base::{Res, Step};
use ft_dsp::Rate;
use ft_engine::{engine, Config, Event, Opener, Track, Wake};
use ft_media::Demux;
use std::sync::Arc;

struct Card(Arc<Vec<u8>>);
impl Opener for Card {
    fn open(&mut self, t: &Track) -> Res<Box<dyn Demux>> {
        ft_media::open(Box::new(self.0.clone()), &t.path)
    }
}
struct Nobody;
impl Wake for Nobody {
    fn feeder(&self) {}
    fn cook(&self) {}
    fn main(&self) {}
}
pub fn whole(data: &Arc<Vec<u8>>, name: &str, want: &[Frame], rate: u32) -> Result<String, String> {
    let c = Config { packed: 3 << 20, ready_ms: 1500, start_ms: 200, out: Rate::hz(rate) };
    let e = engine(&c, Box::new(Card(data.clone())), Box::new(ft_codec::Libs), Arc::new(Nobody));
    let mut e = e.map_err(|e| e.to_string())?;
    e.control.play(Track { id: 1, path: name.into(), part: None, gain: 1.0, measure: false }, 0, true);
    let mut out: Vec<Frame> = Vec::new();
    let mut buf = [[0i16; 2]; 64];
    let mut said = String::new();
    'song: while out.len() < want.len() + 60 * rate as usize {
        while e.feeder.step() == Step::Did {}
        while e.cook.step() == Step::Did {}
        e.voice.fill(&mut buf);
        e.voice.late(0);
        out.extend(buf.iter().map(|f| f.map(|x| x as f64 / 32768.0)));
        while let Some(ev) = e.control.poll() {
            match ev {
                Event::Finished { .. } => break 'song,
                Event::Failed { why, at_ms, .. } => said = format!(", FAILED at {at_ms} ms: {why}"),
                _ => {}
            }
        }
    }
    if want.len() < 1000 {
        return Ok(format!("too short to compare{said}"));
    }
    let late = shift(&out, want, 2 * rate as usize).max(0) as usize;
    let end = out.iter().rposition(|f| f.iter().any(|x| x.abs() > 0.0001)).map_or(0, |n| n + 1);
    let last = want.iter().rposition(|f| f.iter().any(|x| x.abs() > 0.0001)).map_or(0, |n| n + 1);
    let far = db(apart(&out[late.min(out.len())..], want));
    Ok(format!("{far} the end {:+}{said}", end as i64 - late as i64 - last as i64))
}
