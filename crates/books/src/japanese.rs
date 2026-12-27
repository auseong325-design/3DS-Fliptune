// SPDX-License-Identifier: MIT
//! Convert JIS X 0208 row/cell numbers to the shared Shift-JIS table.
use super::*;
pub(super) fn likely(b: &[u8]) -> bool {
    let mut kana = 0;
    let mut pairs = 0;
    let mut wide = false;
    let mut particles = 0;
    let mut tail = b;
    while let [a, rest @ ..] = tail {
        tail = rest;
        if *a < 128 {
            continue;
        }
        let Some((&c, next)) = tail.split_first() else { break };
        tail = next;
        if !matches!(a, 0xa1..=0xfe | 0x8e) || !(0xa1..=0xfe).contains(&c) {
            return false;
        }
        pairs += 1;
        if matches!(a, 164 | 165) {
            kana += 1;
            if *a == 165 || matches!(c, 0xce | 0xcf | 0xf2 | 0xc8 | 0xcb | 0xc7 | 0xac | 0xa4) {
                particles += 1
            }
        }
        if *a >= 176 {
            wide = true
        }
    }
    // The Korean jamo table occupies the same row as hiragana.
    wide && kana >= 8 && kana * 4 >= pairs && particles >= 2
}
pub(super) fn decode_euc(b: &[u8]) -> Res<String> {
    let mut out = Vec::new();
    reserve(&mut out, b.len())?;
    let mut bytes = b.iter().copied();
    while let Some(a) = bytes.next() {
        if a < 128 {
            out.push(a);
            continue;
        }
        let Some(c) = bytes.next() else { break };
        if a == 142 {
            out.push(c);
            continue;
        }
        if a < 161 || c < 161 || a > 254 || c > 254 {
            out.push(b'?');
            continue;
        }
        let row = a - 161;
        let cell = c - 161;
        out.push(row / 2 + if row < 62 { 129 } else { 193 });
        out.push(if row % 2 == 1 {
            cell + 159
        } else if cell >= 63 {
            cell + 65
        } else {
            cell + 64
        });
    }
    Ok(ft_text::charset::decode(&out, Charset::Cp932))
}
