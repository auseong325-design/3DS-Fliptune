// SPDX-License-Identifier: MIT
//! Work for `tools/text-cost.sh`: 2,000 made up names are asked, or get their keys, once.   cost WHAT [QUESTION] [no]
//! `no`: everything but the names
use ft_text::{fold::fold, han::*, order::Readings, tongue::by_code, Order, Query, Sounds};
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map_or("", String::as_str);
    let read = |name: &str| std::fs::read(format!("{}/../..{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    // characters that names are made of, by their language
    let letters: Vec<char> = match arg(0).split('-').next().unwrap() {
        "zh" => "周杰伦王菲邓丽君月亮代表我的心青花瓷女人绿色爱你不是一个夜天空梦".chars().collect(),
        "ja" => "夏夜空花月星海君名恋愛桜雨風光のはをにがたいるかなしラブソング".chars().collect(),
        _ => "eeeeaaaoooiiunnttssrrhldcmfpgwybvk ".chars().collect(),
    };
    let mut seed = 1u32;
    let mut below = |n: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as usize % n
    };
    let long = if letters.len() == 35 { 14 } else { 5 };
    let names: Vec<String> =
        (0..2_000).map(|_| (0..long + below(4)).map(|_| letters[below(letters.len())]).collect()).collect();
    let folded: Vec<String> = names.iter().map(|n| fold(n)).collect();
    let some = if arg(2) == "no" { 0 } else { names.len() };
    let n = match arg(0).split_once('-').map_or("", |a| a.1) {
        "find" => {
            let q = Query::new(arg(1)).with(&Sounds {
                han: Han::new(read(Han::FILE)).map(Arc::new),
                kana: Kana::new(read(Kana::FILE)).map(Arc::new),
                chinese: true,
                japanese: true,
            });
            folded[..some].iter().filter(|n| q.rank(n).is_some()).count()
        }
        "sort" => {
            let number = Order::of(by_code(arg(1)).unwrap());
            let readings = Order::file(number).map_or(Readings::None, |f| Readings::new(number, read(f)));
            let o = Order::new(number, readings);
            let mut keys = Vec::with_capacity(1 << 20);
            names[..some].iter().for_each(|n| o.key(n, &mut keys));
            keys.len()
        }
        // looks up every word of a language once
        "words" => {
            let file = std::fs::read(arg(1)).unwrap();
            let t = ft_text::words::Table::new(&file).unwrap();
            let list = read("/lang/words.tsv");
            let pairs = std::str::from_utf8(&list).unwrap().lines().filter_map(|l| {
                let mut p = l.split('\t').skip(1);
                Some((p.next()?, p.next()?))
            });
            let pairs: Vec<_> = pairs.collect();
            let some = if arg(2) == "no" { 0 } else { pairs.len() };
            eprintln!("{} words", pairs.len());
            pairs[..some].iter().filter(|p| t.get(ft_text::words::key(p.0, p.1)).is_some()).count()
        }
        _ => 0,
    };
    println!("{n}");
}
