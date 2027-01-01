//! Draws the page: a list of shapes, texts and icons in CSS pixels, painted at 2x into an RGBA picture.

use std::collections::HashMap;
use std::rc::Rc;

use ab_glyph::{Font, FontRef, GlyphId, Outline, OutlineCurve, Point as GlyphPoint, PxScale};
use tiny_skia::{
    Color as SkColor, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, Pixmap,
    Point, RadialGradient, SpreadMode, Stroke, StrokeDash, Transform,
};

use super::icons;
use super::pictures::{Picture, Pictures};

/// The page's size in CSS pixels, as upstream's page has it; the picture is twice that.
pub const PAGE_W: f32 = 345.0;
pub const PAGE_H: f32 = 603.0;
pub const SCALE: f32 = 2.0;
pub const PIXEL_W: u32 = 690;
pub const PIXEL_H: u32 = 1206;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub u8, pub u8, pub u8, pub f32);

impl Color {
    pub const fn hex(rgb: u32) -> Self {
        Self((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 1.0)
    }

    pub const fn alpha(self, a: f32) -> Self {
        Self(self.0, self.1, self.2, a)
    }

    fn sk(self) -> SkColor {
        let a = (self.3.clamp(0.0, 1.0) * 255.0).round() as u8;
        SkColor::from_rgba8(self.0, self.1, self.2, a)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// The rectangle `by` smaller on every side (bigger when negative).
    pub fn inset(self, by: f32) -> Self {
        Self::new(
            self.x + by,
            self.y + by,
            (self.w - by * 2.0).max(0.0),
            (self.h - by * 2.0).max(0.0),
        )
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn center(self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Regular,
    Semibold,
    Bold,
    Serif,
    SerifBold,
    SerifItalic,
    /// Chinese, for the letters the others haven't got: never a style's own face.
    Han,
    HanBold,
}

impl Face {
    const ALL: [Self; 8] = [
        Self::Regular,
        Self::Semibold,
        Self::Bold,
        Self::Serif,
        Self::SerifBold,
        Self::SerifItalic,
        Self::Han,
        Self::HanBold,
    ];

    fn data(self) -> &'static [u8] {
        match self {
            Self::Regular => include_bytes!("../fonts/selawk.ttf"),
            Self::Semibold => include_bytes!("../fonts/selawksb.ttf"),
            Self::Bold => include_bytes!("../fonts/selawkb.ttf"),
            Self::Serif => include_bytes!("../fonts/Gelasio-Regular-subset.ttf"),
            Self::SerifBold => include_bytes!("../fonts/Gelasio-Bold-subset.ttf"),
            Self::SerifItalic => include_bytes!("../fonts/Gelasio-Italic-subset.ttf"),
            Self::Han => include_bytes!("../fonts/NotoSansSC-Regular-subset.otf"),
            Self::HanBold => include_bytes!("../fonts/NotoSansSC-Bold-subset.otf"),
        }
    }

    /// Where a letter this face hasn't got may be.
    fn instead(self) -> Self {
        match self {
            Self::Semibold | Self::Bold | Self::SerifBold | Self::HanBold => Self::HanBold,
            Self::Regular | Self::Serif | Self::SerifItalic | Self::Han => Self::Han,
        }
    }

    /// How far the font goes above and below the baseline, in ems, as the faces upstream's page asks for do
    /// (Segoe UI and Georgia; ours have their widths).
    fn metrics(self) -> (f32, f32) {
        match self {
            Self::Regular | Self::Semibold | Self::Bold | Self::Han | Self::HanBold => {
                (1.079, 0.251)
            }
            Self::Serif | Self::SerifBold | Self::SerifItalic => (0.917, 0.219),
        }
    }
}

/// How a text looks. `line` is the line's height in CSS pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub face: Face,
    pub size: f32,
    pub line: f32,
    pub spacing: f32,
    pub color: Color,
}

impl TextStyle {
    /// Line height 1.3, the page's own.
    pub fn new(face: Face, size: f32, color: Color) -> Self {
        Self {
            face,
            size,
            line: size * 1.3,
            spacing: 0.0,
            color,
        }
    }

    pub fn line(self, line: f32) -> Self {
        Self { line, ..self }
    }

    /// Letter spacing in ems.
    pub fn spacing(self, em: f32) -> Self {
        Self {
            spacing: em * self.size,
            ..self
        }
    }

    pub fn color(self, color: Color) -> Self {
        Self { color, ..self }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    None,
    Solid(Color),
    /// CSS angle in degrees (180: top to bottom), and the stops.
    Linear(f32, Vec<(f32, Color)>),
    /// Centre and radius in page pixels, and the stops.
    Radial(f32, f32, f32, Vec<(f32, Color)>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub width: f32,
    pub color: Color,
    pub dashed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// A rectangle with rounded corners (top left, top right, bottom right, bottom left); the border is inside it.
    Box {
        rect: Rect,
        radii: [f32; 4],
        fill: Fill,
        border: Option<Border>,
    },
    /// A soft shadow of a rounded rectangle.
    Shadow {
        rect: Rect,
        radius: f32,
        blur: f32,
        color: Color,
        clip: Option<Rect>,
    },
    /// One line of text from `x`, on `baseline`.
    Text {
        x: f32,
        baseline: f32,
        text: Rc<str>,
        style: TextStyle,
    },
    Icon {
        name: &'static str,
        rect: Rect,
        color: Color,
        flip: bool,
    },
    /// Marv, round.
    Marv { rect: Rect },
    /// Over what stands in for it.
    Picture {
        which: Picture,
        rect: Rect,
        radii: [f32; 4],
    },
    /// The painted lines of a lot: thin leaning stripes.
    Stripes { rect: Rect, color: Color },
    /// Marv's stamp: a framed word, turned 12 degrees to the left around its middle.
    Stamp {
        rect: Rect,
        text: Rc<str>,
        style: TextStyle,
    },
}

impl Op {
    /// Moves it sideways.
    pub fn shift(&mut self, by: f32) {
        match self {
            Self::Box { rect, fill, .. } => {
                rect.x += by;
                if let Fill::Radial(x, ..) = fill {
                    *x += by;
                }
            }
            Self::Shadow { rect, clip, .. } => {
                rect.x += by;
                if let Some(clip) = clip {
                    clip.x += by;
                }
            }
            Self::Text { x, .. } => *x += by,
            Self::Icon { rect, .. }
            | Self::Marv { rect }
            | Self::Picture { rect, .. }
            | Self::Stripes { rect, .. }
            | Self::Stamp { rect, .. } => rect.x += by,
        }
    }

    /// The rows it can touch, a little too many rather than too few.
    fn rows(&self) -> (f32, f32) {
        match self {
            Self::Box { rect, .. }
            | Self::Icon { rect, .. }
            | Self::Marv { rect }
            | Self::Picture { rect, .. }
            | Self::Stripes { rect, .. } => (rect.y - 2.0, rect.bottom() + 2.0),
            Self::Shadow { rect, blur, .. } => (rect.y - blur - 1.0, rect.bottom() + blur + 1.0),
            Self::Text {
                baseline, style, ..
            } => (baseline - style.size * 1.3, baseline + style.size * 0.5),
            Self::Stamp { rect, .. } => (rect.y - rect.w, rect.bottom() + rect.w),
        }
    }
}

struct GlyphBits {
    left: i32,
    top: i32,
    width: u32,
    cover: Vec<u8>,
}

/// The fonts, with the glyphs drawn so far.
pub struct Fonts {
    faces: Vec<FontRef<'static>>,
    glyphs: HashMap<(Face, u32, GlyphId, u8), Option<Rc<GlyphBits>>>,
}

impl Default for Fonts {
    fn default() -> Self {
        Self::new()
    }
}

/// Drawn glyphs kept at most; past it they start over (the page uses a few hundred).
const MAX_GLYPHS: usize = 4096;

impl Fonts {
    pub fn new() -> Self {
        let faces = Face::ALL
            .iter()
            .map(|f| FontRef::try_from_slice(f.data()).expect("the mod's own fonts are valid"))
            .collect();
        Self {
            faces,
            glyphs: HashMap::new(),
        }
    }

    fn face(&self, face: Face) -> &FontRef<'static> {
        &self.faces[face as usize]
    }

    /// The letter, and the face it's in.
    fn glyph(&self, face: Face, c: char) -> (Face, GlyphId) {
        let font = self.face(face);
        let id = font.glyph_id(c);
        if id.0 != 0 {
            return (face, id);
        }
        let id = self.face(face.instead()).glyph_id(c);
        if id.0 != 0 {
            return (face.instead(), id);
        }
        // The fonts have no minus sign: the en dash looks the same.
        let instead = match c {
            '\u{2212}' | '\u{2010}' | '\u{2011}' => '\u{2013}',
            '\u{202f}' | '\u{2009}' | '\u{a0}' => ' ',
            _ => '?',
        };
        (face, font.glyph_id(instead))
    }

    /// Can every style show this letter?
    pub fn has(&self, c: char) -> bool {
        Face::ALL[..6].iter().all(|f| {
            [*f, f.instead()]
                .iter()
                .any(|f| self.face(*f).glyph_id(c).0 != 0)
        })
    }

    /// How far a letter moves the pen in this style.
    fn step(&self, style: &TextStyle, c: char) -> f32 {
        let (face, id) = self.glyph(style.face, c);
        self.advance(face, style.size, id) + style.spacing
    }

    /// Pixels an em is for ab_glyph, which scales by the font's height.
    fn scale(&self, face: Face, size: f32) -> PxScale {
        let font = self.face(face);
        PxScale::from(size * font.height_unscaled() / font.units_per_em().unwrap_or(2048.0))
    }

    fn advance(&self, face: Face, size: f32, id: GlyphId) -> f32 {
        let font = self.face(face);
        font.h_advance_unscaled(id) * size / font.units_per_em().unwrap_or(2048.0)
    }

    pub fn width(&self, text: &str, style: &TextStyle) -> f32 {
        text.chars().map(|c| self.step(style, c)).sum()
    }

    /// `text` cut with "…" to fit `width`, as CSS's ellipsis does.
    pub fn ellipsis(&self, text: &str, style: &TextStyle, width: f32) -> String {
        if self.width(text, style) <= width + 0.01 {
            return text.to_owned();
        }
        let dots = self.width("…", style);
        let mut used = 0.0;
        let mut out = String::new();
        for c in text.chars() {
            used += self.step(style, c);
            if used + dots > width {
                break;
            }
            out.push(c);
        }
        out.push('…');
        out
    }

    /// Breaks text with parts in their own faces into lines of at most `width`. White space counts as one space, and
    /// a word longer than a line is broken anywhere. Chinese has no spaces: it's broken between letters.
    pub fn wrap(&self, parts: &[(&str, TextStyle)], width: f32) -> Vec<Line> {
        let mut letters: Vec<(char, usize)> = Vec::new();
        for (i, (text, _)) in parts.iter().enumerate() {
            for c in text.chars() {
                if c.is_whitespace() && c != '\u{a0}' {
                    if letters.last().is_some_and(|l| l.0 != ' ') {
                        letters.push((' ', i));
                    }
                } else {
                    letters.push((c, i));
                }
            }
        }
        while letters.last().is_some_and(|l| l.0 == ' ') {
            letters.pop();
        }
        let wide = |l: &(char, usize)| self.step(&parts[l.1].1, l.0);
        let mut lines = Vec::new();
        let (mut start, mut at, mut used) = (0, 0, 0.0);
        // the last place to break at: where the line ends, and where the next one starts
        let mut place: Option<(usize, usize)> = None;
        while at < letters.len() {
            let w = wide(&letters[at]);
            if at > start && breaks(letters[at - 1].0, letters[at].0) {
                place = Some((at, at));
            }
            if letters[at].0 == ' ' {
                place = Some((at, at + 1));
            } else if used + w > width + 0.01 && at > start {
                let (end, next) = place.unwrap_or((at, at));
                lines.push(self.line(&letters[start..end], parts));
                start = next;
                at = next;
                used = 0.0;
                place = None;
                continue;
            }
            used += w;
            at += 1;
        }
        if start < letters.len() {
            lines.push(self.line(&letters[start..], parts));
        }
        lines
    }

    fn line(&self, letters: &[(char, usize)], parts: &[(&str, TextStyle)]) -> Line {
        let mut runs: Vec<(String, TextStyle, f32)> = Vec::new();
        let mut last = usize::MAX;
        for &(c, part) in letters {
            if part != last {
                runs.push((String::new(), parts[part].1, 0.0));
                last = part;
            }
            if let Some(run) = runs.last_mut() {
                run.0.push(c);
            }
        }
        for run in &mut runs {
            run.2 = self.width(&run.0, &run.1);
        }
        Line {
            width: runs.iter().map(|r| r.2).sum(),
            runs,
        }
    }

    fn bits(&mut self, face: Face, px: f32, id: GlyphId, sub: u8) -> Option<Rc<GlyphBits>> {
        if self.glyphs.len() > MAX_GLYPHS {
            self.glyphs.clear();
        }
        let key = (face, px.to_bits(), id, sub);
        if let Some(found) = self.glyphs.get(&key) {
            return found.clone();
        }
        let glyph = id.with_scale_and_position(
            self.scale(face, px),
            ab_glyph::point(f32::from(sub) / 4.0, 0.0),
        );
        let made = self.face(face).outline_glyph(glyph).map(|outlined| {
            let b = outlined.px_bounds();
            let (width, height) = (b.width().ceil() as u32, b.height().ceil() as u32);
            let mut cover = vec![0; (width * height) as usize];
            outlined.draw(|x, y, c| {
                if let Some(at) = cover.get_mut((y * width + x) as usize) {
                    *at = (c.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            });
            Rc::new(GlyphBits {
                left: b.min.x as i32,
                top: b.min.y as i32,
                width,
                cover,
            })
        });
        self.glyphs.insert(key, made.clone());
        made
    }
}

/// A Chinese letter or its punctuation.
fn han(c: char) -> bool {
    matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}')
}

/// May a line end between these two, without a space? A line never starts with a comma or ends with an opening bracket.
fn breaks(before: char, after: char) -> bool {
    (han(before) || han(after))
        && before != ' '
        && !"（《〈「『【〔“‘([$".contains(before)
        && !"、。，．！？：；）》〉」』】〕”’…—·%)],.!?:;".contains(after)
}

/// One line of wrapped text: runs with their style and width.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub width: f32,
    pub runs: Vec<(String, TextStyle, f32)>,
}

/// Where a line's baseline is, from the top of its line box.
pub fn baseline(style: &TextStyle) -> f32 {
    let (up, down) = style.face.metrics();
    (style.line - (up + down) * style.size) / 2.0 + up * style.size
}

/// The picture being drawn, and what it takes from page to page.
pub struct Canvas {
    pub fonts: Fonts,
    icons: HashMap<&'static str, Rc<icons::Icon>>,
    marv: Option<Pixmap>,
    pictures: Option<Pictures>,
    wall: Pixmap,
    pixels: Pixmap,
}

impl Canvas {
    /// `marv`: Marv's picture as a PNG; a plain circle stands in for it when it can't be read.
    pub fn new(marv: Option<&[u8]>) -> Self {
        Self {
            fonts: Fonts::new(),
            icons: HashMap::new(),
            marv: marv.and_then(|png| Pixmap::decode_png(png).ok()),
            pictures: None,
            wall: wallpaper(),
            pixels: Pixmap::new(PIXEL_W, PIXEL_H).expect("a size above zero"),
        }
    }

    /// With the pictures of lots and vehicles; without them there are only drawings.
    pub fn with_pictures(mut self, pictures: Pictures) -> Self {
        self.pictures = Some(pictures);
        self
    }

    /// The app was opened: pictures that didn't come are tried again.
    pub fn opened(&mut self) {
        if let Some(pictures) = &mut self.pictures {
            pictures.ask_again();
        }
    }

    /// Is there a picture that wasn't there when the app was last drawn?
    pub fn arrived(&mut self) -> bool {
        self.pictures.as_mut().is_some_and(Pictures::arrived)
    }

    /// RGBA, 8 bits each, row by row. Every pixel is opaque.
    pub fn pixels(&self) -> &[u8] {
        self.pixels.data()
    }

    pub fn png(&self) -> Vec<u8> {
        self.pixels.encode_png().unwrap_or_default()
    }

    /// The wallpaper, which moves with the page.
    pub fn background(&mut self, scroll: f32) {
        if let Some(pictures) = &mut self.pictures {
            pictures.next();
        }
        let side = self.wall.width() as usize;
        let shift = (scroll * SCALE).round() as i64;
        let from = self.wall.data();
        for (y, row) in self
            .pixels
            .data_mut()
            .as_chunks_mut::<{ PIXEL_W as usize * 4 }>()
            .0
            .iter_mut()
            .enumerate()
        {
            let y = (y as i64 + shift).rem_euclid(side as i64) as usize;
            let line = &from[y * side * 4..(y + 1) * side * 4];
            for part in row.chunks_mut(line.len()) {
                part.copy_from_slice(&line[..part.len()]);
            }
        }
    }

    /// Paints `ops`, moved down by `dy`.
    pub fn paint(&mut self, ops: &[Op], dy: f32) {
        for op in ops {
            let (top, bottom) = op.rows();
            if bottom + dy < 0.0 || top + dy > PAGE_H {
                continue;
            }
            match op {
                Op::Box {
                    rect,
                    radii,
                    fill,
                    border,
                } => self.rounded(*rect, *radii, fill, border.as_ref(), dy),
                Op::Shadow {
                    rect,
                    radius,
                    blur,
                    color,
                    clip,
                } => {
                    self.shadow(*rect, *radius, *blur, *color, *clip, dy);
                }
                Op::Text {
                    x,
                    baseline,
                    text,
                    style,
                } => self.text(*x, baseline + dy, text, style),
                Op::Icon {
                    name,
                    rect,
                    color,
                    flip,
                } => self.icon(name, *rect, *color, *flip, dy),
                Op::Marv { rect } => self.marv(*rect, dy),
                Op::Picture { which, rect, radii } => self.picture(which, *rect, *radii, dy),
                Op::Stripes { rect, color } => self.stripes(*rect, *color, dy),
                Op::Stamp { rect, text, style } => self.stamp(*rect, text, style, dy),
            }
        }
    }

    fn rounded(
        &mut self,
        rect: Rect,
        radii: [f32; 4],
        fill: &Fill,
        border: Option<&Border>,
        dy: f32,
    ) {
        let at = Transform::from_translate(0.0, dy).post_scale(SCALE, SCALE);
        let shader = match fill {
            Fill::None => None,
            Fill::Solid(c) => Some(tiny_skia::Shader::SolidColor(c.sk())),
            Fill::Linear(angle, stops) => linear(rect, *angle, stops),
            Fill::Radial(x, y, r, stops) => RadialGradient::new(
                Point::from_xy(*x, *y),
                0.0,
                Point::from_xy(*x, *y),
                *r,
                gradient_stops(stops),
                SpreadMode::Pad,
                Transform::identity(),
            ),
        };
        if let (Some(shader), Some(path)) = (shader, rounded_path(rect, radii)) {
            let paint = Paint {
                shader,
                ..Paint::default()
            };
            self.pixels
                .fill_path(&path, &paint, FillRule::Winding, at, None);
        }
        if let Some(b) = border
            && b.color.3 > 0.0
            && let Some(path) = rounded_path(
                rect.inset(b.width / 2.0),
                radii.map(|r| (r - b.width / 2.0).max(0.0)),
            )
        {
            let mut paint = Paint::default();
            paint.set_color(b.color.sk());
            let dash = b
                .dashed
                .then(|| StrokeDash::new(vec![b.width * 3.0, b.width * 2.0], 0.0))
                .flatten();
            let stroke = Stroke {
                width: b.width,
                dash,
                ..Stroke::default()
            };
            self.pixels.stroke_path(&path, &paint, &stroke, at, None);
        }
    }

    fn shadow(
        &mut self,
        rect: Rect,
        radius: f32,
        blur: f32,
        color: Color,
        clip: Option<Rect>,
        dy: f32,
    ) {
        let area = rect.inset(-blur);
        let area = clip.map_or(area, |c| {
            let (x, y) = (area.x.max(c.x), area.y.max(c.y));
            Rect::new(
                x,
                y,
                area.right().min(c.right()) - x,
                area.bottom().min(c.bottom()) - y,
            )
        });
        let (cx, cy) = rect.center();
        let radius = radius.min(rect.w / 2.0).min(rect.h / 2.0);
        self.each(area, dy, |x, y| {
            // the distance to the rounded rectangle's edge, below zero inside
            let qx = (x - cx).abs() - rect.w / 2.0 + radius;
            let qy = (y - cy).abs() - rect.h / 2.0 + radius;
            let out = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius;
            let t = (0.5 - out / (blur * 2.0)).clamp(0.0, 1.0);
            (color, color.3 * t * t * (3.0 - 2.0 * t))
        });
    }

    fn stripes(&mut self, rect: Rect, color: Color, dy: f32) {
        // repeating-linear-gradient(100deg, transparent 0 46px, color 46px 49px)
        let (sin, cos) = 100f32.to_radians().sin_cos();
        let (cx, cy) = rect.center();
        let half = (rect.w * sin.abs() + rect.h * cos.abs()) / 2.0;
        self.each(rect, dy, |x, y| {
            let t = ((x - cx) * sin - (y - cy) * cos + half).rem_euclid(49.0);
            // how much of the half CSS pixel is on the line
            let cover = ((t - 46.0) * SCALE + 0.5).clamp(0.0, 1.0)
                * ((49.0 - t) * SCALE + 0.5).clamp(0.0, 1.0);
            (color, color.3 * cover)
        });
    }

    /// Blends a colour over every pixel of `area`; `f` gets the pixel's middle in page pixels.
    fn each(&mut self, area: Rect, dy: f32, f: impl Fn(f32, f32) -> (Color, f32)) {
        let x0 = (area.x * SCALE).floor().max(0.0) as u32;
        let x1 = ((area.right() * SCALE).ceil().max(0.0) as u32).min(PIXEL_W);
        let y0 = ((area.y + dy) * SCALE).floor().max(0.0) as u32;
        let y1 = (((area.bottom() + dy) * SCALE).ceil().max(0.0) as u32).min(PIXEL_H);
        let data = self.pixels.data_mut();
        for py in y0..y1 {
            for px in x0..x1 {
                let (color, a) = f((px as f32 + 0.5) / SCALE, (py as f32 + 0.5) / SCALE - dy);
                if a > 0.0 {
                    let at = ((py * PIXEL_W + px) * 4) as usize;
                    blend(&mut data[at..at + 4], color, a);
                }
            }
        }
    }

    fn text(&mut self, x: f32, baseline: f32, text: &str, style: &TextStyle) {
        let px = style.size * SCALE;
        let row = (baseline * SCALE).round() as i32;
        let mut pen = x * SCALE;
        for c in text.chars() {
            let (face, id) = self.fonts.glyph(style.face, c);
            let quarter = (pen * 4.0).round() as i32;
            let (whole, sub) = (quarter.div_euclid(4), quarter.rem_euclid(4) as u8);
            if let Some(bits) = self.fonts.bits(face, px, id, sub) {
                self.glyph(&bits, whole, row, style.color);
            }
            pen += self.fonts.advance(face, px, id) + style.spacing * SCALE;
        }
    }

    fn glyph(&mut self, bits: &GlyphBits, x: i32, y: i32, color: Color) {
        if bits.width == 0 {
            return;
        }
        let data = self.pixels.data_mut();
        for (row, line) in bits.cover.chunks_exact(bits.width as usize).enumerate() {
            let py = y + bits.top + row as i32;
            if !(0..PIXEL_H as i32).contains(&py) {
                continue;
            }
            for (col, &cover) in line.iter().enumerate() {
                let px = x + bits.left + col as i32;
                if cover == 0 || !(0..PIXEL_W as i32).contains(&px) {
                    continue;
                }
                let at = (py as usize * PIXEL_W as usize + px as usize) * 4;
                blend(
                    &mut data[at..at + 4],
                    color,
                    color.3 * f32::from(cover) / 255.0,
                );
            }
        }
    }

    fn icon(&mut self, name: &'static str, rect: Rect, color: Color, flip: bool, dy: f32) {
        let icon = Rc::clone(
            self.icons
                .entry(name)
                .or_insert_with(|| Rc::new(icons::icon(name))),
        );
        // as an SVG keeps its shape: the whole drawing, centred
        let scale = (rect.w / icon.width).min(rect.h / icon.height);
        let (cx, cy) = rect.center();
        let at = Transform::from_translate(-icon.width / 2.0, -icon.height / 2.0)
            .post_scale(if flip { -scale } else { scale }, scale)
            .post_translate(cx, cy + dy)
            .post_scale(SCALE, SCALE);
        for part in &icon.parts {
            let mut paint = Paint::default();
            match &part.fill {
                icons::PartFill::Current => paint.set_color(color.sk()),
                icons::PartFill::Solid(c) => paint.set_color(c.sk()),
                icons::PartFill::Sunset => {
                    let r = part.path.bounds();
                    let stops = [
                        (0.0, Color::hex(0xFFD36A)),
                        (0.55, Color::hex(0xF47B20)),
                        (1.0, Color::hex(0xE0457B)),
                    ];
                    if let Some(s) = linear(
                        Rect::new(r.x(), r.y(), r.width(), r.height()),
                        180.0,
                        &stops,
                    ) {
                        paint.shader = s;
                    }
                }
            }
            match part.stroke {
                None => {
                    let rule = if part.even_odd {
                        FillRule::EvenOdd
                    } else {
                        FillRule::Winding
                    };
                    self.pixels.fill_path(&part.path, &paint, rule, at, None);
                }
                Some(width) => {
                    let stroke = Stroke {
                        width,
                        line_cap: tiny_skia::LineCap::Round,
                        line_join: tiny_skia::LineJoin::Round,
                        ..Stroke::default()
                    };
                    self.pixels
                        .stroke_path(&part.path, &paint, &stroke, at, None);
                }
            }
        }
    }

    fn marv(&mut self, rect: Rect, dy: f32) {
        let r = rect.w / 2.0;
        let at = Transform::from_translate(0.0, dy).post_scale(SCALE, SCALE);
        let Some(path) = rounded_path(rect, [r; 4]) else {
            return;
        };
        let mut paint = Paint::default();
        paint.set_color(Color::hex(0x2A2650).sk());
        if let Some(marv) = &self.marv {
            let side = rect.w / marv.width() as f32;
            paint.shader = tiny_skia::Pattern::new(
                marv.as_ref(),
                SpreadMode::Pad,
                tiny_skia::FilterQuality::Bicubic,
                1.0,
                Transform::from_scale(side, side).post_translate(rect.x, rect.y),
            );
        }
        self.pixels
            .fill_path(&path, &paint, FillRule::Winding, at, None);
    }

    fn picture(&mut self, which: &Picture, rect: Rect, radii: [f32; 4], dy: f32) {
        let size = |side: f32| (side * SCALE).round() as u32;
        let found = self
            .pictures
            .as_mut()
            .and_then(|all| all.get(which, size(rect.w), size(rect.h)));
        let (Some(picture), Some(path)) = (found, rounded_path(rect, radii)) else {
            return;
        };
        let paint = Paint {
            shader: tiny_skia::Pattern::new(
                picture.as_ref(),
                SpreadMode::Pad,
                tiny_skia::FilterQuality::Bilinear,
                1.0,
                Transform::from_scale(
                    rect.w / picture.width() as f32,
                    rect.h / picture.height() as f32,
                )
                .post_translate(rect.x, rect.y),
            ),
            ..Paint::default()
        };
        let at = Transform::from_translate(0.0, dy).post_scale(SCALE, SCALE);
        self.pixels
            .fill_path(&path, &paint, FillRule::Winding, at, None);
    }

    fn stamp(&mut self, rect: Rect, text: &str, style: &TextStyle, dy: f32) {
        let (cx, cy) = rect.center();
        let turned = Transform::from_translate(-cx, -cy)
            .post_concat(Transform::from_rotate(-12.0))
            .post_translate(cx, cy + dy)
            .post_scale(SCALE, SCALE);
        let mut paint = Paint::default();
        paint.set_color(style.color.sk());
        if let Some(frame) = rounded_path(rect.inset(1.5), [4.5; 4]) {
            let stroke = Stroke {
                width: 3.0,
                ..Stroke::default()
            };
            self.pixels
                .stroke_path(&frame, &paint, &stroke, turned, None);
        }
        let mut x = rect.x + 13.0;
        let y = rect.y + 5.0 + baseline(style);
        for c in text.chars() {
            let (face, id) = self.fonts.glyph(style.face, c);
            let font = self.fonts.face(face);
            let unit = style.size / font.units_per_em().unwrap_or(2048.0);
            if let Some(path) = font.outline(id).and_then(|o| outline_path(&o, x, y, unit)) {
                self.pixels
                    .fill_path(&path, &paint, FillRule::Winding, turned, None);
            }
            x += self.fonts.advance(face, style.size, id) + style.spacing;
        }
    }
}

fn blend(px: &mut [u8], color: Color, a: f32) {
    let a = a.clamp(0.0, 1.0);
    for (to, from) in px.iter_mut().zip([color.0, color.1, color.2, 255]) {
        *to = (f32::from(*to) + (f32::from(from) - f32::from(*to)) * a).round() as u8;
    }
}

fn gradient_stops(stops: &[(f32, Color)]) -> Vec<GradientStop> {
    stops
        .iter()
        .map(|(at, c)| GradientStop::new(*at, c.sk()))
        .collect()
}

fn linear(rect: Rect, angle: f32, stops: &[(f32, Color)]) -> Option<tiny_skia::Shader<'static>> {
    let (sin, cos) = angle.to_radians().sin_cos();
    let half = (rect.w * sin.abs() + rect.h * cos.abs()) / 2.0;
    let (cx, cy) = rect.center();
    LinearGradient::new(
        Point::from_xy(cx - sin * half, cy + cos * half),
        Point::from_xy(cx + sin * half, cy - cos * half),
        gradient_stops(stops),
        SpreadMode::Pad,
        Transform::identity(),
    )
}

/// How far a quarter circle's control points are from its ends.
const ROUND: f32 = 0.552_284_8;

fn rounded_path(r: Rect, radii: [f32; 4]) -> Option<Path> {
    let most = (r.w / 2.0).min(r.h / 2.0);
    let [tl, tr, br, bl] = radii.map(|v| v.min(most));
    let (l, t, right, b) = (r.x, r.y, r.right(), r.bottom());
    let mut p = PathBuilder::new();
    p.move_to(l + tl, t);
    p.line_to(right - tr, t);
    if tr > 0.0 {
        p.cubic_to(
            right - tr * (1.0 - ROUND),
            t,
            right,
            t + tr * (1.0 - ROUND),
            right,
            t + tr,
        );
    }
    p.line_to(right, b - br);
    if br > 0.0 {
        p.cubic_to(
            right,
            b - br * (1.0 - ROUND),
            right - br * (1.0 - ROUND),
            b,
            right - br,
            b,
        );
    }
    p.line_to(l + bl, b);
    if bl > 0.0 {
        p.cubic_to(
            l + bl * (1.0 - ROUND),
            b,
            l,
            b - bl * (1.0 - ROUND),
            l,
            b - bl,
        );
    }
    p.line_to(l, t + tl);
    if tl > 0.0 {
        p.cubic_to(
            l,
            t + tl * (1.0 - ROUND),
            l + tl * (1.0 - ROUND),
            t,
            l + tl,
            t,
        );
    }
    p.close();
    p.finish()
}

fn outline_path(outline: &Outline, x: f32, y: f32, unit: f32) -> Option<Path> {
    let at = |p: &GlyphPoint| (x + p.x * unit, y - p.y * unit);
    let mut path = PathBuilder::new();
    let mut end = None;
    for curve in &outline.curves {
        let (from, to) = match curve {
            OutlineCurve::Line(a, b)
            | OutlineCurve::Quad(a, _, b)
            | OutlineCurve::Cubic(a, _, _, b) => (at(a), at(b)),
        };
        if end != Some(from) {
            path.move_to(from.0, from.1);
        }
        match curve {
            OutlineCurve::Line(..) => path.line_to(to.0, to.1),
            OutlineCurve::Quad(_, c, _) => path.quad_to(at(c).0, at(c).1, to.0, to.1),
            OutlineCurve::Cubic(_, c, d, _) => {
                path.cubic_to(at(c).0, at(c).1, at(d).0, at(d).1, to.0, to.1)
            }
        }
        end = Some(to);
    }
    path.finish()
}

/// One tile of the wallpaper: faint suns and palms on the page's colour.
fn wallpaper() -> Pixmap {
    let mut tile = Pixmap::new(240, 240).expect("a size above zero");
    tile.fill(Color::hex(0xE8E6E2).sk());
    let mut paint = Paint::default();
    paint.set_color(SkColor::from_rgba8(0, 0, 0, 9));
    let stroke = Stroke {
        width: 2.0,
        ..Stroke::default()
    };
    for path in icons::wallpaper() {
        tile.stroke_path(
            &path,
            &paint,
            &stroke,
            Transform::from_scale(SCALE, SCALE),
            None,
        );
    }
    tile
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str, width: f32) -> Vec<String> {
        let style = TextStyle::new(Face::Regular, 10.0, Color::hex(0));
        let lines = Fonts::new().wrap(&[(text, style)], width);
        assert!(lines.iter().all(|l| l.width <= width + 0.01), "{lines:?}");
        lines
            .iter()
            .map(|l| l.runs.iter().map(|r| r.0.as_str()).collect())
            .collect()
    }

    #[test]
    fn chinese_breaks_between_letters() {
        // ten wide each
        assert_eq!(
            lines("你的车已经停好了", 35.0),
            ["你的车", "已经停", "好了"]
        );
        // no line starts with a comma or ends with an opening bracket
        assert_eq!(lines("你的车，停好了", 35.0), ["你的", "车，停", "好了"]);
        assert_eq!(lines("停车（两个）", 35.0), ["停车", "（两", "个）"]);
        // a name or a price stays whole, and a space at a break goes
        assert_eq!(lines("登记 Cheetah", 45.0), ["登记", "Cheetah"]);
        assert_eq!(lines("费用是$500元", 45.0), ["费用是", "$500元"]);
    }

    #[test]
    fn words_break_at_spaces() {
        assert_eq!(lines("a car, parked", 34.0), ["a car,", "parked"]);
    }
}
