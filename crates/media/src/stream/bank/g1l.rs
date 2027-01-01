// SPDX-License-Identifier: MIT
//! G1L preserves the directory order, including repeated tracks. Only the
//! next *greater* position bounds a member, not the following entry.
use super::*;

pub(super) fn read(h: &mut Head, list: &mut List, big: bool) -> Res<()> {
    h.big = big;
    if &h.id(4)? != b"0000" {
        return Err(Error::Unsupported("G1L version"));
    }
    let size = h.off(8)?;
    let end = if size == 0 { h.w.len() } else { size };
    let kind = h.d(16)?;
    if !matches!(kind, 0 | 1 | 6 | 9 | 10) {
        return Err(Error::Unsupported("G1L coding"));
    }
    let n = h.count(20)? as usize;
    let data = h.off(12)?.max(24 + n as u64 * 4);
    if n == 0 || end > h.w.len() || data >= end {
        return Err(BAD);
    }
    if list.want > n {
        return Err(Error::Missing);
    }
    let mut directory = Vec::new();
    let mut bounds = Vec::new();
    directory.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
    bounds.try_reserve_exact(n + 1).map_err(|_| Error::NoMemory)?;
    for i in 0..n {
        let p = h.off(24 + i as u64 * 4)?;
        if p < data || p >= end {
            return Err(BAD);
        }
        directory.push(p);
    }
    bounds.extend_from_slice(&directory);
    bounds.sort_unstable();
    bounds.dedup();
    bounds.push(end);
    for (i, &at) in directory.iter().enumerate() {
        // While opening a track we only need its payload. Probing also
        // records each WiiBGM duration, with a bounded number of card seeks.
        let next = bounds[bounds.partition_point(|&pos| pos <= at)];
        let mut item = Item { at, len: next - at, ..Default::default() };
        if list.want == i + 1 || list.want == 0 && (n <= 512 || i == 0) {
            match kind {
                9 => {
                    let (ch, rate, frames, from) = super::super::recordings::wii_header(h, at, next)?;
                    item.ch = ch;
                    item.rate = rate;
                    item.frames = frames;
                    if from > 0 {
                        item.from = from;
                        item.to = frames;
                    }
                }
                1 | 6 => {
                    h.big = false;
                    if item.len < 12 || &h.id(at)? != b"RIFF" || &h.id(at + 8)? != b"WAVE" {
                        return Err(Error::Unsupported("G1L RIFF"));
                    }
                    let bytes = h.off(at + 4)? + 8;
                    if !(12..=item.len).contains(&bytes) {
                        return Err(Error::Short);
                    }
                    item.len = bytes;
                }
                0 | 10 => {
                    if item.len < 36 || &h.id(at)? != b"KOVS" || &h.id(at + 32)? != b"OggS" {
                        return Err(Error::Unsupported("G1L KOVS"));
                    }
                    item.at += 32;
                    item.len -= 32;
                }
                _ => return Err(BAD),
            }
        }
        list.add(h, item, String::new())?;
        if list.want == i + 1 {
            break;
        }
    }
    Ok(())
}
