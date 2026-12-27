// SPDX-License-Identifier: GPL-3.0-only
//! The whole player with one toy in its drawer: what the hand does between the two is a matter of the view, not of the page.
use super::{cover, letters_of, root};
use ft_draw::{Group, List, Tex};
use ft_soft::{Chip, Image, Load};
use ft_table::{art, drawer::Drawer, kit};
use ft_view::{
    demo::Demo,
    model::{Playing, Setting},
    skin::Page,
    toy, Input, Intent, Keys, View,
};

/// Every toy that the hand carries, the drawer with nothing else in it, and its name. Those that are still being made only when
/// their picture in the drawer is one of themselves
pub fn toys() -> Vec<(u8, Drawer, &'static str)> {
    fn only<const N: u8>(n: u8) -> bool {
        n == N
    }
    macro_rules! each {
        ($($n:ident)*) => { [$((toy::$n, only::<{ toy::$n }> as fn(u8) -> bool)),*] };
    }
    let all = each!(CASSETTE GLOBE PHONE LYING KEYS CAPSULE CAMERA MUSICBOX PINWHEEL FLOPPY CD RINGS SPRING VIEWER KALEIDO TILT);
    let made = all.into_iter().filter_map(|(n, is)| Some((n, is, toy::toy(n).filter(|t| t.hold(true).is_some())?)));
    let own = std::fs::read_to_string(root().join("art/things/pic/solid.json")).unwrap();
    made.map(|(n, is, t)| (n, Drawer::new(is), art::name(t.group()).unwrap()))
        .filter(|(n, _, name)| !ft_table::GROWING.contains(n) || own.contains(&format!("{name:?}")))
        .collect()
}

/// The pictures of this toy, of the drawer and of those groups
pub fn load(chip: &mut Chip, number: u8, mut groups: Vec<u16>) {
    let toy = toy::toy(number).unwrap();
    groups.extend([ft_view::art::DEMO, art::THINGS, toy.group()].iter().chain(toy.also()).chain(kit::ALSO));
    groups.sort();
    groups.dedup();
    for g in groups {
        let file = art::name(g).and_then(|n| std::fs::read(root().join(format!("assets/{n}.ftg"))).ok());
        file.into_iter().for_each(|f| chip.load(g, &Group::parse(f).unwrap()));
    }
    cover(chip);
}

pub struct Player {
    pub view: View,
    pub demo: Demo,
    pub now: u64,
    pub depth: f32,
    pub out: Vec<Intent>,
    chip: Chip,
}
impl Player {
    /// The drawer is open and nobody has touched anything.
    pub fn new(number: u8, drawer: Drawer) -> Player {
        let mut demo = Demo::new();
        demo.settings[Setting::Opening as usize] = 0;
        demo.state = Playing::Paused;
        let fonts = ["small", "body", "bold", "title", "pen"];
        let mut view = View::new(fonts.into_iter().map(letters_of).collect()).unwrap();
        view.furnish(ft_table::page, Some(Box::new(drawer)));
        let mut p = Player { view, demo, now: 1000, depth: 1.0, out: vec![], chip: Chip::new() };
        p.frame(None, Keys(0));
        load(&mut p.chip, number, p.view.groups().0);
        p.wait(100);
        // the tab of the drawer
        p.hold(224.0, 12.0, 50);
        p.wait(1500);
        assert_eq!(p.view.page(), Page::Drawer);
        p
    }
    pub fn frame(&mut self, touch: Option<(f32, f32)>, keys: Keys) -> bool {
        self.now += 16;
        let i = Input { now: self.now, dt: 16, touch, keys, depth: self.depth, ..Input::default() };
        let before = self.out.len();
        let fresh = self.view.frame(&self.demo, &i, &mut self.out);
        for o in &self.out[before..] {
            if let Intent::Keep(n, b) = o {
                self.demo.kept.retain(|k| k.0 != *n);
                self.demo.kept.push((*n, b.clone()));
            }
        }
        self.view.uploads().iter().for_each(|u| self.chip.upload(u));
        fresh.top || fresh.bottom
    }
    pub fn wait(&mut self, ms: u32) {
        (0..ms.div_ceil(16)).for_each(|_| _ = self.frame(None, Keys(0)));
    }
    pub fn hold(&mut self, x: f32, y: f32, ms: u32) {
        (0..ms.div_ceil(16)).for_each(|_| _ = self.frame(Some((x, y)), Keys(0)));
    }
    pub fn press(&mut self, k: Keys) {
        self.frame(None, k);
        // the tester has a key for B: there it is held until the hand takes the thing up
        let held = k == Keys::B && self.view.toy() == Some(ft_view::toy::KEYS);
        (0..40).for_each(|_| _ = held && self.view.toy().is_some() && self.frame(None, k));
        self.frame(None, Keys(0));
    }
    /// A chooses the thing, and once more it comes up. After that the first frame of the way out has passed.
    pub fn take(&mut self) {
        self.press(Keys::A);
        self.wait(200);
        self.press(Keys::A);
    }
    /// The orders of a list without anything that is not in the memory of the chip
    pub fn draw(&self, l: &List, wide: usize, eye: f32) -> Image {
        // the large cover comes from the app, what a toy draws with does not
        let missing: Vec<Tex> = self.chip.missing(l).into_iter().filter(|t| *t != Tex::COVER).collect();
        assert_eq!(missing, [], "pictures that are in no group or not uploaded, page {:?}", self.view.page());
        self.chip.draw(l, wide, 240, eye)
    }
    /// Left eye, right eye, lower screen
    pub fn image(&self) -> Image {
        let top = [-1.0, 1.0].map(|e| self.draw(&self.view.top, 400, e));
        Image::beside(&[&top[..], &[self.draw(&self.view.bottom, 320, 0.0)]].concat(), 4)
    }
    pub fn load(&self) -> [Load; 2] {
        [&self.view.top, &self.view.bottom].map(|l| self.chip.count(l))
    }
}
