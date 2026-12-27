// SPDX-License-Identifier: MIT
//! Sorts names for `tools/sorted.mjs`, which asks somebody else whether that is right.
//! In: a file of `language<tab>name`; out: the same, language by language in our order, with the shelf before the name.
use ft_text::{
    order::{names, Readings},
    tongue::by_code,
    Order,
};
use std::collections::BTreeMap;

fn main() {
    let text = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let mut all: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (code, name) in text.lines().filter_map(|l| l.split_once('\t')) {
        all.entry(code).or_default().push(name);
    }
    for (code, list) in all {
        let number = Order::of(by_code(code).unwrap());
        let read = |f: &str| std::fs::read(format!("{}/../..{f}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let o = Order::new(number, Order::file(number).map_or(Readings::None, |f| Readings::new(number, read(f))));
        let key = |name: &&str| {
            let mut k = Vec::new();
            o.key(name, &mut k);
            k
        };
        let mut list: Vec<_> = list.into_iter().map(|n| (key(&n), n)).collect();
        list.sort();
        let shelves = names(number);
        list.iter().for_each(|(k, n)| println!("{code}\t{}\t{n}", shelves[k[0] as usize]));
    }
}
