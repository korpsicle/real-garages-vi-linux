//! The page's icons: upstream's own SVG paths (index.html), read into shapes.

use tiny_skia::{Path, PathBuilder};

use super::canvas::Color;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PartFill {
    /// The colour the icon is drawn in.
    Current,
    Solid(Color),
    /// The logo's sun, yellow to pink.
    Sunset,
}

pub struct Part {
    pub path: Path,
    pub fill: PartFill,
    /// Drawn as a line this wide instead of filled.
    pub stroke: Option<f32>,
    /// SVG `fill-rule="evenodd"`, used for shapes with a hole.
    pub even_odd: bool,
}

pub struct Icon {
    pub width: f32,
    pub height: f32,
    pub parts: Vec<Part>,
}

/// A view box, and each path with the width of its line (filled without one).
type Drawing = ((f32, f32), &'static [(&'static str, Option<f32>)]);

#[rustfmt::skip]
fn drawing(name: &str) -> Drawing {
    match name {
        "car" => ((24.0, 24.0), &[
            ("M6.6 5.2A2.5 2.5 0 0 1 8.9 3.7h6.2a2.5 2.5 0 0 1 2.3 1.5L19 9h.6a1.4 1.4 0 0 1 0 2.8H21v6.2a1 1 0 0 1-1 1h-1.6a1 1 0 0 1-1-1V17H6.6v1a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-6.2h1.4a1.4 1.4 0 0 1 0-2.8H5zM8.6 6l-1.3 3.4h9.4L15.4 6zM6.8 12.3a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3zm10.4 0a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3z", None),
        ]),
        "boat" => ((24.0, 24.0), &[
            ("M11 2.5h1.6l6.2 9.3H12.6v1.4H11zM9.6 6.4v5.4H5.3zM2.5 14.6h19l-2.6 4.2a2 2 0 0 1-1.7.9H6.8a2 2 0 0 1-1.7-.9zM3 21.2c1.5 0 2.2-.8 4.5-.8s3 .8 4.5.8 2.2-.8 4.5-.8 3 .8 4.5.8v1.3c-1.5 0-2.2-.8-4.5-.8s-3 .8-4.5.8-2.2-.8-4.5-.8-3 .8-4.5.8z", None),
        ]),
        "plane" => ((24.0, 24.0), &[
            ("M12 2c.9 0 1.5 1 1.5 2.2v5.2l8 4.6v2.1l-8-2.4v4.4l2.2 1.7v1.7L12 20.6l-3.7.9v-1.7l2.2-1.7v-4.4l-8 2.4V14l8-4.6V4.2C10.5 3 11.1 2 12 2z", None),
        ]),
        "heli" => ((24.0, 24.0), &[
            ("M3 3.5h18v1.6h-8.2V7H14c3.3 0 6 2.4 6 5.4 0 2.2-1.5 3.6-3.6 3.6H17v1.8h3v1.7H7.5v-1.7h2.9V16H9.5c-.8 0-1.5-.3-2-.9L5.6 13H2V9.5h1.6L5 11.2h1.7C7.5 8.7 9.7 7 12.2 7h-1V5.1H3zm12 5.6V12h3.4a4.5 4.5 0 0 0-3.4-2.9zM12.1 16v1.8h3.2V16z", None),
        ]),
        "bike" => ((24.0, 24.0), &[
            ("M5.2 12.4a4.1 4.1 0 1 0 0 8.2 4.1 4.1 0 0 0 0-8.2zm0 2.2a1.9 1.9 0 1 1 0 3.8 1.9 1.9 0 0 1 0-3.8zM18.8 12.4a4.1 4.1 0 1 0 0 8.2 4.1 4.1 0 0 0 0-8.2zm0 2.2a1.9 1.9 0 1 1 0 3.8 1.9 1.9 0 0 1 0-3.8z", None),
            ("M1.8 8.3h6.7c1-1.2 2.4-1.9 4-1.9h2.6l1 3.4-3.4 7.6H9.9c0-3-1.9-5.4-4.8-6.1z", None),
            ("M12.4 4.4h3.1l3.4 11.8", Some(1.8)),
            ("M16.1 7.2a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0-3 0z", None),
        ]),
        "pin" => ((24.0, 24.0), &[
            ("M12 2a7 7 0 0 1 7 7c0 5.2-7 13-7 13S5 14.2 5 9a7 7 0 0 1 7-7zm0 4.2a2.8 2.8 0 1 0 0 5.6 2.8 2.8 0 0 0 0-5.6z", None),
        ]),
        "store" => ((24.0, 24.0), &[
            ("M4 4h16l1.5 5a3 3 0 0 1-5 2.2 3 3 0 0 1-4.5 0 3 3 0 0 1-4.5 0A3 3 0 0 1 2.5 9zM4 13.2a4.8 4.8 0 0 0 2.5.3V20h4v-4h3v4h4v-6.5a4.8 4.8 0 0 0 2.5-.3V22H4z", None),
        ]),
        "mail" => ((24.0, 24.0), &[
            ("M3 5h18a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zm1.5 2.2v.6l7.5 5 7.5-5v-.6zm0 3V17h15v-6.8L12 15.2z", None),
        ]),
        "info" => ((24.0, 24.0), &[
            ("M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20zm-1.3 8v8h2.6v-8zm1.3-4.3a1.6 1.6 0 1 0 0 3.2 1.6 1.6 0 0 0 0-3.2z", None),
        ]),
        "key" => ((24.0, 24.0), &[
            ("M7.5 9a5.5 5.5 0 0 1 10.7-1.8A5.5 5.5 0 0 1 13 14.4V16h-2v2H9v2H5v-3.6l5.1-5.1A5.5 5.5 0 0 1 7.5 9zm8-1.8a1.6 1.6 0 1 0 0 3.2 1.6 1.6 0 0 0 0-3.2z", None),
        ]),
        "receipt" => ((24.0, 24.0), &[
            ("M6 2.5h12a1 1 0 0 1 1 1v18l-2.5-1.6-2.5 1.6-2-1.6-2 1.6-2.5-1.6L5 21.5v-18a1 1 0 0 1 1-1zm2.5 5h7m-7 4h7m-7 4h4", Some(1.8)),
        ]),
        "wrench" => ((24.0, 24.0), &[
            ("M21.7 6.3a6 6 0 0 1-8.2 7.1l-7.3 7.3a2.1 2.1 0 0 1-3-3l7.3-7.3a6 6 0 0 1 7.1-8.2l-3.7 3.7.6 2.9 2.9.6z", None),
        ]),
        "tracker" => ((24.0, 24.0), &[
            ("M9.2 12a2.8 2.8 0 1 0 5.6 0a2.8 2.8 0 1 0 -5.6 0z", None),
            ("M8 8a5.7 5.7 0 0 0 0 8M16 8a5.7 5.7 0 0 1 0 8M5 5a9.9 9.9 0 0 0 0 14M19 5a9.9 9.9 0 0 1 0 14", Some(2.0)),
        ]),
        "chev" => ((24.0, 24.0), &[
            ("M8.6 4.6 10 3.2 18.8 12 10 20.8l-1.4-1.4 7.4-7.4z", None),
        ]),
        "check" => ((24.0, 24.0), &[
            ("M9.4 19.2 2.8 12.6l2.3-2.3 4.3 4.3L18.9 5l2.3 2.3z", None),
        ]),
        "gear" => ((24.0, 24.0), &[
            ("M10 2h4l.6 2.9 1.9.8 2.5-1.6 2.8 2.8-1.6 2.5.8 1.9 2.9.6v4l-2.9.6-.8 1.9 1.6 2.5-2.8 2.8-2.5-1.6-1.9.8L14 22h-4l-.6-2.9-1.9-.8L5 19.9l-2.8-2.8 1.6-2.5-.8-1.9L.1 12V9.900l2.900-.6.8-1.900L2.200 4.900 5 4.100l2.500 1.600 1.900-.8zM12 8.500a3.500 3.500 0 1 0 0 7 3.500 3.500 0 0 0 0-7z", None),
        ]),
        "dot" => ((24.0, 24.0), &[
            ("M7 12a5 5 0 1 0 10 0a5 5 0 1 0 -10 0z", None),
        ]),
        "ruler" => ((24.0, 24.0), &[
            ("M2 12l5-5v3.5h10V7l5 5-5 5v-3.5H7V17z", None),
        ]),
        "palm" => ((56.0, 72.0), &[
            ("M29 72h-4c1-14 2-26 1-40l3 .4c1 14 1 26 0 39.6zM27 30C20 18 8 18 2 24c8-2 16 0 25 6zm0 0c-3-12-12-20-22-19 9 3 16 10 22 19zm0 0c4-12 14-18 24-15-10 2-17 7-24 15zm0 0c8-8 20-8 27-1-9-2-18-2-27 1zm0 0c1-10-2-20-8-26 3 8 6 17 8 26z", None),
        ]),
        _ => ((24.0, 24.0), &[]),
    }
}

/// The icon called `name`; an empty one when there's none.
pub fn icon(name: &str) -> Icon {
    if name == "logo" {
        let parts = [
            ("M1 16a15 15 0 1 0 30 0a15 15 0 1 0-30 0z", PartFill::Sunset),
            (
                "M1 18h30v2H1zM2 22.5h28v2H2zM4.5 27h23v2h-23z",
                PartFill::Solid(Color::hex(0x1E1B3A)),
            ),
        ];
        let parts = parts.into_iter().filter_map(|(d, fill)| {
            Some(Part {
                path: path(d)?,
                fill,
                stroke: None,
                even_odd: false,
            })
        });
        return Icon {
            width: 32.0,
            height: 32.0,
            parts: parts.collect(),
        };
    }
    let even_odd = name == "gear";
    let ((width, height), parts) = drawing(name);
    let parts = parts.iter().filter_map(|(d, stroke)| {
        Some(Part {
            path: path(d)?,
            fill: PartFill::Current,
            stroke: *stroke,
            even_odd,
        })
    });
    Icon {
        width,
        height,
        parts: parts.collect(),
    }
}

/// The lines of one 120 x 120 tile of the wallpaper.
pub fn wallpaper() -> Vec<Path> {
    [
        "M19 30a9 9 0 1 0 18 0a9 9 0 1 0-18 0z",
        "M28 14v-6M28 52v-6M12 30H6M50 30h-6M17 19l-4-4M43 45l-4-4M17 41l-4 4M43 15l-4 4",
        "M86 112V80M86 80c-8-8-20-6-24-2M86 80c8-8 20-6 24-2M86 80c-4-10-14-14-20-12M86 80c4-10 14-14 20-12",
    ]
    .into_iter()
    .filter_map(path)
    .collect()
}

/// The numbers of an SVG path, which may stand without anything between them.
struct Numbers<'a> {
    text: &'a [u8],
    at: usize,
}

impl Numbers<'_> {
    fn skip(&mut self) {
        while self
            .text
            .get(self.at)
            .is_some_and(|c| c.is_ascii_whitespace() || *c == b',')
        {
            self.at += 1;
        }
    }

    fn command(&mut self) -> Option<u8> {
        self.skip();
        let c = *self.text.get(self.at)?;
        c.is_ascii_alphabetic().then(|| {
            self.at += 1;
            c
        })
    }

    fn number(&mut self) -> Option<f32> {
        self.skip();
        let start = self.at;
        let mut dot = false;
        while let Some(&c) = self.text.get(self.at) {
            match c {
                b'-' | b'+' if self.at == start => {}
                b'.' if !dot => dot = true,
                b'0'..=b'9' => {}
                _ => break,
            }
            self.at += 1;
        }
        std::str::from_utf8(&self.text[start..self.at])
            .ok()?
            .parse()
            .ok()
    }

    /// An arc's flag: one digit, often with the next number right behind it.
    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let c = *self.text.get(self.at)?;
        self.at += 1;
        match c {
            b'0' => Some(false),
            b'1' => Some(true),
            _ => None,
        }
    }

    fn more(&mut self) -> bool {
        self.skip();
        self.text
            .get(self.at)
            .is_some_and(|c| !c.is_ascii_alphabetic())
    }
}

/// Reads an SVG path (M L H V C S A Z, either case); nothing when it can't.
pub fn path(d: &str) -> Option<Path> {
    let mut n = Numbers {
        text: d.as_bytes(),
        at: 0,
    };
    let mut out = PathBuilder::new();
    let (mut x, mut y, mut x0, mut y0) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    // the last curve's second control point, for S
    let mut hand: Option<(f32, f32)> = None;
    while let Some(c) = n.command() {
        let mut c = c;
        if c.eq_ignore_ascii_case(&b'z') {
            out.close();
            (x, y) = (x0, y0);
            hand = None;
            continue;
        }
        loop {
            let (bx, by) = if c.is_ascii_lowercase() {
                (x, y)
            } else {
                (0.0, 0.0)
            };
            let mut next = None;
            match c.to_ascii_uppercase() {
                b'M' => {
                    (x, y) = (bx + n.number()?, by + n.number()?);
                    (x0, y0) = (x, y);
                    out.move_to(x, y);
                    // more points after a move are lines
                    c = if c == b'm' { b'l' } else { b'L' };
                }
                b'L' => {
                    (x, y) = (bx + n.number()?, by + n.number()?);
                    out.line_to(x, y);
                }
                b'H' => {
                    x = bx + n.number()?;
                    out.line_to(x, y);
                }
                b'V' => {
                    y = by + n.number()?;
                    out.line_to(x, y);
                }
                b'C' | b'S' => {
                    let (x1, y1) = if c.eq_ignore_ascii_case(&b'c') {
                        (bx + n.number()?, by + n.number()?)
                    } else {
                        hand.map_or((x, y), |(hx, hy)| (2.0 * x - hx, 2.0 * y - hy))
                    };
                    let (x2, y2) = (bx + n.number()?, by + n.number()?);
                    (x, y) = (bx + n.number()?, by + n.number()?);
                    out.cubic_to(x1, y1, x2, y2, x, y);
                    next = Some((x2, y2));
                }
                b'A' => {
                    let (rx, ry, _turn) = (n.number()?, n.number()?, n.number()?);
                    let (large, sweep) = (n.flag()?, n.flag()?);
                    let to = (bx + n.number()?, by + n.number()?);
                    arc(&mut out, (x, y), to, rx.max(ry), large, sweep);
                    (x, y) = to;
                }
                _ => return None,
            }
            hand = next;
            if !n.more() {
                break;
            }
        }
    }
    n.skip();
    if n.at < n.text.len() {
        return None;
    }
    out.finish()
}

/// A circle's arc as curves (every arc in the page's icons is a circle's).
fn arc(out: &mut PathBuilder, from: (f32, f32), to: (f32, f32), r: f32, large: bool, sweep: bool) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let half = dx.hypot(dy) / 2.0;
    if half < 1e-6 || r <= 0.0 {
        out.line_to(to.0, to.1);
        return;
    }
    let r = r.max(half);
    let up = (r * r - half * half).max(0.0).sqrt();
    let side = if large == sweep { -1.0 } else { 1.0 };
    let (cx, cy) = (
        from.0 + dx / 2.0 - side * up * dy / (2.0 * half),
        from.1 + dy / 2.0 + side * up * dx / (2.0 * half),
    );
    let start = (from.1 - cy).atan2(from.0 - cx);
    let mut turn = (to.1 - cy).atan2(to.0 - cx) - start;
    let full = std::f32::consts::TAU;
    if sweep && turn < 0.0 {
        turn += full;
    } else if !sweep && turn > 0.0 {
        turn -= full;
    }
    let steps = (turn.abs() / std::f32::consts::FRAC_PI_2 - 1e-3)
        .ceil()
        .max(1.0);
    let step = turn / steps;
    let k = 4.0 / 3.0 * (step / 4.0).tan() * r;
    let mut a = start;
    for i in 1..=steps as u32 {
        let b = start + step * i as f32;
        let (x1, y1) = (cx + r * a.cos(), cy + r * a.sin());
        let (x2, y2) = if i == steps as u32 {
            to
        } else {
            (cx + r * b.cos(), cy + r * b.sin())
        };
        out.cubic_to(
            x1 - k * a.sin(),
            y1 + k * a.cos(),
            x2 + k * b.sin(),
            y2 - k * b.cos(),
            x2,
            y2,
        );
        a = b;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 20] = [
        "logo", "car", "boat", "plane", "heli", "bike", "pin", "store", "mail", "info", "key",
        "receipt", "wrench", "tracker", "chev", "check", "gear", "dot", "ruler", "palm",
    ];

    #[test]
    fn every_icon_reads_and_stays_in_its_box() {
        for name in NAMES {
            let icon = icon(name);
            assert!(!icon.parts.is_empty(), "{name}");
            for part in &icon.parts {
                let b = part.path.bounds();
                assert!(b.left() > -1.0 && b.top() > -1.0, "{name}: {b:?}");
                assert!(
                    b.right() < icon.width + 1.0 && b.bottom() < icon.height + 1.0,
                    "{name}: {b:?}"
                );
            }
        }
        for name in NAMES.iter().skip(1) {
            assert_eq!(
                icon(name).parts.len(),
                drawing(name).1.len(),
                "{name}: a path that doesn't read"
            );
        }
        assert!(icon("gear").parts[0].even_odd);
        assert!(!icon("check").parts[0].even_odd);
        assert_eq!(wallpaper().len(), 3);
    }

    #[test]
    fn an_arc_goes_round_its_circle() {
        let b = path("M1 16a15 15 0 1 0 30 0a15 15 0 1 0-30 0z")
            .unwrap()
            .compute_tight_bounds()
            .unwrap();
        for (got, want) in [
            (b.left(), 1.0),
            (b.top(), 1.0),
            (b.right(), 31.0),
            (b.bottom(), 31.0),
        ] {
            assert!((got - want).abs() < 0.05, "{b:?}");
        }
    }

    #[test]
    fn a_path_that_makes_no_sense_is_nothing() {
        for d in ["", "M1", "M1 2q3 4 5 6", "M1 2l3 x"] {
            assert!(path(d).is_none(), "{d}");
        }
    }
}
