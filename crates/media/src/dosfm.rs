// SPDX-License-Identifier: GPL-3.0-only
//! Inventory for Composer 667 and FM Tracker. See codec/render/vgm/dosfm.c.
use super::*;
use ft_base::room::zeros;

pub(crate) fn probe(src: &mut dyn Source, name: &str, i: &mut Info) -> Res<()> {
    let plain = render::split(name).ok_or(Error::Bad("FM song number"))?.0;
    let extension = plain.rsplit_once('.').map_or("", |p| p.1);
    // 256 patterns of 256 rows with 8 channels, order, delay and map.
    if src.len() > 218 + 3 * 256 + 8 * 256 * 256 {
        return Err(Error::TooBig);
    }
    let mut b = zeros(src.len() as usize)?;
    src.read_full(0, &mut b)?;
    if b.starts_with(b"FMTracker\x01\x01") {
        fmt(&b, i).ok_or(Error::Bad("FM Tracker"))
    } else if extension.eq_ignore_ascii_case("667") && b.starts_with(b"gf") {
        composer(&b, i).ok_or(Error::Bad("Composer 667"))
    } else {
        Err(Error::Bad("FM header"))
    }
}

fn title(raw: &[u8]) -> String {
    const HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■ ";
    let b = raw.split(|&c| c == 0).next().unwrap_or_default().trim_ascii();
    b.iter()
        .map(|&c| match c {
            0..=31 => ' ',
            32..=127 => char::from(c),
            _ => HIGH.chars().nth((c - 128) as usize).unwrap_or('�'),
        })
        .collect()
}

/// The VGM rack measures time in 44.1 kHz ticks. Two passes and a fade
/// are applied only when there is an explicit jump back into the song.
fn duration(ticks: u64, repeat: u64) -> Option<u32> {
    if ticks == 0 || ticks > 21_600 * 44_100 {
        return None;
    }
    Some(((ticks + repeat) * 1000 / 44100) as u32 + if repeat == 0 { 0 } else { 8_000 })
}

fn fmt(b: &[u8], i: &mut Info) -> Option<()> {
    for ch in b.get(63..215)?.chunks_exact(19) {
        if ch[16] & 0xfc != 0 || ch[17] & 0xfc != 0 || ch[18] & 0xf0 != 0 {
            return None;
        }
    }
    let rows = usize::from(*b.get(215)?) + 1;
    let orders = usize::from(*b.get(216)?) + 1;
    let count = usize::from(*b.get(217)?) + 1;
    let delays = b.get(218 + orders..218 + orders * 2)?;
    if !delays.iter().all(|d| (1..=8).contains(d)) {
        return None;
    }
    let names = b.get(218 + 2 * orders..218 + 2 * orders + count)?;
    let mut active = [None; 256];
    let mut at = 218 + 2 * orders + count;
    for &index in names {
        let mut any = false;
        for _ in 0..8 {
            let mut skip = 0;
            while skip < rows {
                let code = *b.get(at)?;
                at += 1;
                any |= (2..=97).contains(&code);
                skip += 1 + if code >= 128 { usize::from(code & 127) } else { 0 };
            }
        }
        if active[usize::from(index)].replace(any).is_some() {
            return None;
        }
    }
    if !b[218..218 + orders].iter().any(|&p| active[usize::from(p)] == Some(true)) {
        return None;
    }
    // The last row uses the following pattern's delay. The list wraps
    // around, so its sum is unchanged even for a single-row pattern.
    let pulses = rows as u64 * delays.iter().map(|&v| u64::from(v)).sum::<u64>();
    i.ms = duration(pulses * 5 * 44100 / 91, 0)?;
    i.title = title(&b[31..63]);
    Some(())
}

fn composer(b: &[u8], i: &mut Info) -> Option<()> {
    let h = b.get(..772)?;
    if h[2..514].iter().any(|&c| c < 32) || !(1..=15).contains(&h[514]) || !(1..=128).contains(&h[515]) {
        return None;
    }
    let orders = usize::from(h[515]);
    let order = b.get(772..772 + orders)?;
    if order.iter().any(|&p| p >= 128) {
        return None;
    }
    let patterns = b.get(772 + orders + 64 * 11..)?;
    let offset = |k: usize| {
        let p = 516 + 2 * k;
        usize::from(u16::from_le_bytes([h[p], h[p + 1]]))
    };
    if (1..128).any(|k| offset(k) <= offset(k - 1)) {
        return None;
    }
    let mut seen = [u32::MAX; 128];
    let mut pos = 0usize;
    let mut total = 0u32;
    let mut configured = 0;
    let mut sounding = false;
    let mut repeated = 0;
    let mut check_cycle = false;
    while pos < orders {
        if seen[pos] != u32::MAX {
            if !check_cycle {
                repeated = total - seen[pos];
            }
            if sounding || check_cycle {
                break;
            }
            // Only a patch carried across a backward jump can make a
            // previously silent order audible on its next traversal.
            check_cycle = true;
            seen.fill(u32::MAX);
        }
        seen[pos] = total;
        let k = usize::from(order[pos]);
        let start = offset(k);
        let next = if k + 1 < 128 { offset(k + 1) } else { patterns.len() };
        let end = next.min(patterns.len()).min(start + 4674);
        let (rows, target, notes) = sequence(patterns.get(start..end)?, &mut configured)?;
        if !check_cycle {
            total += rows;
        }
        sounding |= notes;
        pos = target.map_or(pos + 1, usize::from);
    }
    if !sounding {
        return None;
    }
    let step = 735 * u64::from(h[514]);
    i.ms = duration(u64::from(total) * step, u64::from(repeated) * step)?;
    Some(())
}

/// Read a compressed 32-row pattern. Effects apply at the end of a row,
/// even when more channel events follow the jump or break byte.
fn sequence(bytes: &[u8], configured: &mut u32) -> Option<(u32, Option<u8>, bool)> {
    let mut input = bytes.iter().copied();
    let mut row = 0;
    let (mut target, mut end, mut sound) = (None, None, false);
    let mut done = false;
    let mut notes = 0u32;
    while let Some(code) = input.next() {
        match code {
            255 => {
                sound |= notes & *configured != 0;
                notes = 0;
                let n = u32::from(input.next()?);
                if n == 0 || row + n >= 32 {
                    done = true;
                    break;
                }
                row += n;
            }
            254 | 253 => {
                let c = input.next()?;
                if c >= 18 || input.next()? >= 64 {
                    return None;
                }
                if code == 254 && (end.is_none() || end == Some(row + 1)) {
                    *configured |= 1 << c;
                }
            }
            252 | 251 => {
                let arg = if code == 252 { Some(input.next()?) } else { None };
                if end.is_none() || end == Some(row + 1) {
                    end = Some(row + 1);
                    target = arg;
                }
            }
            0..=17 => {
                if input.next()? >= 0x7c {
                    return None;
                }
                if end.is_none() || end == Some(row + 1) {
                    notes |= 1 << code;
                }
            }
            _ => return None,
        }
    }
    if !done && end.is_none() {
        return None;
    }
    Some((end.unwrap_or(32), target, sound || notes & *configured != 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmt_timer_and_title() {
        let mut b = [0u8; 230];
        b[..11].copy_from_slice(b"FMTracker\x01\x01");
        b[31..36].copy_from_slice(b"Pr\x82ci");
        b[215] = 23;
        b[219] = 1;
        b[221] = 49;
        b[222] = 128 + 22;
        b[223..].fill(128 + 23);
        let i = crate::probe(&mut &b[..], "test.FMT").unwrap();
        assert_eq!((i.title.as_str(), i.ms), ("Préci", 1318));
        assert_eq!(i.codec, Some(Codec::Render));
        b[219] = 0;
        assert!(crate::probe(&mut &b[..], "test.FMT").is_err());
        b[219] = 1;
        b[79] = 4;
        assert!(crate::probe(&mut &b[..], "test.FMT").is_err());
    }

    #[test]
    fn both_banks_and_jumps() {
        let mut b = vec![0; 1477];
        b[..2].copy_from_slice(b"gf");
        b[2..514].fill(b' ');
        b[514] = 2;
        b[515] = 1;
        for k in 0u16..128 {
            let p = 516 + 2 * usize::from(k);
            b[p..p + 2].copy_from_slice(&(k * 16).to_le_bytes());
        }
        b.extend([254, 17, 63, 17, 64, 255, 5, 252, 0, 255, 0]);
        let i = crate::probe(&mut &b[..], "test.667").unwrap();
        assert_eq!(i.ms, 8400);
        assert_eq!(i.codec, Some(Codec::Render));
        assert_ne!(render::identify("test.c67", &b), Some((4, 0)));
        b[1478] = 18;
        assert!(crate::probe(&mut &b[..], "test.667").is_err());
    }

    #[test]
    #[ignore = "needs codec/render/vgm/verify_dosfm.py --vectors"]
    fn native_vectors() {
        let root = std::path::PathBuf::from(std::env::var("FT_DOSFM_VECTORS").unwrap());
        let mut checked = 0;
        for line in std::fs::read_to_string(root.join("manifest.txt")).unwrap().lines() {
            let (name, value) = line.split_once(' ').unwrap();
            let frames = value.parse::<u64>().unwrap();
            let data = std::fs::read(root.join(name)).unwrap();
            let scanned = crate::probe(&mut &data[..], name);
            if frames == 0 {
                assert!(scanned.is_err(), "accepted {name}");
                continue;
            }
            let info = scanned.unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!(info.codec, Some(Codec::Render), "{name}");
            assert_eq!(info.rate, 32_728, "{name}");
            assert!((u64::from(info.ms)).abs_diff(frames * 1000 / 32_728) <= 1, "{name}");
            if name.ends_with(".fmt") {
                assert_eq!(info.title, "Précision", "{name}");
            }
            checked += 1;
        }
        assert!(checked >= 15);
    }
}
