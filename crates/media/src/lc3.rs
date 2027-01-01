// SPDX-License-Identifier: MIT
//! ETSI-style LC3 test bitstreams, including the optional high-resolution field.
//! These are length-prefixed file records. A Bluetooth stream is not such a file.
use super::*;
use crate::framed::{Layout, Record};

#[derive(Clone, Copy)]
struct Blocks {
    min: usize,
    max: usize,
}
impl Layout for Blocks {
    const MAX: usize = 2 + 625 * 2;
    fn record(&self, data: &[u8]) -> Res<Record> {
        let h = data.get(..2).ok_or(Error::Short)?;
        let bytes = u16::from_le_bytes([h[0], h[1]]) as usize;
        if !(self.min..=self.max).contains(&bytes) {
            return Err(Error::Bad("LC3 block"));
        }
        if bytes + 2 > data.len() {
            return Err(Error::Short);
        }
        Ok(Record { skip_bits: 16, bytes, size: bytes + 2 })
    }
}

pub(super) fn known(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("lc3") || ext.eq_ignore_ascii_case("lc3plus"))
}

fn parse(s: &mut dyn Source) -> Res<(Stream, Blocks, u64)> {
    let h = second::read::<18>(s, 0)?;
    let word = |i: usize| u16::from_le_bytes([h[i], h[i + 1]]) as u32;
    let first = word(2) as u64;
    if word(0) != 0xcc1c || first < 18 || first > 4096 || first % 2 != 0 || word(12) != 0 {
        return Err(Error::Unsupported("LC3 header or protection mode"));
    }
    let high = if first >= 20 {
        match second::read::<2>(s, 18)? {
            [0, 0] => false,
            [1, 0] => true,
            _ => return Err(Error::Unsupported("LC3 extension")),
        }
    } else {
        false
    };
    let (ch, rate, us) = (word(8), word(4) * 100, word(10) * 10);
    let frames = (word(14) | word(16) << 16) as u64;
    if !(1..=2).contains(&ch) || frames == 0 || !matches!(us, 2500 | 5000 | 7500 | 10000) {
        return Err(Error::Unsupported("LC3 parameters"));
    }
    let (min, max) = match (high, rate, us) {
        (false, 8000 | 16000 | 24000 | 32000 | 48000, _) => (20, 400),
        (true, 48000, 2500) => (27, 210),
        (true, 96000, 2500) => (31, 210),
        (true, 48000, 5000) => (46, 375),
        (true, 96000, 5000) => (54, 375),
        (true, 48000, 10000) => (78, 625),
        (true, 96000, 10000) => (93, 625),
        _ => return Err(Error::Unsupported("LC3 sampling rate or mode")),
    };
    let blocks = Blocks { min: min * ch as usize, max: max * ch as usize };
    let each = rate * us / 1_000_000;
    let delay = rate * (if us == 7500 { 4000 } else { 2500 }) / 1_000_000;
    let records = (frames + delay as u64).div_ceil(each as u64);
    let bytes = s.len().checked_sub(first).ok_or(Error::Short)?;
    if bytes < records * (blocks.min as u64 + 2) || bytes > records * (blocks.max as u64 + 2) {
        return Err(Error::Bad("LC3 length"));
    }
    let n = u16::from_le_bytes(second::read(s, first)?) as usize;
    if !(blocks.min..=blocks.max).contains(&n) || n as u64 + 2 > bytes {
        return Err(Error::Bad("LC3 frame"));
    }
    let mut stream = second::stream(Codec::Lc3, rate, ch, 0, Some(frames), each, blocks.max as u32)?;
    stream.start = delay;
    stream.extra = alloc::vec![high as u8, (us / 2500) as u8];
    Ok((stream, blocks, first))
}
pub(super) fn open(mut src: Box<dyn Source>, beside: Option<Arc<dyn render::Beside>>) -> Res<Box<dyn Demux>> {
    let (stream, layout, first) = parse(&mut *src)?;
    let end = src.len();
    // Flush synthesis, pitch and resampling history before the requested position.
    let warm = stream.rate / 4;
    framed::open(src, layout, stream, first, end, warm, beside)
}
pub(super) fn probe(s: &mut dyn Source) -> Res<Info> {
    let (stream, _, first) = parse(s)?;
    Ok(second::told(&stream, s.len() - first, Info::default()))
}

#[cfg(all(test, ft_all_codecs))]
mod tests {
    #[test]
    fn bounds_and_delay() {
        let mut b = [0xcc1cu16, 18, 480, 640, 1, 750, 0, 480, 0, 60]
            .into_iter()
            .flat_map(u16::to_le_bytes)
            .collect::<alloc::vec::Vec<_>>();
        b.resize(80, 0);
        b.extend(60u16.to_le_bytes());
        b.resize(142, 0);
        let (s, _, _) = super::parse(&mut &b[..]).unwrap();
        assert_eq!((s.rate, s.start, s.packet_frames, s.frames), (48000, 192, 360, Some(480)));
        for k in [0, 8, 10, 12, 18] {
            let mut c = b.clone();
            c[k] = 255;
            assert!(super::parse(&mut &c[..]).is_err());
        }
        for i in 0..20 {
            assert!(super::parse(&mut &b[..i]).is_err());
        }
    }
}
