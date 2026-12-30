// SPDX-License-Identifier: GPL-3.0-only
use super::setup::{self as pair, Action};
use super::*;
use crate::art::pc as a;
use alloc::format;
use ft_draw::{Align, Font, Rgba, Sprite};
use ft_link::{SetupPhase, SetupView, Status};
use ft_view::build::short;
use kit::{Pen, Ruling, Stock, BLUE, FAINT, INK, RED};
const W: Rgba = Rgba::WHITE;
pub(super) fn centre(p: &mut Pen, at: Rect, ink: Rgba, s: &str) {
    let f = kit::fit(p.t, &[p.font(), Font::Body, Font::Small], at.w, s);
    p.t.label(p.l, f, at, Align::Middle, ink, s);
}
fn offer_name(view: &SetupView, ip: Ipv4Addr) -> Option<&str> {
    view.nickname(ip).and_then(ft_link::nickname)
}
/// The address has a line of its own. It must remain equally easy to read
/// for a right-to-left name, two identical names, and an unnamed computer.
fn named_cell(p: &mut Pen, at: Rect, name: &str, address: &str, active: bool, seed: u32) {
    let width = at.w - 7.;
    let f = kit::fit(p.t, &[Font::Body, Font::Small], width, name);
    let text = kit::fitting(p.t, f, name, width);
    let row = Rect::new(at.x + 3.5, at.y - 1., width, 17.);
    p.t.label(p.l, f, row, Align::Middle, if active { BLUE } else { INK }, &text);
    let row = Rect::new(row.x, at.y + 15., width, 15.);
    p.t.label(p.l, Font::Small, row, Align::Middle, if active { BLUE } else { INK }, address);
    if active {
        let extent = (p.t.width(Font::Small, address) as f32 * 0.5 + 5.).min(at.w * 0.5 - 2.);
        let (x, y) = (at.middle().0, at.y + 30.);
        kit::stroke(p, (x - extent, y), (x + extent, y), seed, 1., BLUE);
    }
}
/// A name: what there is no room for is left out.
fn line(p: &mut Pen, x: f32, y: f32, w: f32, c: Rgba, s: &str) {
    let f = p.font();
    let v = kit::fitting(p.t, f, s, w);
    p.write(f, (x, y), 0., c, &v)
}
/// The letters for words of the screens that stand below each other: smaller ones when one of them is long in a language
pub(super) fn letters(p: &Pen, w: f32, all: &[&str]) -> Font {
    let has_room = |f: &Font| all.iter().all(|s| p.t.width(*f, s) as f32 <= w);
    [p.font(), Font::Body].into_iter().find(has_room).unwrap_or(Font::Small)
}
fn word(p: &mut Pen, x: f32, y: f32, w: f32, c: Rgba, s: &str) {
    let f = letters(p, w, &[s]);
    word_in(p, f, x, y, w, c, s)
}
/// It stands on the same foot in letters of every size.
fn word_in(p: &mut Pen, f: Font, x: f32, y: f32, w: f32, c: Rgba, s: &str) {
    let down = p.t.line(p.font()).1 - p.t.line(f).1;
    let v = kit::fitting(p.t, f, s, w);
    p.write(f, (x, y + down as f32), 0., c, &v)
}
fn title(p: &Pen, s: &State) -> &'static str {
    use Phase::*;
    match s.phase {
        Discovery if s.stop == Stop::Address => p.tr("주소 확인", "Check PC address"),
        Discovery => {
            if s.manual {
                p.tr("PC 주소", "PC address")
            } else {
                p.tr("PC 찾는 중", "Finding a PC")
            }
        }
        Connecting => p.tr("연결 중", "Connecting"),
        Handshake => p.tr("PC 확인 중", "Checking PC"),
        SignIn => p.tr("등록 확인 중", "Checking pairing"),
        Listing => p.tr("파일 목록", "Files"),
        Connected => p.tr("연결됨", "Connected"),
        Sending => p.tr("PC로 보내는 중", "Sending to PC"),
        Receiving => p.tr("PC에서 받는 중", "Receiving from PC"),
        Matching => p.tr("동기화 중", "Syncing"),
        Ended => match s.stop {
            Stop::Reading => p.tr("SD 확인 중", "Checking SD"),
            Stop::Waiting => p.tr("Wi-Fi 준비 중", "Starting Wi-Fi"),
            Stop::Card => p.tr("SD 읽기 오류", "Can't read SD"),
            Stop::Damaged => p.tr("등록 파일 손상", "Damaged pairing"),
            Stop::Home => "HOME",
            Stop::Ready => p.tr("연결 준비", "Ready"),
            Stop::Full => p.tr("SD 공간 부족", "SD full"),
            Stop::Address => p.tr("주소 오류", "Invalid address"),
            Stop::End(end) => match end {
                End::Lid => p.tr("덮개 닫힘", "Lid closed"),
                End::Closed => p.tr("연결 종료", "Disconnected"),
                End::Timeout => p.tr("응답 시간 초과", "Timed out"),
                End::Network => p.tr("연결 끊김", "Link lost"),
                // tr: the card is paired with another PC
                End::Auth => p.tr("등록이 다른 PC", "Pairing mismatch"),
                End::Tls => p.tr("PC 확인 실패", "PC check failed"),
                End::Protocol => p.tr("통신 오류", "Link error"),
                // tr: too little working memory
                End::Memory => p.tr("메모리 부족", "Not enough memory"),
                End::Unpaired => p.tr("첫 Wi-Fi 연결", "Wi-Fi setup"),
            },
        },
    }
}
fn window(p: &mut Pen, s: &State, after_pairing: bool, unpaired: bool) {
    let pc = "Fliptune-3DS.exe";
    // tr: PC keyboard shortcut and name of the Link tab
    let tab = p.tr("F5 · 연결", "F5 · Link");
    // tr: what to choose in the program on the PC: it begins to wait for the console
    let listen = p.tr("대기 시작", "Listen");
    // tr: what to choose in the program on the PC: it writes the pairing onto the card, or looks at it
    let pair = p.tr("SD 등록 · 확인", "Pair SD");
    let network = p.tr("PC와 같은 공유기", "Same network as PC");
    let addr = p.tr("PC 주소 입력", "Enter PC address");
    let mut ip = String::new();
    if !s.peer.is_unspecified() {
        ip = s.peer.to_string();
    }
    let lines = match s.phase {
        Phase::Discovery if s.stop == Stop::Address || s.manual => [network, tab, addr],
        Phase::Discovery => [pc, tab, listen],
        Phase::Ended => match s.stop {
            Stop::End(End::Unpaired) if unpaired => [p.tr("등록한 PC", "Paired PC"), p.tr("없음", "Not found"), ""],
            Stop::End(End::Unpaired) | Stop::Damaged if after_pairing => [network, tab, listen],
            Stop::End(End::Unpaired) | Stop::Damaged => [pc, tab, pair],
            Stop::End(End::Auth | End::Tls) => [p.tr("등록한 PC 확인", "Check paired PC"), &ip, listen],
            Stop::End(End::Network | End::Timeout | End::Lid) | Stop::Home
                if !s.file.is_empty() && s.last.is_none() =>
            {
                [
                    // tr: heading: what to do on the PC when the link is there again
                    p.tr("연결 후 PC에서", "Then, on the PC"),
                    p.tr("F5 · 연결", "F5 · Link"),
                    // tr: the PC button which resumes interrupted transfers
                    p.tr("파일 맞추기", "File sync"),
                ]
            }
            Stop::End(End::Network | End::Timeout) => [network, p.tr("PC 절전 해제", "Wake PC"), listen],
            Stop::End(End::Memory) => [p.tr("Fliptune 다시 실행", "Restart Fliptune"), "", ""],
            Stop::End(End::Protocol) => [p.tr("PC 앱 다시 실행", "Restart PC app"), tab, listen],
            Stop::Card => [p.tr("본체 전원 끄기", "Power off 3DS"), p.tr("SD 카드 확인", "Check SD card"), ""],
            Stop::Full => [p.tr("SD 공간 확보", "Free space on SD"), "", ""],
            Stop::Waiting => [network, "", ""],
            Stop::Reading => [p.tr("등록 정보 읽는 중", "Reading pairing"), "", ""],
            Stop::Address => [network, tab, addr],
            _ => [pc, tab, listen],
        },
        // tr: the PC that the card knows
        _ => [p.tr("등록한 PC", "Paired PC"), &ip, ""],
    };
    let f = letters(p, 193., &lines);
    for (j, text) in lines.iter().enumerate() {
        word_in(p, f, 55., 56. + 25. * j as f32, 193., if j == 2 { BLUE } else { INK }, text);
    }
}
pub(super) fn setup_steps(p: &Pen, after_pairing: bool) -> [&'static str; 6] {
    if after_pairing {
        [
            // tr: both must be in the same network
            p.tr("같은 공유기", "Same network"),
            p.tr("F5 · 연결", "F5 · Link"),
            p.tr("대기 시작", "Listen"),
            // tr: where to go on the console: the tab Drawer
            p.tr("본체의 서랍", "3DS · Drawer"),
            p.tr("공유기 누르기", "Tap the router"),
            p.tr("연결 누르기", "Tap Connect"),
        ]
    } else {
        [
            "Fliptune-3DS.exe",
            p.tr("본체 전원 끄기", "Power off 3DS"),
            p.tr("SD를 PC에 꽂기", "Put SD in PC"),
            p.tr("SD 등록 · 확인", "Pair SD"),
            p.tr("SD를 본체로", "SD back in 3DS"),
            p.tr("본체 다시 켜기", "Turn 3DS on"),
        ]
    }
}
fn setup(p: &mut Pen, after_pairing: bool) {
    let steps = setup_steps(p, after_pairing);
    let f = letters(p, 142., &steps);
    for (j, step) in steps.iter().enumerate() {
        let y = 18. + j as f32 * 21.;
        p.hand((135., y), -0.04, 15., BLUE, ["1", "2", "3", "4", "5", "6"][j]);
        let accent = if after_pairing { j == 2 || j == 5 } else { j == 3 };
        word_in(p, f, 155., y, 142., if accent { BLUE } else { INK }, step);
    }
}
fn clock(s: u32) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}
fn amount(p: &Pen, v: u32) -> String {
    if v < 1 << 20 {
        kit::kilobytes(p.words, v.div_ceil(1024) as u64)
    } else {
        kit::megabytes(p.words, (v >> 10) * 10 / 1024)
    }
}
fn result(p: &Pen, status: Status) -> &'static str {
    use Status::*;
    match status {
        // tr: key: ends the writing
        OkStatus => p.tr("완료", "Done"),
        Space => p.tr("SD 공간 부족", "SD full"),
        Disk => p.tr("SD 오류", "SD error"),
        Exists => p.tr("같은 이름", "File exists"),
        Stop => p.tr("취소됨", "Canceled"),
        // tr: key
        Again | Busy => p.tr("다시 시도", "Retry"),
        Empty => p.tr("없음", "Empty"),
        Mismatch => p.tr("전송 오류", "Copy failed"),
        Invalid | Rejected => p.tr("거절됨", "Refused"),
    }
}
fn rows(p: &mut Pen, x: f32, y: f32, w: f32, n: usize, s: &str) {
    let f = p.font();
    for (j, r) in ft_view::build::even(p.t, f, s, w, n).into_iter().enumerate() {
        line(p, x, y + j as f32 * 19., w, INK, &s[r])
    }
}
/// By `Status::model`
#[rustfmt::skip]
pub(crate) const POCKETS: [Sprite; 6] = [
    art::pocket_ctr::POCKET, art::pocket_spr::POCKET, art::pocket_n3ds::POCKET,
    art::pocket_ftr::POCKET, art::pocket_red::POCKET, art::pocket_jan::POCKET,
];
/// Where a console lies on the upper screen: on whole points, its picture is turned already
pub(super) fn place(console: &Sprite) -> (f32, f32) {
    let (w, h) = console.size();
    (((339. - w / 2.) as i32) as f32, ((141. - h / 2.) as i32) as f32)
}

impl Page {
    /// Its lamps are power, the link and the data that goes. They stand `step` apart.
    fn router(&self, p: &mut Pen, box_: &Sprite, at: (f32, f32), (lamp, first, step): (&Sprite, (f32, f32), f32)) {
        p.l.sprite(box_, at.0, at.1, W, 0.);
        let data = self.state.transfer() && (p.m.still() || (self.flight * 6.) as u32 & 1 == 0);
        for (i, on) in [1., self.plug, data as u8 as f32].into_iter().enumerate() {
            if on > 0. {
                p.l.sprite(lamp, at.0 + first.0 + step * i as f32, at.1 + first.1, W.fade(on), 0.)
            }
        }
    }
    pub(super) fn upper(&self, p: &mut Pen) {
        kit::mat(p, kit::Side::Top);
        p.l.sprite(&a::LAPTOP, 13., 1., W, 0.);
        self.router(p, &a::ROUTER, (289., 5.), (&a::LAMP, a::LAMP_AT, 12.));
        let console = &POCKETS[self.model.unwrap_or(1) as usize];
        let (x, y) = place(console);
        p.l.sprite(console, x, y, W, 0.);
        let s = &self.state;
        if let Some(view) = &s.setup {
            word(p, 54., 29., 174., W, p.tr("PC 등록", "Pair PC"));
            let ip = if s.peer.is_unspecified() { self.pairing.focus(view).unwrap_or(s.peer) } else { s.peer };
            let peer = short(format_args!("{ip}"));
            let lines = if ip.is_unspecified() || s.phase == Phase::Ended {
                ["Fliptune-3DS.exe", p.tr("F5 · 연결", "F5 · Link"), "QR  /  PIN"]
            } else {
                [offer_name(view, ip).unwrap_or("3DS Fliptune"), p.tr("PC 주소", "PC address"), &peer]
            };
            let f = letters(p, 193., &lines);
            for (j, line) in lines.into_iter().enumerate() {
                word_in(p, f, 55., 56. + 25. * j as f32, 193., if j == 2 { BLUE } else { INK }, line);
            }
            return;
        }
        let unpaired = self.again && self.begun && s.stop == Stop::End(End::Unpaired);
        word(
            p,
            54.,
            29.,
            174.,
            W,
            if unpaired {
                p.tr("SD 카드", "SD card")
            } else if self.after_pairing {
                p.tr("등록 후 연결", "After pairing")
            } else if self.cancelling {
                p.tr("취소 중", "Canceling")
            } else if self.remote && !s.transfer() {
                p.tr("PC 리모컨", "PC remote")
            } else {
                title(p, s)
            },
        );
        if s.transfer() {
            rows(p, 54., 53., 193., 2, s.file.rsplit('/').next().unwrap_or(""));
            let left = s.total.saturating_sub(s.done);
            if s.total > 0 {
                line(p, 54., 92., 193., BLUE, &format!("{} / {}", amount(p, s.done), amount(p, s.total)));
                let t = if s.speed > 0 { clock(left.div_ceil(s.speed)) } else { "--:--".into() };
                // tr: how much time or data is left to be copied, before a number
                let left = p.tr("남음", "Left");
                // tr: how fast it is copied; {0}: 1.5 MB, in one second
                let speed = p.words.trf("{0}/s", "{0}/s", &[&amount(p, s.speed)]);
                word(p, 54., 110., 193., INK, &format!("{left}   {t}   {speed}"))
            } else {
                word(p, 54., 102., 193., BLUE, p.tr("목록 대조 중", "Comparing lists"))
            }
            if self.cancelling || p.m.still() {
                return;
            }
            let f = self.flight;
            // 0 at the netbook, 1 at the console; over the router in the middle
            let t = if s.phase == Phase::Sending { 1. - f } else { f };
            let lift = 4. * f * (1. - f);
            let x = 246. + 93. * t * (2. - t);
            let y = 109. + 16. * t - 81. * lift;
            p.l.turned(
                &a::LEAF,
                x + lift * 3.,
                y + lift * 6.,
                t - 0.55,
                0.65 + lift * 0.5,
                kit::SHADE.fade(lift * 0.45),
                0.,
            );
            p.l.turned(
                &a::LEAF,
                x,
                y,
                t - 0.55,
                0.65 + f * (1. - f) * 2.,
                W.fade((f.min(1. - f) * 9.).min(1.)),
                p.m.depth * 2.5 * lift,
            );
        } else if self.remote {
            self.now(p)
        } else if s.linked() {
            word(p, 54., 53., 190., BLUE, self.peer_name.as_deref().unwrap_or_default());
            if let Some(status) = s.last {
                rows(p, 54., 72., 190., 2, s.file.rsplit('/').next().unwrap_or(""));
                word(p, 54., 110., 190., if status == Status::OkStatus { BLUE } else { RED }, result(p, status))
            } else {
                let idle = self.air.title.is_empty() && self.air.artist.is_empty();
                (if idle { word } else { line })(
                    p,
                    54.,
                    79.,
                    190.,
                    INK,
                    if idle { p.tr("파일 대기 중", "Waiting for files") } else { &self.air.artist },
                );
                (if self.missing { word } else { line })(
                    p,
                    54.,
                    105.,
                    190.,
                    BLUE,
                    if self.missing { p.tr("곡 없음", "Song missing") } else { &self.air.title },
                )
            }
        } else {
            window(p, s, self.after_pairing, unpaired);
        }
    }

    fn now(&self, p: &mut Pen) {
        let a = &self.air;
        if a.title.is_empty() && a.output != 0 {
            let pc = self.peer_name.as_deref().filter(|s| !s.is_empty()).unwrap_or("Fliptune");
            line(p, 54., 55., 193., BLUE, pc);
            if a.state == 0 {
                word(p, 54., 80., 193., INK, p.tr("곡 없음", "No song"));
            } else {
                line(p, 54., 80., 193., INK, &format!("{} / {}", clock(self.second), clock(a.len / 1000)));
            }
            // tr: the song that is playing
            let share = p.tr("지금 듣는 곡", "Now playing");
            word(p, 54., 105., 193., FAINT, &format!("F5 · {share}"));
            return;
        }
        if a.title.is_empty() && a.state == 0 {
            word(p, 54., 55., 193., INK, p.tr("F5 · 연결", "F5 · Link"));
            // tr: the song that is playing
            word(p, 54., 80., 193., BLUE, p.tr("지금 듣는 곡", "Now playing"));
            // tr: a switch in the program on the PC
            word(p, 54., 105., 193., INK, p.tr("본체에 보내기 켜기", "Turn on sharing"));
            return;
        }
        let lyric = a.lyrics.partition_point(|(at, _)| *at <= self.second * 1000);
        if a.full && !a.lyrics.is_empty() {
            let from = lyric.saturating_sub(2);
            for (k, (.., s)) in a.lyrics.iter().skip(from).take(4).enumerate() {
                line(p, 54., 53. + k as f32 * 19., 191., if k + from + 1 == lyric { RED } else { INK }, s)
            }
        } else {
            let r = Rect::new(53., 56., 68., 68.);
            if a.picture {
                p.l.stretch(&Sprite { tex: Tex::page(0), x: 0, y: 0, w: 96, h: 96, scale: 1 }, r, W, 0.)
            } else {
                ft_view::scene::crates::sleeve(p.l, p.t, r, [0.; 2], [BLUE, INK], &a.album, 1.)
            }
            rows(p, 127., 53., 119., 2, if a.title.is_empty() { p.tr("곡 없음", "No song") } else { &a.title });
            line(p, 127., 90., 119., BLUE, &a.artist);
            line(p, 127., 110., 119., INK, &clock(self.second))
        }
        if let Some((_, s)) = lyric.checked_sub(1).and_then(|n| a.lyrics.get(n)).filter(|_| !a.full) {
            kit::askew(p, (144., 184.), (211., 51.), -0.035, Stock::Cream, Ruling::Plain, 0.);
            rows(p, 49., 166., 190., 2, s)
        }
    }
    fn registration(&self, p: &mut Pen, view: &SetupView) {
        let s = &self.state;
        let controls = &self.pairing;
        let w = p.words;
        let browse = controls.browsing(s, view);
        let primary = controls.primary(s, view);
        let label = |y| Rect::new(35., y, 250., 23.);
        let failed = s.phase == Phase::Ended;
        if controls.entering(s, view) {
            let code = &controls.code;
            let mut digits = *b"--- ---";
            for (j, &d) in code.digits.iter().take(code.len).enumerate() {
                digits[j + j / 3] = b'0' + d;
            }
            let number = core::str::from_utf8(&digits).unwrap_or("");
            kit::paper(p, Rect::new(18., 4., 284., 35.), Stock::Cream, Ruling::Lines(35.), 26.);
            centre(p, Rect::new(24., 10., 67., 23.), BLUE, "PC PIN");
            p.t.label(p.l, Font::BodyTwice, Rect::new(91., 6., 138., 32.), Align::Middle, INK, number);
            if code.errors != 0 {
                centre(p, Rect::new(229., 10., 65., 23.), RED, &short(format_args!("! {}/3", code.errors)));
            }
            for (j, label) in pair::PAD.iter().enumerate() {
                let mut feel = controls.press.feel(Action::Pad(j));
                feel.on = code.focus == j;
                feel.off = (j == 11 && code.len != 6) || (j == 9 && code.len == 0);
                kit::button(p, pair::pad(j), label, feel);
            }
            return;
        }
        let list = browse && !failed && !view.peers.is_empty();
        kit::paper(p, Rect::new(16., 9., 288., 138.), Stock::Cream, Ruling::Lines(35.), 26.);
        kit::tape(p, (232., 10.), 0.05, 18);
        if list {
            centre(p, label(12.), BLUE, w.tr("PC 선택", "Choose a PC"));
            let named = view.peers.iter().any(|&ip| offer_name(view, ip).is_some());
            let focus = controls.focus(view);
            for (j, &ip) in view.peers.iter().take(6).enumerate() {
                let at = pair::cell(j);
                let active = focus == Some(ip);
                let address = short(format_args!("{ip}"));
                if named {
                    named_cell(p, at, offer_name(view, ip).unwrap_or("PC"), &address, active, 73 + j as u32);
                    continue;
                }
                let f = letters(p, at.w - 12., &[&address]);
                p.t.label(p.l, f, at, Align::Middle, if active { BLUE } else { INK }, &address);
                if active {
                    let width = (p.t.width(f, &address) as f32 + 12.).min(at.w - 5.);
                    kit::circle(
                        p,
                        Rect::new(at.middle().0 - width * 0.5, at.y + 4., width, at.h - 8.),
                        73 + j as u32,
                        1.,
                    );
                }
            }
        } else {
            let offline;
            let contacting = failed
                && matches!(s.stop, Stop::End(End::Network | End::Timeout))
                && view.phase == SetupPhase::Contacting
                && !s.local.is_unspecified()
                && !s.peer.is_unspecified();
            let (status, ink) = if failed {
                let error: &str = match s.stop {
                    Stop::End(End::Auth) => w.tr("거절됨", "Refused"),
                    Stop::End(End::Network) => {
                        let target = if contacting { "PC" } else { "Wi-Fi" };
                        offline = short(format_args!("{target} · {}", w.tr("연결 안 됨", "Not connected")));
                        &offline
                    }
                    _ => title(p, s),
                };
                (error, RED)
            } else {
                (
                    match view.phase {
                        SetupPhase::Searching if browse => w.tr("PC 찾는 중", "Finding a PC"),
                        SetupPhase::Searching | SetupPhase::Contacting => w.tr("연결 중", "Connecting"),
                        SetupPhase::Compare(_) | SetupPhase::Approval(_) => {
                            w.tr("PC에서 승인하세요.", "Approve on the PC.")
                        }
                        SetupPhase::Saving => w.tr("등록 저장 중", "Saving pairing"),
                    },
                    BLUE,
                )
            };
            let name = if failed { None } else { offer_name(view, s.peer) };
            p.hand_on((38., 15.), -0.02, 165., BLUE, name.unwrap_or("3DS Fliptune · PC"));
            centre(p, label(43.), ink, status);
            // A recognized invitation is distinct from a failed search even
            // if Wi-Fi could not start. Only the public destination is shown.
            let peer = if view.qr && !s.peer.is_unspecified() {
                short(format_args!("QR · {}", s.peer))
            } else {
                short(format_args!("{}", s.peer))
            };
            if contacting {
                let endpoint = short(format_args!("TCP · {}:{}", s.peer, ft_link::PORT));
                centre(p, label(78.), INK, &endpoint);
                centre(p, label(113.), FAINT, "F5   ›   QR / PIN");
            } else if browse {
                centre(p, label(78.), INK, w.tr("PC와 같은 공유기", "Same network as PC"));
                if failed && view.qr {
                    centre(p, label(113.), BLUE, if s.peer.is_unspecified() { "QR" } else { &peer });
                } else if failed {
                    centre(p, label(113.), FAINT, "F5   ›   QR / PIN");
                } else if s.local.is_unspecified() {
                    centre(p, label(113.), FAINT, w.tr("Wi-Fi 준비 중", "Starting Wi-Fi"));
                } else {
                    centre(p, label(113.), FAINT, &short(format_args!("3DS   {}", s.local)));
                }
            } else if let SetupPhase::Compare(code) | SetupPhase::Approval(code) = view.phase {
                if code < 1_000_000 && (view.qr || matches!(view.phase, SetupPhase::Approval(_))) {
                    let number = short(format_args!("{code:06}"));
                    p.t.label(p.l, Font::BodyTwice, Rect::new(40., 73., 240., 32.), Align::Middle, INK, &number);
                }
                if !s.peer.is_unspecified() {
                    centre(p, label(113.), FAINT, &peer);
                }
            } else if !s.peer.is_unspecified() {
                centre(p, label(78.), INK, &peer);
            }
        }
        let cancel = w.tr("B  취소", "B  Cancel");
        if browse {
            kit::button(p, pair::QR, "X  QR", controls.press.feel(Action::Scan));
            kit::button(p, pair::SD, "Y  SD", controls.press.feel(Action::Sd));
            if let Some(action) = primary {
                let text = match action {
                    Action::Retry => w.tr("A  다시 찾기", "A  Retry"),
                    Action::Choose(_) => "A  PIN",
                    _ => cancel,
                };
                kit::button(p, pair::MAIN, text, controls.press.feel(action));
            }
        } else if primary == Some(Action::Back) {
            kit::button(p, pair::CANCEL, cancel, controls.press.feel(Action::Back));
        }
    }
    pub(super) fn lower(&mut self, p: &mut Pen) {
        kit::mat(p, kit::Side::Bottom);
        let s = &self.state;
        if let Some(view) = &s.setup {
            self.registration(p, view);
            self.bar.draw(p);
            return;
        }
        if let Some((msg, saved)) = self.note.as_ref().filter(|_| !s.transfer()) {
            kit::paper(p, Rect::new(32., 18., 256., 166.), Stock::Cream, Ruling::Lines(19.), 26.);
            kit::tape(p, (217., 19.), 0.06, 53);
            rows(p, 43., 26., 235., 6, msg);
            word(
                p,
                43.,
                140.,
                230.,
                BLUE,
                // tr(*): key: writes what is shown into the notes, and what it says afterwards
                if *saved { p.tr("메모에 저장됨", "Saved in Notes") } else { p.tr("메모", "Note") },
            )
        } else if let Some(ip) = self.address {
            kit::paper(p, Rect::new(16., 9., 288., 141.), Stock::White, Ruling::Plain, 0.);
            word(
                p,
                34.,
                14.,
                252.,
                if s.stop == Stop::Address { RED } else { BLUE },
                if s.stop == Stop::Address {
                    p.tr("같은 공유기의 PC 주소", "PC on this network")
                } else {
                    p.tr("PC 주소", "PC address")
                },
            );
            for (j, n) in ip.into_iter().enumerate() {
                let x = FIGURES.0 + FIGURES.1 * j as f32;
                p.write(Font::Title, (x + 12., 76.), 0., INK, &format!("{n:03}"));
                if j == self.place {
                    kit::circle(p, Rect::new(x + 6., 72., 43., 22.), 59, 1.)
                }
                if j != 3 {
                    p.write(Font::Title, (x + 57., 77.), 0., INK, ".")
                }
            }
        } else if self.remote && !s.transfer() {
            kit::paper(p, Rect::new(17., 12., 286., 139.), Stock::Kraft, Ruling::Plain, 0.);
            let n = self.second as f32 * 1000. / self.air.len.max(1) as f32;
            p.l.rect(Rect::new(29., 38., 262., 3.), INK, 0.);
            if self.enabled(Seek) {
                p.l.rect(Rect::new(27. + 262. * n.min(1.), 32., 6., 15.), RED, 0.);
            }
            p.write(Font::Small, (29., 19.), 0., INK, &clock(self.second));
            let end = clock(self.air.len / 1000);
            let x = 291. - p.t.width(Font::Small, &end) as f32;
            p.write(Font::Small, (x, 19.), 0., INK, &end);
            // Display the confirmed PC level, never a speculative local change.
            if matches!(self.air.output, 1..=101 | 129..=229) {
                let value = (self.air.output & 127) - 1;
                let muted = self.air.output & 128 != 0;
                let ink = if muted { RED } else { BLUE };
                let text = format!("{value}%");
                let right = 206. - p.t.width(Font::Small, &text) as f32;
                p.write(Font::Small, (right, 19.), 0., ink, &text);
                let width = (right - 119.).clamp(0., 60.);
                for j in 0..10 {
                    let level = (j * 10) < value && !muted;
                    let col = if level { BLUE } else { FAINT.fade(0.36) };
                    let x = 111. + width * j as f32 / 10.;
                    p.l.rect(Rect::new(x, 24., (width / 10. - 1.).max(1.), 6.), col, 0.);
                }
                if muted {
                    p.l.rect(Rect::new(111., 26., width, 2.), RED, 0.);
                }
            }
        } else {
            let first = matches!(s.stop, Stop::End(End::Unpaired) | Stop::Damaged);
            kit::paper(
                p,
                Rect::new(116., 12., 185., 135.),
                Stock::Cream,
                if first { Ruling::Lines(21.) } else { Ruling::Lines(20.) },
                if first { 24. } else { 34. },
            );
            self.router(p, &a::PARCEL, (1., 11.), (&a::LAMP_LARGE, a::LAMP_LARGE_AT, 16.2));
            p.hand((24., 106.), -0.15, 50., INK, "PC");
            let x = 139.;
            if first {
                setup(p, self.after_pairing);
            } else {
                let name = self.peer_name.as_deref().filter(|n| !n.is_empty()).unwrap_or("Fliptune");
                p.hand_on((x, 22.), -0.03, 149., BLUE, name);
                let peer = if s.linked() { s.peer } else { s.local };
                if s.phase == Phase::Ended {
                    let caption = match s.stop {
                        Stop::Reading | Stop::Waiting => "",
                        Stop::Card | Stop::Full => p.tr("SD 카드", "SD card"),
                        Stop::Ready => p.tr("SD 등록 완료", "SD paired"),
                        _ => p.tr("연결 안 됨", "Not connected"),
                    };
                    word(p, x, 48., 151., INK, caption);
                    if let Some((ip, name)) = self
                        .known
                        .first()
                        .filter(|_| !matches!(s.stop, Stop::Reading | Stop::Card | Stop::Full | Stop::Waiting))
                    {
                        word(p, x, 68., 151., FAINT, if name.is_empty() { "PC" } else { name });
                        line(p, x, 88., 151., INK, &ip.to_string());
                    } else if matches!(s.stop, Stop::Ready | Stop::End(End::Closed | End::Lid) | Stop::Home) {
                        // tr: both must be in the same network
                        word(p, x, 68., 151., INK, p.tr("PC와 같은 공유기", "Same network"));
                    } else if matches!(s.stop, Stop::End(End::Network | End::Timeout)) {
                        word(p, x, 68., 151., INK, p.tr("연결 재시도", "Retry link"));
                    }
                } else if !peer.is_unspecified() {
                    line(p, x, 48., 151., INK, &peer.to_string())
                }
            }
            if s.transfer() {
                word(
                    p,
                    x,
                    68.,
                    151.,
                    INK,
                    &format!("{}  {}", p.tr("남음", "Left"), amount(p, s.total.saturating_sub(s.done))),
                );
                if !s.file.is_empty() {
                    rows(p, x, 89., 151., 2, &s.file)
                }
            } else if s.linked() && !self.resume.path.is_empty() {
                line(p, x, 68., 152., INK, &self.resume.title);
                line(p, x, 88., 152., BLUE, &clock(self.resume.at / 1000))
            } else if s.linked() && !s.recent.is_empty() {
                for (j, n) in s.recent.iter().take(3).enumerate() {
                    line(p, x, 68. + j as f32 * 20., 152., INK, n.rsplit('/').next().unwrap_or(""))
                }
            } else if s.phase != Phase::Ended {
                word(
                    p,
                    x,
                    68.,
                    150.,
                    INK,
                    if s.phase == Phase::Discovery {
                        p.tr("내 주소", "My address")
                    } else if s.linked() {
                        p.tr("PC 주소", "PC address")
                    } else {
                        p.tr("무선 연결", "Wi-Fi")
                    },
                )
            }
        }
        for (b, r) in self.hit() {
            let name = match b {
                Link => {
                    if self.desk.is_some() && !s.linked() {
                        // tr: B, A, Y, X at the beginning are buttons of the console; two blanks after them
                        p.tr("B  취소", "B  Cancel")
                    } else if self.desk.is_some() {
                        p.tr("B  연결 끊기", "B  Disconnect")
                    } else if matches!(s.stop, Stop::Card | Stop::Full) {
                        // tr: A is a button; looks at the pairing on the card
                        p.tr("A  SD 확인", "A  Check SD")
                    } else if matches!(s.stop, Stop::Damaged | Stop::End(End::Unpaired)) {
                        // tr: A is a button; looks at the pairing on the card
                        p.tr("A  등록 확인", "A  Check SD")
                    } else {
                        p.tr("A  연결", "A  Connect")
                    }
                }
                // tr: Y is a button; pairs for the first time
                Guide if self.after_pairing => p.tr("Y  처음 등록", "Y  Setup"),
                Guide => p.tr("Y  다음 단계", "Y  Next steps"),
                Address => p.tr("Y  주소 입력", "Y  Address"),
                Known => p.tr("X  내 PC", "X  My PCs"),
                Remote => {
                    if self.remote {
                        p.tr("B  뒤로", "B  Back")
                    } else {
                        p.tr("X  PC 리모컨", "X  Remote")
                    }
                }
                Cancel => p.tr("A  전송 취소", "A  Cancel"),
                Resume => p.tr("Y  이어 듣기", "Y  Resume"),
                Up(_) => "+",
                Down(_) => "-",
                Join => p.tr("A  연결", "A  Connect"),
                Auto => p.tr("B  뒤로", "B  Back"),
                Play => {
                    if self.air.state == 1 {
                        p.tr("멈춤", "Pause")
                    } else {
                        p.tr("재생", "Play")
                    }
                }
                // tr: key: to the song or place before; very short
                Prev => p.tr("이전", "Prev"),
                Next => p.tr("다음", "Next"),
                Less => "-",
                More => "+",
                // tr: key: switches the sound of the PC off
                Mute => p.tr("음소거", "Mute"),
                Words => {
                    if self.air.full {
                        p.tr("Y  표지", "Y  Cover")
                    } else {
                        p.tr("Y  가사", "Y  Lyrics")
                    }
                }
                Note => {
                    kit::button(p, Rect::new(190., 161., 88., 32.), p.tr("닫기", "Close"), self.press.feel(b));
                    continue;
                }
                Seek => continue,
            };
            let mut feel = self.press.feel(b);
            feel.off = !self.enabled(b);
            kit::button(p, r, name, feel);
        }
        self.bar.draw(p);
        if let Some(sheet) = &mut self.sheet {
            sheet.draw(p)
        }
    }
}
