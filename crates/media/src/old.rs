// SPDX-License-Identifier: MIT
//! AY/YM register files sometimes carry LHA data under their own ending.
use super::*;
use ft_pack::archive::{Archive, How};

const BAD: Error = Error::Bad("AY/YM");

pub fn unpack(bytes: &mut Vec<u8>, name: &str) -> Res<()> {
    let ext = name.rsplit('.').next().unwrap_or("");
    let vtx = ext.eq_ignore_ascii_case("vtx");
    let lha = bytes.get(2..5) == Some(b"-lh") && (ext.eq_ignore_ascii_case("ym") || ext.eq_ignore_ascii_case("mdx"));
    if !vtx && !lha {
        return Ok(());
    }
    let mut header = Vec::new();
    if vtx {
        if !matches!(&bytes[..], [b'a', b'y', ..] | [b'y', b'm', ..]) || bytes.len() < 21 {
            return Err(BAD);
        }
        let mut at = 16;
        for _ in 0..5 {
            at += bytes[at..].iter().position(|&c| c == 0).ok_or(BAD)? + 1;
            if at > 8192 {
                return Err(BAD);
            }
        }
        header.extend_from_slice(&bytes[..at]);
        // Raw -lh5-. Supply only the level-zero envelope to the archive reader.
        let packed = bytes.len() - at;
        if at < 24 {
            bytes.try_reserve(24 - at).map_err(|_| Error::NoMemory)?;
            bytes.resize(packed + 24, 0);
        }
        bytes.copy_within(at..at + packed, 24);
        bytes.truncate(24 + packed);
        bytes[..24].fill(0);
        bytes[0] = 22;
        bytes[2..7].copy_from_slice(b"-lh5-");
        bytes[7..11].copy_from_slice(&(packed as u32).to_le_bytes());
        bytes[11..15].copy_from_slice(&header[12..16]);
    }
    let mut src = bytes.as_slice();
    let archive = Archive::read(&mut src, "lzh")?.ok_or(BAD)?;
    let [member] = archive.members.as_slice() else { return Err(BAD) };
    let at = header.len();
    if member.size == 0 || member.size > render::LARGEST - at as u64 {
        return Err(Error::TooBig);
    }
    header.try_reserve_exact(member.size as usize).map_err(|_| Error::NoMemory)?;
    header.resize(at + member.size as usize, 0);
    match member.how {
        How::Stored { at: from } => src.read_full(from, &mut header[at..])?,
        How::Block { block, skip: 0 } => {
            archive.unpack(block, Box::new(src), 0)?.1.fill(&mut header[at..])?;
        }
        _ => return Err(BAD),
    }
    *bytes = header;
    Ok(())
}

// The five VTX strings usually came from DOS. The YM names came from the ST.
fn legacy(vtx: bool, raw: &[u8]) -> String {
    const ST: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥ßƒáíóúñÑªº¿⌐¬½¼¡«»ãõØøœŒÀÃÕ¨´†¶©®™ĳĲאבגדהוזחטיכלמנסעפצקרשתןךםףץ§∧∞αβΓπΣσµτΦΘΩδ∮φ∈∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²³¯";
    const DOS: &str = "АБВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдежзийклмноп░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀рстуфхцчшщъыьэюяЁёЄєЇїЎў°∙·√№¤■ ";
    let high = if vtx { DOS } else { ST };
    raw.iter()
        .map(|&c| {
            if c < 128 {
                return char::from(c);
            }
            high.chars().nth((c - 128) as usize).unwrap_or('�')
        })
        .collect()
}

pub(crate) fn dos_name(raw: &[u8]) -> String {
    let b = raw.split(|&c| c == 0).next().unwrap_or_default();
    match core::str::from_utf8(b) {
        Ok(s) => s.trim().into(),
        Err(_) => legacy(true, b).trim().into(),
    }
}

fn pc_name(raw: &[u8]) -> String {
    const HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■ ";
    let b = raw.split(|&c| c == 0).next().unwrap_or_default();
    let s: String = b
        .iter()
        .map(|&c| if c < 128 { char::from(c) } else { HIGH.chars().nth((c - 128) as usize).unwrap_or('�') })
        .collect();
    s.trim().into()
}

pub fn tracker(h: &[u8], ext: &str, i: &mut Info) -> bool {
    let is = |e: &str| ext.eq_ignore_ascii_case(e);
    if h.starts_with(b"GT2") && h.len() >= 236 {
        i.title = h[8..40].iter().take_while(|&&b| b != 0).map(|&b| char::from(b)).collect::<String>().trim().into();
        return true;
    }
    if h.starts_with(b"PLM\x1a") && h.len() >= 96 {
        i.title = pc_name(&h[6..54]);
        return true;
    }
    if h.starts_with(b"DDMF") && h.len() >= 66 {
        i.title = pc_name(&h[13..43]);
        i.artist = pc_name(&h[43..63]);
        return true;
    }
    if h.starts_with(b"Extreme") && h.len() >= 18 && h[8] == 1 {
        let at = 18 + usize::from(h[10]) * 17 + usize::from(u16::from_le_bytes([h[16], h[17]]));
        if let Some(&len) = h.get(at) {
            i.title = pc_name(h.get(at + 1..at + 1 + usize::from(len)).unwrap_or_default());
        }
        return true;
    }
    if h.starts_with(b"XAD!") && h.len() >= 80 && matches!(&h[76..78], [1..=3, 0]) {
        i.title = dos_name(&h[4..40]);
        i.artist = dos_name(&h[40..76]);
        return true;
    }
    if h.starts_with(b"MAD+") {
        return h.len() >= 188;
    }
    if h.starts_with(b"DFM\x1a") && h.len() >= 40 && h[6] <= 32 {
        i.title = dos_name(&h[7..7 + h[6] as usize]);
        return true;
    }
    if h.starts_with(b"_A2module_") && h.len() >= 120 {
        if matches!(h[14], 4 | 8) {
            let at = if h[14] == 4 { 26 } else { 34 };
            for (n, dst) in [(at, &mut i.title), (at + 43, &mut i.artist)] {
                *dst = dos_name(&h[n + 1..n + 1 + h[n].min(42) as usize]);
            }
        }
        return true;
    }
    let (title, artist, len) = if render::head_amd(h.get(1062..1071).unwrap_or_default()) {
        (0, 24, 24)
    } else if is("pt1") {
        (69, 0, 30)
    } else if is("pt2") {
        (101, 0, 30)
    } else if is("stc") {
        (7, 0, 18)
    } else if is("stp") {
        if h.get(10..38) != Some(b"KSA SOFTWARE COMPILATION OF ") {
            return h.len() >= 10;
        }
        (38, 0, 25)
    } else if is("asc") || is("as0") {
        if h.len() < 9 {
            return false;
        }
        let at = u16::from_le_bytes([h[2], h[3]]) as usize;
        if at != 72 + h[8] as usize {
            return true;
        }
        (at - 44, at - 20, 20)
    } else if is("psc") {
        (25, 49, 20)
    } else if is("ftc") && h.starts_with(b"Module: ") {
        (8, 0, 42)
    } else if is("gtr") && matches!(h.get(4), Some(16..=18)) {
        (7, 0, 32)
    } else {
        return (is("ftc") && h.len() >= 222) || (is("sqt") && h.len() >= 12);
    };
    let Some(name) = h.get(title..title + len) else { return false };
    i.title = dos_name(name);
    if artist != 0 {
        let Some(name) = h.get(artist..artist + len) else { return false };
        i.artist = dos_name(name);
    }
    true
}

pub fn spectrum(h: &[u8], i: &mut Info) -> Res<()> {
    if h.len() < 203 || !(h.starts_with(b"ProTracker 3.") || h.starts_with(b"Vortex Tracker II")) {
        return Err(BAD);
    }
    for (dst, raw) in [(&mut i.title, &h[30..62]), (&mut i.artist, &h[66..98])] {
        *dst = dos_name(raw);
    }
    Ok(())
}

pub fn tags(h: &[u8], i: &mut Info) -> Res<()> {
    if h.get(2..5) == Some(b"-lh") || matches!(h.get(..4), Some(b"YM2!" | b"YM3!" | b"YM3b")) {
        return Ok(());
    }
    let vtx = matches!(h.get(..2), Some(b"ay" | b"ym"));
    let mut at = 16;
    if !vtx {
        if h.len() < 34 || !matches!(h.get(..4), Some(b"YM5!" | b"YM6!")) {
            return Err(BAD);
        }
        at = 34 + u16::from_be_bytes([h[32], h[33]]) as usize;
        for _ in 0..u16::from_be_bytes([h[20], h[21]]) {
            if at > h.len().saturating_sub(4) {
                return Ok(());
            }
            let size = u32::from_be_bytes([h[at], h[at + 1], h[at + 2], h[at + 3]]);
            at = (at + 4).saturating_add(size as usize);
        }
    }
    let Some(t) = h.get(at..) else { return Ok(()) };
    for (field, b) in [&mut i.title, &mut i.artist].into_iter().zip(t.split(|&c| c == 0)) {
        let b = &b[..b.len().min(512)];
        *field = if let Ok(t) = core::str::from_utf8(b) { t.trim().into() } else { legacy(vtx, b) };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_titles() {
        assert_eq!(legacy(false, b"\x80\x81\x82"), "Çüé");
        assert_eq!(legacy(true, b"\x80\xe0\xf1"), "Арё");
    }
    #[test]
    fn wrapped_registers() {
        let mut bytes = alloc::vec![0; 24];
        bytes[0] = 22;
        bytes[2..7].copy_from_slice(b"-lh0-");
        bytes[7] = 4;
        bytes[11] = 4;
        bytes.extend_from_slice(b"YM3!");
        unpack(&mut bytes, "one.YM").unwrap();
        assert_eq!(bytes, b"YM3!");
        // One block, fourteen copies of one literal, each tree has a single symbol.
        let mut bytes = b"ay\x01\0\0\x58\x0f\x1b\0\x32\0\0\x0e\0\0\0\0\0\0\0\0".to_vec();
        bytes.extend_from_slice(&[0, 14, 0, 0, 0, 0, 0, 0]);
        unpack(&mut bytes, "one.vtx").unwrap();
        assert_eq!(&bytes[21..], &[0; 14]);
    }
}
