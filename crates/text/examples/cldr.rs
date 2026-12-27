// SPDX-License-Identifier: MIT
//! Locale data actually used by the player. See tools/cldr.mjs.
use ft_text::tongue::ALL;

fn main() {
    for t in &ALL {
        let mut forms = String::new();
        for i in 0..=200 {
            forms.push(char::from(b'0' + t.plural.form(i) as u8));
        }
        let [a, b] = t.rest();
        println!("{}\t{}\t{}{}\t{}\t{}\t{}{}", t.code, forms, t.thousands, t.tenths, t.grouped, t.first_day(), a, b);
    }
}
