// SPDX-License-Identifier: MIT
//! The themes of the DSi edition, built anew, and two that are new. One file for each; its pictures and sounds are drawn in
//! `art/<id>/`. The three themes of the first stage are in `scene/`. See the template in `new.rs.txt`.
use crate::{art, skin::Theme};
use alloc::boxed::Box;
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub mod year2027;
pub mod year2027n;
pub mod amp;
pub mod arcade;
pub mod berry;
pub mod clear;
pub mod crystal;
pub mod folder;
pub mod ion;
pub mod jukebox;
pub mod luna;
pub mod matrix;
pub mod matte;
pub mod metro;
pub mod orbit;
pub mod pop;
pub mod prism;
pub mod pulse;
pub mod silver;
pub mod soda;
pub mod stride;
pub mod studio;
pub mod tape;
pub mod tube;
pub mod wheel;

pub struct Entry {
    pub id: &'static str,
    /// Korean and English
    pub name: [&'static str; 2],
    /// The group of assets with everything it needs
    pub group: u16,
    /// `None` until it is finished: then it is not offered anywhere
    pub make: fn() -> Option<Box<dyn Theme>>,
}
/// Number in the settings of the first entry in `ALL`. Numbers stay as they are for ever, new themes are added at the end.
pub const FIRST: i32 = 3;
#[rustfmt::skip]
pub const ALL: &[Entry] = &[
    Entry { id: "wheel", name: ["휠 클래식", "Wheel Classic"], group: art::WHEEL, make: wheel::make },
    Entry { id: "jukebox", name: ["다이너 45", "Diner 45"], group: art::JUKEBOX, make: jukebox::make },
    Entry { id: "silver", name: ["실버믹스 7", "SilverMix 7"], group: art::SILVER, make: silver::make },
    Entry { id: "amp", name: ["앰프 98", "Amp 98"], group: art::AMP, make: amp::make },
    Entry { id: "tape", name: ["테이프 덱", "Tape Deck"], group: art::TAPE, make: tape::make },
    Entry { id: "matrix", name: ["매트릭스 MD", "Matrix MD"], group: art::MATRIX, make: matrix::make },
    Entry { id: "metro", name: ["메트로 FM", "Metro FM"], group: art::METRO, make: metro::make },
    Entry { id: "studio", name: ["스튜디오 11", "Studio 11"], group: art::STUDIO, make: studio::make },
    Entry { id: "luna", name: ["루나 XP", "Luna XP"], group: art::LUNA, make: luna::make },
    Entry { id: "arcade", name: ["비트 아케이드", "Bit Arcade"], group: art::ARCADE, make: arcade::make },
    Entry { id: "folder", name: ["폴더 스카이", "Folder Sky"], group: art::FOLDER, make: folder::make },
    Entry { id: "orbit", name: ["오빗 블랙", "Orbit Black"], group: art::ORBIT, make: orbit::make },
    Entry { id: "berry", name: ["베리 참", "Berry Charm"], group: art::BERRY, make: berry::make },
    Entry { id: "soda", name: ["소다 비치", "Soda Beach"], group: art::SODA, make: soda::make },
    Entry { id: "crystal", name: ["크리스털", "Crystal"], group: art::CRYSTAL, make: crystal::make },
    Entry { id: "matte", name: ["매트 블랙", "Matte Black"], group: art::MATTE, make: matte::make },
    Entry { id: "pulse", name: ["펄스", "Pulse"], group: art::PULSE, make: pulse::make },
    Entry { id: "stride", name: ["스트라이드", "Stride"], group: art::STRIDE, make: stride::make },
    Entry { id: "ion", name: ["이온 웨이브", "Ion Wave"], group: art::ION, make: ion::make },
    Entry { id: "pop", name: ["도트 팝", "Dot Pop"], group: art::POP, make: pop::make },
    Entry { id: "prism", name: ["프리즘 에어", "Prism Air"], group: art::PRISM, make: prism::make },
    // Themes introduced on 3DS
    Entry { id: "tube", name: ["유리관", "Glass Tube"], group: art::TUBE, make: tube::make },
    Entry { id: "clear", name: ["투명 케이스", "Clear Case"], group: art::CLEAR, make: clear::make },
    Entry { id: "year2027", name: ["첫빛 2027", "Dawn 2027"], group: art::YEAR2027, make: year2027::make },
    Entry { id: "year2027n", name: ["눈밤 2027", "Snowfall 2027"], group: art::YEAR2027N, make: year2027n::make },
];
/// Pictures on the PC and tests show themes that are not finished as well; the app never does.
static DRAFTS: AtomicBool = AtomicBool::new(false);
pub fn drafts() -> bool {
    DRAFTS.load(Relaxed)
}
pub fn show_drafts() {
    DRAFTS.store(true, Relaxed);
}
/// The theme with this number in the settings, if it is one of these and finished.
pub fn theme(number: i32) -> Option<Box<dyn Theme>> {
    (ALL.get(usize::try_from(number - FIRST).ok()?)?.make)()
}
