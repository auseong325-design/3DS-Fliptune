// SPDX-License-Identifier: GPL-3.0-only
//! Real songs the player's own way, beside something that must be the same. See README.md.
mod gains;
mod joints;
mod jumps;
mod packets;
mod song;
mod whole;

use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Songs have numbers here and no names: what this prints goes into reports.
pub struct Song {
    pub n: usize,
    pub path: PathBuf,
}
impl Song {
    pub fn name(&self) -> Arc<str> {
        self.path.file_name().unwrap_or_default().to_string_lossy().as_ref().into()
    }
}
fn walk(at: &Path, out: &mut Vec<PathBuf>) {
    let Ok(all) = std::fs::read_dir(at) else { return };
    for e in all.flatten() {
        let (path, name) = (e.path(), e.file_name().to_string_lossy().to_string());
        if path.is_dir() {
            walk(&path, out);
        } else if !name.starts_with('.')
            && ft_media::playable(&ft_base::files::ext(&name))
            && e.metadata().is_ok_and(|m| m.len() > 0)
        {
            out.push(path);
        }
    }
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(|s| &**s);
    let [what, folder, ..] = &args[..] else {
        eprintln!(
            "ft-ears whole|jumps|joints|gains|packets FOLDER [--only FROM..TO] [--out HZ] [--seed N] [--to FOLDER]"
        );
        std::process::exit(2);
    };
    let mut paths = Vec::new();
    walk(Path::new(folder), &mut paths);
    paths.sort();
    let songs = paths.into_iter().enumerate().map(|(i, path)| Song { n: i + 1, path });
    let only = value("--only").and_then(|v| {
        let (a, b) = v.split_once("..").unwrap_or((v, v));
        Some((a.parse().ok()?, b.parse().ok()?))
    });
    let (from, to): (usize, usize) = only.unwrap_or((1, usize::MAX));
    let songs: Vec<Song> = songs.filter(|s| (from..=to).contains(&s.n)).collect();
    let number = |name: &str, other: u32| value(name).and_then(|v| v.parse().ok()).unwrap_or(other);
    match &**what {
        "whole" => whole::run(&songs),
        "jumps" => jumps::run(&songs, number("--seed", 1)),
        "gains" => gains::run(&songs),
        "packets" => packets::run(&songs, value("--to").unwrap_or(".")),
        "joints" => joints::run(&songs, number("--out", 0)),
        _ => eprintln!("whole, jumps, joints, gains or packets"),
    }
}
