// SPDX-License-Identifier: GPL-3.0-only
//! Films as they should not be: opened, read to the end and jumped in. No decoders.
use crate::meter::{File, Reads};
use crate::song::{Case, Costs};
use ft_base::{Error, Rng};
use ft_video::{Film, Words};
use std::sync::Arc;

pub fn run(c: &Case, costs: &mut Costs) -> Result<u32, String> {
    if c.name.ends_with(".srt") {
        _ = Words::parse(&c.data, "srt");
        return Ok(0);
    }
    let reads = Arc::new(Reads::default());
    let file = File { data: c.data.clone(), reads: reads.clone() };
    let Ok(mut f) = reads.step(costs.entry("open").or_default(), || Film::open(file, &c.name)) else { return Ok(0) };
    let (mut r, mut out, mut all) = (Rng::new(c.seed), Vec::new(), 0);
    let tracks = f.info().tracks.len();
    for to in [0, r.below(2_000_000) as i64, i64::MAX, r.below(100_000) as i64] {
        if reads.step(costs.entry("seek").or_default(), || f.seek(to)).is_err() {
            continue;
        }
        let mut n = 0;
        loop {
            match reads.step(costs.entry("packet").or_default(), || f.packet(&mut out)) {
                Ok(Some(p)) if p.track >= tracks => return Err(format!("track {} of {tracks}", p.track)),
                Ok(Some(_)) => n += 1,
                Ok(None) => break,
                Err(Error::Io(_)) => return Err("the card is blamed".into()),
                Err(_) => break,
            }
            // every packet has a byte of the file, or a place in a table
            if n > c.data.len() {
                return Err("packets without end".into());
            }
        }
        all += n as u32;
    }
    Ok(all)
}

/// The ARM build cannot start an ARM child or link the host sound decoders. Run just the reader in this process.
#[test]
#[ignore = "set FT_FILMS to the test folders, then use tools/align/run.sh -p ft-hostile -- --ignored --nocapture"]
fn long_films() {
    let dirs = std::env::var("FT_FILMS").expect("FT_FILMS");
    let dirs: Vec<_> = dirs.split(':').map(String::from).collect();
    let all = crate::songs(&dirs, &[], 0..20_000_001, true);
    assert!(!all.is_empty());
    let first: u32 = std::env::var("FIRST").map_or(0, |n| n.parse().unwrap());
    let rounds: u32 = std::env::var("ROUNDS").map_or(8, |n| n.parse().unwrap());
    let mut costs = Costs::new();
    for round in first..first + rounds {
        for (i, (name, bytes)) in all.iter().enumerate() {
            let seed = round * all.len() as u32 + i as u32 + 1_000_003;
            let mut rng = Rng::new(seed);
            let other = &all[rng.below(all.len() as u32) as usize].1;
            let b = &bytes[..bytes.len().min(699_999)];
            let data = match round {
                0 => b.to_vec(),
                1 => b[..b.len() / 2].to_vec(),
                _ => crate::harm::harm(&mut rng, b, &other[..other.len().min(699_999)]),
            };
            let c = Case { data: data.into(), name: name.clone(), good: Arc::default(), seed, new: false };
            run(&c, &mut costs).unwrap_or_else(|why| panic!("case {seed}: {why}"));
        }
    }
    println!("{} films, {} cases, {costs:?}", all.len(), all.len() * rounds as usize);
}
