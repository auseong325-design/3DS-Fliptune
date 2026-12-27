// SPDX-License-Identifier: MIT
//! Searching all names while somebody types, a slice of the library at a time.
use crate::table::{push, NONE};
use crate::Library;
use alloc::{string::String, vec::Vec};
use ft_text::{hangul::keys, Query, Sounds};

/// So many answers are kept in order, and at most so many artists and albums among them, so that there is room for songs.
const MOST: usize = 300;
const MOST_ARTISTS: usize = 20;
const MOST_ALBUMS: usize = 40;
/// Songs remembered for going back, over all questions
const MOST_ROWS: usize = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Song(u32),
    Album(u32),
    Artist(u32),
}
/// How many there are of each, also beyond the 300
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub songs: u32,
    pub albums: u32,
    pub artists: u32,
}
/// Keeps the question and the answers when the screen is left.
#[derive(Default)]
pub struct Finder {
    typed: String,
    /// For names in Chinese characters
    sounds: Sounds,
    /// The questions on the way to the present one: each one's keystrokes begin with those of the one before
    asked: Vec<Asked>,
    /// How well the artists and then the albums fit the present question; 255 not at all
    names: Vec<u8>,
}
#[derive(Default)]
struct Asked {
    keys: Vec<char>,
    query: Query,
    /// Artists, albums, songs looked at so far
    at: usize,
    done: bool,
    /// The songs that fit, by their places in `Library::songs`. `None`: not known, any of them may
    rows: Option<Vec<u16>>,
    hits: Vec<Hit>,
    /// For each hit how good it is, small is better
    worth: Vec<u8>,
    counts: Counts,
}
impl Finder {
    /// Another question. A longer one of the same beginning only looks through the answers so far, and going back finds
    /// the old answers still there.
    pub fn ask(&mut self, typed: &str, _lib: &Library) {
        if typed == self.typed {
            return;
        }
        self.typed = typed.into();
        let keys = keys(typed);
        while self.asked.last().is_some_and(|a| !keys.starts_with(&a.keys) || !a.done && a.keys != keys) {
            self.asked.pop();
        }
        if keys.is_empty() || self.asked.last().is_some_and(|a| a.keys == keys) {
            return;
        }
        while self.asked.iter().filter_map(|a| a.rows.as_ref()).map(Vec::len).sum::<usize>() > MOST_ROWS {
            self.asked.remove(0);
        }
        let query = Query::new(typed).with(&self.sounds);
        let (done, rows) = if query.is_empty() { (true, None) } else { (false, Some(Vec::new())) };
        self.asked.push(Asked { keys, query, done, rows, ..Asked::default() });
        self.names.clear();
    }
    /// The questions from now on also find Chinese characters by what they sound like, or not any more. Those before are
    /// forgotten: `ask` anew.
    pub fn listen(&mut self, sounds: Sounds) {
        self.sounds = sounds;
        self.typed.clear();
        self.asked.clear();
    }
    pub fn typed(&self) -> &str {
        &self.typed
    }
    /// Looks at up to `songs` more songs. True when all are done. 20,000 songs take at most 0.3 s of an old 3DS altogether.
    pub fn step(&mut self, lib: &Library, songs: usize) -> bool {
        let Some((now, before)) = self.asked.split_last_mut() else { return true };
        let rows = before.last().and_then(|a| a.rows.as_deref());
        let (artists, albums) = (lib.artists(), lib.artists() + lib.albums());
        let end = albums + rows.map_or(lib.songs().len(), <[u16]>::len);
        for i in now.at..end.min(now.at.saturating_add(songs)) {
            if now.done {
                break;
            }
            if i < albums {
                let rank = if i < artists { now.artist(lib, i as u32) } else { now.album(lib, (i - artists) as u32) };
                self.names.push(rank.unwrap_or(u8::MAX));
            } else {
                now.song(lib, rows.map_or((i - albums) as u16, |r| r[i - albums]), &self.names);
            }
            now.at = i + 1;
        }
        now.done |= now.at >= end;
        now.done
    }
    /// The best first. Names that are what was typed come before names that begin with it, then names with a word that
    /// begins with it, then the rest; artists before albums before songs among equals. Songs and albums that only fit
    /// together with the names of their artist or album come last. At most 300, sorted at any moment.
    pub fn hits(&self) -> &[Hit] {
        self.asked.last().map_or(&[], |a| &a.hits)
    }
    pub fn counts(&self) -> Counts {
        self.asked.last().map_or(Counts::default(), |a| a.counts)
    }
    pub fn total(&self) -> u32 {
        let Counts { songs, albums, artists } = self.counts();
        songs + albums + artists
    }
    /// A new library with other numbers: asks again.
    pub fn again(&mut self, lib: &Library) {
        let typed = core::mem::take(&mut self.typed);
        self.asked.clear();
        self.ask(&typed, lib);
    }
}
/// `Query::rank` goes to 8. Those that need the names of others are worth less than all that fit by themselves.
const OTHERS: u8 = 9;

impl Asked {
    fn artist(&mut self, lib: &Library, i: u32) -> Option<u8> {
        let rank = self.query.rank(lib.folded_artist(i))?;
        self.counts.artists += 1;
        self.add(Hit::Artist(i), rank * 4);
        Some(rank)
    }
    fn album(&mut self, lib: &Library, i: u32) -> Option<u8> {
        let name = lib.folded_album(i);
        let own = self.query.rank(name);
        let all = own.or_else(|| {
            let by = lib.albums[i as usize].performer;
            Some(OTHERS + self.query.rank_any(&[name, lib.folded_artist(by as u32)])?)
        });
        if let Some(rank) = all {
            self.counts.albums += 1;
            self.add(Hit::Album(i), rank * 4 + 1);
        }
        own
    }
    /// `names`: what is known already of all artists and albums
    fn song(&mut self, lib: &Library, row: u16, names: &[u8]) {
        let id = lib.by_title[row as usize];
        let rank = self.query.rank(lib.folded_title(row as u32)).or_else(|| {
            let r = lib.rec(id);
            let (artist, album) = (lib.name(r.artist).1, r.album);
            if self.query.text.contains(' ') {
                return Some(OTHERS + self.query.rank_any(&lib.folded(id))?);
            }
            let artist = if artist == NONE { u8::MAX } else { names[artist as usize] };
            let rank = artist.min(names[lib.artists() + album as usize]);
            (rank < u8::MAX).then(|| OTHERS + rank)
        });
        let Some(rank) = rank else { return };
        self.counts.songs += 1;
        self.add(Hit::Song(id), rank * 4 + 2);
        if self.rows.as_mut().is_some_and(|rows| push(rows, row).is_err()) {
            self.rows = None;
        }
    }
    fn add(&mut self, hit: Hit, worth: u8) {
        let same = |h: &Hit| core::mem::discriminant(h) == core::mem::discriminant(&hit);
        let most = match hit {
            Hit::Song(_) => MOST,
            Hit::Album(_) => MOST_ALBUMS,
            Hit::Artist(_) => MOST_ARTISTS,
        };
        // the one that has to go for the new one
        let full = if self.hits.len() == MOST {
            Some(MOST - 1)
        } else if most < MOST && self.hits.iter().filter(|h| same(h)).count() == most {
            self.hits.iter().rposition(same)
        } else {
            None
        };
        if let Some(last) = full {
            if self.worth[last] <= worth {
                return;
            }
            self.hits.remove(last);
            self.worth.remove(last);
        }
        let at = self.worth.partition_point(|&w| w <= worth);
        self.hits.insert(at, hit);
        self.worth.insert(at, worth);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{card, library, scan};
    use ft_base::Rng;
    use ft_text::Composer;
    use std::sync::Arc;

    fn all(f: &mut Finder, lib: &Library, songs: usize) {
        while !f.step(lib, songs) {
            assert!(f.hits().len() <= MOST);
        }
    }
    fn names(f: &Finder, lib: &Library) -> Vec<String> {
        let name = |h: &Hit| match *h {
            Hit::Song(i) => lib.song(i).title.to_string(),
            Hit::Album(i) => format!("[{}]", lib.album(i).name),
            Hit::Artist(i) => format!("<{}>", lib.artist(i).name),
        };
        f.hits().iter().map(name).collect()
    }
    #[test]
    fn the_best_first() {
        let lib = library(&[
            ("/a/1.mp3", "밤편지", "아이유", "Palette"),
            ("/a/2.mp3", "팔레트", "아이유", "Palette"),
            ("/b/1.mp3", "아이유에게", "팬", "편지"),
            ("/c/1.mp3", "봄", "봄여름가을겨울", "봄여름가을겨울"),
            ("/c/2.mp3", "어떤 이의 꿈", "봄여름가을겨울", "봄여름가을겨울"),
            ("/d/1.mp3", "그 봄", "누구", "여름"),
        ]);
        let mut f = Finder::default();
        let mut ask = |typed: &str| {
            f.ask(typed, &lib);
            all(&mut f, &lib, 1);
            (names(&f, &lib).join(" "), f.counts())
        };
        let counts = |songs, albums, artists| Counts { songs, albums, artists };
        assert_eq!(ask("아이유"), ("<아이유> 아이유에게 [Palette] 밤편지 팔레트".into(), counts(3, 1, 1)));
        assert_eq!(ask("봄"), ("봄 <봄여름가을겨울> [봄여름가을겨울] 그 봄 어떤 이의 꿈".into(), counts(3, 1, 1)));
        assert_eq!(ask("ㅇㅇㅇ ㅂ"), ("밤편지".into(), counts(1, 0, 0)));
    }
    /// The slow way: every name against the question, everything sorted at once.
    fn slowly(typed: &str, lib: &Library) -> (Vec<Hit>, Counts) {
        let q = Query::new(typed).with(&Sounds::default());
        let (mut found, mut counts) = (vec![], Counts::default());
        for i in 0..lib.artists() as u32 {
            if let Some(r) = q.rank(lib.folded_artist(i)) {
                counts.artists += 1;
                found.push((r * 4, Hit::Artist(i)));
            }
        }
        for i in 0..lib.albums() as u32 {
            let (name, by) = (lib.folded_album(i), ft_text::fold::fold(lib.album(i).artist));
            let rank = q.rank(name).or_else(|| q.rank_any(&[name, &by]).map(|r| r + 9));
            if let Some(r) = rank {
                counts.albums += 1;
                found.push((r * 4 + 1, Hit::Album(i)));
            }
        }
        for &id in lib.songs() {
            let names = lib.folded(id);
            if let Some(r) = q.rank(names[0]).or_else(|| q.rank_any(&names).map(|r| r + 9)) {
                counts.songs += 1;
                found.push((r * 4 + 2, Hit::Song(id)));
            }
        }
        found.sort_by_key(|f| f.0);
        let (mut artists, mut albums) = (0, 0);
        found.retain(|f| match f.1 {
            Hit::Artist(_) => (artists += 1, artists <= MOST_ARTISTS).1,
            Hit::Album(_) => (albums += 1, albums <= MOST_ALBUMS).1,
            Hit::Song(_) => true,
        });
        found.truncate(MOST);
        (found.into_iter().map(|f| f.1).collect(), counts)
    }
    #[test]
    fn typing_and_taking_back_finds_the_same_as_looking_at_everything() {
        let libs = [1, 2].map(|seed| scan(&card(700, seed), &Arc::new(Library::empty())));
        let (mut r, mut f) = (Rng::new(4), Finder::default());
        let (mut lib, mut some) = (&libs[0], 0);
        for _ in 0..150 {
            let (mut typed, mut composer) = (String::new(), Composer::new());
            let names = lib.folded(r.below(700));
            let strokes = keys(&format!("{} {}", names[r.below(3) as usize], names[r.below(3) as usize]));
            for &k in strokes.iter().take(12) {
                composer.key(&mut typed, k);
                if r.below(6) == 0 {
                    composer.back(&mut typed);
                }
                f.ask(&typed, lib);
                if r.below(8) == 0 {
                    // the next letter comes before the search is through
                    f.step(lib, 100);
                    continue;
                }
                if r.below(20) == 0 {
                    lib = &libs[r.below(2) as usize];
                    f.again(lib);
                }
                all(&mut f, lib, 1 + r.below(900) as usize);
                let (hits, counts) = slowly(&typed, lib);
                assert_eq!((f.hits(), f.counts(), f.typed()), (&hits[..], counts, &typed[..]), "{typed:?}");
                assert_eq!(f.total(), counts.songs + counts.albums + counts.artists);
                some += (counts.songs > 0) as u32;
            }
        }
        assert!(some > 800, "{some}");
    }
    #[test]
    fn going_back_looks_at_nothing_again() {
        let lib = scan(&card(1000, 3), &Arc::new(Library::empty()));
        let mut f = Finder::default();
        let mut first = vec![];
        for typed in ["ㅅ", "사", "살", "사라", "사", "ㅅ"] {
            f.ask(typed, &lib);
            if first.len() < 4 {
                all(&mut f, &lib, 64);
            }
            assert!(f.step(&lib, 0));
            first.push(f.counts());
        }
        assert_eq!(first[4..], [first[1], first[0]]);
        f.ask("", &lib);
        assert!(f.step(&lib, 1) && f.hits().is_empty() && f.total() == 0);
        f.ask(" .", &lib);
        assert!(f.step(&lib, 1) && f.hits().is_empty());
        f.ask(" .a", &lib);
        all(&mut f, &lib, 1000);
        assert!(f.total() > 0);
    }
}
