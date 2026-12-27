// SPDX-License-Identifier: GPL-3.0-only
//! The QR page on a made-up camera and card, at the two native resolutions.
mod common;
use common::Desk;
use ft_view::{
    model::{Seeing, Shot},
    toy::Given,
    Keys,
};
fn photo(s: &str) -> Vec<u8> {
    let q = ft_drawer::qr::make_full(s).unwrap();
    let mut p = vec![232; 400 * 240];
    let pitch = 180 / q.side;
    let edge = (240 - q.side * pitch) / 2;
    for y in 0..q.side * pitch {
        for x in 0..q.side * pitch {
            p[(y + edge) * 400 + x + edge + 80] = 235 - 210 * q.modules[y / pitch * q.side + x / pitch]
        }
    }
    p
}
fn expose(d: &mut Desk, s: &str) {
    d.wait(1500);
    let p = photo(s);
    d.camera(&p);
    d.demo.seeing = Seeing::Yes(d.now as u32);
    d.wait(96);
    *d.demo.shot.borrow_mut() = Some(Shot::Grey(p));
    d.wait(960)
}
// Check the drawn image as well as the encoder. Half-width outside cells
// can pass a symbol round trip and still be unreadable by a phone.
fn readback(d: &mut Desk, s: &str) {
    let q = ft_drawer::qr::make_full(s).unwrap();
    let image = d.image();
    let pitch = 240 / (q.side + 8);
    let edge = (240 - pitch * (q.side + 8)) / 2;
    for y in 0..pitch * (q.side + 8) {
        for x in 0..pitch * (q.side + 8) {
            let (a, b) = (x / pitch, y / pitch);
            let inside = 4..q.side + 4;
            let dark = inside.contains(&a) && inside.contains(&b) && q.modules[(b - 4) * q.side + a - 4] != 0;
            let pos = 3 * ((y + edge) * 400 + x + 80 + edge);
            assert_eq!(&image.rgb[pos..pos + 3], &[if dark { 0 } else { 255 }; 3], "point {x} {y}");
        }
    }
    // Give the reader the entire upper screen, including the mat and paper.
    let pixels = image.rgb[..400 * 240 * 3].chunks_exact(3).map(|p| p[1]).collect();
    let mut reader = ft_qr::Reader::new(pixels, 400, 240).unwrap();
    let result = (0..4000).find_map(|_| reader.step().unwrap()).expect("screen did not scan");
    assert_eq!(result.text, s);
}
fn main() {
    // The plain run has a separate output folder and uses text from this example only.
    let plain = std::env::var_os("FT_QR_PLAIN").is_some();
    common::looks(if plain { "qr-plain" } else { "qr" }, |look, on| {
        let mut d = on(ft_table::qr::new());
        let ko = look.korean;
        d.wait(160);
        d.shot("opening");
        d.demo.seeing = Seeing::Failed(0xd8600123u32 as i32);
        d.wait(80);
        d.shot("camera-off");
        d.press(Keys::X);
        let note = if ko { "식빵 한 봉지\n우유\n딸기잼" } else { "Bread\nMilk\nStrawberry jam" };
        let p = photo(note);
        d.camera(&p);
        d.demo.seeing = Seeing::Yes(1);
        d.wait(160);
        d.shot("finder");
        *d.demo.shot.borrow_mut() = Some(Shot::Grey(p));
        d.wait(224);
        d.strip("feed", 8, 48);
        d.wait(400);
        d.shot("note");
        d.eyes("receipt");
        d.tap(204., 125.);
        d.shot("copied");
        d.tap(115., 124.);
        d.shot("saved");
        d.tap(112., 155.);
        d.wait(300);
        readback(&mut d, note);
        d.shot("display");
        d.eyes("display");
        d.press(Keys::B);
        d.press(Keys::B);
        expose(&mut d, note);
        d.shot("same");
        d.press(Keys::Y);
        d.wait(300);
        d.shot("sources");
        d.press(Keys::A);
        d.wait(560);
        d.shot("write");
        d.press(Keys::X);
        d.wait(180);
        d.shot("paste");
        d.press(Keys::A);
        d.wait(240);
        readback(&mut d, note);
        d.shot("typed-code");
        d.press(Keys::B);
        d.press(Keys::B);
        for (name,s) in [
 ("wifi",r"WIFI:T:WPA2;S:Garden\; Shed;P:Lemonade;;"),
 ("url","https://bird.invalid/postcard/봄"),
 ("vcard","BEGIN:VCARD\nVERSION:3.0\nFN:여름 문구\nTEL:000-0000\nEND:VCARD"),
 ("mecard","MECARD:N:Jun;EMAIL:jun@bird.invalid;;"),
 ("place","geo:0.123,-0.144"),
 ("mail","mailto:jun@bird.invalid?subject=Lunch"),
 ("sms","SMSTO:000:See you at noon"),
 ("tel","tel:000-0000"),("event","BEGIN:VEVENT\nSUMMARY:종이접기\nDTSTART:20261227T100000\nEND:VEVENT"),
 ("playlist","#EXTM3U\n/Bus/Window.flac\n/Bus/Seat 4.mp3"),
 ("long","تذكرة القطار  \nLast_train_from_the_lake-2011_11_22-very-long-name-very-long-name-very-long-name.flac\n바람이 불던 날\n다음 역\n열두 시\n등대까지") ]{
 if plain && name != "long" { continue }
 expose(&mut d,s);d.shot(name);
 if name=="wifi"{d.hold(206.,156.,220);d.shot("held");d.wait(200);d.shot("covered");d.tap(114.,124.);d.wait(180);d.shot("save-password");d.press(Keys::B);d.wait(300)}
 if name=="long"{d.press(if look.left { Keys::Y } else { Keys::DOWN });d.shot("scroll")}
 d.press(Keys::B);
 }
        d.card.put("/window.png", include_bytes!("fixtures/qr.png").to_vec());
        d.page.given(Given::File("/window.png".into()));
        d.wait(32);
        d.shot("reading");
        d.wait(2300);
        d.shot("photograph");
        d.press(Keys::B);
        d.page.given(Given::File("/gone.jpg".into()));
        d.wait(320);
        d.shot("missing");
        d.press(Keys::B);
        d.pulled = true;
        expose(&mut d, note);
        d.tap(112., 123.);
        d.shot("card-out");
        d.pulled = false;
        d.refuses = |s| s == "write";
        d.tap(112., 123.);
        d.shot("write-failed");
        d.refuses = |_| false;
        d.tap(112., 123.);
        d.shot("retry");
        d.press(Keys::B);
        let list = (1..128)
            .map(|n| {
                if ko {
                    format!("12월 {n}번 버스 정류장 · 종이 별\n")
                } else {
                    format!("Paper stars at bus stop {n}\n")
                }
            })
            .collect::<String>();
        // Two complete codes separated only at a real line end.
        let split = list[..list.floor_char_boundary(2953)].rfind('\n').unwrap() + 1;
        let (first, last) = list.split_at(split);
        d.page.given(Given::Text(list.clone()));
        d.wait(100);
        d.shot("printing");
        d.wait(2600);
        readback(&mut d, first);
        d.shot("large-code");
        d.tap(255., 184.);
        d.wait(1800);
        readback(&mut d, last);
        d.shot("last-code");
        d.tap(60., 184.);
        d.wait(2600);
        readback(&mut d, first);
        d.press(Keys::B);
        assert!(d.page.back());
        d.page = ft_table::qr::new();
        d.page.given(Given::Text(String::new()));
        d.wait(160);
        d.shot("empty-note");
        d.tap(161., 153.);
        assert!(d.page.back());
    });
}
