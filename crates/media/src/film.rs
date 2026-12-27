// SPDX-License-Identifier: MIT
//! Sound tracks of films (`ft_video`). The container cuts them into packets; this tells the decoder what is in them.
use crate::even::{tagged, Kind};
use crate::second::*;

/// What the decoder has to know, the bytes of the smallest piece it takes (0: packets are whole as they are), and the frames
/// that such a piece becomes (0: only the decoder will know)
#[derive(Clone, Debug)]
pub struct Sound {
    pub stream: Stream,
    pub block: u32,
    pub per: u32,
}
fn made(kind: Kind, rate: u32, ch: u32, block: u32) -> Res<Sound> {
    if !(1..=8).contains(&ch) || !(1..=384_000).contains(&rate) {
        return Err(Error::Bad("sound of the film"));
    }
    let mut t = stream(kind.codec, rate, ch, 0, None, kind.per.max(8192), 65536)?;
    t.extra = kind.setup(rate);
    Ok(Sound { stream: t, block, per: if block > 0 { kind.per } else { 0 } })
}

/// A sound in AVI and Matroska: what Windows calls WAVEFORMATEX
pub fn windows(format: &[u8]) -> Res<Sound> {
    let mut r = Rd::new(format);
    let (tag, ch, rate) = (r.u16le()?, r.u16le()? as u32, r.u32le()?);
    r.skip(4)?;
    let (align, bits) = (r.u16le()? as u32, r.u16le()? as u32);
    let own = format.get(18..).unwrap_or(&[]);
    if matches!(tag, 10 | 0x160..=0x163) {
        // as it stands in Windows' own files
        let mut b = Vec::with_capacity(54 + format.len() + 2);
        b.resize(54, 0);
        b[..4].copy_from_slice(&0xf8699e40u32.to_le_bytes());
        b[40..44].copy_from_slice(&(format.len().max(18) as u32).to_le_bytes());
        b.extend(format);
        b.resize(b.len().max(72), 0);
        let n = b.len() as u64;
        let a = crate::asf::plain(&mut &b[..], n)?.ok_or(Error::Unsupported("WMA"))?;
        return Ok(Sound { stream: a.0, block: align, per: a.1 });
    }
    let kind = tagged(tag, ch, align, bits, own)?;
    let block = kind.block;
    made(kind, rate, ch, block)
}
/// Flash: the number of the codec there, whether it is in stereo, and the rate that its two bits stand for
pub fn flash(codec: u8, stereo: bool, rate: u32) -> Res<Sound> {
    let ch = 1 + stereo as u32;
    match codec {
        1 => made(Kind::adpcm(4, 4, 0, 4096), rate, ch, 0),
        4..=6 => {
            let rate = [16_000, 8_000, rate][codec as usize - 4];
            made(Kind::new(Codec::Nellymoser, 64, 256), rate, 1, 64)
        }
        _ => Err(Error::Unsupported("sound of the film")),
    }
}
/// The kinds that are found in films only: the places in the list of codec/dec.c
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Rare {
    /// Consoles: Nintendo's THP, and the two of MOFLEX
    Westwood = 15,
    Xa = 16,
    Thp = 20,
    Ea = 24,
    EaR1 = 25,
    Sead = 31,
    Moflex = 34,
    /// Small players from China
    Amv = 39,
    Fast,
    /// Games
    BinkDct,
    BinkRdft,
    Smacker,
    Roq,
    Interplay,
    Xan,
    FourXm,
    Vmd,
    Delphine,
}
pub fn vmd(rate: u32, ch: u32, bits: u8, align: u32) -> Res<Sound> {
    let mut it = made(Kind::adpcm(Rare::Vmd as u8, bits, align, 0), rate, ch, 0)?;
    it.stream.packet_frames = 65536;
    Ok(it)
}
pub fn snd1(rate: u32) -> Res<Sound> {
    let mut it = made(Kind::new(Codec::Snd1, 0, 0), rate, 1, 0)?;
    it.stream.packet_frames = 65536;
    Ok(it)
}
pub fn rare(kind: Rare, rate: u32, ch: u32, bits: u8, extra: &[u8]) -> Res<Sound> {
    if kind == Rare::Fast && !crate::ALL_CODECS {
        return Err(Error::Unsupported("sound of the film"));
    }
    let mut it = made(Kind::adpcm(kind as u8, bits, 0, 0).extra(extra), rate, ch, 0)?;
    if matches!(
        kind,
        Rare::Smacker
            | Rare::Roq
            | Rare::Westwood
            | Rare::Interplay
            | Rare::Xan
            | Rare::FourXm
            | Rare::Delphine
            | Rare::Ea
            | Rare::Sead
            | Rare::EaR1
    ) {
        // the first packet of a game is a second and more
        it.stream.packet_frames = 1 << 16;
    }
    Ok(it)
}
