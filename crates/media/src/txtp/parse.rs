// SPDX-License-Identifier: MIT
//! Strict single-entry subset of https://github.com/vgmstream/vgmstream/blob/master/doc/TXTP.md
use super::*;

const LINE: usize = 768;

fn decimal(s: &str) -> Res<u32> {
    if !s.bytes().all(|c| c.is_ascii_digit()) {
        return Err(BAD);
    }
    s.parse().map_err(|_| BAD)
}

#[derive(Clone, Copy)]
pub(super) enum Time {
    Samples(u32),
    Seconds(u32, u32), // whole seconds and nanoseconds
}

impl Time {
    fn parse(arg: &str) -> Res<Self> {
        if let Some(hex) = arg.strip_prefix("0x").or_else(|| arg.strip_prefix("0X")) {
            if !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err(BAD);
            }
            return Ok(Self::Samples(u32::from_str_radix(hex, 16).map_err(|_| BAD)?));
        }
        if !arg.contains([':', '.']) {
            return Ok(Self::Samples(decimal(arg)?));
        }
        let (clock, nano) = if let Some((before, digits)) = arg.split_once('.') {
            if digits.len() > 9 {
                return Err(BAD);
            }
            (before, decimal(digits)? * 10u32.pow(9 - digits.len() as u32))
        } else {
            (arg, 0)
        };
        let seconds = match clock.split_once(':') {
            Some((minutes, seconds)) => {
                let n = decimal(seconds)?;
                if n >= 60 {
                    return Err(BAD);
                }
                decimal(minutes)?.checked_mul(60).and_then(|m| m.checked_add(n)).ok_or(BAD)?
            }
            None => decimal(clock)?,
        };
        Ok(Self::Seconds(seconds, nano))
    }
    pub(super) fn frames(self, rate: u32) -> u64 {
        match self {
            Self::Samples(n) => u64::from(n),
            Self::Seconds(s, ns) => u64::from(s) * u64::from(rate) + u64::from(ns) * u64::from(rate) / 1_000_000_000,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Loop {
    Whole,
    IfMissing,
    Points(Time, Option<Time>),
}

#[derive(Default)]
pub(super) struct Edits {
    pub points: Option<Loop>,
    pub exact_body: bool,
    pub passes: Option<u32>,
    no_fade: bool,
    pub single_pass: bool,
    pub rate: Option<u32>,
    pub trim: Option<(bool, Time)>,
    pub body: Option<Time>,
    pub cut: [Option<Time>; 2],
    pub pad: [Option<Time>; 2],
}

impl Edits {
    pub(super) fn any(&self) -> bool {
        self.single_pass
            || self.points.is_some()
            || self.passes.is_some()
            || self.rate.is_some()
            || self.trim.is_some()
            || self.body.is_some()
            || self.cut.iter().chain(&self.pad).any(Option::is_some)
    }
}

// Use '/' throughout. No parent components, ambiguous FAT names, aliases,
// remote paths, archive paths or references to another playlist.
pub(super) fn relative(raw: &str) -> Res<String> {
    if raw.len() > LINE {
        return Err(Error::TooBig);
    }
    let mut file = String::new();
    file.try_reserve_exact(raw.len()).map_err(|_| Error::NoMemory)?;
    let mut parts = raw.split(['/', '\\']).peekable();
    while let Some(part) = parts.next() {
        if part == "." && parts.peek().is_some() {
            continue;
        }
        if part.is_empty()
            || part.starts_with('.')
            || part.ends_with('.')
            || part.trim() != part
            || part.chars().any(|c| c.is_control() || ":*?\"<>|=\u{fffd}".contains(c))
            || part.encode_utf16().count() > 255
        {
            return Err(BAD);
        }
        if !file.is_empty() {
            file.push('/');
        }
        file.push_str(part);
    }
    if file.is_empty() || known(&file) || packed::is(&file) {
        return Err(BAD);
    }
    Ok(file)
}

impl Selection {
    pub(super) fn read(src: &mut dyn Source, path: &str) -> Res<Self> {
        if src.len() > 16 * 1024 {
            return Err(Error::TooBig);
        }
        let mut bytes = zeros(src.len() as usize)?;
        src.read_full(0, &mut bytes)?;
        let text = core::str::from_utf8(&bytes).map_err(|_| BAD)?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        if text.chars().any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t') || c == '\u{feff}') {
            return Err(BAD);
        }
        let (mut entry, mut defaults, mut mode) = (None, None, false);
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.len() > LINE {
                return Err(Error::TooBig);
            }
            if line.contains('\r') {
                return Err(BAD);
            }
            let before = line.split('#').next().unwrap_or("");
            if let Some((key, _)) = before.split_once('=') {
                let value = line.split_once('=').ok_or(BAD)?.1.trim();
                match key.trim_end() {
                    "mode" if !mode => {
                        let (kind, comment) = value.split_once('#').unwrap_or((value, " "));
                        if !matches!(kind.trim_end(), "segments" | "layers" | "mixed")
                            || !comment.starts_with([' ', '\t'])
                        {
                            return Err(MORE);
                        }
                        // All modes reduce to the same single entry.
                        mode = true;
                    }
                    "commands" if defaults.is_none() => defaults = Some(value.strip_prefix('#').ok_or(BAD)?),
                    _ => return Err(MORE),
                }
            } else if entry.replace(line).is_some() {
                return Err(MORE);
            }
        }
        let mini = entry.is_none();
        let line = entry.unwrap_or_else(|| files::stem(files::name(path)).trim());
        if line.len() > LINE {
            return Err(Error::TooBig);
        }
        let (base, commands) = match line.split_once('#') {
            Some((base, ops)) => (base.trim_end(), Some(ops)),
            None => (line, None),
        };
        let file = relative(base)?;
        let ext = files::ext(&file);
        if ext == "wvc" || !playable(&ext) {
            return Err(BAD);
        }
        let mut result = Self { file, song: 0, edit: Edits::default() };
        if let Some(ops) = commands {
            result.commands(ops, true, false)?;
        }
        if let Some(ops) = defaults {
            result.commands(ops, mini, true)?;
        }
        let e = &result.edit;
        if e.no_fade != e.passes.is_some()
            || e.passes.is_some() && (e.body.is_some() || e.single_pass)
            || e.points.is_some() && (e.single_pass || !(e.exact_body || e.no_fade))
        {
            return Err(MORE);
        }
        Ok(result)
    }
    fn commands(&mut self, ops: &str, allow_song: bool, defaults: bool) -> Res<()> {
        let e = &mut self.edit;
        let mut applied = false;
        for raw in ops.split('#') {
            // A space after '#' starts a comment. Never promote its contents to commands.
            if raw.starts_with([' ', '\t']) {
                break;
            }
            let op = raw.trim_end();
            let key = *op.as_bytes().first().ok_or(BAD)?;
            if !key.is_ascii() {
                return Err(MORE);
            }
            let arg = op[1..].trim_start();
            match key {
                b'0'..=b'9' | b's' if allow_song && self.song == 0 => {
                    self.song = decimal(if key == b's' { arg } else { op })?.try_into().map_err(|_| BAD)?;
                    if self.song == 0 {
                        return Err(BAD);
                    }
                }
                b'i' if arg.is_empty() && !e.single_pass => e.single_pass = true,
                b'h' if e.rate.is_none() && !(defaults && (e.trim.is_some() || e.points.is_some())) => {
                    let rate = decimal(arg)?;
                    if !(1000..=384_000).contains(&rate) {
                        return Err(BAD);
                    }
                    e.rate = Some(rate);
                }
                b't' if e.trim.is_none() => {
                    e.trim = Some((arg.starts_with('-'), Time::parse(arg.strip_prefix('-').unwrap_or(arg))?));
                }
                b'b' | b'B' if e.body.is_none() => {
                    e.body = Some(Time::parse(arg)?);
                    e.exact_body = key == b'B';
                }
                b'E' | b'e' if arg.is_empty() && e.points.is_none() => {
                    e.points = Some(if key == b'E' { Loop::Whole } else { Loop::IfMissing });
                }
                b'I' if e.points.is_none() => {
                    let mut args = arg.split_ascii_whitespace();
                    let from = Time::parse(args.next().ok_or(BAD)?)?;
                    let to = args.next().map(Time::parse).transpose()?;
                    if args.next().is_some()
                        || matches!(
                            (from, to),
                            (Time::Samples(1..), Some(Time::Seconds(..))) | (Time::Seconds(..), Some(Time::Samples(_)))
                        )
                    {
                        return Err(MORE);
                    }
                    e.points = Some(Loop::Points(from, to));
                }
                b'F' if arg.is_empty() && !e.no_fade => e.no_fade = true,
                b'l' if e.passes.is_none() => {
                    let whole = if let Some((whole, fraction)) = arg.split_once('.') {
                        if fraction.is_empty() || !fraction.bytes().all(|c| c == b'0') {
                            return Err(MORE);
                        }
                        whole
                    } else {
                        arg
                    };
                    let n = decimal(whole)?;
                    if n == 0 {
                        return Err(BAD);
                    }
                    e.passes = Some(n);
                }
                b'p' | b'P' | b'r' | b'R' => {
                    let slots = if key.eq_ignore_ascii_case(&b'p') { &mut e.pad } else { &mut e.cut };
                    if slots[key.is_ascii_uppercase() as usize].replace(Time::parse(arg)?).is_some() {
                        return Err(MORE);
                    }
                }
                _ => return Err(MORE),
            }
            applied = true;
        }
        if defaults && !applied {
            return Err(BAD);
        }
        Ok(())
    }
}
