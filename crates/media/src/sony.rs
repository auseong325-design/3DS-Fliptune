// SPDX-License-Identifier: MIT
//! ATRAC in its own files (OpenMG, SoundTracker's AEA) and in those of games, and CRI's HCA.
use crate::even::Kind;
use crate::second::*;

/// What the twelve bytes behind the name of ATRAC9 say: version, setup, nothing
pub(crate) fn nine(setup: &[u8]) -> Res<Kind> {
    let setup = setup.get(..12).ok_or(Error::Short)?;
    let b = &setup[4..8];
    if b[0] != 0xFE || setup[0] > 2 || setup[1..4] != [0; 3] {
        return Err(Error::Bad("ATRAC9 setup"));
    }
    let frame = [6, 6, 7, 7, 7, 8, 8, 8][(b[1] >> 4 & 7) as usize];
    let bytes = ((b[2] as u32) << 3 | b[3] as u32 >> 5) + 1;
    let many = b[3] >> 3 & 3;
    Ok(Kind::new(Codec::Atrac9, bytes << many, 1 << (frame + many)).warm(2).extra(&setup[..12]))
}

/// The tag before an OMA file is ID3 under another name.
struct Renamed<'a>(File<'a>);
impl Source for Renamed<'_> {
    fn len(&self) -> u64 {
        self.0.len()
    }
    fn read_at(&mut self, at: u64, b: &mut [u8]) -> Res<usize> {
        let n = self.0.read_at(at, b)?;
        for (i, x) in b[..n].iter_mut().enumerate().take(3usize.saturating_sub(at as usize)) {
            *x = b"ID3"[at as usize + i];
        }
        Ok(n)
    }
}
/// Where the head of an OMA file begins
fn omg(s: File) -> Res<u64> {
    let h = read::<10>(s, 0)?;
    if h.starts_with(b"ea3") {
        let size = h[6..].iter().fold(0, |n, &b| n << 7 | (b & 127) as u64);
        return Ok(10 + size + if h[5] & 16 > 0 { 10 } else { 0 });
    }
    Ok(0)
}
/// Older players took MP3 in this wrapping too. It is a file in the file.
pub(crate) fn mp3(s: File) -> Res<Option<u64>> {
    let at = omg(s)?;
    let h = read::<33>(s, at)?;
    Ok((h.starts_with(b"EA3") && h[32] == 3 && open_to_all(&h)).then_some(at + 96))
}
fn open_to_all(h: &[u8]) -> bool {
    matches!(h[6..8], [0xFF, 0xFF] | [0xFF, 0x80])
}
pub(crate) fn oma(s: File, i: Option<&mut Info>) -> Res<Track> {
    let at = omg(s)?;
    if let Some(i) = i.filter(|_| at > 0) {
        tags(&mut Renamed(s), 0, i)?;
    }
    let h = read::<96>(s, at)?;
    if !h.starts_with(b"EA3") {
        return Err(Error::Bad("OMA head"));
    }
    if !open_to_all(&h) {
        return Err(Error::Unsupported("locked OMA"));
    }
    let v = u32::from_be_bytes([0, h[33], h[34], h[35]]);
    let rate = [32000, 44100, 48000, 88200, 96000, 0, 0, 0][(v >> 13 & 7) as usize];
    let (kind, ch) = match h[32] {
        0 => {
            let joint = (v >> 17 & 1) as u8;
            let mut extra = [1, 0, 0, 0, 0, 0, joint, 0, joint, 0, 1, 0, 0, 0];
            extra[2..6].copy_from_slice(&(rate as u32).to_le_bytes());
            (Kind::new(Codec::Atrac3, (v & 0x3FF) * 8, 1024).warm(2).extra(&extra), 2)
        }
        1 => {
            let ch = [0, 1, 2, 3, 4, 6, 7, 8][(v >> 10 & 7) as usize];
            (Kind::new(Codec::Atrac3p, (v & 0x3FF) * 8 + 8, 2048).warm(2), ch)
        }
        _ => return Err(Error::Unsupported("OMA codec")),
    };
    let data = at + 96;
    kind.track(rate, ch, &[(data, s.len().saturating_sub(data))], 0, None)
}
/// From MiniDisc
pub(crate) fn aea(s: File, i: Option<&mut Info>) -> Res<Track> {
    let h = read::<265>(s, 0)?;
    let ch = h[264] as u32;
    if !(1..=2).contains(&ch) {
        return Err(Error::Bad("AEA channels"));
    }
    if let Some(i) = i {
        words(i, &[("title", &h[4..260])]);
    }
    let kind = Kind::new(Codec::Atrac1, 212 * ch, 512).warm(2);
    kind.track(44100, ch, &[(2048, s.len().saturating_sub(2048))], 0, None)
}

pub(crate) fn hca(s: File) -> Res<Track> {
    let h = read::<8>(s, 0)?;
    let data = u16::from_be_bytes([h[6], h[7]]) as u64;
    if !(32..=4096).contains(&data) {
        return Err(Error::Bad("HCA head"));
    }
    let mut b = bytes(s, 0, data, 4096)?;
    let mut r = Rd::new(&b[8..]);
    // the names of the parts are masked when the sound is locked
    let name = |r: &mut Rd| r.array::<4>().map(|n| n.map(|c| c & 127));
    if name(&mut r)? != *b"fmt\0" {
        return Err(Error::Bad("HCA head"));
    }
    let v = r.u32be()?;
    let (ch, rate, blocks) = (v >> 24, v & 0xFF_FFFF, r.u32be()?);
    let (before, behind) = (r.u16be()? as u32, r.u16be()? as u64);
    let part = name(&mut r)?;
    let block = r.u16be()? as u32;
    match &part {
        b"comp" => r.skip(10)?,
        b"dec\0" => r.skip(6)?,
        _ => return Err(Error::Bad("HCA kind")),
    }

    let mut points = None;
    while let Ok(part) = name(&mut r) {
        match &part {
            b"vbr\0" => return Err(Error::Unsupported("HCA of changing size")),
            b"ath\0" => r.skip(2)?,
            b"loop" => {
                let a = r.u32be()? as u64;
                let z = r.u32be()? as u64;
                let from = (a * 1024 + r.u16be()? as u64).saturating_sub(before as u64);
                let to = ((z + 1) * 1024).saturating_sub(r.u16be()? as u64 + before as u64);
                if to <= u32::MAX as u64 && from < to {
                    points = Some((from as u32, to as u32))
                }
            }
            b"rva\0" => r.skip(4)?,
            b"ciph" => {
                if r.u16be()? != 0 {
                    return Err(Error::Unsupported("locked HCA"));
                }
            }
            _ => break,
        }
    }
    b.extend([0; 10]);
    let real = (blocks as u64 * 1024).checked_sub(before as u64 + behind);
    let kind = Kind::new(Codec::Hca, block, 1024).warm(2).extra(&b);
    let len = (blocks as u64 * block as u64).min(s.len().saturating_sub(data));
    let (mut t, r) = kind.track(rate, ch, &[(data, len)], before, real)?;
    if let Some((a, z)) = points {
        crate::stream::compressed::mark(&mut t, a, z)
    }
    Ok((t, r))
}
