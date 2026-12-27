// SPDX-License-Identifier: GPL-3.0-only
//! Searching while somebody types.
use crate::trade::News;
use crate::worker::{Did, Job, Turn};
use alloc::{string::String, sync::Arc};
use ft_library::{Finder, Library};
use ft_text::{
    fold::fold,
    han::{Han, Kana},
    Sounds,
};

/// Songs looked at in one step: under 8 ms of an old 3DS. Counted by `tools/text-cost.sh`: a name takes about 500
/// instructions, and up to 6,000 (0.06 ms) where what is typed is also compared with the sound of Chinese characters. Two
/// words are looked for in title, artist and album.
const SONGS: usize = 500;
const SONGS_BY_SOUND: usize = 50;
/// The first answers are shown after so many milliseconds, even if not all songs have been looked at.
const FIRST: u32 = 80;

#[derive(Default)]
pub struct Search {
    finder: Finder,
    /// The question if the finder has not heard it yet
    text: Option<String>,
    /// What the finder knows about the sound of Chinese characters: only as long as there is a question that needs it
    sounds: Sounds,
    /// The language has changed since the finder heard of the tables.
    spoken: bool,
    question: u32,
    /// The library that was searched
    lib: Option<Arc<Library>>,
    busy: bool,
    /// When the next answers are due
    due: u32,
}
impl Search {
    /// Another question. It throws away the work on the one before.
    pub fn ask(&mut self, question: u32, text: String, now: u32) {
        self.text = Some(text);
        (self.question, self.busy, self.due) = (question, true, now + FIRST);
    }
    /// The language of the screens, by the number of its order
    pub fn speak(&mut self, order: u8) {
        self.sounds.chinese = ft_text::order::is_chinese(order);
        self.sounds.japanese = ft_text::order::is_japanese(order);
        self.spoken = true;
    }
}
impl Search {
    /// Reads the tables that this question needs in this library, 47 and 117 KB, and gives them back when there is no question.
    fn listen(&mut self, text: &str, t: &Turn) {
        let text = fold(text);
        let [han, kana] = t.lib.tables(&text);
        let new = (han.is_some() && self.sounds.han.is_none(), kana.is_some() && self.sounds.kana.is_none());
        let read = |name| t.os.rom().read(name, 128 << 10).ok();
        if text.is_empty() {
            if self.sounds.han.take().is_none() & self.sounds.kana.take().is_none() {
                return;
            }
        } else if new == (false, false) && !self.spoken {
            return;
        }
        if new.0 {
            self.sounds.han = han.and_then(read).and_then(Han::new).map(Arc::new);
        }
        if new.1 {
            self.sounds.kana = kana.and_then(read).and_then(Kana::new).map(Arc::new);
        }
        self.spoken = false;
        self.finder.listen(self.sounds.clone());
    }
}
impl Job for Search {
    fn step(&mut self, t: &mut Turn) -> Did {
        if let Some(text) = self.text.take() {
            self.listen(&text, t);
            self.finder.ask(&text, &t.lib);
        }
        if self.lib.as_ref().is_none_or(|l| !Arc::ptr_eq(l, &t.lib)) {
            self.lib = Some(t.lib.clone());
            // it may be the first one with Chinese characters
            let typed: String = self.finder.typed().into();
            self.listen(&typed, t);
            self.finder.ask(&typed, &t.lib);
            self.finder.again(&t.lib);
            self.busy |= !self.finder.typed().is_empty();
        }
        if !self.busy {
            return Did::Nothing;
        }
        let by_sound = self.sounds.han.is_some() || self.sounds.kana.is_some();
        let done = self.finder.step(&t.lib, if by_sound { SONGS_BY_SOUND } else { SONGS });
        if done || t.now >= self.due {
            let (hits, counts) = (self.finder.hits().into(), self.finder.counts());
            t.out.tell(News::Found { question: self.question, hits, counts, done });
            self.due = t.now + 5 * FIRST;
        }
        self.busy = !done;
        Did::Something
    }
}
