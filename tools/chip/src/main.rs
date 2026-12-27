// SPDX-License-Identifier: GPL-3.0-only
//! ft-chip chip.bin: the orders at which the picture chip of a console has stopped, one line for each thing it was to draw, and
//! what is wrong with them. What they point at (corners, pictures) stayed on the console.
use std::io::Read;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("ft-chip chip.bin");
        return ExitCode::from(2);
    };
    // gfx_open reserves space for three views and their headers. A saved list may be short after a failed card write.
    const LIMIT: usize = 4 * (3 * 40000 + 0x1000);
    let mut file = Vec::new();
    if let Err(e) = std::fs::File::open(&path).and_then(|f| f.take(LIMIT as u64 + 1).read_to_end(&mut file)) {
        eprintln!("{path}: {e}");
        return ExitCode::from(2);
    }
    if file.len() > LIMIT || file.len() % 4 != 0 {
        eprintln!("{path}: unexpected length for a command list");
        return ExitCode::FAILURE;
    }
    let words: Vec<u32> = file.as_chunks().0.iter().map(|b| u32::from_le_bytes(*b)).collect();
    let (draws, report) = ft_chip::read(&words);
    draws.iter().for_each(|d| println!("{d}"));
    println!("{} words, {} draws, {} things wrong", words.len(), report.draws, report.faults.len());
    for (what, (n, at)) in &report.faults {
        println!("  {what} ({n} times, first at {at})");
    }
    if report.faults.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
