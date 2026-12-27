// SPDX-License-Identifier: GPL-3.0-only
use alloc::{format, string::String, vec::Vec};
use ft_drawer::qr::{classify, Form};
use ft_qr::{forget, Read};
use ft_view::words::{Pair, Words};

pub(super) struct Ticket {
    pub kind: Form,
    pub text: String,
    pub face: String,
    pub password: String,
    pub binary: bool,
    pub songs: bool,
}
impl Drop for Ticket {
    fn drop(&mut self) {
        forget(&mut self.password);
        forget(&mut self.face);
        forget(&mut self.text)
    }
}
fn field(s: &str, key: &str) -> String {
    let mut escaped = false;
    let mut start = 0;
    for (i, ch) in s.char_indices().chain(core::iter::once((s.len(), ';'))) {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == ';' {
            if let Some((k, v)) = s[start..i].split_once(':') {
                if k.trim().eq_ignore_ascii_case(key) {
                    let mut text = String::with_capacity(v.len());
                    let mut chars = v.chars();
                    while let Some(c) = chars.next() {
                        text.push(if c == '\\' { chars.next().unwrap_or(c) } else { c })
                    }
                    return text;
                }
            }
            start = i + 1
        }
    }
    String::new()
}
fn network(s: &str) -> Option<&str> {
    let s = s.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    s.get(..5)?.eq_ignore_ascii_case("wifi:").then_some(&s[5..])
}
impl Ticket {
    pub fn new(mut r: Read, w: &Words) -> Self {
        let mut t = Self {
            kind: Form::Note,
            text: String::new(),
            face: String::new(),
            password: String::new(),
            binary: r.binary,
            songs: false,
        };
        if let Some(s) = network(&r.text) {
            t.kind = Form::Wifi;
            t.password = field(s, "P");
            t.text = format!("{}\n{}", field(s, "S"), field(s, "T"));
            t.face = t.text.clone();
            if !t.password.is_empty() {
                t.face.push_str("\n••••••••")
            }
            return t;
        }
        t.text = core::mem::take(&mut r.text);
        if let Ok(m) = classify(&t.text) {
            t.kind = m.form;
            if !m.host.is_empty() {
                t.face = format!("{}\n{}", m.host, t.text)
            } else if !m.fields.is_empty() {
                for (k, v) in &m.fields {
                    if !t.face.is_empty() {
                        t.face.push('\n')
                    }
                    let label = match k.to_ascii_uppercase().as_str() {
                        "N" | "FN" => w.tr("이름", "Name"),
                        // tr: an e-mail
                        "EMAIL" => w.tr("이메일", "Email"),
                        "TEL" => w.tr("전화", "Phone"),
                        // tr: row in a contact: a street, or a link
                        "ADR" => w.tr("주소", "Address"),
                        "SUMMARY" | "SUBJECT" | "SUB" => w.tr("제목", "Title"),
                        // tr: when an appointment begins
                        "DTSTART" => w.tr("시작", "Start"),
                        // tr: when an appointment ends
                        "DTEND" => w.tr("끝", "End"),
                        // tr: where an appointment takes place
                        "LOCATION" => w.tr("장소", "Place"),
                        // tr: row: what a message says
                        "BODY" => w.tr("내용", "Text"),
                        "TO" if matches!(t.kind, Form::Phone | Form::Place) => "",
                        // tr: row: who gets the message
                        "TO" => w.tr("받는 이", "To"),
                        _ => k.as_str(),
                    };
                    if !label.is_empty() {
                        t.face.push_str(label);
                        t.face.push_str("  ");
                    }
                    t.face.push_str(v)
                }
            }
        }
        t.songs = t.kind == Form::Song
            || ["#EXTM3U", "FLIPTUNE-PLAYLIST:", "PLAYLIST:"]
                .iter()
                .any(|k| t.text.get(..k.len()).is_some_and(|s| s.eq_ignore_ascii_case(k)));
        if t.songs {
            t.kind = Form::Song
        }
        if t.face.is_empty() {
            t.face = t.text.clone()
        }
        t
    }
    pub fn title(&self, w: &Words) -> &'static str {
        if self.binary {
            return w.tr("기타", "Other");
        }
        w.say(match self.kind {
            // tr: a QR code that holds nothing but a text
            Form::Note => Pair("글", "Text"),
            Form::Song => Pair("재생목록", "Playlist"),
            Form::Link => Pair("주소", "Address"),
            Form::Wifi => Pair("와이파이", "Wi-Fi"),
            Form::Contact => Pair("연락처", "Contact"),
            Form::Phone => Pair("전화번호", "Phone"),
            // tr: an e-mail
            Form::Mail => Pair("이메일", "Email"),
            // tr: a text message from a phone
            Form::Message => Pair("문자", "Message"),
            // tr: a place on the map
            Form::Place => Pair("위치", "Location"),
            // tr: an appointment
            Form::Event => Pair("일정", "Event"),
        })
    }
    pub fn playlist(&self, m: &dyn ft_view::model::Model) -> Vec<(u32, u32)> {
        let mut songs = Vec::new();
        for (i, line) in self.text.lines().take(256).enumerate() {
            let line = if i == 0 { line.split_once(':').map_or(line, |a| a.1) } else { line }.trim();
            if !line.is_empty() && !line.starts_with('#') {
                if let Some(song) = m.song_of(line, "/", None) {
                    songs.push((song, 0))
                }
            }
        }
        songs
    }
}
/// Retain parts until the last scan. A changed count or parity starts a fresh set.
#[derive(Default)]
pub(super) struct Parts {
    key: (u8, u8),
    slots: Vec<Option<Read>>,
}
impl Parts {
    pub fn add(&mut self, mut r: Read) -> Option<Read> {
        let Some((i, n, p)) = r.part else {
            self.slots.clear();
            return Some(r);
        };
        if self.key != (n, p) || self.slots.is_empty() {
            self.key = (n, p);
            self.slots = (0..n).map(|_| None).collect()
        }
        let j = i as usize;
        if self.slots.iter().enumerate().all(|(k, v)| k == j || v.is_some()) {
            let total: usize = self.slots.iter().flatten().map(|v| v.text.len()).sum::<usize>() + r.text.len();
            let mut all = String::new();
            if all.try_reserve_exact(total).is_err() {
                self.slots.clear();
                return None;
            }
            for (k, s) in self.slots.iter().enumerate() {
                all += if j == k { &r.text } else { &s.as_ref()?.text }
            }
            forget(&mut r.text);
            r.text = all;
            r.part = None;
            self.slots.clear();
            return Some(r);
        }
        self.slots[j] = Some(r);
        None
    }
    pub fn count(&self) -> (usize, usize) {
        (self.slots.iter().flatten().count(), self.slots.len())
    }
}
