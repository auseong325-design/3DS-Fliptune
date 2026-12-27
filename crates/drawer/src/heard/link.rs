// SPDX-License-Identifier: MIT
//! The PC asks for DSM1, including the origin of each count. Do not fold
//! incoming rows into our append log: it would count them again on return.
use super::*;
use alloc::collections::BTreeSet;
use ft_base::crc32;

const BYTES: usize = 60000;
#[derive(Default)]
struct Sides {
    gone: BTreeSet<u32>,
    rows: Vec<(u32, Heard)>,
}
fn ym(m: &str) -> Res<()> {
    if m.len() != 7 || !matches!(year_month(m), Some((2000..=2099, _))) {
        return Err(BAD);
    }
    Ok(())
}
impl Sides {
    fn put(&mut self, id: u32, mut h: Heard) -> Res<()> {
        if self.gone.contains(&id) {
            return Ok(());
        }
        if let Some((_, a)) = self.rows.iter_mut().find(|(k, b)| *k == id && b.same(&h)) {
            if a.last > h.last {
                core::mem::swap(a, &mut h)
            }
            h.count = h.count.max(a.count);
            h.days |= a.days;
            *a = h;
        } else {
            if self.rows.len() >= 1000 {
                return Err(Error::TooBig);
            }
            self.rows.try_reserve(1).map_err(|_| Error::NoMemory)?;
            self.rows.push((id, h))
        }
        Ok(())
    }
    fn take(&mut self, m: &str, own: u32, s: &str) -> Res<()> {
        if s.is_empty() {
            return Ok(());
        }
        let mut it = s.lines();
        if it.next() != Some(&format!("#heard 1 {m}")) {
            return Err(BAD);
        }
        for line in it {
            let (key, val) = line.split_once('\t').ok_or(BAD)?;
            let gone = key == "gone";
            let id = u32::from_str_radix(if gone { val } else { key }, 16).ok().filter(|x| *x != 0).ok_or(BAD)?;
            if id == own {
                continue;
            }
            if gone {
                self.gone.insert(id);
                if self.gone.len() > 200 {
                    return Err(Error::TooBig);
                }
                self.rows.retain(|(k, _)| *k != id);
            } else {
                let normalized = format!("{id:08x}\t{val}");
                self.put(id, Heard::read(normalized.as_bytes(), true).ok_or(BAD)?)?;
            }
        }
        Ok(())
    }
    fn load(fs: &dyn Files, m: &str, own: u32) -> Res<Self> {
        ym(m)?;
        let mut a = Self::default();
        let bytes = text(fs, &format!("{ROOT}/Heard/{m}.pc"))?;
        a.take(m, own, core::str::from_utf8(&bytes).map_err(|_| BAD)?)?;
        Ok(a)
    }
    fn pack(&self, m: &str) -> Res<String> {
        let mut body = format!("#heard 1 {m}\n");
        body.try_reserve_exact(BYTES).map_err(|_| Error::NoMemory)?;
        for id in &self.gone {
            body.push_str(&format!("gone\t{id:08X}\n"))
        }
        for (id, h) in &self.rows {
            let path = h.path.strip_prefix("3ds/Fliptune/").unwrap_or(&h.path);
            let path = if path.len() < 256 { path } else { "" };
            if h.title.is_empty() && path.is_empty() {
                continue;
            }
            let line = format!(
                "{id:08X}\t{}\t{:08X}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                h.count.min(65535),
                h.days,
                h.last,
                h.seconds,
                h.cue,
                field(path, 255),
                field(&h.title, 95),
                field(&h.artist, 63)
            );
            if body.len() + line.len() > BYTES {
                return Err(Error::TooBig);
            }
            body.push_str(&line);
        }
        Ok(body)
    }
}
pub fn merge(fs: &dyn Files, own: u32, s: &str) -> Res<()> {
    let m = s.get(9..16).ok_or(BAD)?;
    let mut tx = Tx::begin(fs)?;
    let mut a = Sides::load(fs, m, own)?;
    a.take(m, own, s)?;
    let body = a.pack(m)?;
    tx.write(&format!("Heard/{m}.pc"), |sink| sink.put(body.as_bytes()))?;
    tx.commit()
}
pub fn export(fs: &dyn Files, m: &str, own: u32) -> Res<Vec<u8>> {
    let mut a = Sides::load(fs, m, own)?;
    let mut local = Sum::default();
    local.take(&text(fs, &format!("{ROOT}/Heard/{m}.txt"))?, false);
    for h in local.sorted() {
        a.put(own, h)?;
    }
    if a.rows.is_empty() && a.gone.is_empty() {
        return Err(Error::Missing);
    }
    let body = a.pack(m)?;
    let mut out = format!("#DSM1 {:08X} {:08X}\n", body.len(), crc32(0, body.as_bytes())).into_bytes();
    out.try_reserve_exact(body.len()).map_err(|_| Error::NoMemory)?;
    out.extend_from_slice(body.as_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::{Mem, Mortal};
    const A: &str = "#heard 1 2026-12\n0000000A\t2\t1\t5\t33\t0\tmusic/t\tT\tA\n";
    const B: &str = "#heard 1 2026-12\n0000000A\t3\t2\t7\t33\t0\tmusic/t\tT\tA\n";
    #[test]
    fn round_trip_and_deletion() {
        let fs = Mem::new();
        let d = Date { year: 2026, month: 12, day: 3, ..Date::default() };
        heard(&fs, &Heard::new("/3ds/Fliptune/music/t", "T", "A", 33, 0, d), d).unwrap();
        for s in [A, B, A] {
            merge(&fs, 1, s).unwrap()
        }
        let b = export(&fs, "2026-12", 1).unwrap();
        let s = core::str::from_utf8(&b[24..]).unwrap();
        assert_eq!(&b[..24], format!("#DSM1 {:08X} {:08X}\n", s.len(), crc32(0, s.as_bytes())).as_bytes());
        assert!(s.contains("0000000A\t3\t00000003") && s.contains("00000001\t1"));
        merge(&fs, 1, s).unwrap();
        assert_eq!(month(&fs, 2026, 12).unwrap()[0].count, 4);
        merge(&fs, 1, "#heard 1 2026-12\ngone\t0000000A\n").unwrap();
        merge(&fs, 1, B).unwrap();
        assert_eq!(month(&fs, 2026, 12).unwrap()[0].count, 1);
    }
    #[test]
    fn every_cut_is_one_whole_month() {
        for at in 0..220 {
            let fs = Mem::new();
            merge(&fs, 1, A).unwrap();
            let _ = merge(&Mortal::new(&fs, at), 1, B);
            store::settle(&fs).unwrap();
            let list = month(&fs, 2026, 12).unwrap();
            assert_eq!(list.len(), 1);
            assert!([(2, 1), (3, 3)].contains(&(list[0].count, list[0].days)));
        }
    }
}
