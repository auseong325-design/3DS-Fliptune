// SPDX-License-Identifier: GPL-3.0-only
//! The same file through the FFmpeg of this PC, mixed down to two channels as codec/dec.c does it.
use crate::{dsd, Frame};
use std::process::Command;

fn run(cmd: &mut Command) -> Result<Vec<u8>, String> {
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.stdout.is_empty() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(out.stdout)
}
/// Its sound, and the rate that FFmpeg sees; `dsd`: the rate that DSD is brought down to
pub fn of(path: &str, dsd: Option<u32>) -> Result<(Vec<Frame>, u32), String> {
    let entries =
        ["-v", "error", "-select_streams", "a:0", "-show_entries", "stream=sample_rate,channels,channel_layout"];
    let said = run(Command::new("ffprobe").args(entries).args(["-of", "csv=p=0", path]))?;
    let said = String::from_utf8_lossy(&said);
    let mut said = said.trim().split(',');
    let rate: u32 = said.next().and_then(|s| s.parse().ok()).ok_or("no rate")?;
    let channels: usize = said.next().and_then(|s| s.parse().ok()).ok_or("no channels")?;
    let layout = said.next().unwrap_or("");
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-v", "error", "-i", path, "-map", "0:a:0"]);
    let raw = run(cmd.args(["-c:a", "pcm_f64le", "-f", "f64le", "-"]))?;
    let x: Vec<f64> = raw.as_chunks::<8>().0.iter().map(|b| f64::from_le_bytes(*b)).collect();
    if let Some(to) = dsd {
        let x: Vec<Frame> = x.chunks_exact(channels).map(|f| [f[0], f[channels.min(2) - 1]]).collect();
        return Ok((dsd::down(&x, (rate / to) as usize), rate));
    }
    let k = std::f64::consts::FRAC_1_SQRT_2;
    let (l, r, both, none) = ([1.0, 0.0], [0.0, 1.0], [k, k], [0.0, 0.0]);
    let (sl, sr) = ([k, 0.0], [0.0, k]);
    let w: Vec<[f64; 2]> = match (channels, layout) {
        (1, _) => vec![[1.0, 1.0]],
        (2, _) => vec![l, r],
        (3, "2.1") => vec![l, r, none],
        (3, _) => vec![l, r, both],
        (4, "quad" | "quad(side)") => vec![l, r, sl, sr],
        (4, _) => vec![l, r, both, both],
        (5, _) => vec![l, r, both, sl, sr],
        (6, _) => vec![l, r, both, none, sl, sr],
        (7, "7.0") => vec![l, r, both, sl, sr, sl, sr],
        (7, _) => vec![l, r, both, none, both, sl, sr],
        (8, "7.1") => vec![l, r, both, none, sl, sr, sl, sr],
        (8, x) if x.contains("FLC") => vec![l, r, both, sl, sr, sl, sr, both],
        _ => return Err(format!("a layout nobody has thought of: {channels} {layout}")),
    };
    let sum = |c: usize| w.iter().map(|w| w[c]).sum::<f64>();
    let loud = 1.0 / sum(0).max(sum(1));
    let mix = |f: &[f64], c: usize| f.iter().zip(&w).map(|(x, w)| x * w[c]).sum::<f64>() * loud;
    Ok((x.chunks_exact(channels).map(|f| [mix(f, 0), mix(f, 1)]).collect(), rate))
}
