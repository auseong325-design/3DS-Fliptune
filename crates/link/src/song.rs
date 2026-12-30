// SPDX-License-Identifier: MIT
use super::{word, Key, Lines, Pc, Player, Reply, Status};
use alloc::vec::Vec;

#[derive(Default)]
struct Part {
    serial: u8,
    total: usize,
    data: Vec<u8>,
    done: bool,
}

#[derive(Default)]
pub(super) struct Air {
    parts: [Part; 7],
    receipt: Option<super::Receipt>,
    serial: u8,
    last: Option<u64>,
    offset: usize,
    used: usize,
}
fn string(data: &[u8]) -> Reply<&str> {
    core::str::from_utf8(data).ok().filter(|s| !s.contains('\0')).ok_or(Status::Rejected)
}
fn decode(kind: usize, serial: u8, p: &[u8]) -> Reply<Pc<'_>> {
    Ok(match kind {
        1 if p.len() >= 2 && p[0] == 1 => Pc::Hello { name: string(&p[2..])?, counts: p[1] & 4 != 0 },
        2 if p.len() == 16 && p[0] <= 3 && p[1] <= 15 => Pc::State {
            state: p[0],
            controls: p[1],
            // Keep accepting the old reserved byte; never use it as a command.
            output: match p[3] {
                level @ (1..=101 | 127 | 129..=229) => level,
                _ => 0,
            },
            serial: p[2],
            ms: word(&p[4..]),
            length_ms: word(&p[8..]),
            local_seconds: word(&p[12..]),
        },
        3 => {
            let mut fields = p.split(|b| *b == 0);
            let mut take = || string(fields.next().ok_or(Status::Rejected)?);
            let song = Pc::Song { serial, title: take()?, artist: take()?, album: take()?, player: take()? };
            if fields.next() != Some(&[][..]) || fields.next().is_some() {
                return Err(Status::Rejected);
            }
            song
        }
        4 if p.is_empty() => Pc::Cover(p),
        4 if p.len() == 18436 && p.starts_with(&[96, 0, 96, 0]) => Pc::Cover(&p[4..]),
        5 => {
            let mut lines = Lines(p);
            while !lines.0.is_empty() {
                let (_, s) = lines.next().ok_or(Status::Rejected)?;
                if s.contains('\0') {
                    return Err(Status::Rejected);
                }
            }
            Pc::Lyrics(Lines(p))
        }
        6 if p.len() >= 2 && p[0] <= 4 && p[1] == 0 => Pc::Note { color: p[0], text: string(&p[2..])? },
        _ => return Err(Status::Rejected),
    })
}
fn letter(out: &mut [u8], used: &mut usize, kind: u8, serial: u8, value: u32) {
    let r = &mut out[*used..*used + 15];
    r.fill(0);
    r[0] = kind;
    r[1] = serial;
    r[2..6].copy_from_slice(&value.to_le_bytes());
    *used += 15
}
fn next(serial: &mut u8) -> u8 {
    *serial = serial.wrapping_add(1).max(1);
    *serial
}
impl Air {
    pub fn close(&mut self, p: &mut dyn Player) {
        if self.last.is_some() {
            p.pc(Pc::Bye);
        }
        *self = Self::default();
    }
    pub fn expire(&mut self, p: &mut dyn Player, now: u64) {
        if self.offset == 0 && self.last.is_some_and(|t| now.saturating_sub(t) >= 12000) {
            self.close(p)
        }
    }
    pub fn abort(&mut self) {
        self.used = 0;
        self.offset = 0
    }
    pub fn turn(&mut self, p: &mut dyn Player, now: u64, data: &[u8], out: &mut [u8]) -> Reply<Option<usize>> {
        if !data.len().is_multiple_of(63) {
            return Err(Status::Invalid);
        }
        if self.offset < data.len() {
            let msg = &data[self.offset..self.offset + 63];
            self.offset += 63;
            self.take(p, now, msg, out)?;
            return Ok(None);
        }
        if self.last.is_some() && self.used + 15 <= out.len() {
            if let Some(key) = p.key() {
                let (kind, value) = match key {
                    Key::Seek(ms) => (3, ms),
                    Key::Pause => (4, 0),
                    Key::Play => (5, 0),
                    Key::Next => (8, 0),
                    Key::Previous => (9, 0),
                    Key::Volume(db) => (10, db as u8 as u32),
                    Key::Mute => (11, 0),
                    Key::WantSong => (7, 3),
                    Key::WantCover => (7, 4),
                    Key::WantLyrics => (7, 5),
                };
                letter(out, &mut self.used, kind, next(&mut self.serial), value);
                return Ok(None);
            }
        }
        let n = self.used;
        self.abort();
        Ok(Some(n))
    }
    fn take(&mut self, p: &mut dyn Player, now: u64, b: &[u8], out: &mut [u8]) -> Reply<()> {
        let kind = b[0] as usize;
        let serial = b[1];
        let len = u16::from_le_bytes([b[2], b[3]]) as usize;
        let at = u16::from_le_bytes([b[4], b[5]]) as usize;
        let n = b[6] as usize;
        let limits = [0, 34, 16, 480, 18436, 24000, 402, 0];
        if !(1..=7).contains(&kind)
            || serial == 0
            || len > limits[kind]
            || n > 56
            || at + n > len
            || (len != 0 && n == 0)
        {
            return Err(Status::Invalid);
        }
        if kind == 7 {
            let offset = self.offset;
            self.close(p);
            self.offset = offset;
            return Ok(());
        }
        self.last = Some(now);
        let part = &mut self.parts[kind];
        if serial != part.serial || part.total != len || (kind <= 2 && at == 0) {
            part.data.clear();
            part.data.try_reserve_exact(len).map_err(|_| Status::Space)?;
            part.total = len;
            part.serial = serial;
            part.done = false;
            if kind == 6 {
                self.receipt = None
            }
        }
        if part.done {
            if kind == 6 {
                if let Some(receipt) = self.receipt {
                    letter(out, &mut self.used, 6, serial, receipt as u32)
                }
            }
            return Ok(());
        }
        if part.data.len() < at {
            letter(out, &mut self.used, 2, serial, kind as u32 | ((part.data.len() as u32) << 16));
            return Ok(());
        }
        if part.data.len() > at {
            return Ok(());
        }
        part.data.extend_from_slice(&b[7..7 + n]);
        if part.data.len() == len {
            let msg = match decode(kind, serial, &part.data) {
                Ok(v) => v,
                Err(e) => {
                    part.data.clear();
                    return Err(e);
                }
            };
            let result = p.pc(msg);
            part.done = true;
            match kind {
                1 => letter(out, &mut self.used, 1, next(&mut self.serial), 1 + 256 * u32::from(p.keeps_notes())),
                6 => {
                    self.receipt = Some(result);
                    letter(out, &mut self.used, 6, serial, result as u32)
                }
                _ => {}
            }
        }
        Ok(())
    }
}
