// SPDX-License-Identifier: MIT
//! A pair of mono recordings in the same folder. Missing sides still play by themselves.
use super::*;
use crate::render::Beside;
use alloc::format;

fn partner(name: &str) -> Option<(alloc::string::String, bool)> {
    let (base, ext) = name.rsplit('/').next()?.rsplit_once('.')?;
    if !["dsp", "vag", "idsp", "adx", "bcwav", "brwav", "bfwav", "mdsp", "csmp", "bms"]
        .iter()
        .any(|x| ext.eq_ignore_ascii_case(x))
    {
        return None;
    }
    for (a, b) in [("_L", "_R"), ("_l", "_r"), ("(channel 0)", "(channel 1)")] {
        for (left, x, y) in [(true, a, b), (false, b, a)] {
            if let Some(prefix) = base.strip_suffix(x) {
                return Some((format!("{prefix}{y}.{ext}"), left));
            }
        }
    }
    None
}
fn other(t: &Stream, name: &str, beside: Option<&dyn Beside>) -> Option<(Box<dyn Demux>, bool)> {
    if t.channels != 1 || !t.extra.starts_with(b"GAME") {
        return None;
    }
    let (next, left) = partner(name)?;
    let src = beside?.open(&next).ok()?;
    let d = crate::second::open(src, &next).ok()?;
    let r = d.stream();
    (r.channels == 1 && r.rate == t.rate && r.length() == t.length() && r.loop_points() == t.loop_points())
        .then_some((d, left))
}
pub(crate) fn join(d: Box<dyn Demux>, name: &str, beside: Option<&dyn Beside>) -> Box<dyn Demux> {
    let Some((o, left)) = other(d.stream(), name, beside) else { return d };
    let mut t = d.stream().clone();
    t.channels = 2;
    t.packet_bytes *= 2;
    if let Some(f) = &mut t.pcm {
        f.channels = 2
    }
    Box::new(Pair { t, sides: if left { [d, o] } else { [o, d] }, scratch: Vec::new() })
}
struct Pair {
    t: Stream,
    sides: [Box<dyn Demux>; 2],
    scratch: Vec<u8>,
}
impl Demux for Pair {
    fn single_pass(&mut self) -> Res<()> {
        if self.t.loop_points().is_none() {
            return Ok(());
        }
        for side in &mut self.sides {
            side.single_pass()?;
        }
        let t = self.sides[0].stream();
        if t.length() != self.sides[1].stream().length() {
            return Err(Error::Bad("stereo recording length"));
        }
        self.t.frames = t.frames;
        self.t.extra[4..12].fill(0);
        Ok(())
    }
    fn stream(&self) -> &Stream {
        &self.t
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        let a = self.sides[0].seek(to)?;
        if self.sides[1].seek(to)? != a {
            return Err(Error::Bad("stereo seek"));
        }
        Ok(a)
    }
    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        if self.scratch.is_empty() {
            self.scratch.try_reserve_exact(2048).map_err(|_| Error::NoMemory)?;
            self.scratch.resize(2048, 0)
        }
        let a = self.sides[0].next(out)?;
        if self.sides[1].next(&mut self.scratch)? != a {
            return Err(Error::Bad("stereo pair"));
        }
        let Some(mut p) = a else { return Ok(None) };
        if p.len > 2048 || p.len * 2 > out.len() {
            return Err(Error::Short);
        }
        for i in (0..p.len / 2).rev() {
            out.copy_within(2 * i..2 * i + 2, 4 * i);
            out[4 * i + 2..4 * i + 4].copy_from_slice(&self.scratch[2 * i..2 * i + 2])
        }
        p.len *= 2;
        Ok(Some(p))
    }
}
#[cfg(test)]
#[test]
fn both_names() {
    use alloc::sync::Arc;
    struct Folder;
    fn side(x: u8) -> Box<dyn Source> {
        let mut v = alloc::vec![0;104];
        v[3] = 14;
        v[7] = 16;
        v[10] = 0x7d;
        v[13] = 1; // end one sample before the last one
        v[19] = 5;
        v[23] = 12;
        v[97] = x;
        Box::new(Arc::new(v))
    }
    impl Beside for Folder {
        fn open(&self, name: &str) -> Res<Box<dyn Source>> {
            match name {
                "a_l.dsp" => Ok(side(0x12)),
                "a_r.dsp" => Ok(side(0x34)),
                _ => Err(Error::Missing),
            }
        }
    }
    for name in ["a_l.dsp", "a_r.dsp"] {
        let mut d = crate::open_with(Folder.open(name).unwrap(), name, Some(Arc::new(Folder))).unwrap();
        assert!(d.stream().loop_points().is_some());
        d.single_pass().unwrap();
        assert_eq!(d.stream().length(), 14);
        assert_eq!(d.stream().loop_points(), None);
        let mut out = [0; 64];
        d.next(&mut out).unwrap();
        assert_eq!(out[..8], [1, 0, 3, 0, 2, 0, 4, 0]);
    }
}
