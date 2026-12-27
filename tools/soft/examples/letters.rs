// SPDX-License-Identifier: MIT
//! A page with all fonts, as shots/letters.png (three times as large) and shots/letters-1.png.
//!     cargo run -p ft-soft --example letters
use ft_draw::{Align, Font, List, Rect, Rgba, Type};
use ft_soft::Chip;
use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut t = Type::new();
    for (f, name) in [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen]
        .into_iter()
        .zip(["small", "body", "bold", "title", "pen"])
    {
        t.add(f, std::fs::read(root.join(format!("assets/fonts/{name}.ftf"))).unwrap()).unwrap();
    }
    let ink = Rgba::hex(0x342A28);
    let mut l = List::default();
    l.clear(Rgba::hex(0xFAF4E2));
    t.begin();
    let mut y = 4.0;
    for (f, s) in [
        (Font::Small, "여름 끝의 버스 · 오후네시 3:20 / 4:05  Quick brown fox, jumps — “over” Ångström"),
        (Font::Body, "퇴근길 모음 12곡 · 48분  Déjà vu, Žižek, Ελλάδα, Привет, 日本語のうた 漢字"),
        (Font::Bold, "퇴근길 모음 Beyoncé Dvořák 日本語 Привет ㄱㄴㄷ 재생 목록 대기열"),
        (Font::Title, "파도 소리 셋째 날 Sigur Rós 夏の終わり (Live) Čajkovskij Чайковский"),
        (Font::Pen, "바다 보러 가자… Summer mix ’24 — café “A”면 60분 ♪"),
    ] {
        t.draw(&mut l, f, 6.0, y, ink, s);
        y += t.line(f).0 as f32 + 3.0;
    }
    let red = Rgba::hex(0xCE543E);
    for (i, a) in [Align::Left, Align::Middle, Align::Right].into_iter().enumerate() {
        let r = Rect::new(6.0 + 130.0 * i as f32, y, 124.0, 17.0);
        l.rect(r, red, 0.0);
        t.label(
            &mut l,
            Font::Body,
            r,
            a,
            Rgba::hex(0xFFFAEC),
            ["아주 긴 제목이라 다 들어가지 않음", "다음에", "Right Ág"][i],
        );
    }
    y += 24.0;
    for (i, f) in [Font::Body, Font::Title, Font::Pen].into_iter().enumerate() {
        let (s, c) = (0.12 + 0.1 * i as f32).sin_cos();
        let x0 = 10.0 + 130.0 * i as f32;
        t.draw_on(&mut l, f, ink, "기울인 글자 Tilted", &|x, y1| (x0 + x * c - y1 * s, y + x * s + y1 * c, 0.0));
    }
    let mut chip = Chip::new();
    let new = t.uploads();
    new.iter().for_each(|u| chip.upload(u));
    let im = chip.draw(&l, 400, 240, 0.0);
    std::fs::create_dir_all(root.join("shots")).unwrap();
    im.save_png(&root.join("shots/letters-1.png")).unwrap();
    im.zoom(3).save_png(&root.join("shots/letters.png")).unwrap();
    println!("{} letters put on pages, {} corners, {} orders", new.len(), l.verts.len(), l.cmds.len());
}
