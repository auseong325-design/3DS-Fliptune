// SPDX-License-Identifier: GPL-3.0-only
//! What a program for the corners touches. Reads the same words as app/shaders/check.py, which looks at the ways through them.
use std::collections::BTreeSet;
use std::sync::LazyLock;

/// The player binary checked by check.py, unpacked as in libctru gpu/shbin.c. A card may be from a different build.
pub struct Shader {
    pub code: Vec<u32>,
    pub operands: Vec<u32>,
    pub entries: Vec<u32>,
}
pub static PLAYER: LazyLock<Shader> = LazyLock::new(|| {
    let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/gfx.shbin"));
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    let n = word(4) as usize;
    let p = 8 + 4 * n;
    let row = |field, stride| {
        let start = p + word(p + field) as usize;
        (0..word(p + field + 4) as usize).map(|i| word(start + stride * i)).collect()
    };
    Shader {
        code: row(8, 4),
        operands: row(16, 8),
        entries: (0..n).map(|i| word(word(8 + 4 * i) as usize + 8)).collect(),
    }
});

pub struct Used {
    /// Bits: numbers c0 to c95 that are read
    pub numbers: u128,
    /// Bits: inputs that are read, outputs that are written
    pub inputs: u32,
    pub outputs: u32,
}
/// Everything that can be reached from the first word
pub fn used(code: &[u32], from: usize) -> Used {
    let mut u = Used { numbers: 0, inputs: 0, outputs: 0 };
    let (mut todo, mut seen) = (vec![from], BTreeSet::new());
    while let Some(at) = todo.pop() {
        if !seen.insert(at) || at >= code.len() {
            continue;
        }
        let w = code[at];
        let op = w >> 26;
        match op {
            0x22 => continue,                                     // end
            0x21 => {}                                            // nop
            0x2C | 0x2D => todo.push((w >> 10 & 0xFFF) as usize), // jump on a yes or no
            0x20..=0x2D => {}                                     // check.py stops the build with one of the others
            _ => {
                let (to, from): (Option<u32>, Vec<u32>) = if op >= 0x30 {
                    let wide =
                        if op < 0x38 { [w >> 12 & 0x1F, w >> 5 & 0x7F] } else { [w >> 10 & 0x7F, w >> 5 & 0x1F] };
                    (Some(w >> 24 & 0x1F), vec![w >> 17 & 0x1F, wide[0], wide[1]])
                } else {
                    let two = if matches!(op, 0x18..=0x1B) {
                        [w >> 12 & 0x1F, w >> 7 & 0x7F]
                    } else {
                        [w >> 12 & 0x7F, w >> 7 & 0x1F]
                    };
                    let single = matches!(op, 5..=7 | 0xB | 0xE..=0x13);
                    let none = matches!(op, 0x12 | 0x2E | 0x2F);
                    ((!none).then_some(w >> 21 & 0x1F), two[..if single { 1 } else { 2 }].to_vec())
                };
                if let Some(o) = to.filter(|o| *o < 16) {
                    u.outputs |= 1 << o;
                }
                for r in from {
                    match r {
                        0..=0xF => u.inputs |= 1 << r,
                        0x20.. => u.numbers |= 1 << (r - 0x20),
                        _ => {}
                    }
                }
            }
        }
        todo.push(at + 1);
    }
    u
}
