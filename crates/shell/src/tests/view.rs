// SPDX-License-Identifier: GPL-3.0-only
//! Takes the place of `ft_view::View`: draws nothing, wants what the test wants.
use alloc::vec::Vec;
use ft_base::Res;
use ft_draw::{Font, List, Need, Upload};
use ft_view::model::Kind;
use ft_view::{Fresh, Input, Intent, Model};

pub struct View {
    pub top: List,
    pub bottom: List,
    pub wishes: Vec<Intent>,
    pub page_under_test: Option<Box<dyn ft_view::toy::Toy>>,
    pub screens: Option<Box<ft_view::screens::Screens>>,
    pub front: Option<Box<ft_view::View>>,
    pub touch: Option<(f32, f32)>,
    pub groups: Vec<u16>,
    /// So many of them are not seen yet
    pub later: usize,
    pub covers: Vec<u32>,
    pub track: Option<u32>,
    pub lights: bool,
    pub lower: bool,
    pub locked: bool,
    pub rest: u32,
    pub place: Vec<u8>,
    pub moves: u32,
    pub agains: u32,
    pub frames: u32,
    /// Looks at the needle and the bands
    pub meters: bool,
    pub fonts: usize,
    pub more: Vec<Font>,
    pub missing: Vec<Need>,
    pub found: Vec<(Need, Vec<u8>)>,
    /// What pages have not saved yet
    pub owes: Vec<Intent>,
    /// Frames in which a button was down
    pub pressed: u32,
    stamp: u32,
}
impl View {
    pub fn new(fonts: Vec<Vec<u8>>) -> Res<View> {
        assert!(fonts.is_empty(), "the opening does not wait for them");
        Ok(View {
            top: List::default(),
            bottom: List::default(),
            wishes: Vec::new(),
            page_under_test: None,
            screens: None,
            front: None,
            touch: None,
            groups: vec![0, 1],
            later: 1,
            covers: Vec::new(),
            track: None,
            lights: true,
            lower: true,
            locked: false,
            rest: 1_000,
            place: Vec::new(),
            moves: 0,
            agains: 0,
            frames: 0,
            meters: false,
            fonts: 0,
            more: Vec::new(),
            missing: Vec::new(),
            found: Vec::new(),
            owes: Vec::new(),
            pressed: 0,
            stamp: 0,
        })
    }
    pub fn furnish(
        &mut self,
        _: fn(u8) -> Option<Box<dyn ft_view::toy::Toy>>,
        _: Option<Box<dyn ft_view::toy::Chest>>,
    ) {
    }
    pub fn frame(&mut self, m: &dyn Model, i: &Input, out: &mut Vec<Intent>) -> Fresh {
        self.frames += 1;
        self.pressed += (i.keys.0 != 0) as u32;
        if self.meters {
            m.needle();
            m.bands();
        }
        out.append(&mut self.wishes);
        if let Some(front) = &mut self.front {
            let fresh = front.frame(m, i, out);
            self.lights = front.lights();
            self.lower = front.lower();
            return fresh;
        }
        if self.page_under_test.is_some() || self.screens.is_some() {
            let w = ft_view::scene::Moment {
                model: m,
                dt: i.dt as f32 / 1000.,
                time: i.now as f64 / 1000.,
                tilt: i.tilt,
                depth: i.depth,
            };
            if let Some(page) = &mut self.page_under_test {
                page.step(&w, i, out);
            }
            if let Some(s) = &mut self.screens {
                let deaf = s.hand.is_deaf();
                s.hand.step(i);
                let input =
                    if deaf || s.hand.is_deaf() { Input { now: i.now, dt: i.dt, ..Input::default() } } else { *i };
                s.step(&w, &ft_draw::Type::new(), &input, m.stamp() != self.stamp, out);
                s.speak(m, out);
            }
        }
        let new = m.stamp() != self.stamp;
        self.stamp = m.stamp();
        Fresh { top: new, bottom: new }
    }
    pub fn toy(&self) -> Option<u8> {
        None
    }
    pub fn in_credits(&self) -> bool {
        self.front.as_ref().is_none_or(|v| v.in_credits())
    }
    pub fn page(&self) -> ft_view::skin::Page {
        ft_view::skin::Page::Play
    }
    pub fn stopped(&mut self, _: &dyn Model) -> (List, List) {
        Default::default()
    }
    pub fn font(&mut self, f: Font, data: Vec<u8>) -> Res<()> {
        assert!(self.fonts == f as usize && data.len() == 300_000);
        self.fonts += 1;
        Ok(())
    }
    pub fn more(&mut self, f: Font, head: &[u8]) -> Res<()> {
        assert!(head.len() == 5_000);
        self.more.push(f);
        Ok(())
    }
    pub fn missing(&self) -> Vec<Need> {
        self.missing.clone()
    }
    pub fn retry(&mut self) {
        let lost = self.found.extract_if(.., |f| f.1.is_empty());
        self.missing.extend(lost.map(|f| f.0));
    }
    pub fn found(&mut self, n: Need, letters: Vec<u8>) {
        self.missing.retain(|m| *m != n);
        self.found.push((n, letters));
    }
    pub fn uploads(&mut self) -> Vec<Upload> {
        Vec::new()
    }
    pub fn groups(&self) -> (Vec<u16>, usize) {
        (self.groups.clone(), self.groups.len() - self.later)
    }
    pub fn lifted(&self) -> Option<u32> {
        self.track
    }
    pub fn covers(&self, out: &mut Vec<u32>) {
        out.extend(&self.covers);
    }
    pub fn lower(&self) -> bool {
        self.lights && self.lower
    }
    pub fn lights(&self) -> bool {
        self.lights
    }
    pub fn locked(&self) -> bool {
        self.locked
    }
    pub fn lid_shut(&mut self) {
        if let Some(s) = &mut self.screens {
            s.lid_shut();
        }
        if let Some(v) = &mut self.front {
            v.lid_shut();
        }
        if let Some(page) = &mut self.page_under_test {
            page.lid();
        }
    }
    pub fn hand_in(&mut self, out: &mut Vec<Intent>) {
        if let Some(s) = &mut self.screens {
            s.hand_in(out);
        }
        if let Some(v) = &mut self.front {
            v.hand_in(out);
        }
        out.append(&mut self.owes);
        if let Some(page) = &mut self.page_under_test {
            page.hand_in(out);
        }
    }
    pub fn unsaved(&self) -> bool {
        !self.owes.is_empty() || self.page_under_test.as_ref().is_some_and(|p| p.unsaved())
    }
    pub fn again(&mut self) {
        if let Some(v) = &mut self.front {
            v.again();
        }
        self.agains += 1;
    }
    pub fn rest(&self) -> u32 {
        self.rest
    }
    pub fn save(&self) -> Vec<u8> {
        self.place.clone()
    }
    pub fn restore(&mut self, data: &[u8]) {
        self.place = data.into();
    }
    pub fn moved(&mut self, to: &dyn Fn(Kind) -> Option<Kind>) {
        self.moves += 1;
        self.covers = self
            .covers
            .iter()
            .filter_map(|&i| to(Kind::Album(i)))
            .filter_map(|k| if let Kind::Album(i) = k { Some(i) } else { None })
            .collect();
    }
}
