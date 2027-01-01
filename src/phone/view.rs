//! What each screen looks like: upstream's index.html as shapes and texts at their places on the page.

use std::borrow::Cow;
use std::collections::HashSet;
use std::rc::Rc;

use super::app::{Screen, Sheet};
use super::canvas::{
    Border, Color, Face, Fill, Fonts, Line, Op, PAGE_H, PAGE_W, Rect, TextStyle, baseline,
};
use super::pictures::Picture;
use super::status::{Car, Destination, Lot, Message, Offer, Payment, Status};
use super::text::{
    by_name, dollars, dotted, imperial, number, price, size_line, space_name, spaces_line,
    to_where, used,
};
use super::words::{t, tr};

const CARD: Color = Color::hex(0xF8F7F4);
const LINE: Color = Color::hex(0xD3D0CA);
const INK: Color = Color::hex(0x1A1922);
const MUTED: Color = Color::hex(0x6C6973);
const NAVY: Color = Color::hex(0x1E1B3A);
const SUN: Color = Color::hex(0xFFB627);
const ORANGE: Color = Color::hex(0xF47B20);
const PINK: Color = Color::hex(0xE0457B);
const TEAL: Color = Color::hex(0x22BFA0);
const RED: Color = Color::hex(0xE5322D);
const WHITE: Color = Color::hex(0xFFFFFF);
const CLEAR: Color = Color(0, 0, 0, 0.0);
const SOFT: Color = Color::hex(0x45434C);

/// The header bar's height: it stays on top of the page.
pub const HEADER: f32 = 63.0;
/// The page's sides.
const LEFT: f32 = 12.0;
const WIDE: f32 = PAGE_W - 24.0;
const RADIUS: f32 = 14.0;
/// Each in its own language.
const LANGUAGES: [(&str, &str); 4] = [
    ("en", "English"),
    ("fr", "Français"),
    ("es", "Español"),
    ("zh", "简体中文"),
];
/// What has the focus in a lane stays this far from the screen's sides.
pub const LANE_EDGE: f32 = 16.0;
/// Up to this many vehicles, Home lists them all.
const FEW: usize = 5;

fn text(face: Face, size: f32, color: Color) -> TextStyle {
    TextStyle::new(face, size, color)
}

fn regular(size: f32, color: Color) -> TextStyle {
    text(Face::Regular, size, color)
}

fn bold(size: f32, color: Color) -> TextStyle {
    text(Face::Bold, size, color)
}

/// Something the d-pad can stand on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub key: String,
    pub rect: Rect,
    /// How far above it the page shows when it gets the focus (CSS's scroll margin).
    pub above: f32,
    /// The lane it's in: things side by side, which left and right go along.
    pub lane: Option<&'static str>,
    /// What's chosen in its lane.
    pub chosen: bool,
    /// Which group of a list it's in.
    pub group: Option<usize>,
}

/// How far a lane is scrolled, and how far it can be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LanePlace {
    pub name: &'static str,
    pub at: f32,
    pub most: f32,
}

/// How All Vehicles is sorted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Lot,
    Name,
    Type,
    Newest,
}

impl Sort {
    const ALL: [(Self, &str, &str, &str); 4] = [
        (Self::Lot, "lot", "Lot", "Previous or next lot"),
        (Self::Name, "name", "A to Z", "Previous or next letter"),
        (Self::Type, "type", "Type", "Previous or next type"),
        (Self::Newest, "new", "Newest", ""),
    ];

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|s| s.1 == name).map(|s| s.0)
    }
}

/// A screen, laid out: what to draw, what can have the focus, and how long it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub ops: Vec<Op>,
    pub items: Vec<Item>,
    pub lanes: Vec<LanePlace>,
    /// Where each group's heading is.
    pub groups: Vec<f32>,
    pub height: f32,
}

enum Badge<'a> {
    None,
    Marv,
    Icon(&'a str, Fill, Color),
    /// A vehicle's: wider than the others, with its picture or its icon.
    Vehicle(&'a Car, Fill, Color),
}

fn vehicle(car: &Car) -> Badge<'_> {
    if car.state == "parked" {
        Badge::Vehicle(car, Fill::Solid(Color::hex(0xE3E1DC)), NAVY)
    } else {
        Badge::Vehicle(car, Fill::Solid(TEAL), WHITE)
    }
}

fn plain(icon: &str) -> Badge<'_> {
    Badge::Icon(icon, Fill::Solid(Color::hex(0xE3E1DC)), NAVY)
}

fn sunny(icon: &str) -> Badge<'_> {
    Badge::Icon(
        icon,
        Fill::Linear(160.0, vec![(0.0, SUN), (1.0, ORANGE)]),
        WHITE,
    )
}

enum Tail {
    None,
    Chevron,
    Check,
    Chip(String, Color),
    Amount(String, Color),
}

struct Row<'a> {
    key: Option<String>,
    badge: Badge<'a>,
    title: Cow<'a, str>,
    detail: Cow<'a, str>,
    tail: Tail,
    standout: bool,
    unread: bool,
    /// Texts over as many lines as they take, instead of cut.
    whole: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Align {
    Left,
    Center,
    Right,
}

struct Builder<'a> {
    fonts: &'a Fonts,
    focus: Option<&'a str>,
    page: Page,
    y: f32,
}

impl Builder<'_> {
    fn push(&mut self, op: Op) {
        self.page.ops.push(op);
    }

    fn fill(&mut self, rect: Rect, radius: f32, color: Color) {
        self.push(Op::Box {
            rect,
            radii: [radius; 4],
            fill: Fill::Solid(color),
            border: None,
        });
    }

    fn icon(&mut self, name: &str, x: f32, y: f32, side: f32, color: Color) {
        let name = NAMES.iter().find(|n| **n == name).copied().unwrap_or("dot");
        self.push(Op::Icon {
            name,
            rect: Rect::new(x, y, side, side),
            color,
            flip: false,
        });
    }

    fn put(&mut self, x: f32, top: f32, text: &str, style: TextStyle) {
        self.push(Op::Text {
            x,
            baseline: top + baseline(&style),
            text: Rc::from(text),
            style,
        });
    }

    /// One line, cut to `width`; returns how wide it came out.
    fn line(&mut self, x: f32, top: f32, width: f32, text: &str, style: TextStyle) -> f32 {
        let shown = self.fonts.ellipsis(text, &style, width);
        self.put(x, top, &shown, style);
        self.fonts.width(&shown, &style)
    }

    fn lines(&mut self, lines: &[Line], x: f32, top: f32, width: f32, align: Align) -> f32 {
        let mut y = top;
        for line in lines {
            let mut at = match align {
                Align::Left => x,
                Align::Center => x + (width - line.width) / 2.0,
                Align::Right => x + width - line.width,
            };
            let mut height = 0.0f32;
            for (text, style, w) in &line.runs {
                self.put(at, y, text, *style);
                at += w;
                height = height.max(style.line);
            }
            y += height;
        }
        y - top
    }

    /// Text over as many lines as it takes; returns how high it came out.
    fn paragraph(
        &mut self,
        x: f32,
        top: f32,
        width: f32,
        text: &str,
        style: TextStyle,
        align: Align,
    ) -> f32 {
        let lines = self.fonts.wrap(&[(text, style)], width);
        self.lines(&lines, x, top, width, align)
    }

    /// Makes `rect` something the d-pad can stand on, with the ring when it does. Returns whether it does.
    fn focusable(&mut self, key: &str, rect: Rect) -> bool {
        self.page.items.push(Item {
            key: key.to_owned(),
            rect,
            above: 76.0,
            ..Item::default()
        });
        self.focus == Some(key)
    }

    fn ring(&mut self, rect: Rect, radii: [f32; 4], offset: f32) {
        self.push(Op::Box {
            rect: rect.inset(-offset - 3.0),
            radii: radii.map(|r| r + offset + 3.0),
            fill: Fill::None,
            border: Some(Border {
                width: 3.0,
                color: ORANGE,
                dashed: false,
            }),
        });
    }

    fn section(&mut self, title: &str, count: &str) {
        self.y += 14.0;
        let style = bold(17.0, INK);
        let w = self.line(LEFT + 4.0, self.y, WIDE - 8.0, title, style);
        if !count.is_empty() {
            self.put(
                LEFT + 4.0 + w + 6.0,
                self.y + 1.95,
                count,
                regular(14.0, MUTED),
            );
        }
        self.y += 22.1 + 8.0;
    }

    /// Things side by side, as `body` puts them from the left on; it returns where the last one ends.
    fn lane(&mut self, name: &'static str, along: f32, body: impl FnOnce(&mut Self) -> f32) {
        let (op, item) = (self.page.ops.len(), self.page.items.len());
        let end = body(self);
        let most = (end + LEFT - PAGE_W).max(0.0);
        let at = along.clamp(0.0, most);
        for op in &mut self.page.ops[op..] {
            op.shift(-at);
        }
        for item in &mut self.page.items[item..] {
            item.rect.x -= at;
            item.lane = Some(name);
        }
        self.page.lanes.push(LanePlace { name, at, most });
    }

    fn row(&mut self, row: &Row) {
        let edge = if row.standout { 2.5 } else { 1.5 };
        let (title, detail) = (bold(16.0, INK), regular(13.5, MUTED));
        let whole = row.whole.then(|| {
            let taken = if matches!(row.tail, Tail::None) {
                0.0
            } else {
                34.0
            };
            let w = WIDE - (edge + 12.0) * 2.0 - taken;
            [
                self.fonts.wrap(&[(&row.title, title)], w),
                self.fonts.wrap(&[(&row.detail, detail)], w),
            ]
        });
        let inner = match (&row.badge, &whole) {
            (_, Some([title, detail])) => {
                title.len() as f32 * 20.8 + 1.0 + detail.len() as f32 * 17.55
            }
            (Badge::None, _) => 39.35,
            (Badge::Vehicle(..), _) => 46.0,
            _ => 42.0,
        };
        let rect = Rect::new(LEFT, self.y, WIDE, (inner + 20.0 + edge * 2.0f32).max(64.0));
        let focused = row.key.as_ref().is_some_and(|k| self.focusable(k, rect));
        let border = if row.standout { PINK } else { LINE };
        self.push(Op::Box {
            rect,
            radii: [RADIUS; 4],
            fill: if row.key.is_some() {
                Fill::Solid(CARD)
            } else {
                Fill::None
            },
            border: Some(Border {
                width: edge,
                color: if focused { CLEAR } else { border },
                dashed: row.key.is_none(),
            }),
        });
        let mid = rect.y + rect.h / 2.0;
        let mut x = rect.x + edge + 10.0;
        match &row.badge {
            Badge::None => {}
            Badge::Marv => {
                self.push(Op::Marv {
                    rect: Rect::new(x, mid - 21.0, 42.0, 42.0),
                });
            }
            Badge::Icon(name, fill, color) => {
                let disc = Rect::new(x, mid - 21.0, 42.0, 42.0);
                self.push(Op::Box {
                    rect: disc,
                    radii: [21.0; 4],
                    fill: fill.clone(),
                    border: None,
                });
                self.icon(name, x + 10.0, mid - 11.0, 22.0, *color);
            }
            Badge::Vehicle(car, fill, color) => {
                let rect = Rect::new(x - 2.0, mid - 23.0, 74.0, 46.0);
                self.push(Op::Box {
                    rect,
                    radii: [9.0; 4],
                    fill: fill.clone(),
                    border: None,
                });
                self.icon(car.icon(), x + 24.0, mid - 11.0, 22.0, *color);
                if let Some(pic) = &car.pic {
                    self.push(Op::Picture {
                        which: Picture::SmallVehicle(pic.clone()),
                        rect,
                        radii: [9.0; 4],
                    });
                }
                x += 28.0;
            }
        }
        if row.unread {
            self.fill(Rect::new(x - 1.0, mid - 22.0, 12.0, 12.0), 6.0, CARD);
            self.fill(Rect::new(x + 1.0, mid - 20.0, 8.0, 8.0), 4.0, RED);
        }
        if !matches!(row.badge, Badge::None) {
            x += 54.0;
        }
        let mut right = rect.right() - edge - 14.0;
        match &row.tail {
            Tail::None => {}
            Tail::Chevron => {
                self.icon("chev", right - 18.0, mid - 9.0, 18.0, MUTED);
                right -= 30.0;
            }
            Tail::Check => {
                self.icon("check", right - 22.0, mid - 11.0, 22.0, NAVY);
                right -= 34.0;
            }
            Tail::Chip(text, color) => {
                let style = bold(12.0, WHITE);
                let w = self.fonts.width(text, &style) + 18.0;
                self.fill(Rect::new(right - w, mid - 10.8, w, 21.6), 10.8, *color);
                self.put(right - w + 9.0, mid - 7.8, text, style);
                right -= w + 12.0;
            }
            Tail::Amount(text, color) => {
                let style = bold(16.0, *color);
                let w = self.fonts.width(text, &style);
                self.put(right - w, mid - 10.4, text, style);
                right -= w + 20.0;
            }
        }
        if let Some([title, detail]) = &whole {
            let top = mid - inner / 2.0;
            let high = self.lines(title, x, top, right - x, Align::Left);
            self.lines(detail, x, top + high + 1.0, right - x, Align::Left);
        } else {
            self.line(x, mid - 19.67, right - x, &row.title, title);
            self.line(x, mid + 2.13, right - x, &row.detail, detail);
        }
        if focused {
            self.ring(rect, [RADIUS; 4], 1.0);
        }
        self.y += rect.h;
    }

    /// A button's text, over as many lines as it takes.
    fn label(&self, text: &str, wide: f32, color: Color) -> Vec<Line> {
        self.fonts.wrap(&[(text, bold(16.0, color))], wide - 28.0)
    }

    fn button(&mut self, key: &str, rect: Rect, label: &str, look: Button) {
        let focused = self.focusable(key, rect);
        let (fill, border, color) = match look {
            Button::Full(color) => (Fill::Solid(color), None, WHITE),
            Button::Ghost => (Fill::None, Some(LINE), INK),
            Button::Danger => (Fill::None, Some(Color::hex(0xE3B3B8)), Color::hex(0xC62D3A)),
        };
        let r = rect.h / 2.0;
        let border = border.map(|color| Border {
            width: 1.5,
            color,
            dashed: false,
        });
        self.push(Op::Box {
            rect,
            radii: [r; 4],
            fill,
            border,
        });
        let lines = self.label(label, rect.w, color);
        let top = rect.y + (rect.h - lines.len() as f32 * 20.8) / 2.0;
        self.lines(&lines, rect.x, top, rect.w, Align::Center);
        if focused {
            self.ring(rect, [r; 4], 1.0);
        }
    }

    /// The buttons under each other, 8 px apart.
    fn buttons(&mut self, buttons: &[(&str, String, Button)]) {
        for (i, (key, label, look)) in buttons.iter().enumerate() {
            if i > 0 {
                self.y += 8.0;
            }
            let edge = if matches!(look, Button::Full(_)) {
                0.0
            } else {
                3.0
            };
            let h = self.label(label, WIDE, INK).len() as f32 * 20.8 + 24.0 + edge;
            self.button(key, Rect::new(LEFT, self.y, WIDE, h), label, *look);
            self.y += h;
        }
    }

    /// An icon and a text beside it, the text over as many lines as it takes.
    fn icon_line(&mut self, x: f32, width: f32, icon: &str, text: &str) {
        self.y += 6.0;
        let lines = self
            .fonts
            .wrap(&[(text, regular(15.0, SOFT))], width - 26.0);
        let h = (lines.len() as f32 * 19.5).max(18.0);
        self.icon(
            icon,
            x,
            self.y + (h - 18.0) / 2.0,
            18.0,
            Color::hex(0x5B5864),
        );
        self.lines(&lines, x + 26.0, self.y, width - 26.0, Align::Left);
        self.y += h;
    }

    /// A lot's picture, over a drawing for a lot without one: the sunset, its painted lines and up to two palms.
    fn art(&mut self, lot: &Lot, rect: Rect, radius: f32, palms: u8) {
        let stops = [
            (0.0, 0xFFCF6B),
            (0.38, 0xF79A55),
            (0.62, 0xE7698A),
            (0.625, 0x6E5C8F),
            (0.63, 0x4A4752),
            (1.0, 0x3C3A43),
        ];
        self.push(Op::Box {
            rect,
            radii: [radius, radius, 0.0, 0.0],
            fill: Fill::Linear(180.0, stops.map(|(at, c)| (at, Color::hex(c))).to_vec()),
            border: None,
        });
        let sun = Rect::new(rect.x + rect.w / 2.0 - 32.0, rect.y + 26.0, 64.0, 64.0);
        let glow = Color::hex(0xFFC850).alpha(0.7);
        self.push(Op::Shadow {
            rect: sun,
            radius: 32.0,
            blur: 30.0,
            color: glow,
            clip: Some(rect),
        });
        self.push(Op::Box {
            rect: sun,
            radii: [32.0; 4],
            fill: Fill::Linear(180.0, vec![(0.0, Color::hex(0xFFE39A)), (1.0, SUN)]),
            border: None,
        });
        self.push(Op::Stripes {
            rect: Rect::new(rect.x, rect.bottom() - 44.0, rect.w, 44.0),
            color: WHITE.alpha(0.85 * 0.55),
        });
        let palm = Color::hex(0x2A2340).alpha(0.9);
        let bottom = rect.bottom() - 38.0;
        if palms > 0 {
            let left = Rect::new(rect.x + 14.0, bottom - 72.0, 56.0, 72.0);
            self.push(Op::Icon {
                name: "palm",
                rect: left,
                color: palm,
                flip: false,
            });
        }
        if palms > 1 {
            let right = Rect::new(rect.right() - 10.0 - 50.4, bottom - 57.6, 44.8, 57.6);
            self.push(Op::Icon {
                name: "palm",
                rect: right,
                color: palm,
                flip: true,
            });
        }
        self.push(Op::Picture {
            which: Picture::Lot(lot.id.as_str().into()),
            rect,
            radii: [radius, radius, 0.0, 0.0],
        });
    }

    fn banner(&mut self, x: f32, width: f32, text: &str, sale: bool) {
        let (back, color) = if sale {
            (SUN, Color::hex(0x3A2400))
        } else {
            (TEAL, Color::hex(0x10302A))
        };
        self.fill(Rect::new(x, self.y, width, 27.5), 0.0, back);
        let style = bold(15.0, color);
        let w = self.fonts.width(text, &style);
        self.put(x + (width - w) / 2.0, self.y + 4.0, text, style);
        self.y += 27.5;
    }

    /// Draws `body`, then puts a card of its height behind it. Returns the card's place.
    fn card(&mut self, color: Color, border: Option<Border>, body: impl FnOnce(&mut Self)) -> Rect {
        self.card_at(LEFT, WIDE, color, border, body)
    }

    fn card_at(
        &mut self,
        x: f32,
        wide: f32,
        color: Color,
        border: Option<Border>,
        body: impl FnOnce(&mut Self),
    ) -> Rect {
        let (top, at) = (self.y, self.page.ops.len());
        body(self);
        let rect = Rect::new(x, top, wide, self.y - top);
        self.page.ops.insert(
            at,
            Op::Box {
                rect,
                radii: [RADIUS; 4],
                fill: Fill::Solid(color),
                border: None,
            },
        );
        if border.is_some() {
            self.push(Op::Box {
                rect,
                radii: [RADIUS; 4],
                fill: Fill::None,
                border,
            });
        }
        rect
    }

    /// A lot's spaces as a bar, the taken ones filled.
    fn spaces(&mut self, s: &Status, lot: &Lot, x: f32, wide: f32, gap: f32) {
        let one = ((wide + gap) / lot.slots.max(1) as f32 - gap).max(1.0);
        for i in 0..lot.slots {
            let taken = s.cars.iter().any(|c| c.lot == lot.id && c.slot == i + 1);
            let color = if taken { TEAL } else { Color::hex(0xD9D6D0) };
            let rect = Rect::new(x + i as f32 * (one + gap), self.y, one, 8.0);
            self.fill(rect, 4.0, color);
        }
        self.y += 8.0;
    }

    /// A lot on a card of its own: its picture, its name with what `beside` says, a line, and what `body` puts below.
    fn lot_card(
        &mut self,
        card: &LotCard,
        x: f32,
        wide: f32,
        body: impl FnOnce(&mut Self, f32, f32),
    ) {
        let border = (self.focus != Some(&card.key)).then_some(SOLID);
        let rect = self.card_at(x, wide, CARD, border, |b| {
            let (x, w) = (x + 1.5, wide - 3.0);
            b.y += 1.5;
            b.art(card.lot, Rect::new(x, b.y, w, 112.0), 12.5, 0);
            if let Some(free) = &card.free {
                let style = bold(12.5, WHITE);
                let wide = b.fonts.width(free, &style) + 20.0;
                let pill = Rect::new(x + w - 8.0 - wide, b.y + 8.0, wide, 22.25);
                b.fill(pill, 11.125, Color(20, 17, 42, 0.86));
                b.put(pill.x + 10.0, pill.y + 3.0, free, style);
            }
            b.y += 112.0 + 8.0;
            let (x, w) = (x + 12.0, w - 24.0);
            let style = bold(16.0, INK);
            let mut name = w;
            if !card.beside.is_empty() {
                let wide = b.fonts.width(&card.beside, &style);
                b.put(x + w - wide, b.y, &card.beside, style);
                name -= wide + 8.0;
            }
            b.line(x, b.y, name, &card.lot.name, style);
            b.y += 20.8;
            b.line(x, b.y, w, &card.line, regular(13.0, MUTED));
            b.y += 16.9;
            body(b, x, w);
            b.y += 11.0 + 1.5;
        });
        if self.focusable(&card.key, rect) {
            self.ring(rect, [RADIUS; 4], 1.0);
        }
    }

    /// What a page is about: a name, and a line under it.
    fn from(&mut self, title: &str, detail: &str) {
        let (x, w) = (LEFT + 4.0, WIDE - 8.0);
        self.y += 12.0;
        let style = bold(20.0, INK).line(23.0);
        self.y += self.paragraph(x, self.y, w, title, style, Align::Left) + 2.0;
        self.y += self.paragraph(x, self.y, w, detail, regular(14.0, MUTED), Align::Left) + 10.0;
    }

    fn fine(&mut self, text: &str, margin: f32, align: Align) {
        self.y += margin;
        self.y += self.paragraph(
            LEFT + 4.0,
            self.y,
            WIDE - 8.0,
            text,
            regular(12.0, MUTED).line(16.0),
            align,
        );
    }

    fn about(&mut self, text: &str) {
        self.y += 18.0;
        self.y += self.paragraph(
            LEFT,
            self.y,
            WIDE,
            text,
            regular(12.0, MUTED),
            Align::Center,
        );
    }
}

struct LotCard<'a> {
    key: String,
    lot: &'a Lot,
    free: Option<String>,
    beside: String,
    line: String,
}

#[derive(Clone, Copy)]
enum Button {
    Full(Color),
    Ghost,
    Danger,
}

const SOLID: Border = Border {
    width: 1.5,
    color: LINE,
    dashed: false,
};

const NAMES: [&str; 19] = [
    "logo", "car", "boat", "plane", "heli", "bike", "pin", "store", "info", "key", "receipt",
    "wrench", "tracker", "chev", "check", "gear", "dot", "ruler", "palm",
];

/// What the page shows besides the script's status.
pub struct Extra<'a> {
    pub id: &'a str,
    /// What was picked on the screen before: the lot a vehicle goes to.
    pub sub: &'a str,
    pub about: &'a str,
    /// Messages that were unread when the conversation was opened: they stay marked new.
    pub new_messages: &'a HashSet<String>,
    /// How far a lane is scrolled.
    pub along: &'a dyn Fn(&str) -> f32,
    pub sort: Sort,
    /// Where the vehicle can go, once the script has said so.
    pub moves: Option<&'a [Destination]>,
}

pub fn page(
    fonts: &Fonts,
    screen: Screen,
    status: Option<&Status>,
    extra: &Extra,
    focus: Option<&str>,
) -> Page {
    let mut b = Builder {
        fonts,
        focus,
        page: Page::default(),
        y: HEADER + 6.0,
    };
    let empty = Status::default();
    let s = status.unwrap_or(&empty);
    match screen {
        Screen::Closed => {
            let why = match status {
                None => tr("Our script is not running."),
                Some(s) if s.open => tr("We don't know you yet. Somebody will be in touch."),
                Some(s) => s.why.clone(),
            };
            closed(&mut b, &why);
        }
        Screen::Letter => letter(&mut b, s),
        Screen::Home => home(&mut b, s, extra),
        Screen::Market => {
            b.y += 8.0;
            for (i, lot) in s.lots.iter().enumerate() {
                b.y += if i > 0 { 8.0 } else { 0.0 };
                listing(&mut b, lot);
            }
        }
        Screen::Lot => {
            if let Some(lot) = s.lot(extra.id) {
                one_lot(&mut b, s, lot);
            }
        }
        Screen::Car => {
            if let Some(car) = s.car(extra.id) {
                one_car(&mut b, s, car);
            }
        }
        Screen::All => all_cars(&mut b, s, extra),
        Screen::Move => {
            if let Some(car) = s.car(extra.id) {
                move_to_lot(&mut b, s, car, extra.moves);
            }
        }
        Screen::MoveTo => {
            let to = extra.moves.unwrap_or_default().iter();
            let to = to.into_iter().find(|m| m.lot == extra.sub);
            if let (Some(car), Some(lot), Some(to)) = (s.car(extra.id), s.lot(extra.sub), to) {
                move_to_space(&mut b, car, lot, to);
            }
        }
        Screen::Spend => spending(&mut b, s),
        Screen::Thread => thread(&mut b, s, extra.new_messages),
        Screen::Settings => settings(&mut b, s),
        Screen::Tools => tools(&mut b, s, extra.about),
    }
    b.page.height = (b.y + 18.0).max(PAGE_H);
    b.page
}

fn closed(b: &mut Builder, why: &str) {
    b.y += 60.0;
    b.icon("logo", PAGE_W / 2.0 - 42.0, b.y, 84.0, WHITE);
    b.y += 96.0;
    b.y += b.paragraph(
        LEFT + 20.0,
        b.y,
        WIDE - 40.0,
        &tr("We're closed"),
        bold(24.0, INK).line(27.6),
        Align::Center,
    );
    b.y += 6.0;
    b.y += b.paragraph(
        LEFT + 20.0,
        b.y,
        WIDE - 40.0,
        why,
        regular(15.0, MUTED),
        Align::Center,
    );
    b.y += 60.0;
}

fn letter(b: &mut Builder, s: &Status) {
    let dark = Color::hex(0x2A2830);
    b.y += 14.0;
    let (top, first) = (b.y, b.page.ops.len());
    let (x, w) = (LEFT + 18.0, WIDE - 36.0);
    b.y += 18.0;
    let firm = text(Face::SerifBold, 16.5, dark).line(18.15).spacing(0.08);
    b.y += b.paragraph(x, b.y, w, "TOLLIVER & ASSOCIATES", firm, Align::Center) + 3.0;
    let what = text(Face::SerifItalic, 12.0, MUTED).line(14.0);
    let line = tr("Attorneys at Law · Business Formation · Discretion");
    b.y += b.paragraph(x, b.y, w, &line, what, Align::Center) + 8.0;
    b.fill(Rect::new(x, b.y, w, 2.0), 0.0, dark);
    b.y += 14.0;
    let body = text(Face::Serif, 14.0, dark).line(20.3);
    let strong = TextStyle {
        face: Face::SerifBold,
        ..body
    };
    let fee = dollars(s.llc_fee);
    let more = tr(
        "You're about to have more cars than parking. In Leonida that's a problem: tickets, tows, the impound, and a DMV \
         that takes it personally.",
    );
    let idea = tr("Here's my idea. We form a company:") + " ";
    let company = tr("Sunshine Storage & Registry LLC");
    let does = tr(
        ". Your company buys the lots, your company registers the cars, and when the state comes asking, it asks a \
         filing cabinet in my office.",
    );
    let mine = tr("My fee for the paperwork is a one-time") + " ";
    let after = tr(". After that, you're in business.");
    let paragraphs: [&[(&str, TextStyle)]; 3] = [
        &[(&more, body)],
        &[(&idea, body), (&company, strong), (&does, body)],
        &[(&mine, body), (&fee, strong), (&after, body)],
    ];
    for parts in paragraphs {
        let lines = b.fonts.wrap(parts, w);
        b.y += b.lines(&lines, x, b.y, w, Align::Left) + 10.0;
    }
    b.put(
        x,
        b.y,
        "Marv",
        text(Face::SerifItalic, 22.0, dark).line(28.0),
    );
    b.y += 28.0;
    b.put(
        x,
        b.y,
        "Marv Tolliver, Esq.",
        text(Face::Serif, 12.0, MUTED).line(14.0),
    );
    b.y += 14.0 + 16.0;
    let paper = Rect::new(LEFT, top, WIDE, b.y - top);
    if s.llc {
        let filed = tr("FILED");
        let style = bold(18.0, TEAL.alpha(0.85)).line(24.0).spacing(0.12);
        let wide = b.fonts.width(&filed, &style) + 26.0;
        let rect = Rect::new(
            paper.right() - 16.0 - wide,
            paper.bottom() - 26.0 - 34.0,
            wide,
            34.0,
        );
        b.push(Op::Stamp {
            rect,
            text: Rc::from(filed),
            style,
        });
    }
    let shade = Color(0, 0, 0, 0.08);
    let under = [
        Op::Shadow {
            rect: Rect {
                y: top + 8.0,
                ..paper
            },
            radius: 6.0,
            blur: 20.0,
            color: shade,
            clip: None,
        },
        Op::Box {
            rect: Rect {
                y: top + 1.0,
                ..paper
            },
            radii: [6.0; 4],
            fill: Fill::Solid(Color::hex(0xD9D5CC)),
            border: None,
        },
        Op::Box {
            rect: paper,
            radii: [6.0; 4],
            fill: Fill::Solid(Color::hex(0xFCFBF7)),
            border: None,
        },
    ];
    b.page.ops.splice(first..first, under);
    b.y += 14.0;
    if !s.llc {
        b.buttons(&[(
            "form-llc",
            format!("{} {}", tr("Form the LLC ·"), price(s.llc_fee)),
            Button::Full(NAVY),
        )]);
    }
}

fn chip(car: &Car) -> Tail {
    let color = match car.shown_state() {
        "parked" | "delivered" => TEAL,
        "out" | "coming" => ORANGE,
        "with_you" => NAVY,
        "home" => Color::hex(0x8A86A8),
        "wrecked" => Color::hex(0xB3392F),
        _ => MUTED,
    };
    Tail::Chip(car.state_name(), color)
}

fn home(b: &mut Builder, s: &Status, extra: &Extra) {
    b.y += 8.0;
    if let Some(o) = &s.current {
        offer(b, o);
    }

    // a few are all listed here; with more, only those that aren't on their spaces, and the rest on a page of their own
    let few = s.cars.len() <= FEW;
    let mut cars: Vec<&Car> = s
        .cars
        .iter()
        .filter(|c| few || c.shown_state() != "parked")
        .collect();
    let count = if cars.is_empty() {
        String::new()
    } else {
        cars.len().to_string()
    };
    b.section(
        &tr(if few { "My Vehicles" } else { "Out and About" }),
        &count,
    );
    cars.sort_by(|a, c| {
        a.order().cmp(&c.order()).then(
            a.id.as_f64()
                .unwrap_or(0.0)
                .total_cmp(&c.id.as_f64().unwrap_or(0.0)),
        )
    });
    let mine: Vec<&Lot> = s.lots.iter().filter(|l| l.owned).collect();
    if !few && cars.is_empty() {
        b.row(&fixed(
            "check",
            "Everything's parked",
            "Vehicles you take out show up here.",
        ));
    }
    if s.cars.is_empty() {
        let detail = mine.first().map_or_else(
            || tr("Buy a lot first, then register vehicles there."),
            |l| t("Drive one to {lot} and register it.", &[("lot", &l.name)]),
        );
        b.row(&Row {
            detail: detail.into(),
            ..fixed("car", "No vehicles on file", "")
        });
    }
    for (i, car) in cars.iter().enumerate() {
        b.y += if i > 0 { 8.0 } else { 0.0 };
        car_row(b, "home", car, &car.line());
    }

    let count = if mine.len() > 1 {
        mine.len().to_string()
    } else {
        String::new()
    };
    b.section(&tr("My Lots"), &count);
    if mine.is_empty() {
        b.row(&fixed(
            "pin",
            "You don't own a lot yet",
            "Browse the listings below.",
        ));
    }
    if !mine.is_empty() {
        b.y += 4.0;
        let top = b.y;
        b.lane("lots", (extra.along)("lots"), |b| {
            for (i, lot) in mine.iter().enumerate() {
                b.y = top;
                let free = lot.slots.saturating_sub(lot.used);
                let card = LotCard {
                    key: format!("home/lot/{}", lot.id),
                    lot,
                    free: Some(if free > 0 {
                        t("{n} free", &[("n", &free.to_string())])
                    } else {
                        tr("Full")
                    }),
                    beside: String::new(),
                    line: dotted(&[used(lot), lot.distance.map_or_else(String::new, imperial)]),
                };
                b.lot_card(&card, LEFT + i as f32 * 242.0, 232.0, |b, x, w| {
                    b.y += 7.0;
                    b.spaces(s, lot, x, w, 3.0);
                });
            }
            LEFT + mine.len() as f32 * 242.0 - 10.0
        });
        b.y += 6.0;
    }
    if !few {
        b.y += 14.0;
        let n = s.cars.len().to_string();
        let detail = t("{n} on file · by lot, name or type", &[("n", &n)]);
        b.row(&Row {
            badge: Badge::Icon("car", Fill::Solid(NAVY), SUN),
            ..link("home/all", tr("All Vehicles"), detail)
        });
    }

    b.section(&tr("Sunshine"), "");
    if s.llc {
        let sale = s.lots.len() - mine.len();
        let detail = if sale > 0 {
            t("{n} available", &[("n", &sale.to_string())])
        } else {
            tr("You own every lot on the market")
        };
        b.row(&Row {
            badge: sunny("store"),
            ..link("home/market", tr("Lots for Sale"), detail)
        });
    } else {
        let detail = format!("{} {}", tr("Marv's letter ·"), price(s.llc_fee));
        b.row(&Row {
            badge: sunny("store"),
            ..link("home/letter", tr("Form your LLC"), detail)
        });
    }
    b.y += 8.0;
    let detail = s
        .messages
        .last()
        .map_or("Tolliver & Associates", |m| m.preview.as_str());
    let unread = s.unread > 0.0;
    let tail = if unread {
        Tail::Chip(number(s.unread), RED)
    } else {
        Tail::Chevron
    };
    b.row(&Row {
        badge: Badge::Marv,
        tail,
        unread,
        ..link("home/mail", "Marv Tolliver", detail)
    });
    b.y += 8.0;
    if let Some(d) = s.driver.as_ref().filter(|d| d.hired || d.offered) {
        // hired, it's just his status: nothing to open
        let (title, detail, tail) = if d.hired {
            let left = t(
                "{left} of {n} free runs left today",
                &[("left", &number(d.left)), ("n", &number(d.per_day))],
            );
            (d.name.clone(), left, Tail::None)
        } else {
            let offer = dotted(&[d.name.clone(), tr("driver & mechanic"), price(d.price)]);
            (tr("Hire a driver"), offer, Tail::Chevron)
        };
        b.row(&Row {
            badge: sunny("key"),
            tail,
            ..link("home/driver", title, detail)
        });
        b.y += 8.0;
    }
    let detail = if s.spent_total > 0.0 {
        t("{price} all told", &[("price", &dollars(s.spent_total))])
    } else {
        tr("Fees, deliveries and repairs")
    };
    b.row(&Row {
        badge: sunny("receipt"),
        ..link("home/spend", tr("Spending"), detail)
    });
    b.y += 8.0;
    let detail = tr(match s.texts_choice() {
        "some" => "Marv's texts: only what matters",
        "none" => "Marv's texts: none",
        _ => "Marv's texts: all",
    });
    b.row(&Row {
        badge: plain("gear"),
        ..link("home/settings", tr("Settings"), detail)
    });
    b.y += 8.0;
    b.row(&link("home/tools", tr("About"), tr("Activity, version")));
    b.about(extra.about);
}

fn car_row(b: &mut Builder, page: &str, car: &Car, detail: &str) {
    b.row(&Row {
        badge: vehicle(car),
        tail: chip(car),
        standout: car.standout,
        ..link(&format!("{page}/car/{}", car.key), &car.title, detail)
    });
}

/// The vehicles in groups, each with its heading: left and right go from one to the next.
fn groups(s: &Status, sort: Sort) -> Vec<(String, Vec<&Car>)> {
    let mut groups: Vec<(String, Vec<&Car>)> = Vec::new();
    if sort == Sort::Lot {
        // in the order of the listings
        groups.extend(s.lots.iter().map(|l| (l.name.clone(), Vec::new())));
    }
    for car in &s.cars {
        let name = match sort {
            Sort::Lot => car.lot_name.clone(),
            Sort::Name => match car.title.chars().next() {
                Some(c) if c.is_ascii_alphabetic() => c.to_ascii_uppercase().to_string(),
                _ => "0-9".to_owned(),
            },
            Sort::Type if car.category.is_empty() => tr("Other"),
            Sort::Type => tr(&car.category),
            Sort::Newest => tr("Newest First"),
        };
        match groups.iter_mut().find(|(n, _)| *n == name) {
            Some((_, cars)) => cars.push(car),
            None => groups.push((name, vec![car])),
        }
    }
    groups.retain(|(_, cars)| !cars.is_empty());
    if sort != Sort::Lot {
        groups.sort_by(|a, b| by_name(&a.0, &b.0));
    }
    let id = |c: &Car| c.id.as_f64().unwrap_or(0.0);
    for (_, cars) in &mut groups {
        cars.sort_by(|a, b| match sort {
            Sort::Lot => a.slot.cmp(&b.slot),
            Sort::Newest => id(b).total_cmp(&id(a)),
            _ => by_name(&a.title, &b.title).then(id(a).total_cmp(&id(b))),
        });
    }
    groups
}

fn all_cars(b: &mut Builder, s: &Status, extra: &Extra) {
    b.y += 8.0 + 4.0;
    b.lane("sorts", (extra.along)("sorts"), |b| {
        let mut x = LEFT;
        for (sort, name, label, _) in Sort::ALL {
            let on = sort == extra.sort;
            let label = tr(label);
            let (back, line, color) = if on {
                (NAVY, NAVY, WHITE)
            } else {
                (CARD, LINE, INK)
            };
            let style = bold(14.0, color);
            let tick = if on { 19.0 } else { 0.0 };
            let wide = b.fonts.width(&label, &style) + tick + 29.0;
            let rect = Rect::new(x, b.y, wide, 35.2);
            let focused = b.focusable(&format!("all/sort/{name}"), rect);
            if let Some(item) = b.page.items.last_mut() {
                item.chosen = on;
            }
            b.push(Op::Box {
                rect,
                radii: [17.6; 4],
                fill: Fill::Solid(back),
                border: Some(Border {
                    color: line,
                    ..SOLID
                }),
            });
            if on {
                b.icon("check", x + 14.5, b.y + 10.6, 14.0, color);
            }
            b.put(x + 14.5 + tick, b.y + 8.5, &label, style);
            if focused {
                b.ring(rect, [17.6; 4], 1.0);
            }
            x += wide + 7.0;
        }
        x - 7.0
    });
    b.y += 35.2 + 6.0;

    let groups = groups(s, extra.sort);
    let hint = Sort::ALL
        .iter()
        .find(|h| h.0 == extra.sort)
        .map_or("", |h| h.3);
    if !hint.is_empty() && groups.len() > 1 {
        b.y += 6.0;
        let (hint, style) = (tr(hint), regular(12.5, MUTED));
        let wide = b.fonts.width(&hint, &style);
        let x = (PAGE_W - wide) / 2.0;
        b.push(Op::Icon {
            name: "chev",
            rect: Rect::new(x - 17.0, b.y + 2.6, 11.0, 11.0),
            color: MUTED,
            flip: true,
        });
        b.put(x, b.y, &hint, style);
        b.icon("chev", x + wide + 6.0, b.y + 2.6, 11.0, MUTED);
        b.y += 16.25;
    }
    for (n, (name, cars)) in groups.iter().enumerate() {
        b.y += 2.0; // its heading keeps 16 px from what's above it, 14 of them its own
        b.page.groups.push(b.y + 14.0);
        b.section(name, &cars.len().to_string());
        for (i, car) in cars.iter().enumerate() {
            b.y += if i > 0 { 8.0 } else { 0.0 };
            // under its lot's name, only the space
            let detail = if extra.sort == Sort::Lot && car.shown_state() == "parked" {
                car.space_name()
            } else {
                car.line()
            };
            car_row(b, "all", car, &detail);
            if let Some(item) = b.page.items.last_mut() {
                item.group = Some(n);
                if i == 0 {
                    item.above = 116.0; // its heading comes into view with it
                }
            }
        }
    }
}

fn move_to_lot(b: &mut Builder, s: &Status, car: &Car, moves: Option<&[Destination]>) {
    let kept = t("Kept at {lot}", &[("lot", &car.lot_name)]);
    b.from(&car.title, &format!("{kept} · {}", car.space_name()));
    let Some(moves) = moves else { return };
    let all: Vec<_> = moves
        .iter()
        .filter_map(|m| Some((m, s.lot(&m.lot)?)))
        .collect();
    if all.is_empty() {
        b.row(&fixed(
            "pin",
            "No free space fits it",
            "Free one up, or buy another lot.",
        ));
    }
    for (i, (to, lot)) in all.into_iter().enumerate() {
        b.y += if i > 0 { 8.0 } else { 0.0 };
        let card = LotCard {
            key: format!("move/{}", lot.id),
            lot,
            free: None,
            beside: price(to.cost()),
            line: to_where(to, lot),
        };
        b.lot_card(&card, LEFT, WIDE, |_, _, _| {});
    }
}

fn move_to_space(b: &mut Builder, car: &Car, lot: &Lot, to: &Destination) {
    let run = if to.free {
        tr("a free run")
    } else {
        String::new()
    };
    b.from(
        &lot.name,
        &dotted(&[car.title.clone(), price(to.cost()), run]),
    );
    // ("Free" is a price)
    let mut free = tr("free");
    if let Some(first) = free.chars().next() {
        free.replace_range(..first.len_utf8(), &first.to_uppercase().to_string());
    }
    for (i, space) in to.spaces.iter().enumerate() {
        b.y += if i > 0 { 8.0 } else { 0.0 };
        b.row(&Row {
            badge: plain("pin"),
            tail: Tail::None,
            ..link(&format!("moveto/{i}"), &space.name, free.clone())
        });
    }
}

/// A row that opens something, with a chevron.
fn link<'a>(key: &str, title: impl Into<Cow<'a, str>>, detail: impl Into<Cow<'a, str>>) -> Row<'a> {
    Row {
        key: Some(key.to_owned()),
        badge: plain("info"),
        title: title.into(),
        detail: detail.into(),
        tail: Tail::Chevron,
        standout: false,
        unread: false,
        whole: false,
    }
}

/// A dashed row that only says something.
fn fixed<'a>(icon: &'a str, title: &str, detail: &str) -> Row<'a> {
    Row {
        key: None,
        badge: plain(icon),
        title: tr(title).into(),
        detail: tr(detail).into(),
        tail: Tail::None,
        standout: false,
        unread: false,
        whole: false,
    }
}

/// The vehicle the player sits in: a dark card to register it, or a light one saying why not.
fn offer(b: &mut Builder, o: &Offer) {
    let open = !o.registered && o.ok;
    let (top, first) = (b.y, b.page.ops.len());
    let edge = if open { 2.0 } else { 1.5 };
    let (x, w) = (LEFT + edge + 16.0, WIDE - (edge + 16.0) * 2.0);
    b.y += edge + 14.0;
    let (kicker, detail) = if open {
        let scuba = if o.scuba.is_some() {
            tr("can have scuba gear")
        } else {
            String::new()
        };
        let kept = t("kept at {lot}", &[("lot", &o.lot)]);
        (
            "Register this vehicle",
            dotted(&[size_line(o), kept, scuba]),
        )
    } else if o.registered {
        ("On file", tr("This vehicle is registered with Sunshine."))
    } else {
        let fee = o.fee.map_or_else(String::new, |fee| {
            let what = if o.off_books {
                "Off the books"
            } else {
                "Registration"
            };
            let about = if o.estimate {
                format!(" ({})", tr("est."))
            } else {
                String::new()
            };
            format!("{} {}{about}", tr(what), price(fee))
        });
        let why = if o.tracker.is_some() {
            String::new()
        } else {
            o.why.clone()
        };
        ("Not registered", dotted(&[size_line(o), fee, why]))
    };
    let (ink, faint, accent) = if open {
        (WHITE, WHITE.alpha(0.75), SUN)
    } else {
        (INK, MUTED, ORANGE)
    };
    b.y += b.paragraph(
        x,
        b.y,
        w,
        &tr(kicker).to_uppercase(),
        bold(11.0, accent).spacing(0.2),
        Align::Left,
    ) + 2.0;
    b.y += b.paragraph(x, b.y, w, &o.title, bold(24.0, ink), Align::Left) + 2.0;
    b.y += b.paragraph(x, b.y, w, &detail, regular(13.5, faint), Align::Left);
    if open {
        b.y += 8.0;
        let suffix = if o.gift {
            format!(" · {}", tr("on Marv"))
        } else if o.estimate {
            format!(" {}", tr("est."))
        } else {
            String::new()
        };
        let fee = format!("{}{suffix}", price(o.fee.unwrap_or(0.0)));
        b.y += b.paragraph(x, b.y, w, &fee, bold(30.0, ink), Align::Left) + 10.0;
        let cta = Rect::new(x, b.y, w, 36.5);
        let border = Some(Border {
            width: 1.5,
            color: WHITE.alpha(0.35),
            dashed: false,
        });
        b.push(Op::Box {
            rect: cta,
            radii: [18.25; 4],
            fill: Fill::None,
            border,
        });
        b.icon("chev", x + 15.5, b.y + 9.25, 18.0, WHITE);
        b.put(
            x + 41.5,
            b.y + 8.5,
            &tr("Register with Sunshine"),
            bold(15.0, WHITE),
        );
        b.y += cta.h;
    } else if let Some(tracker) = o.tracker.as_ref().filter(|_| !o.registered) {
        // Marv won't take it until Rafi has the tracker out (a red icon for advanced, yellow for standard, as the HUD)
        let advanced = tracker == "advanced";
        b.y += 10.0;
        let said = tr(if advanced {
            "Advanced tracker on board. Take it to Rafi's Garage first."
        } else {
            "Tracker on board. Take it to Rafi's Garage first."
        });
        let lines = b.fonts.wrap(&[(&said, bold(14.0, ink))], w - 40.0);
        let high = lines.len() as f32 * 18.2;
        let h = high.max(30.0);
        let (back, color) = if advanced {
            (Color::hex(0xD93A2B), WHITE)
        } else {
            (Color::hex(0xFFC21A), Color::hex(0x3A2400))
        };
        b.fill(Rect::new(x, b.y + (h - 30.0) / 2.0, 30.0, 30.0), 15.0, back);
        b.icon("tracker", x + 5.0, b.y + (h - 20.0) / 2.0, 20.0, color);
        b.lines(
            &lines,
            x + 40.0,
            b.y + (h - high) / 2.0,
            w - 40.0,
            Align::Left,
        );
        b.y += h;
    }
    b.y += 16.0 + edge;
    let rect = Rect::new(LEFT, top, WIDE, b.y - top);
    let (fill, color) = if open {
        let dark = vec![(0.0, Color::hex(0x15122C)), (1.0, Color::hex(0x2C255C))];
        (Fill::Linear(150.0, dark), Color::hex(0x4B3F9A))
    } else {
        (Fill::Solid(CARD), LINE)
    };
    let card = Op::Box {
        rect,
        radii: [18.0; 4],
        fill,
        border: None,
    };
    let frame = Some(Border {
        width: edge,
        color,
        dashed: !open,
    });
    b.page.ops.insert(first, card);
    if open {
        let shine = vec![(0.0, ORANGE.alpha(0.45)), (0.7, ORANGE.alpha(0.0))];
        let glow = Fill::Radial(rect.right() - 32.0, rect.y + 32.0, 99.0, shine);
        b.page.ops.insert(
            first + 1,
            Op::Box {
                rect,
                radii: [18.0; 4],
                fill: glow,
                border: None,
            },
        );
    }
    b.push(Op::Box {
        rect,
        radii: [18.0; 4],
        fill: Fill::None,
        border: frame,
    });
    if open && b.focusable("home/offer", rect) {
        b.ring(rect, [18.0; 4], 2.0);
    }
}

fn place(lot: &Lot) -> String {
    dotted(&[
        lot.area.clone(),
        lot.distance
            .map_or_else(String::new, |d| t("{away} away", &[("away", &imperial(d))])),
    ])
}

fn listing(b: &mut Builder, lot: &Lot) {
    let key = format!("market/{}", lot.id);
    let border = if b.focus == Some(&key) {
        None
    } else {
        Some(SOLID)
    };
    let rect = b.card(CARD, border, |b| {
        let (x, w) = (LEFT + 1.5, WIDE - 3.0);
        b.y += 1.5;
        b.art(lot, Rect::new(x, b.y, w, 150.0), 12.5, 2);
        b.y += 150.0;
        b.banner(
            x,
            w,
            &tr(if lot.owned { "Sold" } else { "For Sale" }),
            !lot.owned,
        );
        let (x, w) = (x + 14.0, w - 28.0);
        b.y += 14.0;
        b.line(x, b.y, w, &lot.name, bold(21.0, INK));
        b.y += 27.3 + 4.0;
        let shown = if lot.owned {
            tr("Owned")
        } else {
            price(lot.price)
        };
        b.put(x, b.y, &shown, bold(22.0, PINK));
        b.y += 28.6;
        if !lot.blurb.is_empty() {
            b.y += 6.0;
            b.y += b.paragraph(x, b.y, w, &lot.blurb, regular(13.5, MUTED), Align::Left);
        }
        b.icon_line(x, w, "car", &spaces_line(lot));
        b.icon_line(x, w, "pin", &place(lot));
        b.y += 15.5;
    });
    if b.focusable(&key, rect) {
        b.ring(rect, [RADIUS; 4], 1.0);
    }
}

fn one_lot(b: &mut Builder, s: &Status, lot: &Lot) {
    b.y += 8.0;
    let in_slot = |slot: u32| s.cars.iter().find(|c| c.lot == lot.id && c.slot == slot);
    b.card(CARD, Some(SOLID), |b| {
        let (x, w) = (LEFT + 1.5, WIDE - 3.0);
        b.y += 1.5;
        let high = w * 9.0 / 16.0;
        b.art(lot, Rect::new(x, b.y, w, high), 12.5, 1);
        b.y += high;
        b.banner(
            x,
            w,
            &tr(if lot.owned { "Owned" } else { "For Sale" }),
            !lot.owned,
        );
        let (x, w) = (x + 14.0, w - 28.0);
        b.y += 14.0;
        b.line(x, b.y, w, &lot.name, bold(21.0, INK));
        b.y += 27.3;
        if !lot.blurb.is_empty() {
            b.y += 6.0;
            b.y += b.paragraph(x, b.y, w, &lot.blurb, regular(13.5, MUTED), Align::Left);
        }
        b.icon_line(
            x,
            w,
            "car",
            &if lot.owned {
                t("{spaces} used", &[("spaces", &used(lot))])
            } else {
                spaces_line(lot)
            },
        );
        let place = place(lot);
        b.icon_line(x, w, "pin", if place.is_empty() { "—" } else { &place });
        if lot.owned && lot.slots > 0 {
            b.y += 8.0;
            b.spaces(s, lot, x, w, 5.0);
        }
        b.y += 15.5;
    });
    b.y += 14.0;
    if !lot.owned {
        b.buttons(&[(
            "lot/buy",
            format!("{} · {}", tr("Buy"), price(lot.price)),
            Button::Full(NAVY),
        )]);
        b.y += 8.0;
    }
    b.buttons(&[("lot/gps", tr("Set GPS"), Button::Full(NAVY))]);
    if !lot.owned {
        return;
    }
    b.section(&tr("Spaces"), "");
    for slot in 1..=lot.slots {
        b.y += if slot > 1 { 8.0 } else { 0.0 };
        let name = space_name(Some(lot), slot);
        match in_slot(slot) {
            Some(car) => {
                let doing = if car.state == "parked" {
                    String::new()
                } else {
                    car.line()
                };
                let detail = dotted(&[name, doing]);
                let row = link(&format!("lot/car/{}", car.key), &car.title, &detail);
                let fill = Fill::Solid(Color::hex(0xE3E1DC));
                b.row(&Row {
                    badge: Badge::Vehicle(car, fill, NAVY),
                    tail: chip(car),
                    ..row
                });
            }
            None => b.row(&Row {
                detail: format!("{name} · {}", tr("free")).into(),
                ..fixed("dot", "Empty", "")
            }),
        }
    }
}

fn one_car(b: &mut Builder, s: &Status, car: &Car) {
    b.y += 8.0;
    let hero = Rect::new(LEFT, b.y, WIDE, 150.0);
    let colors = if car.shown_state() == "parked" {
        [0x8EF0D7, 0x22BFA0, 0x167A79, 0x1E1B3A]
    } else {
        [0xFFC75A, 0xF47B20, 0x8C3E7A, 0x2A2350]
    };
    let stops = [0.0, 0.45, 0.8, 1.0]
        .into_iter()
        .zip(colors.map(Color::hex))
        .collect();
    let fill = Fill::Radial(PAGE_W / 2.0, b.y + 165.0, (WIDE / 2.0).hypot(165.0), stops);
    b.push(Op::Box {
        rect: hero,
        radii: [RADIUS; 4],
        fill,
        border: None,
    });
    for (down, dark) in [(8.0, 0.10), (6.0, 0.14), (4.0, 0.10)] {
        b.icon(
            car.icon(),
            PAGE_W / 2.0 - 48.0,
            b.y + 27.0 + down,
            96.0,
            Color(0, 0, 0, dark),
        );
    }
    b.icon(car.icon(), PAGE_W / 2.0 - 48.0, b.y + 27.0, 96.0, WHITE);
    if let Some(pic) = &car.pic {
        b.push(Op::Picture {
            which: Picture::Vehicle(pic.clone()),
            rect: hero,
            radii: [RADIUS; 4],
        });
    }
    b.y += 150.0 + 12.0;
    let (x, w) = (LEFT + 4.0, WIDE - 8.0);
    b.y += b.paragraph(
        x,
        b.y,
        w,
        &car.title,
        bold(24.0, INK).line(27.6),
        Align::Left,
    ) + 2.0;
    let category = if car.category.is_empty() {
        "Vehicle"
    } else {
        &car.category
    };
    let category = tr(category);
    b.y += b.paragraph(x, b.y, w, &category, regular(14.0, MUTED), Align::Left) + 12.0;

    let out = car.state != "parked";
    let left = if out { car.away } else { None };
    let space = car
        .space
        .clone()
        .unwrap_or_else(|| space_name(s.lot(&car.lot), car.slot));
    let q = &car.quote;
    let condition = if q.damage <= 0.0 {
        tr("Like new")
    } else if q.damage >= 95.0 {
        tr("Wrecked")
    } else {
        format!("{}%", number(100.0 - q.damage))
    };
    let facts = [
        ("dot", "Status", car.state_name()),
        ("pin", "Kept at", format!("{} · {space}", car.lot_name)),
        (
            "ruler",
            if left.is_some() { "Left" } else { "Lot is" },
            left.or(car.distance).map_or_else(
                || "—".to_owned(),
                |d| t("{away} from you", &[("away", &imperial(d))]),
            ),
        ),
        ("wrench", "Condition", condition),
        ("receipt", "Spent on it", dollars(car.spent)),
    ];
    for (icon, name, value) in facts {
        let name = tr(name);
        b.fill(Rect::new(LEFT, b.y, WIDE, 1.0), 0.0, LINE);
        let label = regular(15.0, INK);
        let at = x + 30.0 + b.fonts.width(&name, &label) + 10.0;
        let lines = b.fonts.wrap(&[(&value, bold(15.0, INK))], x + w - at);
        let h = (lines.len() as f32 * 19.5).max(20.0);
        let mid = b.y + 11.0 + h / 2.0;
        b.icon(icon, x, mid - 10.0, 20.0, Color::hex(0x5B5864));
        b.put(x + 30.0, mid - 9.75, &name, label);
        b.lines(
            &lines,
            at,
            mid - lines.len() as f32 * 9.75,
            x + w - at,
            Align::Right,
        );
        b.y += h + 21.0;
    }
    b.fill(Rect::new(LEFT, b.y, WIDE, 1.0), 0.0, LINE);
    b.y += 1.0;
    b.fine(&car.hint(s.keep), 10.0, Align::Left);
    b.y += 14.0;

    let mut buttons = Vec::new();
    if let Some(action) = q.action.as_deref()
        && car.coming.is_none()
        && !(action == "deliver" && car.state == "with_you")
    {
        // near you it's fixed or replaced on the spot, else delivered; aircraft fly in and are never delivered
        let what = tr(match action {
            "repair" => "Repair",
            "replace" => "Replace",
            "rebuild" => "Rebuild",
            _ => "Deliver to me",
        });
        let cost = if q.free {
            tr("free run")
        } else {
            price(q.total)
        };
        buttons.push((
            "car/deliver",
            format!("{what} · {cost}"),
            Button::Full(NAVY),
        ));
    }
    if car.state != "with_you" && car.coming.is_none() {
        let to = match &car.space {
            _ if car.state != "parked" => tr("Set GPS to it"),
            Some(space) => t("Set GPS to {space}", &[("space", space)]),
            None => tr("Set GPS to its space"),
        };
        buttons.push(("car/gps", to, Button::Full(NAVY)));
    }
    if car.shown_state() == "parked" {
        buttons.push(("car/move", tr("Move to another space"), Button::Full(NAVY)));
    }
    if matches!(car.scuba.as_deref(), Some("add" | "swap"))
        && car.coming.is_none()
        && car.state != "wrecked"
    {
        buttons.push((
            "car/scuba",
            format!("{} · {}", tr("Add scuba gear"), price(s.scuba_price)),
            Button::Full(NAVY),
        ));
    }
    buttons.push(("car/cancel", tr("Cancel registration"), Button::Danger));
    b.buttons(&buttons);
}

/// The name a payment goes by in the d-pad's memory: the same payment twice gets #2.
fn payment_keys(payments: &[Payment]) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for p in payments {
        let name = format!("spend/{}|{}|{}|{}", p.kind, p.amount, p.what, p.ago);
        let again = (1..)
            .map(|n| format!("{name}#{n}"))
            .find(|k| !keys.contains(k));
        keys.push(again.unwrap_or(name));
    }
    keys
}

fn spending(b: &mut Builder, s: &Status) {
    b.y += 8.0;
    let border = if b.focus == Some("spend/card") {
        None
    } else {
        Some(SOLID)
    };
    let rect = b.card(CARD, border, |b| {
        let (x, w) = (LEFT + 15.5, WIDE - 31.0);
        b.y += 13.5;
        b.put(
            x,
            b.y,
            &tr("Spent with Sunshine").to_uppercase(),
            bold(12.0, MUTED).spacing(0.12),
        );
        b.y += 15.6 + 2.0;
        b.line(x, b.y, w, &dollars(s.spent_total), bold(21.0, INK));
        b.y += 27.3 + 12.0;
        for (name, amount) in &s.spent_kinds {
            b.y += 6.0;
            b.fill(Rect::new(x, b.y, w, 1.0), 0.0, LINE);
            b.put(x + 2.0, b.y + 9.0, name, regular(15.0, SOFT));
            let value = dollars(*amount);
            let style = bold(15.0, SOFT);
            b.put(
                x + w - 2.0 - b.fonts.width(&value, &style),
                b.y + 9.0,
                &value,
                style,
            );
            b.y += 36.5;
        }
        if !s.spent_kinds.is_empty() {
            b.fill(Rect::new(x, b.y, w, 1.0), 0.0, LINE);
            b.y += 1.0;
        }
        b.y += 15.5;
    });
    if b.focusable("spend/card", rect) {
        b.ring(rect, [RADIUS; 4], 1.0);
    }
    b.section(&tr("Recent"), "");
    if s.payments.is_empty() {
        b.row(&fixed(
            "receipt",
            "Nothing yet",
            "Fees and deliveries show up here.",
        ));
    }
    for (i, (p, key)) in s.payments.iter().zip(payment_keys(&s.payments)).enumerate() {
        b.y += if i > 0 { 8.0 } else { 0.0 };
        let kind = match p.kind.as_str() {
            "reg" => "Registration",
            "delivery" => "Delivery",
            "repair" => "Repairs",
            "lot" => "Lot",
            "driver" => "Staff",
            "llc" => "LLC",
            other => other,
        };
        let back = p.amount < 0.0;
        let ago = match p.ago as i64 {
            0 => tr("today"),
            1 => tr("yesterday"),
            days => t("{n} days ago", &[("n", &days.to_string())]),
        };
        let kind = tr(kind);
        let detail = if back {
            dotted(&[t("{kind} refund", &[("kind", &kind)]), ago])
        } else {
            dotted(&[kind, ago])
        };
        let amount = format!(
            "{}{}",
            if back { "+" } else { "\u{2212}" },
            dollars(p.amount.abs())
        );
        let tail = Tail::Amount(amount, if back { Color::hex(0x1E9E7A) } else { INK });
        b.row(&Row {
            badge: Badge::None,
            tail,
            ..link(&key, &p.what, detail)
        });
    }
    b.fine(
        &tr("Sunshine keeps its own books: these payments aren't in the bank's history. Totals are kept for good, the list \
         holds the latest."),
        10.0,
        Align::Left,
    );
}

/// What pressing a message does, as it's shown under it.
fn link_label(m: &Message, s: &Status) -> Option<String> {
    let driver = s.driver.as_ref();
    Some(match m.link.as_deref()? {
        "market" => tr("View the listings"),
        "letter" => tr("Read the letter"),
        "driver" => {
            let d = driver.filter(|d| !d.hired)?;
            t("Hire {name}", &[("name", &d.name)])
        }
        lot if lot.starts_with("lot/") => tr("Open the lot"),
        _ => tr("Open"),
    })
}

fn thread(b: &mut Builder, s: &Status, new: &HashSet<String>) {
    b.y += 14.0;
    let face = Rect::new(PAGE_W / 2.0 - 36.0, b.y, 72.0, 72.0);
    b.push(Op::Shadow {
        rect: Rect {
            y: face.y + 4.0,
            ..face
        },
        radius: 36.0,
        blur: 12.0,
        color: Color(0, 0, 0, 0.18),
        clip: None,
    });
    b.push(Op::Marv { rect: face });
    b.y += 78.0;
    b.y += b.paragraph(
        LEFT,
        b.y,
        WIDE,
        "Marv Tolliver",
        bold(18.0, INK),
        Align::Center,
    ) + 2.0;
    let firm = tr("Tolliver & Associates · Attorney at Law");
    b.y += b.paragraph(LEFT, b.y, WIDE, &firm, regular(13.0, MUTED), Align::Center) + 12.0;
    for (i, m) in s.messages.iter().enumerate() {
        b.y += if i > 0 { 8.0 } else { 0.0 };
        let style = regular(15.0, INK).line(20.7);
        let lines = b.fonts.wrap(&[(&m.text, style)], WIDE * 0.86 - 29.0);
        let label = link_label(m, s);
        let go = bold(14.0, ORANGE).line(19.32);
        let go_wide = label.as_ref().map_or(0.0, |l| b.fonts.width(l, &go) + 21.0);
        let wide = lines.iter().map(|l| l.width).fold(go_wide, f32::max);
        let high = lines.len() as f32 * 20.7;
        let rect = Rect::new(
            LEFT,
            b.y,
            wide + 29.0,
            high + 23.0 + if label.is_some() { 36.32 } else { 0.0 },
        );
        let key = format!("mail/{}", m.id);
        let focused = b.focusable(&key, rect);
        if i == 0
            && let Some(item) = b.page.items.last_mut()
        {
            item.above = 230.0; // the first message brings Marv's name into view
        }
        let fresh = !m.read || new.contains(&m.id);
        let color = if focused {
            CLEAR
        } else if fresh {
            Color::hex(0xE9B7A0)
        } else {
            LINE
        };
        let radii = [18.0, 18.0, 18.0, 6.0];
        b.push(Op::Box {
            rect,
            radii,
            fill: Fill::Solid(CARD),
            border: Some(Border { color, ..SOLID }),
        });
        let (x, y) = (rect.x + 14.5, rect.y + 11.5);
        b.lines(&lines, x, y, wide, Align::Left);
        if let Some(label) = label {
            let y = y + high + 8.0;
            b.fill(Rect::new(x, y, wide, 1.0), 0.0, LINE);
            b.put(x, y + 9.0, &label, go);
            b.icon("chev", x + go_wide - 15.0, y + 11.16, 15.0, ORANGE);
        }
        if focused {
            b.ring(rect, radii, 1.0);
        }
        b.y += rect.h;
    }
    b.y += 4.0;
    b.fine(
        &tr("Nothing Marv sends is kept in your game's own messages."),
        10.0,
        Align::Center,
    );
}

fn settings(b: &mut Builder, s: &Status) {
    b.section(&tr("Marv's Texts"), "");
    let chosen = s.texts_choice();
    let choices = [
        ("all", "All", "Business, jokes and opinions"),
        (
            "some",
            "Only What Matters",
            "Deliveries, money and new lots",
        ),
        ("none", "None", "Marv stays out of your phone"),
    ];
    for (i, (value, title, detail)) in choices.into_iter().enumerate() {
        b.y += if i > 0 { 8.0 } else { 0.0 };
        let tail = if value == chosen {
            Tail::Check
        } else {
            Tail::None
        };
        b.row(&Row {
            badge: Badge::None,
            tail,
            whole: true,
            ..link(&format!("settings/{value}"), tr(title), tr(detail))
        });
    }
    b.fine(
        &tr("You won't miss out: his offers and listings are always in this app. Each save has its own setting."),
        10.0,
        Align::Left,
    );
    b.section(&tr("Rafi at Wild Hog Point"), "");
    let choices = [
        (
            "built",
            true,
            "Built Up",
            "A floating deck at the dock, a shelter and lights at the workshop",
        ),
        (
            "left",
            false,
            "Left As It Was",
            "Nothing built there. Rafi works all the same.",
        ),
    ];
    for (i, (value, on, title, detail)) in choices.into_iter().enumerate() {
        b.y += if i > 0 { 8.0 } else { 0.0 };
        let tail = if on == s.platform {
            Tail::Check
        } else {
            Tail::None
        };
        b.row(&Row {
            badge: Badge::None,
            tail,
            whole: true,
            ..link(&format!("settings/{value}"), tr(title), tr(detail))
        });
    }
    b.fine(&tr("The same for all your saves."), 10.0, Align::Left);
    b.section(&tr("Language"), "");
    // which one "Same as the Game" means now, or that Sunshine isn't in it
    let game = s.lang_game.as_deref();
    let game = game
        .and_then(|code| LANGUAGES.iter().find(|l| l.0 == code))
        .map_or_else(
            || tr("Sunshine isn't in the game's language yet: English"),
            |l| l.1.to_owned(),
        );
    let picked = s.lang_choice.as_deref().unwrap_or("auto");
    let auto = ("auto", tr("Same as the Game"), game);
    let own = LANGUAGES.map(|(code, name)| (code, name.to_owned(), String::new()));
    for (i, (code, title, detail)) in std::iter::once(auto).chain(own).enumerate() {
        b.y += if i > 0 { 8.0 } else { 0.0 };
        b.row(&Row {
            badge: Badge::None,
            tail: if code == picked {
                Tail::Check
            } else {
                Tail::None
            },
            whole: true,
            ..link(&format!("settings/lang-{code}"), title, detail)
        });
    }
    b.fine(
        &tr("For this app, Marv, Rafi and his garage. The same for all your saves."),
        10.0,
        Align::Left,
    );
}

fn tools(b: &mut Builder, s: &Status, about: &str) {
    b.section(&tr("About"), "");
    b.fine(
        &tr("Sunshine Storage & Registry is the Real Garages VI mod. Your vehicles are on file with Sunshine, kept by the \
         mod in your story save. If the mod is removed they wait in its records, and they're back as you left them when \
         it's installed again."),
        0.0,
        Align::Left,
    );
    b.about(about);
    b.section(&tr("Activity"), "");
    for note in &s.notes {
        b.fill(Rect::new(LEFT + 9.0, b.y + 6.0, 4.0, 4.0), 2.0, MUTED);
        b.y += b.paragraph(
            LEFT + 20.0,
            b.y,
            WIDE - 24.0,
            note,
            regular(12.0, MUTED).line(16.0),
            Align::Left,
        );
    }
}

/// The bar on top: the wordmark at home, a title elsewhere, and what's in the bank.
pub fn header(fonts: &Fonts, title: Option<&str>, bank: Option<f64>) -> Vec<Op> {
    let mut b = Builder {
        fonts,
        focus: None,
        page: Page::default(),
        y: 0.0,
    };
    b.fill(Rect::new(0.0, 0.0, PAGE_W, 54.0), 0.0, NAVY);
    b.icon("logo", 14.0, 12.0, 30.0, WHITE);
    let mut right = PAGE_W - 14.0;
    if let Some(bank) = bank {
        let (shown, style) = (dollars(bank), bold(14.0, WHITE));
        let w = fonts.width(&shown, &style) + 26.0;
        let rect = Rect::new(right - w, 12.9, w, 28.2);
        b.push(Op::Box {
            rect,
            radii: [14.1; 4],
            fill: Fill::Linear(
                90.0,
                vec![(0.0, Color::hex(0x120F2A)), (1.0, Color::hex(0x3A2F7A))],
            ),
            border: Some(Border {
                width: 1.0,
                color: WHITE.alpha(0.18),
                dashed: false,
            }),
        });
        b.put(rect.x + 13.0, 17.9, &shown, style);
        right = rect.x - 10.0;
    }
    match title {
        Some(title) => {
            b.line(
                54.0,
                15.3,
                right - 54.0,
                title,
                text(Face::Semibold, 18.0, WHITE),
            );
        }
        None => {
            b.line(
                54.0,
                9.5,
                right - 54.0,
                "Sunshine",
                bold(20.0, WHITE).line(22.0).spacing(-0.01),
            );
            let sub = text(Face::Semibold, 10.0, WHITE.alpha(0.7)).spacing(0.18);
            b.line(
                54.0,
                31.5,
                right - 54.0,
                &tr("Storage & Registry").to_uppercase(),
                sub,
            );
        }
    }
    for (i, color) in [SUN, ORANGE, PINK].into_iter().enumerate() {
        b.fill(
            Rect::new(0.0, 54.0 + i as f32 * 3.0, PAGE_W, 3.0),
            0.0,
            color,
        );
    }
    b.page.ops
}

pub fn toast(fonts: &Fonts, said: &str, bad: bool) -> Vec<Op> {
    let mut b = Builder {
        fonts,
        focus: None,
        page: Page::default(),
        y: 0.0,
    };
    let lines = fonts.wrap(&[(said, text(Face::Semibold, 14.0, WHITE))], WIDE - 28.0);
    let h = lines.len() as f32 * 18.2 + 22.0;
    let rect = Rect::new(LEFT, PAGE_H - 14.0 - h, WIDE, h);
    b.push(Op::Shadow {
        rect: Rect {
            y: rect.y + 8.0,
            ..rect
        },
        radius: RADIUS,
        blur: 24.0,
        color: Color(0, 0, 0, 0.3),
        clip: None,
    });
    b.fill(rect, RADIUS, if bad { Color::hex(0x8E1F2C) } else { NAVY });
    b.lines(
        &lines,
        rect.x + 14.0,
        rect.y + 11.0,
        rect.w - 28.0,
        Align::Left,
    );
    b.page.ops
}

/// The question at the bottom of the screen, over the darkened page.
pub fn sheet(
    fonts: &Fonts,
    sheet: &Sheet,
    bank: Option<f64>,
    cash: Option<f64>,
    focus: Option<&str>,
) -> Page {
    let mut b = Builder {
        fonts,
        focus,
        page: Page::default(),
        y: 18.0,
    };
    let (x, w) = (16.0, PAGE_W - 32.0);
    let kicker = sheet.kicker.to_uppercase();
    b.y += b.paragraph(
        x,
        b.y,
        w,
        &kicker,
        bold(12.0, ORANGE).spacing(0.12),
        Align::Left,
    ) + 2.0;
    b.y += b.paragraph(x, b.y, w, &sheet.title, bold(21.0, INK), Align::Left) + 6.0;
    b.y += b.paragraph(x, b.y, w, &sheet.detail, regular(14.0, MUTED), Align::Left);
    if let Some(extra) = &sheet.extra {
        b.y += 12.0;
        let edge = 1.5;
        let text_x = x + edge + 10.0;
        let box_x = x + w - edge - 14.0 - 24.0;
        let text_w = (box_x - 12.0 - text_x).max(1.0);
        let title_lines = b.fonts.wrap(&[(&extra.title, bold(16.0, INK))], text_w);
        let detail_lines = b
            .fonts
            .wrap(&[(&extra.detail, regular(13.5, MUTED))], text_w);
        let height_of = |lines: &[Line]| -> f32 {
            lines
                .iter()
                .map(|l| l.runs.iter().map(|(_, s, _)| s.line).fold(0.0f32, f32::max))
                .sum()
        };
        let (title_h, detail_h) = (height_of(&title_lines), height_of(&detail_lines));
        let gap = if !title_lines.is_empty() && !detail_lines.is_empty() {
            1.0
        } else {
            0.0
        };
        let text_h = title_h + gap + detail_h;
        let rect = Rect::new(x, b.y, w, (text_h + 20.0 + edge * 2.0).max(64.0));
        let focused = b.focusable("sheet/opt", rect);
        b.push(Op::Box {
            rect,
            radii: [RADIUS; 4],
            fill: Fill::Solid(CARD),
            border: Some(Border {
                width: edge,
                color: if focused { CLEAR } else { LINE },
                dashed: false,
            }),
        });
        let mid = rect.y + rect.h / 2.0;
        let text_top = mid - text_h / 2.0;
        b.lines(&title_lines, text_x, text_top, text_w, Align::Left);
        b.lines(
            &detail_lines,
            text_x,
            text_top + title_h + gap,
            text_w,
            Align::Left,
        );
        b.push(Op::Box {
            rect: Rect::new(box_x, mid - 12.0, 24.0, 24.0),
            radii: [7.0; 4],
            fill: Fill::None,
            border: Some(Border {
                width: 2.0,
                color: MUTED,
                dashed: false,
            }),
        });
        if extra.checked {
            b.icon("check", box_x + 4.0, mid - 8.0, 16.0, INK);
        }
        if focused {
            b.ring(rect, [RADIUS; 4], 1.0);
        }
        b.y += rect.h;
    }
    if let Some(amount) = sheet.shown_amount() {
        b.y += 10.0;
        b.y += b.paragraph(x, b.y, w, &price(amount), bold(30.0, INK), Align::Left);
        // as the title does it: under $1,000 in cash while your pocket has it, else BuckMe (Core.in_cash)
        let cash = cash.unwrap_or(0.0);
        let (from, bal) = if amount > 0.0 && amount < 1000.0 && cash >= amount {
            (tr("Cash"), Some(cash))
        } else {
            ("BuckMe".to_owned(), bank)
        };
        if let Some(bal) = bal {
            let after = if bal < amount {
                if bal != 0.0 {
                    format!("BuckMe {} · {}", dollars(bal), tr("not enough"))
                } else {
                    tr("This takes BuckMe")
                }
            } else {
                dotted(&[
                    format!("{from} {}", dollars(bal)),
                    t("after {price}", &[("price", &dollars(bal - amount))]),
                ])
            };
            b.y += b.paragraph(x, b.y, w, &after, regular(13.0, MUTED), Align::Left);
        }
    }
    b.y += 14.0;
    let half = (w - 8.0) / 2.0;
    let no = tr("Cancel");
    let lines = [&no, &sheet.yes].map(|text| b.label(text, half, INK).len());
    let high = lines[0].max(lines[1]) as f32 * 20.8 + 27.0;
    b.button(
        "sheet/no",
        Rect::new(x, b.y, half, high),
        &no,
        Button::Ghost,
    );
    let color = if sheet.danger {
        Color::hex(0xC62D3A)
    } else {
        NAVY
    };
    b.button(
        "sheet/yes",
        Rect::new(x + half + 8.0, b.y, half, high),
        &sheet.yes,
        Button::Full(color),
    );
    b.y += high + 16.0;
    let h = b.y;
    let rect = Rect::new(0.0, 0.0, PAGE_W, h);
    let under = [
        Op::Box {
            rect: Rect::new(0.0, h - PAGE_H, PAGE_W, PAGE_H),
            radii: [0.0; 4],
            fill: Fill::Solid(Color(15, 12, 35, 0.55)),
            border: None,
        },
        Op::Shadow {
            rect: Rect { y: -10.0, ..rect },
            radius: 20.0,
            blur: 30.0,
            color: Color(0, 0, 0, 0.25),
            clip: None,
        },
        Op::Box {
            rect,
            radii: [20.0, 20.0, 0.0, 0.0],
            fill: Fill::Solid(CARD),
            border: None,
        },
    ];
    b.page.ops.splice(0..0, under);
    b.page.height = h;
    b.page
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phone::canvas::Canvas;

    fn texts(page: &Page) -> Vec<String> {
        page.ops
            .iter()
            .filter_map(|op| match op {
                Op::Text { text, .. } => Some(text.to_string()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn sheet_balance_uses_cash_under_1000_else_buckme() {
        let fonts = Canvas::new(None).fonts;
        let make = |amount: f64| {
            let mut s = Sheet::test_default();
            s.kicker = "Test".to_owned();
            s.title = "Pay?".to_owned();
            s.amount = Some(amount);
            s.yes = "Pay".to_owned();
            s
        };
        let t = texts(&sheet(
            &fonts,
            &make(350.0),
            Some(5000.0),
            Some(500.0),
            None,
        ));
        assert!(t.iter().any(|s| s == "Cash $500 · after $150"), "{t:?}");

        let t = texts(&sheet(
            &fonts,
            &make(350.0),
            Some(5000.0),
            Some(200.0),
            None,
        ));
        assert!(
            t.iter().any(|s| s == "BuckMe $5,000 · after $4,650"),
            "{t:?}"
        );

        let t = texts(&sheet(
            &fonts,
            &make(1500.0),
            Some(500.0),
            Some(2000.0),
            None,
        ));
        assert!(t.iter().any(|s| s == "BuckMe $500 · not enough"), "{t:?}");

        let t = texts(&sheet(&fonts, &make(1500.0), Some(0.0), Some(2000.0), None));
        assert!(t.iter().any(|s| s == "This takes BuckMe"), "{t:?}");
    }

    #[test]
    fn gift_offer_shows_on_marv_suffix() {
        let fonts = Canvas::new(None).fonts;
        let s = Status {
            open: true,
            llc: false,
            lots: vec![Lot {
                id: "k".to_owned(),
                name: "Key Lento".to_owned(),
                owned: true,
                slots: 1,
                ..Lot::default()
            }],
            current: Some(Offer {
                title: "Grotti Cheetah".to_owned(),
                category: "Super".to_owned(),
                ok: true,
                fee: Some(0.0),
                gift: true,
                lot: "Key Lento".to_owned(),
                ..Offer::default()
            }),
            ..Status::default()
        };
        let extra = Extra {
            id: "",
            sub: "",
            about: "",
            new_messages: &HashSet::new(),
            along: &|_| 0.0,
            sort: Sort::Lot,
            moves: None,
        };
        let t = texts(&page(&fonts, Screen::Home, Some(&s), &extra, None));
        assert!(t.iter().any(|s| s == "Free · on Marv"), "{t:?}");
    }

    #[test]
    fn sheet_extra_adds_to_bill_only_when_checked() {
        let fonts = Canvas::new(None).fonts;
        let mut s = Sheet::test_default();
        s.kicker = "Sunshine Registry".to_owned();
        s.title = "Register the Dinghy?".to_owned();
        s.amount = Some(500.0);
        s.yes = "Pay & Register".to_owned();
        s.extra = Some(Sheet::test_extra(
            "Add scuba gear, $1,500",
            "On deck, ready to dive.",
            1500.0,
            false,
        ));
        let off = texts(&sheet(&fonts, &s, Some(5000.0), Some(600.0), None));
        assert!(off.iter().any(|l| l == "$500"), "{off:?}");
        assert!(off.iter().any(|l| l == "Cash $600 · after $100"), "{off:?}");

        s.extra.as_mut().unwrap().checked = true;
        let on = texts(&sheet(&fonts, &s, Some(5000.0), Some(600.0), None));
        assert!(on.iter().any(|l| l == "$2,000"), "{on:?}");
        assert!(
            on.iter().any(|l| l == "BuckMe $5,000 · after $3,000"),
            "{on:?}"
        );
    }
}
