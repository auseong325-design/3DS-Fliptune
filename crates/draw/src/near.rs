// SPDX-License-Identifier: MIT
//! What titles have in them that no font for this size can show, drawn as the sign that comes nearest.

/// Signs of our own (`tools/fontsigns.py`): a fire, a face without a name for every picture that has no sign, one that smiles
const FIRE: char = '\u{E000}';
const FACE: char = '\u{E001}';
/// A letter that is nowhere: what printers put there until the type was cut
pub const NOWHERE: char = '〓';
const SMILE: char = '\u{E002}';
const NOTHING: char = '\u{200D}';

pub fn near(c: char) -> char {
    let small = |i: u32| char::from_u32(if i < 26 { 65 + i } else { 71 + i }).unwrap_or(c);
    let code = c as u32;
    match code {
        // letters and marks of Thai in another form or place than usual (`ft_text::turn`)
        0xF700..=0xF71B => c,
        // each company has its own pictures there
        0xE000..=0xF8FF => NOWHERE,
        // the capitals of Georgian, which only headings in capitals have
        0x1C90..=0x1CBF => char::from_u32(code - 0x1C90 + 0x10D0).unwrap_or(c),
        ..=0xFFFF => c,
        // letters in fancy dress
        0x1D400..=0x1D6A3 => small((code - 0x1D400) % 52),
        0x1D7CE..=0x1D7FF => char::from_digit((code - 0x1D7CE) % 10, 10).unwrap_or(c),
        0x1F130..=0x1F149 => small(code - 0x1F130),
        0x1F150..=0x1F169 => small(code - 0x1F150),
        0x1F170..=0x1F189 => small(code - 0x1F170),
        // flags, as the two letters they are made of
        0x1F1E6..=0x1F1FF => small(code - 0x1F1E6),
        // the colour of a skin, the parts of a flag, the shape of a sign
        0x1F3FB..=0x1F3FF | 0xE0000..=0xE0FFF => NOTHING,
        0x1F491 | 0x1F493..=0x1F49F | 0x1F5A4 | 0x1F90D | 0x1F90E | 0x1F9E1 | 0x1FA75..=0x1FA77 | 0x1FAC0 | 0x1FAF6 => {
            '♥'
        }
        0x1F3B6 => '♫',
        // printed music, clefs above all
        0x1D100..=0x1D1FF => '♪',
        0x1F399
        | 0x1F3A4
        | 0x1F3A7
        | 0x1F3B5
        | 0x1F3B7..=0x1F3BC
        | 0x1F4BF
        | 0x1F4C0
        | 0x1F4FB
        | 0x1F941
        | 0x1FA95
        | 0x1FA97
        | 0x1FA98 => '♪',
        0x1F31F | 0x1F320 => '★',
        0x1F386 | 0x1F387 | 0x1F4AB | 0x1FA84 => '✨',
        0x1F304 | 0x1F305 | 0x1F307 | 0x1F31E | 0x1F324 => '☀',
        0x1F303 | 0x1F30C | 0x1F311..=0x1F31D => '☾',
        0x1F302 | 0x1F326 | 0x1F327 => '☂',
        0x1F325 | 0x1F329..=0x1F32C => '☁',
        0x1F328 | 0x1F9CA => '❄',
        0x1F30B | 0x1F4A5 | 0x1F525 | 0x1F9E8 => FIRE,
        0x1F337..=0x1F33C | 0x1F3F5 | 0x1F490 | 0x1F4AE | 0x1F940 | 0x1FAB7 | 0x1FABB => '✿',
        0x1F600..=0x1F60E
        | 0x1F617..=0x1F61D
        | 0x1F638..=0x1F63D
        | 0x1F642
        | 0x1F643
        | 0x1F917
        | 0x1F929
        | 0x1F970
        | 0x1F973 => SMILE,
        0x1F4DE | 0x1F4F1 | 0x1F4F2 => '☎',
        0x1F48C | 0x1F4E7..=0x1F4E9 => '✉',
        0x1F534 | 0x1F535 | 0x1F7E0..=0x1F7E4 => '●',
        0x1F7E5..=0x1F7EB => '■',
        0x1F48E | 0x1F536..=0x1F539 => '◆',
        0x1F53A => '▲',
        0x1F53B => '▼',
        0x1F000..=0x1FAFF => FACE,
        // in Japanese names, and in none of the lists
        0x20BB7 => '吉',
        _ => c,
    }
}
