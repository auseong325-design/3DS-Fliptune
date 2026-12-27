// SPDX-License-Identifier: GPL-3.0-only
//! What the files say about their loudness, beside what FFmpeg measures (EBU R128): `written` should be -18 LUFS minus that.
//! And what the player finds out while it plays them.
use crate::song::{open_file, Linear, Reads};
use crate::Song;
use ft_dsp::loud::{Loudness, Meter};
use ft_dsp::{resample::Resampler, Frame, Rate};
use std::process::Command;
use std::sync::Arc;

/// The meter behind the rate changer, as in the engine
fn own(song: &Song) -> Option<Loudness> {
    let mut song = Linear::new(song).ok()?;
    let mut change = Resampler::new(Rate::hz(song.rate()), Rate::NDSP);
    let mut meter = Meter::new(Rate::NDSP);
    let (mut pcm, mut x) = (Vec::new(), [[0.0; 2]; 256]);
    while song.next(&mut pcm) {
        let sound: Vec<Frame> = pcm.drain(..).map(|f| f.map(|v| v as f32 * (1.0 / 2_147_483_648.0))).collect();
        let mut at = 0;
        while at < sound.len() {
            let (taken, put) = change.run(&sound[at..], &mut x);
            at += taken;
            meter.run(&x[..put]);
        }
    }
    Some(meter.result())
}
pub fn run(songs: &[Song]) {
    println!(
        "song | written: song, album (dB), peak | measured: LUFS, gain, peak (dB) | by the player: LUFS, peak (dB)"
    );
    for song in songs {
        let Ok(mut src) = open_file(&song.path, &Arc::new(Reads::default())) else { continue };
        let Ok(i) = ft_media::probe(&mut src, &song.name()) else { continue };
        let mut c = Command::new("ffmpeg");
        c.args(["-v", "info", "-nostats", "-nostdin", "-i"]).arg(&song.path);
        c.args(["-map", "0:a:0", "-af", "ebur128=peak=true:framelog=quiet", "-f", "null", "-"]);
        let said = c.output().map(|o| String::from_utf8_lossy(&o.stderr).to_string()).unwrap_or_default();
        let sum = said.rsplit("Summary:").next().unwrap_or("");
        let value = |key: &str| {
            let v = sum.split(key).nth(1).and_then(|t| t.split_whitespace().next());
            v.and_then(|v| v.parse::<f32>().ok()).unwrap_or(f32::NAN)
        };
        let (lufs, peak) = (value("I:"), value("Peak:"));
        let db = |v: Option<i16>| v.map_or("-".into(), |v| format!("{:+.1}", v as f32 / 100.0));
        let own = own(song).unwrap_or(Loudness { lufs: f32::NAN, peak: f32::NAN });
        println!(
            "{:4} | {} {} {} | {lufs:.1} {:+.1} {peak:.1} | {:.1} {:.1}",
            song.n,
            db(i.gain.track),
            db(i.gain.album),
            i.gain.track_peak,
            -18.0 - lufs,
            own.lufs,
            20.0 * own.peak.log10()
        );
    }
}
