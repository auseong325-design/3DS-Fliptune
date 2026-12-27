// SPDX-License-Identifier: GPL-3.0-only
//! The player as it runs on the console, with the files that lie inside the app.
use crate::shelf::{Data, Shelf};
use crate::world::{Face, Make, Parts, World};
use ft_draw::{Group, List, Upload};
use ft_dsp::Rate;
use ft_engine::{Decoders, Now};
use ft_shell::{Happened, Kept, Ui, Wishes};
use ft_view::{Input, Intent};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// `/fonts` and `/assets`, from the folder `assets` of this project; `/words` from the folder that `FT_WORDS` names (made by
/// `tools/words.py pack`), without it there are Korean and English
pub fn rom() -> Result<Shelf, String> {
    let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
    let mut rom = Shelf::default();
    for (dir, name) in [(root.join("fonts"), "fonts"), (root, "assets")] {
        put(&mut rom, &dir, name).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    if let Some(dir) = std::env::var_os("FT_WORDS").map(PathBuf::from) {
        put(&mut rom, &dir, "words").map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    Ok(rom)
}
fn put(rom: &mut Shelf, dir: &Path, name: &str) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        if e.file_type()?.is_file() {
            rom.put(
                &format!("/{name}/{}", e.file_name().to_string_lossy()),
                Data::host(&e.path(), e.metadata()?.len()),
            );
        }
    }
    Ok(())
}
pub fn make() -> Make {
    Arc::new(|w: Arc<World>, decoders: Box<dyn Decoders>, out: Rate| {
        let p = ft_shell::start(w, decoders, out)?;
        let worker = Some(p.worker);
        Ok(Parts { face: Box::new(Real(p.ui)), feeder: p.feeder, cook: p.cook, voice: p.voice, worker })
    })
}
struct Real(Ui);
impl Face for Real {
    fn frame(&mut self, i: &Input) -> Wishes {
        self.0.frame(i)
    }
    fn happened(&mut self, h: Happened) {
        self.0.happened(h);
    }
    fn wants(&mut self, i: Intent) {
        self.0.want_too(i);
    }
    fn now(&self) -> Now {
        self.0.heard().0
    }
    fn playing(&self) -> bool {
        self.0.playing()
    }
    fn kept(&self) -> Option<Kept> {
        self.0.kept()
    }
    fn place(&self) -> (u32, Option<u8>) {
        self.0.place()
    }
    fn for_writing(&self) -> u32 {
        self.0.for_writing()
    }
    fn listed(&self) -> (usize, bool) {
        self.0.listed()
    }
    fn reading(&self) -> Option<(u32, u32)> {
        self.0.reading()
    }
    fn as_recorded(&self) -> bool {
        self.0.as_recorded()
    }
    fn as_radio(&self) -> bool {
        self.0.as_radio()
    }
    fn title(&self) -> &str {
        self.0.heard().1
    }
    fn lists(&self) -> Option<(&List, &List)> {
        Some(self.0.lists())
    }
    fn uploads(&mut self) -> Vec<Upload> {
        self.0.uploads()
    }
    fn groups(&mut self) -> (Vec<(u16, Group)>, Vec<u16>) {
        self.0.groups()
    }
}
