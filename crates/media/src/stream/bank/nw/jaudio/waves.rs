// SPDX-License-Identifier: MIT
//! Resolve WSYS control IDs to individual waves. The order of the records in
//! WINF is not a wave ID. Only referenced audio is read from each AW.
use super::*;

pub(super) struct Directory {
    d: Data,
    entries: Vec<(u16, u16, usize)>,
    pub(super) groups: usize,
}

fn block(d: &Data, offset: usize, tag: &[u8; 4]) -> Res<usize> {
    let p = ptr(d, offset)?;
    if d.data::<4>(p)? != *tag {
        return Err(BAD_J);
    }
    Ok(p)
}
impl Directory {
    pub(super) fn read(s: File) -> Res<Self> {
        let d = header(s, b"WSYS")?;
        let info = block(&d, 16, b"WINF")?;
        let scene = block(&d, 20, b"WBCT")?;
        let groups = d.count(info + 4, 4)?;
        if !(1..=256).contains(&groups) || d.count(scene + 8, 4)? != groups {
            return Err(BAD_J);
        }
        let mut entries = Vec::new();
        for g in 0..groups {
            let a = ptr(&d, info + 8 + 4 * g)?;
            let b = block(&d, scene + 12 + 4 * g, b"SCNE")?;
            let c = block(&d, b + 12, b"C-DF")?;
            let n = d.count(a + 112, 4)?;
            if d.count(c + 4, 4)? != n || n + entries.len() > 16384 {
                return Err(BAD_J);
            }
            entries.try_reserve(n).map_err(|_| Error::NoMemory)?;
            for j in 0..n {
                let id = ptr(&d, c + 8 + 4 * j)?;
                let wave = ptr(&d, a + 116 + 4 * j)?;
                entries.push((d.short(id + 2)?, g as u16, wave));
            }
        }
        entries.sort_unstable_by_key(|x| x.0);
        if entries.is_empty() || entries.windows(2).any(|w| w[0].0 == w[1].0) {
            return Err(BAD_J);
        }
        Ok(Self { d, entries, groups })
    }
    pub(super) fn find(&self, system: u16, id: u16) -> Res<(WaveId, u8)> {
        if self.d.word(8)? != system as u32 {
            return Err(Error::Missing);
        }
        let i = self.entries.binary_search_by_key(&id, |x| x.0).map_err(|_| Error::Missing)?;
        let (_, g, p) = self.entries[i];
        let root = self.d.byte(p + 2)?;
        if root > 127 {
            return Err(BAD_J);
        }
        Ok((WaveId(g.into(), p as u32), root))
    }
    pub(super) fn load(
        &self,
        s: File,
        p: usize,
        left: usize,
        work: Option<&mut [u8]>,
        beside: Option<&dyn Beside>,
    ) -> Res<voices::Wave> {
        let d = &self.d;
        let format = d.byte(p + 1)?;
        let rate = d.real(p + 4)?;
        if !(1000.0..=192000.0).contains(&rate) {
            return Err(BAD_J);
        }
        let mut pos = d.word(p + 8)? as u64;
        let bytes = d.word(p + 12)? as u64;
        let total = d.word(p + 28)? as u64;
        let (block, frames) = match format {
            0 => (9, 16),
            1 => (5, 16),
            2 => (1, 1),
            3 => (2, 1),
            _ => return Err(UNSUP),
        };
        if total == 0 || pos + bytes > s.len() || total.div_ceil(frames) * block > bytes {
            return Err(Error::Short);
        }
        let (end, repeat) = match d.word(p + 16)? {
            0 => (total, 0),
            1 | 0xffff_ffff => {
                let start = d.word(p + 20)? as u64;
                let end = d.word(p + 24)? as u64;
                if start >= end || end > total {
                    return Err(BAD_J);
                }
                (end, (end - start) as u32)
            }
            _ => return Err(UNSUP),
        };
        if end + 17 > left as u64 {
            return Err(Error::TooBig);
        }
        let Some(work) = work else {
            return voices::description(1, (rate + 0.5) as u32, end as u32, repeat);
        };
        let mut pcm = Vec::new();
        pcm.try_reserve_exact(end as usize + 17).map_err(|_| Error::NoMemory)?;
        let mut last = [0i32; 2];
        let mut remain = end.div_ceil(frames) * block;
        while remain != 0 {
            if beside.is_some_and(|b| b.cancelled()) {
                return Err(Error::Stopped);
            }
            let len = remain.min(work.len() as u64 / block * block);
            let buf = &mut work[..len as usize];
            s.read_full(pos, buf)?;
            pos += len;
            remain -= len;
            match format {
                2 => pcm.extend(buf.iter().map(|&x| (x as i8 as i16) << 8)),
                3 => pcm.extend(buf.chunks_exact(2).map(|x| i16::from_be_bytes([x[0], x[1]]))),
                _ => {
                    for unit in buf.chunks_exact(block as usize) {
                        afc(unit, &mut last, &mut pcm, end as usize);
                    }
                }
            }
        }
        voices::from_pcm(pcm, 1, (rate + 0.5) as u32, repeat)
    }
}

// AFC predictor pairs in Q11, indexed by the low nibble of the frame header.
// Both encodings carry sixteen deltas, most significant bits first.
fn afc(b: &[u8], hist: &mut [i32; 2], pcm: &mut Vec<i16>, limit: usize) {
    const PRED: [(i32, i32); 16] = [
        (0, 0),
        (2048, 0),
        (0, 2048),
        (1024, 1024),
        (4096, -2048),
        (3584, -1536),
        (3072, -1024),
        (4608, -2560),
        (4200, -2248),
        (4800, -2300),
        (5120, -3072),
        (2048, -2048),
        (1024, -1024),
        (-1024, 1024),
        (-1024, 0),
        (-2048, 0),
    ];
    let bits = if b.len() == 9 { 4 } else { 2 };
    let shift = (b[0] >> 4) as usize + 4 - bits;
    let (a, c) = PRED[(b[0] & 15) as usize];
    for i in 0..16.min(limit - pcm.len()) {
        let pos = i * bits;
        let code = (b[1 + pos / 8] << (pos % 8)) as i8 >> (8 - bits);
        let val = ((code as i32) << shift) + ((a * hist[0] + c * hist[1]) >> 11);
        hist[1] = hist[0];
        hist[0] = val.clamp(-32768, 32767);
        pcm.push(hist[0] as i16);
    }
}
