// SPDX-License-Identifier: MIT
use super::*;

fn trim(b: &[u8]) -> &[u8] {
    b.trim_ascii()
}
fn number(b: &mut &[u8]) -> Res<u16> {
    let n = b.iter().take_while(|x| x.is_ascii_digit()).count();
    if n == 0 || n > 4 {
        return Err(BAD);
    }
    let v = b[..n].iter().fold(0u16, |v, x| v * 10 + (x - b'0') as u16);
    *b = &b[n..];
    Ok(v)
}
fn decimal(mut b: &[u8]) -> Res<u16> {
    let v = number(&mut b)?;
    if b.is_empty() {
        Ok(v)
    } else {
        Err(BAD)
    }
}
fn pop(b: &mut &[u8]) -> Res<u8> {
    let (&first, tail) = b.split_first().ok_or(BAD)?;
    *b = tail;
    Ok(first)
}
fn take(b: &mut &[u8], key: &[u8]) -> bool {
    if b.get(..key.len()).is_some_and(|p| p.eq_ignore_ascii_case(key)) {
        *b = &b[key.len()..];
        true
    } else {
        false
    }
}
fn field(b: &[u8]) -> String {
    let b = trim(b);
    ft_text::charset::decode(b, ft_text::charset::guess(b))
}
fn pitch(c: u8, oct: u8, change: i16) -> Res<Option<i16>> {
    let tone = match c.to_ascii_lowercase() {
        b'p' | b'r' if change == 0 => return Ok(None),
        b'c' => 0,
        b'd' => 2,
        b'e' => 4,
        b'f' => 5,
        b'g' => 7,
        b'a' => 9,
        b'b' | b'h' => 11,
        _ => return Err(BAD),
    };
    Ok(Some((oct as i16 + 1) * 12 + tone + change))
}
fn modifier(b: &mut &[u8]) -> u8 {
    if take(b, b"..") || take(b, b":") {
        2
    } else if take(b, b".") {
        1
    } else if take(b, b";") {
        3
    } else {
        0
    }
}
fn tempo(score: &mut Score, n: u16) -> Res<()> {
    if !(20..=900).contains(&n) {
        return Err(BAD);
    }
    score.bpm = n;
    Ok(())
}
fn duration(n: u16) -> Res<u8> {
    if n.is_power_of_two() && n <= 64 {
        Ok(n.trailing_zeros() as u8)
    } else {
        Err(BAD)
    }
}
fn style(s: &mut Score, b: &[u8]) -> Res<()> {
    s.style = match b {
        b"n" | b"N" | b"0" => 0,
        b"c" | b"C" | b"1" => 1,
        b"s" | b"S" | b"2" => 2,
        _ => return Err(BAD),
    };
    Ok(())
}
fn rtttl(input: &[u8], s: &mut Score) -> Res<()> {
    let mut it = input.splitn(3, |&x| x == b':');
    s.title = field(it.next().ok_or(BAD)?);
    let settings = trim(it.next().ok_or(BAD)?);
    let source = trim(it.next().ok_or(BAD)?);
    let mut dur = 2;
    let mut octave = 6;
    s.bpm = 63;
    let mut loops = 0;
    for key in settings.split(|&c| c == b',').map(trim).filter(|k| !k.is_empty()) {
        let mut pair = key.splitn(2, |&c| c == b'=');
        let name = trim(pair.next().ok_or(BAD)?);
        let value = trim(pair.next().ok_or(BAD)?);
        match name {
            b"d" | b"D" => dur = duration(decimal(value)?)?,
            b"o" | b"O" => octave = u8::try_from(decimal(value)?).map_err(|_| BAD)?,
            b"b" | b"B" => tempo(s, decimal(value)?)?,
            b"s" | b"S" => style(s, value)?,
            b"l" | b"L" => loops = decimal(value)?,
            _ => return Err(BAD),
        }
    }
    if octave > 8 || loops > 14 {
        return Err(BAD);
    }
    for _ in 0..=loops {
        for mut b in source.split(|&x| x == b',').map(trim).filter(|n| !n.is_empty()) {
            if take(&mut b, b"b=") {
                tempo(s, decimal(b)?)?;
                continue;
            }
            if take(&mut b, b"s=") {
                style(s, b)?;
                continue;
            }
            let d = if b.first().is_some_and(u8::is_ascii_digit) { duration(number(&mut b)?)? } else { dur };
            let key = pop(&mut b)?;
            let accidental = if take(&mut b, b"#") {
                1
            } else if take(&mut b, b"b") {
                -1
            } else {
                0
            };
            let mut t = modifier(&mut b);
            let oct = if b.first().is_some_and(u8::is_ascii_digit) { pop(&mut b)? - b'0' } else { octave };
            if t == 0 {
                t = modifier(&mut b);
            }
            if !b.is_empty() || oct > 8 {
                return Err(BAD);
            }
            s.push(pitch(key, oct, accidental)?, d, t)?;
        }
    }
    Ok(())
}

fn volume(s: &mut Score, b: &mut &[u8]) -> Res<()> {
    s.volume = if take(b, b"+") {
        s.volume.saturating_add(1).min(15)
    } else if take(b, b"-") {
        s.volume.saturating_sub(1)
    } else {
        u8::try_from(number(b)?).ok().filter(|&v| v <= 15).ok_or(BAD)?
    };
    Ok(())
}
fn im_notes(mut b: &[u8], s: &mut Score, in_repeat: bool) -> Res<()> {
    while !b.is_empty() {
        if take(&mut b, b"(") {
            if in_repeat {
                return Err(BAD);
            }
            let end = b.iter().position(|&c| c == b')').ok_or(BAD)?;
            let body = &b[..end];
            b = &b[end + 1..];
            let sep = body.iter().position(|&c| c == b'@').ok_or(BAD)?;
            let mut suffix = &body[sep + 1..];
            let count = number(&mut suffix)?;
            if count == 0 || count > 64 {
                return Err(Error::Unsupported("iMelody loop"));
            }
            if !matches!(suffix, b"" | b"V+" | b"V-" | b"v+" | b"v-") {
                return Err(BAD);
            }
            for _ in 0..=count {
                let old = s.steps.len();
                im_notes(&body[..sep], s, true)?;
                if s.steps.len() == old {
                    return Err(BAD);
                }
                if !suffix.is_empty() {
                    let mut sign = &suffix[1..];
                    volume(s, &mut sign)?;
                }
            }
            continue;
        }
        if [b"vibeon".as_slice(), b"vibeoff", b"ledon", b"ledoff", b"backon", b"backoff"]
            .iter()
            .any(|word| take(&mut b, word))
        {
            continue;
        }
        if take(&mut b, b"V") {
            volume(s, &mut b)?;
            continue;
        }
        let mut octave = 5;
        if take(&mut b, b"*") {
            let ch = pop(&mut b)?;
            if !matches!(ch, b'0'..=b'8') {
                return Err(BAD);
            }
            octave = ch - b'0' + 1;
        }
        let change = if take(&mut b, b"#") {
            1
        } else if take(&mut b, b"&") {
            -1
        } else {
            0
        };
        let n = pitch(pop(&mut b)?, octave, change)?;
        let d = pop(&mut b)?;
        if !matches!(d, b'0'..=b'5') {
            return Err(BAD);
        }
        s.push(n, d - b'0', modifier(&mut b))?;
    }
    Ok(())
}
fn emy(mut b: &[u8], s: &mut Score) -> Res<()> {
    let mut base = 4;
    while !b.is_empty() {
        if take(&mut b, b"*") {
            let digit = pop(&mut b)?;
            if !matches!(digit, b'0'..=b'6') {
                return Err(BAD);
            }
            base = digit - b'0' + 1;
        }
        let mut oct = base;
        for _ in 0..2 {
            if take(&mut b, b"+") {
                oct += 1;
            }
        }
        let mut change = if take(&mut b, b"#") {
            1
        } else if take(&mut b, b"&") || take(&mut b, b"@") || take(&mut b, b"(b)") {
            -1
        } else {
            0
        };
        let key = pop(&mut b)?;
        if change == 0 && take(&mut b, b"#") {
            change = 1;
        }
        let mut d = if key.is_ascii_uppercase() { 2 } else { 3 };
        let mut spec = modifier(&mut b);
        if let Some(&digit @ b'0'..=b'3') = b.first() {
            b = &b[1..];
            d = if digit < b'2' { 2 } else { 3 };
            spec = if digit & 1 == 0 { 1 } else { 0 };
        }
        s.push(pitch(key, oct, change)?, d, spec)?;
    }
    Ok(())
}
pub(super) fn read(data: &[u8], ext: &str, s: &mut Score) -> Res<()> {
    let data = trim(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data));
    if data.contains(&0) {
        return Err(BAD);
    }
    let em = ext.eq_ignore_ascii_case("emy");
    if !em && !ext.eq_ignore_ascii_case("imy") && !ext.eq_ignore_ascii_case("imelody") {
        return rtttl(data, s);
    }
    let mut notes = Vec::new();
    notes.try_reserve_exact(data.len()).map_err(|_| Error::NoMemory)?;
    let mut started = false;
    let mut ended = false;
    let mut body = false;
    let mut check = data;
    if em && !take(&mut check, b"BEGIN:EMELODY") && !take(&mut check, b"MELODY:") {
        notes.extend(data.iter().copied().filter(|c| !c.is_ascii_whitespace()));
        return emy(&notes, s);
    }
    for mut line in data.split(|&c| matches!(c, b'\r' | b'\n')).map(trim).filter(|l| !l.is_empty()) {
        if ended {
            return Err(BAD);
        }
        let tag = if em { b"EMELODY".as_slice() } else { b"IMELODY" };
        if take(&mut line, b"BEGIN:") {
            if started || !line.eq_ignore_ascii_case(tag) {
                return Err(BAD);
            }
            started = true;
        } else if take(&mut line, b"END:") {
            if !body || !line.eq_ignore_ascii_case(tag) {
                return Err(BAD);
            }
            ended = true;
        } else if take(&mut line, b"MELODY:") {
            if body {
                return Err(BAD);
            }
            body = true;
            notes.extend(line.iter().copied().filter(|c| !c.is_ascii_whitespace()));
        } else if body {
            notes.extend(line.iter().copied().filter(|c| !c.is_ascii_whitespace()));
        } else if take(&mut line, b"NAME:") {
            s.title = field(line);
        } else if take(&mut line, b"COMPOSER:") {
            s.author = field(line);
        } else if take(&mut line, b"BEAT:") {
            let bpm = decimal(trim(line))?;
            if bpm < 25 {
                return Err(BAD);
            }
            tempo(s, bpm)?;
        } else if take(&mut line, b"STYLE:") {
            line = trim(line);
            take(&mut line, b"S");
            style(s, line)?;
        } else if take(&mut line, b"VOLUME:") {
            line = trim(line);
            take(&mut line, b"V");
            volume(s, &mut line)?;
            if !line.is_empty() {
                return Err(BAD);
            }
        } else if !take(&mut line, b"VERSION:") && !take(&mut line, b"FORMAT:") && !take(&mut line, b"CLASS:") {
            return Err(BAD);
        }
    }
    if !body || started != ended {
        return Err(BAD);
    }
    if em {
        emy(&notes, s)
    } else {
        im_notes(&notes, s, false)
    }
}
