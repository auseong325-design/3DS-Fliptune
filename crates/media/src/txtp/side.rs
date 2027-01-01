// SPDX-License-Identifier: MIT
//! Fail early for required side files that a computed-music renderer would
//! otherwise only request after opening. The renderer still validates contents.
use super::*;

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

#[inline(never)]
pub(super) fn check(src: &mut dyn Source, name: &str, head: &[u8], near: &dyn Beside, song: u16) -> Res<()> {
    let ext = files::ext(name);
    let kind = render::identify(name, head).map(|x| x.0);
    let new = new_ending(&ext) || kind.is_some_and(render::new_kind);
    if new && !near.new_console() {
        return Err(Error::TooHeavy);
    }
    let stem = files::stem(name);
    let side = |suffix| near.open(&alloc::format!("{stem}.{suffix}"));
    if head.starts_with(b"PSF") && kind.is_some() {
        let version = *head.get(3).ok_or(Error::Short)?;
        psf(src, version, near, ext.starts_with("mini"))?;
    } else if kind == Some(render::ATARI) && matches!(ext.as_str(), "md1" | "md2") {
        let upper = name.as_bytes()[name.len() - 3] == b'M';
        for (i, suffix) in (if upper { ["D15", "D8"] } else { ["d15", "d8"] }).into_iter().enumerate() {
            if i == 0 && ext == "md2" {
                continue;
            }
            match side(suffix) {
                Ok(mut s) => {
                    if valid_pages(&mut *s)? {
                        return Ok(());
                    }
                }
                Err(Error::Missing) => (),
                Err(e) => return Err(e),
            }
        }
        return Err(Error::Missing);
    } else if head.starts_with(b"SSAR") {
        let (bank, several) = row_bank(src, head, song)?;
        match side("sdat") {
            Ok(mut f) => archive(&mut *f, bank)?,
            Err(Error::Missing) => {
                if several {
                    return Err(Error::Missing);
                }
                sbnk(&mut *side("sbnk")?)?;
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn valid_pages(src: &mut dyn Source) -> Res<bool> {
    if !(288..=12320).contains(&src.len()) {
        return Ok(false);
    }
    let mut p = [0; 32];
    src.read_full(0, &mut p)?;
    let mut end = p[0];
    let mut empty = false;
    for (&a, &b) in p[..16].iter().zip(&p[16..]) {
        if a == 0 && b == 0 {
            empty = true;
            continue;
        }
        if empty || a != end || b <= a {
            return Ok(false);
        }
        end = b;
    }
    Ok(p[0] != 0 && end > p[0] && 32 + 256 * u64::from(end - p[0]) <= src.len())
}

fn sbnk(src: &mut dyn Source) -> Res<()> {
    let mut h = [0; 60];
    src.read_full(0, &mut h)?;
    let n = word(&h, 8);
    if &h[..4] != b"SBNK"
        || &h[16..20] != b"DATA"
        || src.len() > 1 << 20
        || n < 60
        || u64::from(n) > src.len()
        || word(&h, 56) > (n - 60) / 4
    {
        return Err(BAD);
    }
    Ok(())
}

// Inspect just the selected INFO bank entry and its FAT row. The regular
// archive probe enumerates songs, which need not exist in this side file.
fn archive(src: &mut dyn Source, index: u16) -> Res<()> {
    let mut h = [0; 64];
    src.read_full(0, &mut h)?;
    if &h[..4] != b"SDAT" || u16::from_le_bytes([h[12], h[13]]) > 64 {
        return Err(BAD);
    }
    let info = u64::from(word(&h, 24));
    let size = word(&h, 28);
    let fat = u64::from(word(&h, 32));
    let space = word(&h, 36);
    if !(40..=1 << 20).contains(&size)
        || space < 12
        || info + u64::from(size) > src.len()
        || fat + u64::from(space) > src.len()
    {
        return Err(BAD);
    }
    src.read_full(info, &mut h[..20])?;
    if &h[..4] != b"INFO" {
        return Err(BAD);
    }
    let list = word(&h, 16);
    let id = u32::from(index);
    if list < 40 || list > size - 4 || id >= (size - 4 - list) / 4 {
        return Err(Error::Missing);
    }
    let pos = info + u64::from(list);
    src.read_full(pos, &mut h[..4])?;
    if id >= word(&h, 0) || word(&h, 0) > (size - list - 4) / 4 {
        return Err(Error::Missing);
    }
    src.read_full(pos + 4 + 4 * u64::from(id), &mut h[..4])?;
    let entry = word(&h, 0);
    if entry < 40 || entry > size - 12 {
        return Err(Error::Missing);
    }
    src.read_full(info + u64::from(entry), &mut h[..2])?;
    let file = u32::from(u16::from_le_bytes([h[0], h[1]]));
    if file >= (space - 12) / 16 {
        return Err(Error::Missing);
    }
    src.read_full(fat + 12 + 16 * u64::from(file), &mut h[..8])?;
    let at = u64::from(word(&h, 0));
    let len = u64::from(word(&h, 4));
    if !(64..0x40000000).contains(&at) || at + len > src.len() {
        return Err(BAD);
    }
    sbnk(&mut Part { src, at, len })
}

// Detached banks can only describe one bank number. As in the renderer,
// unused rows do not participate. The main probe has validated the index.
#[inline(never)]
fn row_bank(src: &mut dyn Source, h: &[u8], mut song: u16) -> Res<(u16, bool)> {
    if h.len() < 32 {
        return Err(Error::Short);
    }
    let n = word(h, 28);
    let space = word(h, 8).checked_sub(word(h, 24)).ok_or(BAD)?;
    if n > 65536 {
        return Err(Error::TooBig);
    }
    let mut rows = [0; 12 * 32];
    let mut first = None;
    let mut separate = false;
    let mut selected = None;
    for start in (0..n).step_by(32) {
        let group = &mut rows[..(n - start).min(32) as usize * 12];
        src.read_full(32 + 12 * u64::from(start), group)?;
        for row in group.as_chunks::<12>().0 {
            if word(row, 0) >= space || row[6] > 127 {
                continue;
            }
            let bank = u16::from_le_bytes([row[4], row[5]]);
            if first.replace(bank).is_some_and(|b| b != bank) {
                separate = true;
            }
            if song > 0 {
                song -= 1;
                if song == 0 {
                    selected = Some(bank);
                }
            }
        }
    }
    Ok((selected.ok_or(Error::Missing)?, separate))
}

// Match the bounded PSF container walk without inflating a program during
// indexing. One file handle and one tag buffer at a time. Libraries in an
// overlay chain are all resolved from the selected song's directory.
fn psf(src: &mut dyn Source, version: u8, near: &dyn Beside, mini: bool) -> Res<()> {
    let mut files = 0;
    let mut todo = Vec::new();
    let mut collect = |src: &mut dyn Source, todo: &mut Vec<(Vec<u8>, u8)>, depth: u8| -> Res<()> {
        let mut h = [0; 16];
        src.read_full(0, &mut h)?;
        if &h[..3] != b"PSF" || h[3] != version {
            return Err(BAD);
        }
        let at = 16 + u64::from(word(&h, 4)) + u64::from(word(&h, 8));
        let n = src.len().checked_sub(at).ok_or(Error::Short)?;
        if n < 5 {
            return Ok(());
        }
        let mut mark = [0; 5];
        src.read_full(at, &mut mark)?;
        if &mark != b"[TAG]" {
            return Ok(());
        }
        if n > 50_005 {
            return Err(Error::TooBig);
        }
        let mut tags = zeros(n as usize - 5)?;
        src.read_full(at + 5, &mut tags)?;
        let mut keys = 0u32;
        for line in tags.split(|&b| b == b'\n') {
            let Some(eq) = line.iter().position(|&b| b == b'=') else { continue };
            let key = line[..eq].trim_ascii();
            if !key.get(..4).is_some_and(|k| k.eq_ignore_ascii_case(b"_lib")) {
                continue;
            }
            let index = match &key[4..] {
                b"" => 1,
                [c @ b'2'..=b'9'] => *c - b'0',
                [a @ b'1'..=b'2', b @ b'0'..=b'9'] => 10 * (*a - b'0') + (*b - b'0'),
                _ => return Err(BAD),
            };
            let raw = line[eq + 1..].trim_ascii();
            if raw.is_empty()
                || raw.len() >= 256
                || raw.starts_with(b"/")
                || raw.starts_with(b"\\")
                || raw.iter().any(|&b| b < 32 || matches!(b, b':' | b'*'))
                || keys & (1 << index) != 0
            {
                return Err(BAD);
            }
            if files >= 24 || depth >= 6 {
                return Err(Error::TooBig);
            }
            keys |= 1 << index;
            files += 1;
            todo.try_reserve(1).map_err(|_| Error::NoMemory)?;
            todo.push((raw.to_vec(), depth + 1));
        }
        // A gap in _lib2, _lib3, ... would silently skip later patches.
        if keys >= 4 && !(keys | 3).wrapping_add(1).is_power_of_two() {
            return Err(BAD);
        }
        Ok(())
    };
    collect(src, &mut todo, 0)?;
    if mini && todo.is_empty() {
        return Err(Error::Missing);
    }
    while let Some((raw, depth)) = todo.pop() {
        if near.cancelled() {
            return Err(Error::Stopped);
        }
        let mut found = false;
        for file in render::names(&raw) {
            match near.open(&file) {
                Ok(mut library) => {
                    collect(&mut *library, &mut todo, depth)?;
                    found = true;
                    break;
                }
                Err(Error::Missing) => (),
                Err(e) => return Err(e),
            }
        }
        if !found {
            return Err(Error::Missing);
        }
    }
    Ok(())
}
