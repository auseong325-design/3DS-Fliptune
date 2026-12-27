// SPDX-License-Identifier: GPL-3.0-only
//! A month of the book: the days that have a page are smeared with crayon, any other day gets one.
use super::*;
use ft_draw::Align;

const MONTH: [Rect; 2] = [Rect::new(23., 7., 48., 28.), Rect::new(249., 7., 48., 28.)];
const FOOT: [Rect; 2] = [Rect::new(26., 206., 120., 28.), Rect::new(174., 206., 120., 28.)];
fn cell(n: u8) -> Rect {
    Rect::new(27. + 38. * (n % 7) as f32, 50. + 25. * (n / 7) as f32, 38., 25.)
}
fn shift(d: Date, days: i64) -> Date {
    let date = Date::from_seconds(d.seconds() + days * 86400);
    if (2005..2200).contains(&date.year) {
        date
    } else {
        d
    }
}
fn month(d: Date, by: i32) -> Date {
    let m = d.year as i32 * 12 + d.month as i32 - 1 + by;
    let year = (m / 12) as u16;
    if !(2005..2200).contains(&year) {
        return d;
    }
    let mut target = Date { year, month: (m % 12 + 1) as u8, ..d };
    while target.day > 28 && Date::from_seconds(target.seconds()).month != target.month {
        target.day -= 1
    }
    target
}
fn dates(d: Date, t: &'static ft_text::tongue::Tongue) -> impl Iterator<Item = (Date, Rect)> {
    let first = Date { day: 1, ..d };
    let from = t.column(first.weekday());
    (0..31)
        .map(move |i| (Date::from_seconds(first.seconds() + i * 86400), cell(from + i as u8)))
        .take_while(move |(date, _)| date.month == d.month)
}
pub(super) type Marks = Asked<Res<u32>>;
/// Which days of a month have a page
fn marks(out: &mut Vec<Intent>, d: Date) -> Marks {
    let name = format!("{:04}-{:02}", d.year, d.month);
    work::read(out, move |card, _| {
        let all = made::list(card, &name)?;
        Ok(all.iter().filter(|n| n.kind == Kind::Diary).fold(0, |bits, n| bits | 1 << (n.date.day % 32)))
    })
}
impl Diary {
    pub(super) fn open_calendar(&mut self, out: &mut Vec<Intent>) {
        self.calendar = Some(self.date);
        (self.marks, self.marking) = (0, Some(marks(out, self.date)));
    }
    pub(super) fn calendar(&mut self, d: Date, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let tongue = m.model.words().tongue;
        let (k, again) = (self.hand.keys.down, self.hand.keys.again);
        let right = tongue.from_right();
        let did = self.press.step(&self.hand.finger, |(x, y)| {
            let x = if right { 320. - x } else { x };
            let button = MONTH.iter().chain(&FOOT).position(|r| r.inset(-3.).has(x, y));
            button.or_else(|| dates(d, tongue).find(|(_, r)| r.has(x, y)).map(|(d, _)| 4 + d.day as usize))
        });
        let today = m.model.status().date;
        let ahead = if right { -1 } else { 1 };
        let ways = [(Keys::LEFT, -ahead), (Keys::RIGHT, ahead), (Keys::UP, -7), (Keys::DOWN, 7)];
        let mut next = Some(d);
        match did {
            Did::Tap(n @ (0 | 1)) => next = Some(month(d, if n == 0 { -1 } else { 1 })),
            Did::Tap(2) => next = None,
            Did::Tap(3) => next = Some(today),
            Did::Tap(n) => (next, self.turn) = (None, Some(Turn::New(Date { day: (n - 4) as u8, ..d }))),
            _ if k.has(Keys::B | Keys::Y) => next = None,
            _ if k.has(Keys::A) => (next, self.turn) = (None, Some(Turn::New(d))),
            _ if k.has(Keys::X) => next = Some(today),
            _ => {
                if let Some((_, by)) = ways.into_iter().find(|w| again.has(w.0)) {
                    next = Some(shift(d, by))
                }
            }
        }
        let changed = next != self.calendar;
        if changed {
            self.noise.make(m, i, out, Sound::Paper);
            self.calendar = next;
            if let Some(n) = next.filter(|n| (n.year, n.month) != (d.year, d.month)) {
                (self.marks, self.marking) = (0, Some(marks(out, n)));
            }
        }
        changed | self.press.moves(m.dt) | (did != Did::Nothing)
    }
    pub(super) fn month(&self, p: &mut Pen, d: Date) {
        kit::paper(p, Rect::new(19., 3., 282., 199.), kit::Stock::Cream, kit::Ruling::Plain, 0.);
        print::label(p, Rect::new(74., 6., 172., 28.), &p.words.month_of(d.year, d.month), kit::INK);
        self.tray.draw(p);
        p.turn(320.);
        for (i, r) in MONTH.into_iter().chain(FOOT).enumerate() {
            let s = ["", "", p.tr("취소", "Cancel"), p.tr("오늘", "Today")][i];
            kit::button(p, r, s, self.press.feel(i));
            if i < 2 {
                arrow(p, r.middle(), i == 0);
            }
        }
        let tongue = p.words.tongue;
        let ink = |day| kit::day_ink(tongue, day, kit::INK);
        for (day, s) in (0..7).zip(p.words.days_letter) {
            let r = cell(tongue.column(day));
            p.t.label(p.l, Font::Small, Rect { y: 32., h: 15., ..r }, Align::Middle, ink(day), s)
        }
        print::rule(p, 27., 47., 266., 1.);
        // the page that lies there may not be on the card yet
        let own = (self.date.year, self.date.month) == (d.year, d.month) && !self.is_blank();
        let marks = self.marks | (own as u32) << (self.date.day % 32);
        for (date, r) in dates(d, tongue) {
            if marks >> date.day & 1 != 0 {
                let c = tools::shown(tools::CRAYONS[[2, 3, 7, 9, 5][date.day as usize % 5]]);
                for (n, y) in [16., 19.].into_iter().enumerate() {
                    kit::stroke(
                        p,
                        (r.x + 10., r.y + y),
                        (r.x + 28., r.y + y - 1.),
                        date.day as u32 * 2 + n as u32,
                        1.,
                        c,
                    );
                }
            }
            p.t.label(p.l, p.font(), r, Align::Middle, ink(date.weekday()), &format!("{}", date.day));
            if date.day == d.day {
                kit::circle_with(p, Rect::new(r.x + 8., r.y + 3., 22., 19.), d.day as u32, 1., kit::RED);
            }
        }
        p.turn_back();
    }
}
/// A small wedge as it is printed on an eraser
fn arrow(p: &mut Pen, (x, y): (f32, f32), left: bool) {
    for i in 0..5 {
        let high = 1. + 2. * i as f32;
        let x = libm::roundf(x) + if left { i as f32 - 3. } else { 2. - i as f32 };
        p.l.rect(Rect::new(x, libm::roundf(y) - i as f32 - 1., 1., high), kit::INK, 0.);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leap_day() {
        let tongue = &ft_text::tongue::ALL[0];
        let d = Date { year: 2024, month: 1, day: 31, ..Date::default() };
        let feb = month(d, 1);
        assert_eq!(feb.day, 29);
        assert_eq!(dates(feb, tongue).count(), 29);
        assert_eq!(month(feb, 12).day, 28);
        assert_eq!(shift(feb, 1).day, 1);
    }
}
