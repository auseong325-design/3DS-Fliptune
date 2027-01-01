// SPDX-License-Identifier: MIT
// LCD touch targets are shared with the keepsake players. Each desktop
// provides its own scene parameters, textures, keyboard and sound bank.
include!("edition.rs");

fn show_record(l: &mut List, t: &mut Type, s: &mut Stage, now: &Now) {
    let r = TYPE;
    let font = t.up(Font::Title);
    let y = if t.large { r.y + 27.0 } else { r.y + 25.0 };
    let wait = kit::text(
        l, t, font, Rect { h: if t.large { 25.0 } else { 22.0 }, ..r },
        Align::Left, INK, now.title, s.title.since.max(0.001),
    );
    s.title.drawn(wait);
    let artist = if now.artist.is_empty() { now.format } else { now.artist };
    t.label(l, Font::Body, Rect { y, ..r }, Align::Left, LIVE, artist);
    let album = if now.album_name.is_empty() && !now.artist.is_empty() { now.format } else { now.album_name };
    t.label(l, Font::Small, Rect { y: y+20.0, h: 15.0, ..r }, Align::Left, NOTE, album);
    counter(l, t, now, TIMER);
}
