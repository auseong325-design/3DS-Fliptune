// SPDX-License-Identifier: MIT
//! Text interchange for user-supplied cylinders. The caller owns both buffers.
use super::musicbox::*;
use core::fmt::{self, Write};

pub const MB_NOTE: [&str; 18] =
    ["G4", "A4", "B4", "C5", "D5", "E5", "F5", "G5", "G#5", "A5", "B5", "C6", "D6", "D#6", "E6", "F6", "F#6", "G6"];
fn blank(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b',' | b';' | b'\r')
}
fn trim(mut s: &[u8]) -> &[u8] {
    while s.first().is_some_and(|&c| blank(c)) {
        s = &s[1..];
    }
    while s.last().is_some_and(|&c| blank(c)) {
        s = &s[..s.len() - 1];
    }
    s
}
fn note(s: &[u8]) -> Option<usize> {
    let (&head, tail) = s.split_first()?;
    let base = *[9, 11, 0, 2, 4, 5, 7].get(head.to_ascii_lowercase().checked_sub(b'a')? as usize)?;
    let (delta, digit) = match *tail {
        [n] => (0, n),
        [b'#', n] => (1, n),
        [b'b', n] => (-1, n),
        _ => return None,
    };
    if !digit.is_ascii_digit() {
        return None;
    }
    let half = base + delta + 12 * i32::from(digit - b'0');
    [55, 57, 59, 60, 62, 64, 65, 67, 68, 69, 71, 72, 74, 75, 76, 77, 78, 79].iter().position(|&v| v == half)
}
fn copy(out: &mut [u8], src: &[u8]) -> usize {
    if out.is_empty() {
        return 0;
    }
    let mut n = src.len().min(out.len() - 1);
    while n > 0 && src.get(n).is_some_and(|&b| b & 192 == 128) {
        n -= 1;
    }
    out[..n].copy_from_slice(&src[..n]);
    out[n] = 0;
    n
}
fn word(s: &[u8]) -> &[u8] {
    s.split(|&b| b == 0).next().unwrap_or_default()
}
pub fn mb_word(out: &mut [u8], both: &[u8], english: bool) -> usize {
    let s = word(both);
    copy(
        out,
        match s.iter().position(|&b| b == b'|') {
            Some(i) if english => &s[i + 1..],
            Some(i) => &s[..i],
            None => s,
        },
    )
}
pub fn mb_read(t: &mut MbTune, text: &[u8]) -> bool {
    mb_clear(t, MB_LEAST);
    if text.contains(&0) {
        return false;
    }
    let mut n = 0;
    for line in text.strip_prefix(&[239, 187, 191]).unwrap_or(text).split(|&b| b == 10) {
        let line = trim(line);
        if matches!(line.first(), None | Some(b'#' | b'/')) {
            continue;
        }
        if let Some(i) = line.iter().position(|&b| b == b':') {
            let k = trim(&line[..i]);
            let s = trim(&line[i + 1..]);
            let number =
                || s.iter().take_while(|b| b.is_ascii_digit()).take(6).fold(0i32, |a, b| a * 10 + i32::from(b - b'0'));
            if k.eq_ignore_ascii_case(b"title") || k.eq_ignore_ascii_case(b"by") {
                let dest = if k.len() == 5 { &mut t.title } else { &mut t.by };
                let len = copy(dest, s);
                for b in &mut dest[..len] {
                    if *b < 32 {
                        *b = 32;
                    }
                }
                continue;
            }
            if k.eq_ignore_ascii_case(b"tempo") {
                let v = number();
                if v != 0 {
                    t.tempo = v.clamp(30, 900) as i16;
                }
                continue;
            }
            if k.eq_ignore_ascii_case(b"beat") {
                t.beat = number().clamp(1, 12) as u8;
                continue;
            }
            if k.eq_ignore_ascii_case(b"bar") {
                t.bar = number().clamp(1, 12) as u8;
                continue;
            }
        }
        let pins = line.split(|&b| blank(b)).filter_map(note).fold(0, |a, i| a | (1 << i));
        if pins != 0 || matches!(line[0], b'-' | b'.') {
            t.pin[n] = pins;
            n += 1;
            if n == 144 {
                break;
            }
        }
    }
    t.steps = (n as i16).max(16);
    n > 0
}
struct Buffer<'a>(&'a mut [u8], usize);
impl Buffer<'_> {
    fn put(&mut self, s: &[u8]) -> fmt::Result {
        let end = self.1 + s.len();
        if end >= self.0.len() {
            return Err(fmt::Error);
        }
        self.0[self.1..end].copy_from_slice(s);
        self.1 = end;
        self.0[end] = 0;
        Ok(())
    }
    fn encode(&mut self, t: &MbTune) -> fmt::Result {
        self.write_str(HEADER)?;
        self.put(word(&t.title))?;
        self.write_str("\nby: ")?;
        self.put(word(&t.by))?;
        writeln!(self, "\ntempo: {}\nbeat: {}\nbar: {}", t.tempo, t.beat, t.bar)?;
        let bar = usize::from(t.beat) * usize::from(t.bar);
        for (i, &mask) in t.pin.iter().take(t.steps.max(0) as usize).enumerate() {
            if bar != 0 && i % bar == 0 {
                self.write_char('\n')?;
            }
            let mut any = false;
            for (j, name) in MB_NOTE.iter().enumerate() {
                if (mask >> j) & 1 != 0 {
                    if any {
                        self.write_char(' ')?;
                    }
                    self.write_str(name)?;
                    any = true;
                }
            }
            self.write_str(if any { "\n" } else { "-\n" })?;
        }
        Ok(())
    }
}
impl Write for Buffer<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.put(s.as_bytes())
    }
}
pub fn mb_write(t: &MbTune, out: &mut [u8]) -> usize {
    let mut b = Buffer(out, 0);
    if b.encode(t).is_err() {
        0
    } else {
        b.1
    }
}
#[test]
fn empty_cylinder_roundtrip() {
    let mut t = MbTune::default();
    assert!(mb_read(&mut t, b"tempo: 120\n-\n"));
    let mut buf = [0; 1024];
    let n = mb_write(&t, &mut buf);
    let mut restored = MbTune::default();
    assert!(mb_read(&mut restored, &buf[..n]));
    assert_eq!(restored, t);
    assert!(!mb_read(&mut restored, b"-\0"));
    assert_eq!(mb_write(&t, &mut []), 0);
}

const HEADER:&str="# 오르골 곡. 한 줄이 한 칸이고, 위에서 아래로 연주해요.\n# 함께 울릴 음은 빈칸으로 띄워 적고, 쉬는 칸은 - 로 적어요. 빈 줄은 세지 않아요.\n# A tune for the music box. One line is one step, played from top to bottom:\n# notes that sound together with spaces between, - for a rest. Empty lines do not count.\n# 16-144\n# G4 A4 B4 C5 D5 E5 F5 G5 G#5 A5 B5 C6 D6 D#6 E6 F6 F#6 G6\n# tempo: 1분에 지나가는 칸 / steps a minute. beat: 한 박의 칸 / steps in a beat. bar: 한 마디의 박 / beats in a bar\ntitle: ";
