// Everything that was gradients and pseudo-elements in the Lumen CSS theme: window glow, active menu
// item highlight, hero background, app logo, daily chart, the bar under a tile, window buttons
use crate::{Msg, col};
use iced::mouse;
use iced::widget::canvas::{self, Cache, Frame, Geometry, LineDash, Path, Stroke, Text, gradient::Linear};
use iced::{Color, Font, Point, Rectangle, Renderer, Size, Theme, Vector, alignment};

fn fill(f: &mut Frame, x: f32, y: f32, w: f32, h: f32, c: Color) {
    f.fill_rectangle(Point::new(x, y), Size::new(w, h), c);
}

/// radial-gradient(rx ry at cx cy, color, transparent stop): rings with low opacity
fn radial(f: &mut Frame, center: Point, rx: f32, ry: f32, c: Color, alpha: f32, stop: f32) {
    let n = 40;
    let per = 1.0 - (1.0 - alpha).powf(1.0 / n as f32);
    f.with_save(|f| {
        f.translate(Vector::new(center.x, center.y));
        f.scale_nonuniform(Vector::new(rx / ry, 1.0));
        for i in 0..n {
            let k = 1.0 - i as f32 / n as f32;
            f.fill(&Path::circle(Point::ORIGIN, ry * stop * k), Color { a: per, ..c });
        }
    });
}

/// Glow from the top-right corner of a card of width w with corner radius r, clipped to the card.
/// canvas can't clip to a rounded rect, so each layer is a quarter ellipse whose corner outside the
/// rounding is cut along the same arc (otherwise the glow sticks out past the corner as a square).
fn corner_glow(f: &mut Frame, w: f32, r: f32, rx: f32, ry: f32, c: Color, alpha: f32, stop: f32) {
    let n = 40;
    let per = 1.0 - (1.0 - alpha).powf(1.0 / n as f32);
    // a point inside the card: if it falls into the corner past the rounding, move it onto the arc
    let inside = |p: Point| {
        let (cx, cy) = (w - r, r);
        if p.x > cx && p.y < cy {
            let (dx, dy) = (p.x - cx, p.y - cy);
            let d = (dx * dx + dy * dy).sqrt();
            if d > r {
                return Point::new(cx + dx / d * r, cy + dy / d * r);
            }
        }
        p
    };
    for i in 0..n {
        let k = 1.0 - i as f32 / n as f32;
        let (ax, ay) = (rx * stop * k, ry * stop * k);
        let layer = Path::new(|p| {
        // ellipse arc from the top edge to the right one, through the inside of the card
            let steps = 24;
            for s in 0..=steps {
                let t = s as f32 / steps as f32 * std::f32::consts::FRAC_PI_2;
                let pt = inside(Point::new(w - ax * t.cos(), ay * t.sin()));
                if s == 0 { p.move_to(pt) } else { p.line_to(pt) }
            }
        // back along the right edge, around the corner rounding and along the top edge
            for s in 0..=12 {
                let t = s as f32 / 12.0 * std::f32::consts::FRAC_PI_2;
                p.line_to(inside(Point::new(w - r + r * t.cos(), r - r * t.sin())));
            }
            p.close();
        });
        f.fill(&layer, Color { a: per, ..c });
    }
}

/// Accent strip on the left, like border-left on a rounded card: follows the corner arcs and fades out
fn left_stripe(f: &mut Frame, h: f32, r: f32, width: f32, c: Color) {
    let path = Path::new(|p| {
        let steps = 12;
        let quarter = std::f32::consts::FRAC_PI_2;
    // outer edge is the corner arc, inner one an ellipse with horizontal radius r - width
        p.move_to(Point::new(r, 0.0));
        for s in 1..=steps {
            let t = s as f32 / steps as f32 * quarter;
            p.line_to(Point::new(r - r * t.sin(), r - r * t.cos()));
        }
        p.line_to(Point::new(0.0, h - r));
        for s in 1..=steps {
            let t = s as f32 / steps as f32 * quarter;
            p.line_to(Point::new(r - r * t.cos(), h - r + r * t.sin()));
        }
        for s in 1..=steps {
            let t = s as f32 / steps as f32 * quarter;
            p.line_to(Point::new(r - (r - width) * t.sin(), h - r + r * t.cos()));
        }
        p.line_to(Point::new(width, r));
        for s in 1..=steps {
            let t = s as f32 / steps as f32 * quarter;
            p.line_to(Point::new(r - (r - width) * t.cos(), r - r * t.sin()));
        }
        p.close();
    });
    f.fill(&path, c);
}

pub fn grad_stops(l: Linear, a: f32) -> Linear {
    l.add_stop(0.0, Color { a, ..col(0xb8adff) }).add_stop(0.55, Color { a, ..col(0x8f7dff) }).add_stop(1.0, Color { a, ..col(0x7462f5) })
}

/// Window background: dark, with a purple glow top right and a teal one bottom left
pub struct Backdrop<'a>(pub &'a Cache);
impl canvas::Program<Msg> for Backdrop<'_> {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        vec![self.0.draw(r, b.size(), |f| {
            fill(f, 0.0, 0.0, b.width, b.height, col(crate::BG));
            radial(f, Point::new(b.width, -0.1 * b.height), 900.0, 520.0, col(0x7c6cff), 0.13, 0.6);
            radial(f, Point::new(0.0, 1.1 * b.height), 700.0, 500.0, col(crate::TEAL), 0.05, 0.6);
        })]
    }
}

/// Active menu item highlight: slides between items, with a glowing strip on the left
pub struct SideInk {
    pub y: f32,
    pub h: f32,
    pub pad: f32,
}
impl canvas::Program<Msg> for SideInk {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(r, b.size());
        let acc = col(crate::ACC);
        let (x, w) = (self.pad, b.width - self.pad * 2.0);
        let rect = Path::rounded_rectangle(Point::new(x, self.y), Size::new(w, self.h), 10.0.into());
        let g = Linear::new(Point::new(x, 0.0), Point::new(x + w, 0.0)).add_stop(0.0, Color { a: 0.2, ..acc }).add_stop(1.0, Color { a: 0.06, ..acc });
        f.fill(&rect, g);
        f.stroke(&rect, Stroke::default().with_color(Color { a: 0.22, ..acc }).with_width(1.0));
        // strip at the menu edge with box-shadow 0 0 12px
        let (by, bh) = (self.y + 9.0, self.h - 18.0);
        for i in 1..=6 {
            let d = i as f32 * 1.8;
            let p = Path::rounded_rectangle(Point::new(-d, by - d), Size::new(3.0 + d * 2.0, bh + d * 2.0), (3.0 + d).into());
            f.fill(&p, Color { a: 0.07 - i as f32 * 0.01, ..acc });
        }
        let bar = Path::rounded_rectangle(Point::new(0.0, by), Size::new(3.0, bh), iced::border::Radius::default().top_right(3.0).bottom_right(3.0));
        f.fill(&bar, acc);
        vec![f.into_geometry()]
    }
}

/// App logo: a rounded square with a gradient and a dark diamond inside
pub struct Mark;
impl canvas::Program<Msg> for Mark {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(r, b.size());
        let s = b.width;
        let sq = Path::rounded_rectangle(Point::ORIGIN, Size::new(s, s), 9.0.into());
        f.fill(&sq, grad_stops(Linear::new(Point::ORIGIN, Point::new(s, s)), 1.0));
        f.fill_rectangle(Point::new(6.0, 0.5), Size::new(s - 12.0, 1.0), Color::from_rgba(1.0, 1.0, 1.0, 0.35));
        let c = s / 2.0;
        let d = (s - 18.0) / 2.0 * std::f32::consts::SQRT_2;
        let diamond = Path::new(|p| {
            p.move_to(Point::new(c, c - d));
            p.line_to(Point::new(c + d, c));
            p.line_to(Point::new(c, c + d));
            p.line_to(Point::new(c - d, c));
            p.close();
        });
        f.fill(&diamond, col(crate::BG));
        vec![f.into_geometry()]
    }
}

/// Hero background: card, purple glow in the top-right corner, accent strip on the left
pub struct HeroBg {
    pub glow: f32,
    pub alpha: f32,
}
impl canvas::Program<Msg> for HeroBg {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(r, b.size());
        let (w, h) = (b.width, b.height);
        let a = self.alpha;
        let card = Path::rounded_rectangle(Point::ORIGIN, b.size(), 14.0.into());
        f.fill(&card, Color { a, ..col(crate::PANEL) });
        let top = Linear::new(Point::ORIGIN, Point::new(0.0, h)).add_stop(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.03 * a)).add_stop(1.0, Color::TRANSPARENT);
        f.fill(&card, top);
        corner_glow(&mut f, w, 14.0, 520.0, 260.0, col(crate::ACC), 0.22 * self.glow * a, 0.65);
        left_stripe(&mut f, h, 14.0, 3.0, Color { a, ..col(crate::ACC) });
        let border = Path::rounded_rectangle(Point::new(0.5, 0.5), Size::new(w - 1.0, h - 1.0), 13.5.into());
        f.stroke(&border, Stroke::default().with_color(Color { a, ..col(crate::LINE) }).with_width(1.0));
        vec![f.into_geometry()]
    }
}

/// Hours per day over 2 weeks: bars grow one after another, today in the accent color, brighter under the cursor
pub struct Days<'a> {
    pub hours: &'a [f32; 14],
    pub labels: &'a [&'static str; 14],
    pub grow: [f32; 14],
}
impl canvas::Program<Msg> for Days<'_> {
    type State = Option<usize>;
    fn update(&self, st: &mut Option<usize>, ev: &iced::Event, b: Rectangle, cur: mouse::Cursor) -> Option<canvas::Action<Msg>> {
        if let iced::Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft) = ev {
            let slot = (b.width - 34.0) / 14.0;
            let now = cur.position_in(b).filter(|p| p.x < b.width - 34.0).map(|p| ((p.x / slot) as usize).min(13));
            if now != *st {
                *st = now;
                return Some(canvas::Action::request_redraw());
            }
        }
        None
    }
    fn draw(&self, st: &Option<usize>, r: &Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(r, b.size());
        let label_h = 20.0;
        let ch = b.height - label_h;
        let cw = b.width - 34.0;
        let top = self.hours.iter().cloned().fold(1.0f32, f32::max).ceil();
        let mono = crate::MONO;
        let dim = col(crate::DIM);
        for h in [0.0, (top / 2.0).round(), top] {
            let y = ch - h / top * (ch - 6.0);
            if h > 0.0 {
                let p = Path::line(Point::new(0.0, y), Point::new(cw, y));
                f.stroke(&p, Stroke { line_dash: LineDash { segments: &[3.0, 3.0], offset: 0 }, ..Stroke::default().with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.07)).with_width(1.0) });
            }
            f.fill_text(Text {
                    content: t!("{h} h", h),
                position: Point::new(b.width, y),
                color: dim,
                size: 10.0.into(),
                font: mono,
                align_x: alignment::Horizontal::Right.into(),
                align_y: alignment::Vertical::Center,
                ..Text::default()
            });
        }
        fill(&mut f, 0.0, ch, cw, 1.0, col(crate::LINE));
        let slot = cw / 14.0;
        let bw = (slot - 8.0).min(34.0);
        for (i, h) in self.hours.iter().enumerate() {
            let today = i == 13;
            let x = i as f32 * slot + (slot - bw) / 2.0;
            let bh = h / top * (ch - 6.0) * self.grow[i];
            let base = if today { col(crate::ACC) } else { col(crate::TEAL) };
            let hot = *st == Some(i);
            let lift = |c: Color| if hot { Color { r: (c.r * 1.2).min(1.0), g: (c.g * 1.2).min(1.0), b: (c.b * 1.2).min(1.0), ..c } } else { c };
            if bh > 0.5 {
                if today {
                    for k in 1..=5 {
                        let d = k as f32 * 2.0;
                        let p = Path::rounded_rectangle(Point::new(x - d, ch - bh - d), Size::new(bw + d * 2.0, bh + d), (4.0 + d).into());
                        f.fill(&p, Color { a: 0.035, ..base });
                    }
                }
                let g = Linear::new(Point::new(0.0, ch), Point::new(0.0, ch - bh))
                    .add_stop(0.0, lift(Color { a: 0.35, ..base }))
                    .add_stop(1.0, lift(base));
                let p = Path::rounded_rectangle(Point::new(x, ch - bh), Size::new(bw, bh), iced::border::Radius::default().top(4.0));
                f.fill(&p, g);
            }
            f.fill_text(Text {
                content: self.labels[i].to_string(),
                position: Point::new(i as f32 * slot + slot / 2.0, b.height - 4.0),
                color: if today { col(crate::ACC) } else { dim },
                size: 10.5.into(),
                font: mono,
                align_x: alignment::Horizontal::Center.into(),
                align_y: alignment::Vertical::Bottom,
                ..Text::default()
            });
            if hot {
            let t = if *h > 0.0 { t!("{h} h", h = format!("{h:.1}")) } else { "—".into() };
                f.fill_text(Text {
                    content: t,
                    position: Point::new(i as f32 * slot + slot / 2.0, (ch - bh - 6.0).max(10.0)),
                    color: Color::WHITE,
                    size: 11.0.into(),
                    font: mono,
                    align_x: alignment::Horizontal::Center.into(),
                    align_y: alignment::Vertical::Bottom,
                    ..Text::default()
                });
            }
        }
        vec![f.into_geometry()]
    }
}

/// Bar at the bottom of a tile: on hover it grows from 34 px to full width and turns teal
pub struct Underline(pub f32);
impl canvas::Program<Msg> for Underline {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(r, b.size());
        let w = 34.0 + (b.width - 34.0) * self.0;
        let p = Path::rounded_rectangle(Point::ORIGIN, Size::new(w, b.height), (b.height / 2.0).into());
        f.fill(&p, crate::mix(col(crate::LINE_HI), col(crate::TEAL), self.0));
        vec![f.into_geometry()]
    }
}

/// Minimize / maximize / close icons
#[derive(Clone, Copy)]
pub enum Glyph {
    Min,
    Max,
    Close,
}
pub struct WinGlyph(pub Glyph, pub Color);
impl canvas::Program<Msg> for WinGlyph {
    type State = ();
    fn draw(&self, _: &(), r: &Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(r, b.size());
        let c = Point::new(b.width / 2.0, b.height / 2.0);
        let s = Stroke::default().with_color(self.1).with_width(1.3);
        let k = 5.5;
        match self.0 {
            Glyph::Min => f.stroke(&Path::line(Point::new(c.x - k, c.y), Point::new(c.x + k, c.y)), s),
            Glyph::Max => f.stroke(&Path::rounded_rectangle(Point::new(c.x - k + 0.5, c.y - k + 0.5), Size::new(k * 2.0 - 1.0, k * 2.0 - 1.0), 2.0.into()), s),
            Glyph::Close => {
                f.stroke(&Path::line(Point::new(c.x - k, c.y - k), Point::new(c.x + k, c.y + k)), s);
                f.stroke(&Path::line(Point::new(c.x + k, c.y - k), Point::new(c.x - k, c.y + k)), s);
            }
        }
        vec![f.into_geometry()]
    }
}

#[allow(dead_code)]
pub fn font_unused(_: Font) {}
