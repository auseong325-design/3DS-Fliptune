//! The equalizer, and what stands on the upper screen in place of the scene
use super::*;
use crate::{
    model::{Model, OWN},
    screens::Thing,
};

fn knob(band: usize, half: f32) -> (f32, f32) {
    (at::EQ[band].middle().0, at::EQ[band].y + 58.0 - 2.0 * half)
}
fn place(r: &mut Rig, wanted: Thing) -> Rect {
    let mut found = None;
    let s = &r.view.screens;
    s.things(&r.demo, &r.view.letters, &mut |t, at| found = found.or((t == wanted).then_some(at)));
    found.unwrap()
}
/// A preset is on; the page is open, from the menu of the play page.
fn open(preset: i32) -> Rig {
    let mut r = rig();
    r.demo.settings[Setting::Eq as usize] = preset;
    r.tap_on(at::SMALL[3]);
    r.tap_name("choice", "이퀄라이저");
    assert_eq!(r.view.screens.page, Page::Equalizer);
    r.wishes();
    r
}
#[test]
fn a_finger_moves_a_slider() {
    let mut r = open(1);
    let first = r.demo.gains(1);
    let from = first[3] as f32;
    // held beside its middle it does not jump, and as long as the finger lies still nothing changes
    let (x, y) = knob(3, from);
    r.hold(x, y + 7.0, 300);
    assert_eq!(r.wishes(), []);
    // the whole preset becomes the own setting, with this band moved
    r.drag((x, y + 7.0), (x, y + 7.0 - 16.0), 200);
    r.wait(200);
    let mut own = first;
    own[3] += 8;
    assert_eq!((r.demo.setting(Setting::Eq), r.demo.gains), (OWN, own));
    // a touch elsewhere brings the knob to the finger, never further than the end
    let (x, y) = knob(9, 24.0);
    r.tap(x, y - 9.0);
    own[9] = 24;
    assert_eq!(r.demo.gains, own);
    // 0 holds it, also half a decibel beside it
    let (x, y) = knob(9, 1.0);
    r.tap(x, y);
    own[9] = 0;
    assert_eq!(r.demo.gains, own);
    // the other presets are as they were
    assert_eq!(r.demo.gains(1), first);
    // the value stands there for a moment only, then nothing moves any more
    r.wait(2000);
    r.demo.status.date.sec = 0;
    assert_eq!(r.idle(20_000), (0, 0));
}
#[test]
fn buttons_move_the_sliders() {
    let mut r = open(OWN);
    r.press(Keys::RIGHT);
    r.press(Keys::UP);
    r.press(Keys::UP);
    r.press(Keys::LEFT);
    r.press(Keys::LEFT);
    r.press(Keys::DOWN);
    assert_eq!(r.demo.gains, [0, 2, 0, 0, 0, 0, 0, 0, 0, -1]);
    // held it goes on, to the end and no further
    r.keep(Keys::DOWN, 6000);
    assert_eq!(r.demo.gains[9], -24);
    // the pad does the same, and to the side it goes to the next band once
    r.pad = (0.0, 1.0);
    r.wait(4000);
    assert_eq!(r.demo.gains[9], 24);
    r.pad = (0.9, 0.0);
    r.wait(500);
    r.pad = (0.0, 0.0);
    r.wait(100);
    assert_eq!(r.view.screens.tone.band, 0);
    assert_eq!(r.demo.gains, [0, 2, 0, 0, 0, 0, 0, 0, 0, 24]);
}
#[test]
fn off_and_on_again() {
    let mut r = open(3);
    let off = place(&mut r, Thing::Switch(0));
    r.tap_on(off);
    assert_eq!(r.demo.setting(Setting::Eq), 0);
    r.press(Keys::A);
    assert_eq!(r.demo.setting(Setting::Eq), 3);
    // the presets, by finger and by button
    let preset = place(&mut r, Thing::Preset);
    r.tap_on(preset);
    assert_eq!(r.names("choice").len(), 8);
    assert_eq!(r.on("choice"), ["목소리"]);
    r.tap_name("choice", "밤에 작게");
    assert_eq!(r.demo.setting(Setting::Eq), 4);
    r.press(Keys::B);
    r.press(Keys::X);
    assert_eq!(r.on("choice"), ["밤에 작게"]);
    r.press(Keys::B);
    // switched off, then moved: it is on again
    r.press(Keys::A);
    r.press(Keys::UP);
    assert_eq!(r.demo.setting(Setting::Eq), OWN);
    // what was on last outlives a restart
    r.demo.settings[Setting::Eq as usize] = 2;
    r.wait(100);
    r.press(Keys::A);
    let kept = r.view.save();
    let mut r = Rig::new(r.demo);
    r.view.restore(&kept);
    r.wait(300);
    assert_eq!(r.view.screens.page, Page::Equalizer);
    r.press(Keys::A);
    assert_eq!(r.demo.setting(Setting::Eq), 2);
    r.press(Keys::B);
    assert_eq!(r.view.screens.page, Page::Settings);
}
#[test]
fn back_goes_where_one_was() {
    let mut r = open(0);
    r.press(Keys::B);
    assert_eq!(r.view.screens.page, Page::Play);
    r.tap_on(at::TABS[4]);
    r.press(Keys::X);
    r.press(Keys::DOWN);
    r.press(Keys::A);
    assert_eq!(r.view.screens.page, Page::Equalizer);
    r.press(Keys::B);
    assert_eq!((r.view.screens.page, r.view.screens.part, r.view.screens.set.chosen), (Page::Settings, 1, 1));
}
#[test]
fn another_picture_above() {
    let mut r = rig();
    r.demo.state = Playing::Yes;
    for (name, above) in [("표지", Above::Cover), ("파형", Above::Spectrum), ("장면", Above::Scene)] {
        r.tap_on(at::SMALL[3]);
        r.tap_name("choice", "위 화면");
        r.tap_name("choice", name);
        r.press(Keys::B);
        r.press(Keys::B);
        r.tap_on(at::TABS[2]);
        assert_eq!(r.view.screens.above(), above);
        r.tap_on(at::TABS[4]);
        assert_eq!(r.view.screens.above(), Above::Scene);
        r.tap_on(at::TABS[0]);
        assert_eq!(r.view.screens.above(), above);
        // the picture of the sound moves while something plays, the cover never
        let drawn = r.idle(2000).0;
        match above {
            Above::Cover => assert!(drawn <= 3, "{drawn}"),
            Above::Spectrum => assert!(drawn > 100, "{drawn}"),
            _ => {}
        }
        r.demo.state = Playing::Paused;
        r.wait(3000);
        r.demo.status.date.sec = 0;
        assert_eq!(r.idle(20_000), (0, 0), "{name}");
        r.demo.state = Playing::Yes;
        r.wait(100);
    }
    // without a song the scene says so
    r.demo.settings[Setting::Upper as usize] = 1;
    r.demo.state = Playing::Nothing;
    r.wait(100);
    assert_eq!(r.view.screens.above(), Above::Scene);
}
