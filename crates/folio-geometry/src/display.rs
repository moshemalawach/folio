use std::fmt::Write as _;
use std::sync::OnceLock;

use ab_glyph::{Font, FontArc, OutlineCurve, PxScale, ScaleFont};
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, StrokeDash, Transform,
};

use crate::eval::*;
use crate::types::*;

const FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/Carlito-Regular.ttf");

fn font() -> &'static FontArc {
    static FONT: OnceLock<FontArc> = OnceLock::new();
    FONT.get_or_init(|| FontArc::try_from_slice(FONT_BYTES).expect("embedded Carlito font"))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projection {
    pub width: f64,
    pub height: f64,
    pub center: Point,
    pub px_per_unit: f64,
}

impl Projection {
    pub fn from_view(
        view: &View,
        width: f64,
        height: f64,
        auto_bounds: Option<(f64, f64, f64, f64)>,
    ) -> Self {
        let width = width.max(1.0);
        let height = height.max(1.0);
        match view.mode {
            ViewMode::Fixed => Self {
                width,
                height,
                center: Point::new(view.center[0], view.center[1]),
                px_per_unit: view.px_per_unit(),
            },
            ViewMode::Fit => {
                let fit = view.fit.unwrap_or_else(|| {
                    let bounds = auto_bounds.unwrap_or((-5.0, 5.0, -4.0, 4.0));
                    [bounds.0, bounds.1, bounds.2, bounds.3]
                });
                let [x_min, x_max, y_min, y_max] = fit;
                let dx = (x_max - x_min).max(1e-6);
                let dy = (y_max - y_min).max(1e-6);
                let scale = (width / dx).min(height / dy);
                Self {
                    width,
                    height,
                    center: Point::new((x_min + x_max) / 2.0, (y_min + y_max) / 2.0),
                    px_per_unit: scale,
                }
            }
        }
    }

    pub fn world_to_screen(&self, point: Point) -> (f64, f64) {
        (
            self.width / 2.0 + (point.x - self.center.x) * self.px_per_unit,
            self.height / 2.0 - (point.y - self.center.y) * self.px_per_unit,
        )
    }

    pub fn screen_to_world(&self, x: f64, y: f64) -> Point {
        Point::new(
            self.center.x + (x - self.width / 2.0) / self.px_per_unit,
            self.center.y - (y - self.height / 2.0) / self.px_per_unit,
        )
    }

    pub fn visible_world_bounds(&self) -> (f64, f64, f64, f64) {
        let min = self.screen_to_world(0.0, self.height);
        let max = self.screen_to_world(self.width, 0.0);
        (min.x, max.x, min.y, max.y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAnchor {
    Start,
    Middle,
    End,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrokeStyle {
    pub color: [u8; 3],
    pub width: f64,
    pub pattern: LinePattern,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LabelSpec {
    pub at: (f64, f64),
    pub text: String,
    pub size: f64,
    pub color: [u8; 3],
    pub anchor: TextAnchor,
    pub bold: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DrawCommand {
    Polyline {
        id: ObjectId,
        points: Vec<(f64, f64)>,
        stroke: Option<StrokeStyle>,
        fill: Option<[u8; 3]>,
        closed: bool,
    },
    Circle {
        id: ObjectId,
        center: (f64, f64),
        radius: f64,
        stroke: Option<StrokeStyle>,
        fill: Option<[u8; 3]>,
    },
    Arc {
        id: ObjectId,
        center: (f64, f64),
        radius: f64,
        start_angle: f64,
        sweep: f64,
        stroke: Option<StrokeStyle>,
        fill: Option<[u8; 3]>,
    },
    Point {
        id: ObjectId,
        at: (f64, f64),
        radius: f64,
        color: [u8; 3],
        shape: PointShape,
    },
    Label {
        id: ObjectId,
        label: LabelSpec,
    },
    Region {
        id: ObjectId,
        points: Vec<(f64, f64)>,
        color: [u8; 3],
        alpha: u8,
    },
    Slider {
        id: ObjectId,
        rect: (f64, f64, f64, f64),
        min: f64,
        max: f64,
        value: f64,
        label: String,
        color: [u8; 3],
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum HotspotKind {
    Point,
    Curve,
    Slider {
        rect: (f64, f64, f64, f64),
        min: f64,
        max: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hotspot {
    pub id: ObjectId,
    pub kind: HotspotKind,
    pub x: f64,
    pub y: f64,
    pub radius: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccessibleNode {
    pub id: ObjectId,
    pub name: String,
    pub role: String,
    pub state: String,
    pub value: String,
    pub description: String,
    pub dependencies: Vec<ObjectId>,
    pub screen: Option<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DisplayList {
    pub width: f64,
    pub height: f64,
    pub center: Point,
    pub px_per_unit: f64,
    pub physical_scale: Option<f64>,
    pub commands: Vec<DrawCommand>,
    pub hotspots: Vec<Hotspot>,
    pub accessibility: Vec<AccessibleNode>,
}

fn format_float(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let mut text = format!("{value:.4}");
    while text.contains('.') && text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    if text == "-0" {
        text = "0".to_string();
    }
    text
}

fn format2(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let mut text = format!("{value:.3}");
    while text.contains('.') && text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    if text == "-0" {
        text = "0".to_string();
    }
    text
}

fn hex_escape(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn color_hex(color: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2])
}

fn opacity_attr(alpha: f64) -> String {
    if alpha >= 0.999 {
        String::new()
    } else {
        format!(" fill-opacity=\"{}\"", format2(alpha))
    }
}

fn dash_attr(pattern: LinePattern) -> &'static str {
    match pattern {
        LinePattern::Solid => "",
        LinePattern::Dashed => " stroke-dasharray=\"7 5\"",
        LinePattern::Dotted => " stroke-dasharray=\"1.5 4\"",
        LinePattern::DashDot => " stroke-dasharray=\"9 4 2 4\"",
    }
}

fn stroke_attrs(style: &StrokeStyle) -> String {
    format!(
        "stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{}",
        color_hex(style.color),
        format2(style.width),
        dash_attr(style.pattern)
    )
}

pub fn nice_grid_step(px_per_unit: f64) -> f64 {
    let target = 42.0 / px_per_unit.max(1e-9);
    let exponent = target.log10().floor();
    let base = 10.0_f64.powf(exponent);
    let normalized = target / base;
    let factor = if normalized <= 1.5 {
        1.0
    } else if normalized <= 3.5 {
        2.0
    } else if normalized <= 7.5 {
        5.0
    } else {
        10.0
    };
    base * factor
}

fn clip_segment(
    a: (f64, f64),
    b: (f64, f64),
    width: f64,
    height: f64,
) -> Option<((f64, f64), (f64, f64))> {
    let (mut x0, mut y0) = a;
    let (x1, y1) = b;
    let dx = x1 - x0;
    let dy = y1 - y0;
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;
    let checks = [(-dx, x0), (dx, width - x0), (-dy, y0), (dy, height - y0)];
    for (p, q) in checks {
        if p.abs() <= 1e-12 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    x0 += t0 * dx;
    y0 += t0 * dy;
    let end = (x0 + (t1 - t0) * dx, y0 + (t1 - t0) * dy);
    Some(((x0, y0), end))
}

fn clip_infinite_line(
    projection: &Projection,
    a: Point,
    b: Point,
) -> Option<((f64, f64), (f64, f64))> {
    let p = projection.world_to_screen(a);
    let q = projection.world_to_screen(b);
    let dx = q.0 - p.0;
    let dy = q.1 - p.1;
    if dx.abs() + dy.abs() <= 1e-9 {
        return None;
    }
    let extent = (projection.width + projection.height) * 4.0 / (dx.abs().max(dy.abs()).max(1e-9));
    let far1 = (p.0 - dx * extent, p.1 - dy * extent);
    let far2 = (p.0 + dx * extent, p.1 + dy * extent);
    clip_segment(far1, far2, projection.width, projection.height)
}

fn clip_ray(
    projection: &Projection,
    origin: Point,
    through: Point,
) -> Option<((f64, f64), (f64, f64))> {
    let p = projection.world_to_screen(origin);
    let q = projection.world_to_screen(through);
    let dx = q.0 - p.0;
    let dy = q.1 - p.1;
    if dx.abs() + dy.abs() <= 1e-9 {
        return None;
    }
    let extent = (projection.width + projection.height) * 4.0 / (dx.abs().max(dy.abs()).max(1e-9));
    let far = (p.0 + dx * extent, p.1 + dy * extent);
    clip_segment(p, far, projection.width, projection.height)
}

fn screen_points(projection: &Projection, points: &[Point]) -> Vec<(f64, f64)> {
    points
        .iter()
        .map(|point| projection.world_to_screen(*point))
        .collect()
}

fn label_width(text: &str, size: f64) -> f64 {
    let scaled = font().as_scaled(PxScale::from(size as f32));
    text.chars()
        .map(|ch| scaled.h_advance(scaled.glyph_id(ch)) as f64)
        .sum()
}

fn label_baseline(spec: &LabelSpec) -> f64 {
    let scaled = font().as_scaled(PxScale::from(spec.size as f32));
    let ascent = scaled.ascent() as f64;
    let descent = scaled.descent() as f64;
    spec.at.1 + (ascent + descent) / 2.0
}

fn label_start_x(spec: &LabelSpec) -> f64 {
    let width = label_width(&spec.text, spec.size);
    match spec.anchor {
        TextAnchor::Start => spec.at.0,
        TextAnchor::Middle => spec.at.0 - width / 2.0,
        TextAnchor::End => spec.at.0 - width,
    }
}

fn text_outline_path(spec: &LabelSpec) -> String {
    let face = font();
    let scale = PxScale::from(spec.size as f32);
    let scaled = face.as_scaled(scale);
    let factor = scaled.scale_factor();
    let baseline = label_baseline(spec);
    let mut caret = label_start_x(spec);
    let mut path = String::new();
    for ch in spec.text.chars() {
        let id = scaled.glyph_id(ch);
        if let Some(outline) = face.outline(id) {
            for curve in &outline.curves {
                let map = |p: ab_glyph::Point| -> (f64, f64) {
                    (
                        caret + p.x as f64 * factor.horizontal as f64,
                        baseline - p.y as f64 * factor.vertical as f64,
                    )
                };
                match curve {
                    OutlineCurve::Line(p0, p1) => {
                        let a = map(*p0);
                        let b = map(*p1);
                        let _ = write!(
                            path,
                            "M{} {} L{} {} ",
                            format2(a.0),
                            format2(a.1),
                            format2(b.0),
                            format2(b.1)
                        );
                    }
                    OutlineCurve::Quad(p0, p1, p2) => {
                        let a = map(*p0);
                        let b = map(*p1);
                        let c = map(*p2);
                        let _ = write!(
                            path,
                            "M{} {} Q{} {} {} {} ",
                            format2(a.0),
                            format2(a.1),
                            format2(b.0),
                            format2(b.1),
                            format2(c.0),
                            format2(c.1)
                        );
                    }
                    OutlineCurve::Cubic(p0, p1, p2, p3) => {
                        let a = map(*p0);
                        let b = map(*p1);
                        let c = map(*p2);
                        let d = map(*p3);
                        let _ = write!(
                            path,
                            "M{} {} C{} {} {} {} {} {} ",
                            format2(a.0),
                            format2(a.1),
                            format2(b.0),
                            format2(b.1),
                            format2(c.0),
                            format2(c.1),
                            format2(d.0),
                            format2(d.1)
                        );
                    }
                }
            }
        }
        caret += scaled.h_advance(id) as f64;
    }
    path
}

pub fn measure_text(text: &str, size: f64) -> f64 {
    label_width(text, size)
}

impl DisplayList {
    pub fn to_svg(&self) -> String {
        let mut out = String::new();
        let (width_attr, height_attr, scale_attr) = match self.physical_scale {
            Some(_) => (
                format!("{:.6}cm", self.width / PX_PER_CM),
                format!("{:.6}cm", self.height / PX_PER_CM),
                "actual",
            ),
            None => (
                format!("{}px", format2(self.width)),
                format2(self.height) + "px",
                "fit",
            ),
        };
        let _ = write!(
            out,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width_attr}\" height=\"{height_attr}\" viewBox=\"0 0 {} {}\" data-scale=\"{scale_attr}\" data-px-per-cm=\"{}\">",
            format2(self.width),
            format2(self.height),
            format2(PX_PER_CM)
        );
        for command in &self.commands {
            match command {
                DrawCommand::Polyline {
                    id,
                    points,
                    stroke,
                    fill,
                    closed,
                } => {
                    if points.len() < 2 {
                        continue;
                    }
                    let mut d = String::new();
                    for (index, point) in points.iter().enumerate() {
                        let _ = write!(
                            d,
                            "{}{} {} ",
                            if index == 0 { "M" } else { "L" },
                            format2(point.0),
                            format2(point.1)
                        );
                    }
                    if *closed {
                        d.push('Z');
                    }
                    let fill_color = fill
                        .map(|color| format!("fill=\"{}\"", color_hex(color)))
                        .unwrap_or_else(|| "fill=\"none\"".to_string());
                    let stroke_attr = stroke
                        .as_ref()
                        .map(stroke_attrs)
                        .unwrap_or_else(|| "stroke=\"none\"".to_string());
                    let _ = write!(
                        out,
                        "<path data-id=\"{id}\" d=\"{}\" {fill_color} {stroke_attr}/>",
                        d.trim()
                    );
                }
                DrawCommand::Circle {
                    id,
                    center,
                    radius,
                    stroke,
                    fill,
                } => {
                    let fill_color = fill
                        .map(|color| format!("fill=\"{}\"", color_hex(color)))
                        .unwrap_or_else(|| "fill=\"none\"".to_string());
                    let stroke_attr = stroke
                        .as_ref()
                        .map(stroke_attrs)
                        .unwrap_or_else(|| "stroke=\"none\"".to_string());
                    let _ = write!(
                        out,
                        "<circle data-id=\"{id}\" cx=\"{}\" cy=\"{}\" r=\"{}\" {fill_color} {stroke_attr}/>",
                        format2(center.0),
                        format2(center.1),
                        format2(*radius)
                    );
                }
                DrawCommand::Arc {
                    id,
                    center,
                    radius,
                    start_angle,
                    sweep,
                    stroke,
                    fill,
                } => {
                    let steps = ((sweep.abs() * 64.0).ceil() as usize).clamp(8, 720);
                    let mut points = Vec::with_capacity(steps + 2);
                    points.push((center.0, center.1));
                    for step in 0..=steps {
                        let angle = start_angle + sweep * step as f64 / steps as f64;
                        points.push((
                            center.0 + radius * angle.cos(),
                            center.1 + radius * angle.sin(),
                        ));
                    }
                    let fill_color = fill
                        .map(|color| format!("fill=\"{}\"", color_hex(color)))
                        .unwrap_or_else(|| "fill=\"none\"".to_string());
                    let stroke_attr = stroke
                        .as_ref()
                        .map(stroke_attrs)
                        .unwrap_or_else(|| "stroke=\"none\"".to_string());
                    let mut d = String::new();
                    for (index, point) in points.iter().enumerate() {
                        let _ = write!(
                            d,
                            "{}{} {} ",
                            if index == 0 { "M" } else { "L" },
                            format2(point.0),
                            format2(point.1)
                        );
                    }
                    d.push('Z');
                    let _ = write!(
                        out,
                        "<path data-id=\"{id}\" d=\"{}\" {fill_color} {stroke_attr}/>",
                        d.trim()
                    );
                }
                DrawCommand::Point {
                    id,
                    at,
                    radius,
                    color,
                    shape,
                } => {
                    let fill = color_hex(*color);
                    let stroke_color = "#ffffff";
                    match shape {
                        PointShape::Circle => {
                            let _ = write!(
                                out,
                                "<circle data-id=\"{id}\" cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{fill}\" stroke=\"{stroke_color}\" stroke-width=\"1\"/>",
                                format2(at.0),
                                format2(at.1),
                                format2(*radius)
                            );
                        }
                        PointShape::Square => {
                            let _ = write!(
                                out,
                                "<rect data-id=\"{id}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{fill}\" stroke=\"{stroke_color}\" stroke-width=\"1\"/>",
                                format2(at.0 - radius),
                                format2(at.1 - radius),
                                format2(radius * 2.0),
                                format2(radius * 2.0)
                            );
                        }
                        PointShape::Cross => {
                            let r = radius;
                            let _ = write!(
                                out,
                                "<path data-id=\"{id}\" d=\"M{} {} L{} {} M{} {} L{} {}\" stroke=\"{fill}\" stroke-width=\"2\" fill=\"none\"/>",
                                format2(at.0 - r),
                                format2(at.1),
                                format2(at.0 + r),
                                format2(at.1),
                                format2(at.0),
                                format2(at.1 - r),
                                format2(at.0),
                                format2(at.1 + r)
                            );
                        }
                    }
                }
                DrawCommand::Label { id, label } => {
                    let path = text_outline_path(label);
                    let _ = write!(
                        out,
                        "<path data-id=\"{id}\" data-label=\"{}\" d=\"{}\" fill=\"{}\"{} />",
                        hex_escape(&label.text),
                        path.trim(),
                        color_hex(label.color),
                        if label.bold {
                            " stroke=\"currentColor\" stroke-width=\"0.3\""
                        } else {
                            ""
                        }
                    );
                }
                DrawCommand::Region {
                    id,
                    points,
                    color,
                    alpha,
                } => {
                    if points.len() < 3 {
                        continue;
                    }
                    let mut d = String::new();
                    for (index, point) in points.iter().enumerate() {
                        let _ = write!(
                            d,
                            "{}{} {} ",
                            if index == 0 { "M" } else { "L" },
                            format2(point.0),
                            format2(point.1)
                        );
                    }
                    d.push('Z');
                    let _ = write!(
                        out,
                        "<path data-id=\"{id}\" d=\"{}\" fill=\"{}\"{} />",
                        d.trim(),
                        color_hex(*color),
                        opacity_attr(*alpha as f64 / 255.0)
                    );
                }
                DrawCommand::Slider {
                    id,
                    rect,
                    min,
                    max,
                    value,
                    label,
                    color,
                } => {
                    let (x, y, width, height) = *rect;
                    let fraction = if max > min {
                        ((value - min) / (max - min)).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let mid = y + height / 2.0;
                    let knob_x = x + 8.0 + fraction * (width - 16.0).max(1.0);
                    let _ = write!(
                        out,
                        "<path data-id=\"{id}\" d=\"M{} {} L{} {}\" stroke=\"{}\" stroke-width=\"2\" fill=\"none\"/>",
                        format2(x + 8.0),
                        format2(mid),
                        format2(x + width - 8.0),
                        format2(mid),
                        color_hex(*color)
                    );
                    let _ = write!(
                        out,
                        "<circle data-id=\"{id}\" cx=\"{}\" cy=\"{}\" r=\"6\" fill=\"{}\" stroke=\"#ffffff\" stroke-width=\"1\"/>",
                        format2(knob_x),
                        format2(mid),
                        color_hex(*color)
                    );
                    let _ = write!(
                        out,
                        "<path data-id=\"{id}\" data-label=\"{}\" d=\"{}\" fill=\"{}\"/>",
                        hex_escape(label),
                        text_outline_path(&LabelSpec {
                            at: (x + 8.0, y - 2.0),
                            text: label.clone(),
                            size: 12.0,
                            color: [36, 36, 36],
                            anchor: TextAnchor::Start,
                            bold: false,
                        })
                        .trim(),
                        color_hex([36, 36, 36])
                    );
                }
            }
        }
        out.push_str("</svg>");
        out
    }

    pub fn to_png(&self, scale: f64) -> Vec<u8> {
        let scale = scale.clamp(0.25, 8.0);
        let width = (self.width * scale).ceil().max(1.0) as u32;
        let height = (self.height * scale).ceil().max(1.0) as u32;
        let mut pixmap = Pixmap::new(width, height).expect("valid pixmap");
        pixmap.fill(tiny_skia::Color::WHITE);
        for command in &self.commands {
            match command {
                DrawCommand::Region {
                    points,
                    color,
                    alpha,
                    ..
                } => {
                    let path = polygon_path(points, scale);
                    let paint = solid_paint(*color, *alpha as f32 / 255.0);
                    if let Some(path) = path {
                        pixmap.fill_path(
                            &path,
                            &paint,
                            FillRule::Winding,
                            Transform::identity(),
                            None,
                        );
                    }
                }
                DrawCommand::Polyline {
                    points,
                    stroke,
                    fill,
                    closed,
                    ..
                } => {
                    if let Some(fill_color) = fill {
                        if let Some(path) = polygon_path(points, scale) {
                            let paint = solid_paint(*fill_color, 0.55);
                            pixmap.fill_path(
                                &path,
                                &paint,
                                FillRule::Winding,
                                Transform::identity(),
                                None,
                            );
                        }
                    }
                    if let Some(style) = stroke {
                        if let Some(path) = polyline_path(points, *closed, scale) {
                            let paint = solid_paint(style.color, 1.0);
                            if let Some(stroke) = skia_stroke(style.width * scale, style.pattern) {
                                pixmap.stroke_path(
                                    &path,
                                    &paint,
                                    &stroke,
                                    Transform::identity(),
                                    None,
                                );
                            }
                        }
                    }
                }
                DrawCommand::Circle {
                    center,
                    radius,
                    stroke,
                    fill,
                    ..
                } => {
                    let path = circle_path((center.0 * scale, center.1 * scale), radius * scale);
                    if let Some(fill_color) = fill {
                        let paint = solid_paint(*fill_color, 0.55);
                        pixmap.fill_path(
                            &path,
                            &paint,
                            FillRule::Winding,
                            Transform::identity(),
                            None,
                        );
                    }
                    if let Some(style) = stroke {
                        let paint = solid_paint(style.color, 1.0);
                        if let Some(stroke) = skia_stroke(style.width * scale, style.pattern) {
                            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                        }
                    }
                }
                DrawCommand::Arc {
                    center,
                    radius,
                    start_angle,
                    sweep,
                    stroke,
                    fill,
                    ..
                } => {
                    let steps = ((sweep.abs() * 48.0).ceil() as usize).clamp(8, 512);
                    let mut points = Vec::with_capacity(steps + 2);
                    points.push((center.0, center.1));
                    for step in 0..=steps {
                        let angle = start_angle + sweep * step as f64 / steps as f64;
                        points.push((
                            center.0 + radius * angle.cos(),
                            center.1 + radius * angle.sin(),
                        ));
                    }
                    if let Some(fill_color) = fill {
                        if let Some(path) = polygon_path(&points, scale) {
                            let paint = solid_paint(*fill_color, 0.55);
                            pixmap.fill_path(
                                &path,
                                &paint,
                                FillRule::Winding,
                                Transform::identity(),
                                None,
                            );
                        }
                    }
                    if let Some(style) = stroke {
                        if let Some(path) = polygon_path(&points, scale) {
                            let paint = solid_paint(style.color, 1.0);
                            if let Some(stroke) = skia_stroke(style.width * scale, style.pattern) {
                                pixmap.stroke_path(
                                    &path,
                                    &paint,
                                    &stroke,
                                    Transform::identity(),
                                    None,
                                );
                            }
                        }
                    }
                }
                DrawCommand::Point {
                    at,
                    radius,
                    color,
                    shape,
                    ..
                } => match shape {
                    PointShape::Circle => {
                        let path = circle_path((at.0 * scale, at.1 * scale), radius * scale);
                        let paint = solid_paint(*color, 1.0);
                        pixmap.fill_path(
                            &path,
                            &paint,
                            FillRule::Winding,
                            Transform::identity(),
                            None,
                        );
                    }
                    _ => {
                        let mut points = vec![
                            (at.0 - radius, at.1 - radius),
                            (at.0 + radius, at.1 - radius),
                            (at.0 + radius, at.1 + radius),
                            (at.0 - radius, at.1 + radius),
                        ];
                        if matches!(shape, PointShape::Cross) {
                            points = vec![(at.0 - radius, at.1), (at.0 + radius, at.1)];
                        }
                        if let Some(path) = polyline_path(&points, false, scale) {
                            let paint = solid_paint(*color, 1.0);
                            if let Some(stroke) = skia_stroke(2.0 * scale, LinePattern::Solid) {
                                pixmap.stroke_path(
                                    &path,
                                    &paint,
                                    &stroke,
                                    Transform::identity(),
                                    None,
                                );
                            }
                        }
                    }
                },
                DrawCommand::Label { label, .. } => {
                    draw_label_png(&mut pixmap, label, scale);
                }
                DrawCommand::Slider {
                    rect,
                    min,
                    max,
                    value,
                    label,
                    color,
                    ..
                } => {
                    let (x, y, width, height) = *rect;
                    let fraction = if max > min {
                        ((value - min) / (max - min)).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let mid = y + height / 2.0;
                    let knob_x = x + 8.0 + fraction * (width - 16.0).max(1.0);
                    let points = vec![(x + 8.0, mid), (x + width - 8.0, mid)];
                    if let (Some(path), Some(stroke)) = (
                        polyline_path(&points, false, scale),
                        skia_stroke(2.0 * scale, LinePattern::Solid),
                    ) {
                        let paint = solid_paint(*color, 1.0);
                        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                    }
                    let path = circle_path((knob_x * scale, mid * scale), 6.0 * scale);
                    let paint = solid_paint(*color, 1.0);
                    pixmap.fill_path(
                        &path,
                        &paint,
                        FillRule::Winding,
                        Transform::identity(),
                        None,
                    );
                    draw_label_png(
                        &mut pixmap,
                        &LabelSpec {
                            at: (x + 8.0, y - 2.0),
                            text: label.clone(),
                            size: 12.0,
                            color: [36, 36, 36],
                            anchor: TextAnchor::Start,
                            bold: false,
                        },
                        scale,
                    );
                }
            }
        }
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("png header");
        writer.write_image_data(pixmap.data()).expect("png data");
        drop(writer);
        png
    }

    pub fn hit_test(&self, x: f64, y: f64, tolerance: f64) -> Option<Hit> {
        let mut best: Option<Hit> = None;
        for hotspot in &self.hotspots {
            if let HotspotKind::Slider { rect, .. } = hotspot.kind {
                if x >= rect.0 && x <= rect.0 + rect.2 && y >= rect.1 && y <= rect.1 + rect.3 {
                    return Some(Hit {
                        id: hotspot.id,
                        part: HitPart::Slider,
                        distance: 0.0,
                        screen: (x, y),
                        parameter: None,
                    });
                }
            }
        }
        let consider = |best: &mut Option<Hit>, hit: Hit| {
            if best.as_ref().is_none_or(|existing| {
                hit.distance < existing.distance
                    || (hit.distance == existing.distance
                        && matches!(hit.part, HitPart::Point)
                        && !matches!(existing.part, HitPart::Point))
            }) {
                *best = Some(hit);
            }
        };
        for hotspot in &self.hotspots {
            if matches!(hotspot.kind, HotspotKind::Point) {
                let distance = ((x - hotspot.x).powi(2) + (y - hotspot.y).powi(2)).sqrt();
                if distance <= hotspot.radius + tolerance {
                    consider(
                        &mut best,
                        Hit {
                            id: hotspot.id,
                            part: HitPart::Point,
                            distance: distance * 0.25,
                            screen: (hotspot.x, hotspot.y),
                            parameter: None,
                        },
                    );
                }
            }
        }
        for command in &self.commands {
            match command {
                DrawCommand::Point { id, at, radius, .. } => {
                    let distance = ((x - at.0).powi(2) + (y - at.1).powi(2)).sqrt();
                    if distance <= radius + tolerance {
                        consider(
                            &mut best,
                            Hit {
                                id: *id,
                                part: HitPart::Point,
                                distance: distance * 0.25,
                                screen: *at,
                                parameter: None,
                            },
                        );
                    }
                }
                DrawCommand::Polyline {
                    id, points, closed, ..
                } if *id != 0 && points.len() >= 2 => {
                    let count = if *closed {
                        points.len()
                    } else {
                        points.len() - 1
                    };
                    for index in 0..count {
                        let a = points[index];
                        let b = points[(index + 1) % points.len()];
                        let distance = point_segment_distance((x, y), a, b);
                        if distance <= tolerance {
                            consider(
                                &mut best,
                                Hit {
                                    id: *id,
                                    part: HitPart::Curve,
                                    distance,
                                    screen: nearest_point_on_segment((x, y), a, b),
                                    parameter: None,
                                },
                            );
                        }
                    }
                }
                DrawCommand::Circle {
                    id, center, radius, ..
                } if *id != 0 => {
                    let d = ((x - center.0).powi(2) + (y - center.1).powi(2)).sqrt();
                    let distance = (d - radius).abs();
                    if distance <= tolerance {
                        let scale = if d > 1e-9 { radius / d } else { 1.0 };
                        consider(
                            &mut best,
                            Hit {
                                id: *id,
                                part: HitPart::Curve,
                                distance,
                                screen: (
                                    center.0 + (x - center.0) * scale,
                                    center.1 + (y - center.1) * scale,
                                ),
                                parameter: None,
                            },
                        );
                    }
                }
                DrawCommand::Arc {
                    id,
                    center,
                    radius,
                    start_angle,
                    sweep,
                    ..
                } if *id != 0 => {
                    let steps = ((sweep.abs() * 32.0).ceil() as usize).clamp(8, 256);
                    let mut previous = None;
                    for step in 0..=steps {
                        let angle = start_angle + sweep * step as f64 / steps as f64;
                        let point = (
                            center.0 + radius * angle.cos(),
                            center.1 + radius * angle.sin(),
                        );
                        if let Some(last) = previous {
                            let distance = point_segment_distance((x, y), last, point);
                            if distance <= tolerance {
                                consider(
                                    &mut best,
                                    Hit {
                                        id: *id,
                                        part: HitPart::Curve,
                                        distance,
                                        screen: nearest_point_on_segment((x, y), last, point),
                                        parameter: None,
                                    },
                                );
                            }
                        }
                        previous = Some(point);
                    }
                }
                DrawCommand::Label { id, label } if *id != 0 => {
                    let width = label_width(&label.text, label.size);
                    let baseline = label_baseline(label);
                    let left = label_start_x(label);
                    let right = left + width;
                    let top = baseline - label.size;
                    let bottom = baseline + label.size * 0.3;
                    if x >= left - 4.0 && x <= right + 4.0 && y >= top - 4.0 && y <= bottom + 4.0 {
                        consider(
                            &mut best,
                            Hit {
                                id: *id,
                                part: HitPart::Label,
                                distance: 0.5,
                                screen: (x, y),
                                parameter: None,
                            },
                        );
                    }
                }
                _ => {}
            }
        }
        best
    }

    pub fn accessible_node(&self, id: ObjectId) -> Option<&AccessibleNode> {
        self.accessibility.iter().find(|node| node.id == id)
    }
}

fn point_segment_distance(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (nx, ny) = nearest_point_on_segment(p, a, b);
    ((p.0 - nx).powi(2) + (p.1 - ny).powi(2)).sqrt()
}

fn nearest_point_on_segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let n = dx * dx + dy * dy;
    if n <= 1e-12 {
        return a;
    }
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / n).clamp(0.0, 1.0);
    (a.0 + dx * t, a.1 + dy * t)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitPart {
    Point,
    Curve,
    Label,
    Slider,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub id: ObjectId,
    pub part: HitPart,
    pub distance: f64,
    pub screen: (f64, f64),
    pub parameter: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SnapKind {
    Point(ObjectId),
    Intersection {
        a: ObjectId,
        b: ObjectId,
        branch: u8,
    },
    Grid {
        step: f64,
    },
    Free,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Snap {
    pub world: Point,
    pub screen: (f64, f64),
    pub kind: SnapKind,
}

impl DisplayList {
    pub fn projection(&self) -> Projection {
        Projection {
            width: self.width,
            height: self.height,
            center: self.center,
            px_per_unit: self.px_per_unit,
        }
    }
}

fn solid_paint(color: [u8; 3], alpha: f32) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(
        color[0],
        color[1],
        color[2],
        (alpha.clamp(0.0, 1.0) * 255.0) as u8,
    );
    paint.anti_alias = true;
    paint
}

fn skia_stroke(width: f64, pattern: LinePattern) -> Option<Stroke> {
    let mut stroke = Stroke {
        width: width as f32,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    let dash = match pattern {
        LinePattern::Solid => None,
        LinePattern::Dashed => Some(vec![
            7.0 * (width / 2.0).max(0.5) as f32,
            5.0 * (width / 2.0).max(0.5) as f32,
        ]),
        LinePattern::Dotted => Some(vec![
            1.5 * (width / 2.0).max(0.5) as f32,
            4.0 * (width / 2.0).max(0.5) as f32,
        ]),
        LinePattern::DashDot => Some(vec![9.0, 4.0, 2.0, 4.0]),
    };
    stroke.dash = dash.and_then(|values| StrokeDash::new(values, 0.0));
    (stroke.width > 0.0).then_some(stroke)
}

fn polyline_path(points: &[(f64, f64)], closed: bool, scale: f64) -> Option<tiny_skia::Path> {
    if points.len() < 2 {
        return None;
    }
    let mut builder = PathBuilder::new();
    builder.move_to((points[0].0 * scale) as f32, (points[0].1 * scale) as f32);
    for point in &points[1..] {
        builder.line_to((point.0 * scale) as f32, (point.1 * scale) as f32);
    }
    if closed {
        builder.close();
    }
    builder.finish()
}

fn polygon_path(points: &[(f64, f64)], scale: f64) -> Option<tiny_skia::Path> {
    if points.len() < 3 {
        return None;
    }
    let mut builder = PathBuilder::new();
    builder.move_to((points[0].0 * scale) as f32, (points[0].1 * scale) as f32);
    for point in &points[1..] {
        builder.line_to((point.0 * scale) as f32, (point.1 * scale) as f32);
    }
    builder.close();
    builder.finish()
}

fn circle_path(center: (f64, f64), radius: f64) -> tiny_skia::Path {
    let mut builder = PathBuilder::new();
    builder.push_circle(center.0 as f32, center.1 as f32, radius as f32);
    builder.finish().expect("circle path")
}

fn draw_label_png(pixmap: &mut Pixmap, spec: &LabelSpec, scale: f64) {
    let face = font();
    let px_scale = spec.size * scale;
    let scaled = face.as_scaled(PxScale::from(px_scale as f32));
    let factor = scaled.scale_factor();
    let baseline = label_baseline(spec) * scale;
    let mut caret = label_start_x(spec) * scale;
    let mut builder = PathBuilder::new();
    for ch in spec.text.chars() {
        let id = scaled.glyph_id(ch);
        if let Some(outline) = face.outline(id) {
            for curve in &outline.curves {
                let map = |p: ab_glyph::Point| -> (f32, f32) {
                    (
                        (caret + p.x as f64 * factor.horizontal as f64) as f32,
                        (baseline - p.y as f64 * factor.vertical as f64) as f32,
                    )
                };
                match curve {
                    OutlineCurve::Line(p0, p1) => {
                        let a = map(*p0);
                        let b = map(*p1);
                        builder.move_to(a.0, a.1);
                        builder.line_to(b.0, b.1);
                    }
                    OutlineCurve::Quad(p0, p1, p2) => {
                        let a = map(*p0);
                        let b = map(*p1);
                        let c = map(*p2);
                        builder.move_to(a.0, a.1);
                        builder.quad_to(b.0, b.1, c.0, c.1);
                    }
                    OutlineCurve::Cubic(p0, p1, p2, p3) => {
                        let a = map(*p0);
                        let b = map(*p1);
                        let c = map(*p2);
                        let d = map(*p3);
                        builder.move_to(a.0, a.1);
                        builder.cubic_to(b.0, b.1, c.0, c.1, d.0, d.1);
                    }
                }
            }
        }
        caret += scaled.h_advance(id) as f64;
    }
    if let Some(path) = builder.finish() {
        let paint = solid_paint(spec.color, 1.0);
        pixmap.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

fn world_bounds_of_evaluation(evaluation: &Evaluation) -> Option<(f64, f64, f64, f64)> {
    let mut bounds = (
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    let mut add = |point: Point| {
        if point.is_finite() {
            bounds.0 = bounds.0.min(point.x);
            bounds.1 = bounds.1.max(point.x);
            bounds.2 = bounds.2.min(point.y);
            bounds.3 = bounds.3.max(point.y);
        }
    };
    for object in &evaluation.objects {
        if !object.state.is_valid() {
            continue;
        }
        match &object.value {
            Some(Value::Point(point)) => add(*point),
            Some(Value::Curve(curve)) => {
                if let Some((x0, x1, y0, y1)) = curve.bounds() {
                    add(Point::new(x0, y0));
                    add(Point::new(x1, y1));
                }
            }
            Some(Value::Region(Region { curve, .. })) => {
                if let Some((x0, x1, y0, y1)) = curve.bounds() {
                    add(Point::new(x0, y0));
                    add(Point::new(x1, y1));
                }
            }
            _ => {}
        }
    }
    if bounds.0.is_finite() {
        if bounds.1 - bounds.0 < 1e-6 {
            bounds.1 += 1.0;
        }
        if bounds.3 - bounds.2 < 1e-6 {
            bounds.3 += 1.0;
        }
        let pad_x = (bounds.1 - bounds.0) * 0.1;
        let pad_y = (bounds.3 - bounds.2) * 0.1;
        Some((
            bounds.0 - pad_x,
            bounds.1 + pad_x,
            bounds.2 - pad_y,
            bounds.3 + pad_y,
        ))
    } else {
        None
    }
}

impl Construction {
    pub fn projection(&self, width: f64, height: f64) -> Projection {
        let evaluation = self.evaluate();
        let bounds = world_bounds_of_evaluation(&evaluation);
        Projection::from_view(&self.view, width, height, bounds)
    }

    pub fn display_list(&self, width: f64, height: f64, decimal_comma: bool) -> DisplayList {
        let evaluation = self.evaluate();
        self.display_list_with(&evaluation, width, height, decimal_comma)
    }

    pub fn display_list_with(
        &self,
        evaluation: &Evaluation,
        width: f64,
        height: f64,
        decimal_comma: bool,
    ) -> DisplayList {
        crate::probe::record_display_list_build();
        let width = width.max(1.0);
        let height = height.max(1.0);
        let bounds = world_bounds_of_evaluation(evaluation);
        let projection = Projection::from_view(&self.view, width, height, bounds);
        let mut list = DisplayList {
            width,
            height,
            center: projection.center,
            px_per_unit: projection.px_per_unit,
            physical_scale: match self.view.mode {
                ViewMode::Fixed => Some(1.0),
                ViewMode::Fit => None,
            },
            commands: Vec::new(),
            hotspots: Vec::new(),
            accessibility: Vec::new(),
        };
        let mut scalar_index = 0usize;
        if self.view.show_grid {
            draw_grid(&mut list, &projection, &self.view);
        }
        if self.view.show_axes {
            draw_axes(&mut list, &projection, &self.view);
        }
        let mut slider_index = 0usize;
        let mut label_index = 0usize;
        for object in &evaluation.objects {
            let eval = object;
            let style = self
                .object(object.id)
                .map(|o| &o.style)
                .cloned()
                .unwrap_or_default();
            if eval.unsupported {
                let label = LabelSpec {
                    at: (14.0, 22.0 + label_index as f64 * 20.0),
                    text: format!("{} (unsupported)", eval.name),
                    size: 13.0,
                    color: [150, 90, 20],
                    anchor: TextAnchor::Start,
                    bold: false,
                };
                label_index += 1;
                list.commands
                    .push(DrawCommand::Label { id: eval.id, label });
                list.accessibility
                    .push(accessible_node(self, object, decimal_comma, None));
                continue;
            }
            if matches!(
                self.object(eval.id).map(|o| &o.definition),
                Some(Definition::Slider { .. })
            ) {
                if let Some(Value::Scalar(value)) = &eval.value {
                    if let Some(Definition::Slider { min, max, .. }) =
                        self.object(eval.id).map(|o| &o.definition)
                    {
                        let rect = (
                            16.0,
                            height - 24.0 - slider_index as f64 * 30.0,
                            150.0,
                            20.0,
                        );
                        let label_text = match &style.label {
                            Some(label) => label.clone(),
                            None => format!(
                                "{} = {}",
                                eval.name,
                                folio_expr::format_number(*value, decimal_comma)
                            ),
                        };
                        list.commands.push(DrawCommand::Slider {
                            id: eval.id,
                            rect,
                            min: *min,
                            max: *max,
                            value: *value,
                            label: label_text,
                            color: style.color,
                        });
                        list.hotspots.push(Hotspot {
                            id: eval.id,
                            kind: HotspotKind::Slider {
                                rect,
                                min: *min,
                                max: *max,
                            },
                            x: rect.0 + rect.2 / 2.0,
                            y: rect.1 + rect.3 / 2.0,
                            radius: 8.0,
                        });
                        slider_index += 1;
                        list.accessibility.push(accessible_node(
                            self,
                            object,
                            decimal_comma,
                            Some((rect.0, rect.1)),
                        ));
                        continue;
                    }
                }
            }
            if !style.visible {
                list.accessibility
                    .push(accessible_node(self, object, decimal_comma, None));
                continue;
            }
            if !eval.state.is_valid() {
                list.accessibility
                    .push(accessible_node(self, object, decimal_comma, None));
                continue;
            }
            let stroke_style = StrokeStyle {
                color: style.color,
                width: style.width,
                pattern: style.line_pattern,
            };
            let display_name = style.label.clone().unwrap_or_else(|| eval.name.clone());
            match &eval.value {
                Some(Value::Point(point)) => {
                    let screen = projection.world_to_screen(*point);
                    let radius = style.point_size.max(2.0);
                    list.commands.push(DrawCommand::Point {
                        id: eval.id,
                        at: screen,
                        radius,
                        color: style.color,
                        shape: style.point_shape,
                    });
                    list.hotspots.push(Hotspot {
                        id: eval.id,
                        kind: HotspotKind::Point,
                        x: screen.0,
                        y: screen.1,
                        radius: radius.max(10.0),
                    });
                    if style.show_label {
                        list.commands.push(DrawCommand::Label {
                            id: eval.id,
                            label: LabelSpec {
                                at: (screen.0 + radius + 4.0, screen.1 - radius - 6.0),
                                text: display_name,
                                size: 13.0,
                                color: style.color,
                                anchor: TextAnchor::Start,
                                bold: style.bold,
                            },
                        });
                    }
                    list.accessibility.push(accessible_node(
                        self,
                        object,
                        decimal_comma,
                        Some(screen),
                    ));
                }
                Some(Value::Scalar(value)) => {
                    scalar_index += 1;
                    let definition = self.object(eval.id).map(|o| &o.definition);
                    let anchor_world = scalar_anchor(self, evaluation, eval.id, definition);
                    let mut anchor_screen = anchor_world
                        .map(|point| projection.world_to_screen(point))
                        .unwrap_or((16.0, 18.0 + scalar_index as f64 * 18.0));
                    if let Some(Definition::Angle { a, b, c }) = definition {
                        if let (Some(pa), Some(pb), Some(pc)) = (
                            evaluation.point(*a),
                            evaluation.point(*b),
                            evaluation.point(*c),
                        ) {
                            let vertex = projection.world_to_screen(pb);
                            let angle_start = -((pa.y - pb.y).atan2(pa.x - pb.x));
                            let angle_end = -((pc.y - pb.y).atan2(pc.x - pb.x));
                            let mut sweep = angle_end - angle_start;
                            while sweep > std::f64::consts::PI {
                                sweep -= std::f64::consts::TAU;
                            }
                            while sweep < -std::f64::consts::PI {
                                sweep += std::f64::consts::TAU;
                            }
                            let radius = 30.0;
                            list.commands.push(DrawCommand::Arc {
                                id: eval.id,
                                center: vertex,
                                radius,
                                start_angle: angle_start,
                                sweep,
                                stroke: Some(stroke_style.clone()),
                                fill: None,
                            });
                            if style.angle_marks {
                                list.commands.push(DrawCommand::Arc {
                                    id: eval.id,
                                    center: vertex,
                                    radius: radius + 6.0,
                                    start_angle: angle_start,
                                    sweep,
                                    stroke: Some(stroke_style.clone()),
                                    fill: None,
                                });
                            }
                            if style.angle_marks && style.ticks > 0 {
                                let count = style.ticks.clamp(1, 4) as usize;
                                let mid_angle = angle_start + sweep / 2.0;
                                let direction = if sweep >= 0.0 { 1.0 } else { -1.0 };
                                for index in 0..count {
                                    let offset = (index as f64 - (count as f64 - 1.0) / 2.0)
                                        * 0.09
                                        * direction;
                                    let angle = mid_angle + offset;
                                    let inner = radius - 3.0;
                                    let outer = radius + 9.0;
                                    list.commands.push(DrawCommand::Polyline {
                                        id: eval.id,
                                        points: vec![
                                            (
                                                vertex.0 + inner * angle.cos(),
                                                vertex.1 + inner * angle.sin(),
                                            ),
                                            (
                                                vertex.0 + outer * angle.cos(),
                                                vertex.1 + outer * angle.sin(),
                                            ),
                                        ],
                                        stroke: Some(stroke_style.clone()),
                                        fill: None,
                                        closed: false,
                                    });
                                }
                            }
                            let mid = angle_start + sweep / 2.0;
                            anchor_screen = (
                                vertex.0 + (radius + 14.0) * mid.cos(),
                                vertex.1 + (radius + 14.0) * mid.sin(),
                            );
                        }
                    }
                    if style.show_label {
                        let text = match &style.label {
                            Some(label) => label.clone(),
                            None => {
                                let suffix = match definition {
                                    Some(Definition::Angle { .. }) => "°",
                                    _ => "",
                                };
                                format!(
                                    "{} = {}{}",
                                    eval.name,
                                    folio_expr::format_number(*value, decimal_comma),
                                    suffix
                                )
                            }
                        };
                        list.commands.push(DrawCommand::Label {
                            id: eval.id,
                            label: LabelSpec {
                                at: anchor_screen,
                                text,
                                size: 12.0,
                                color: style.color,
                                anchor: TextAnchor::Start,
                                bold: style.bold,
                            },
                        });
                    }
                    if let Some(Definition::Integral { curve, from, to }) = definition {
                        if let Some(curve) = evaluation.curve(*curve) {
                            draw_integral_shading(
                                &mut list,
                                &projection,
                                evaluation,
                                curve,
                                from,
                                to,
                                style.color,
                            );
                        }
                    }
                    list.accessibility.push(accessible_node(
                        self,
                        object,
                        decimal_comma,
                        Some(anchor_screen),
                    ));
                }
                Some(Value::Region(region)) => {
                    if let Curve::Function { .. } = region.curve.as_ref() {
                        draw_inequality_shading(
                            &mut list,
                            &projection,
                            &region.curve,
                            region.relation,
                            style.color,
                            style.fill,
                        );
                    }
                    if let Some(point) = representative_point(&region.curve, &projection) {
                        if style.show_label {
                            list.commands.push(DrawCommand::Label {
                                id: eval.id,
                                label: LabelSpec {
                                    at: (point.0 + 8.0, point.1 - 8.0),
                                    text: display_name,
                                    size: 13.0,
                                    color: style.color,
                                    anchor: TextAnchor::Start,
                                    bold: style.bold,
                                },
                            });
                        }
                        list.accessibility.push(accessible_node(
                            self,
                            object,
                            decimal_comma,
                            Some(point),
                        ));
                    }
                }
                Some(Value::Curve(curve)) => {
                    let representative = draw_curve(
                        &mut list,
                        &projection,
                        eval.id,
                        curve,
                        &style,
                        &stroke_style,
                    );
                    let rep = representative.or_else(|| representative_point(curve, &projection));
                    if style.show_label {
                        if let Some((x, y)) = rep {
                            list.commands.push(DrawCommand::Label {
                                id: eval.id,
                                label: LabelSpec {
                                    at: (x + 8.0, y - 8.0),
                                    text: display_name,
                                    size: 13.0,
                                    color: style.color,
                                    anchor: TextAnchor::Start,
                                    bold: style.bold,
                                },
                            });
                        }
                    }
                    if let Some((x, y)) = rep {
                        list.hotspots.push(Hotspot {
                            id: eval.id,
                            kind: HotspotKind::Curve,
                            x,
                            y,
                            radius: 6.0,
                        });
                    }
                    list.accessibility
                        .push(accessible_node(self, object, decimal_comma, rep));
                }
                None => {
                    list.accessibility
                        .push(accessible_node(self, object, decimal_comma, None));
                }
            }
        }
        list
    }

    pub fn to_svg(&self, width: f64, height: f64, decimal_comma: bool) -> String {
        self.display_list(width, height, decimal_comma).to_svg()
    }

    pub fn to_png(&self, width: f64, height: f64, scale: f64, decimal_comma: bool) -> Vec<u8> {
        self.display_list(width, height, decimal_comma)
            .to_png(scale)
    }

    pub fn hit_test(
        &self,
        width: f64,
        height: f64,
        x: f64,
        y: f64,
        tolerance: f64,
        decimal_comma: bool,
    ) -> Option<Hit> {
        let evaluation = self.evaluate();
        let list = self.display_list_with(&evaluation, width, height, decimal_comma);
        let mut hit = list.hit_test(x, y, tolerance)?;
        if hit.part == HitPart::Curve {
            if let Some(curve) = evaluation.curve(hit.id) {
                let projection = Projection::from_view(
                    &self.view,
                    width,
                    height,
                    world_bounds_of_evaluation(&evaluation),
                );
                let world = projection.screen_to_world(x, y);
                let (_, parameter, _) = nearest_point_on_curve(&curve, world);
                hit.parameter = Some(parameter);
            }
        }
        Some(hit)
    }

    pub fn snap(&self, width: f64, height: f64, x: f64, y: f64, tolerance: f64) -> Snap {
        let evaluation = self.evaluate();
        let projection = Projection::from_view(
            &self.view,
            width,
            height,
            world_bounds_of_evaluation(&evaluation),
        );
        let mut best: Option<(f64, Snap)> = None;
        let mut consider = |distance: f64, snap: Snap| {
            if distance <= tolerance
                && best
                    .as_ref()
                    .is_none_or(|(best_distance, _)| distance < *best_distance)
            {
                best = Some((distance, snap));
            }
        };
        for object in &evaluation.objects {
            if let Some(Value::Point(point)) = object.value {
                let screen = projection.world_to_screen(point);
                let distance = ((screen.0 - x).powi(2) + (screen.1 - y).powi(2)).sqrt();
                consider(
                    distance,
                    Snap {
                        world: point,
                        screen,
                        kind: SnapKind::Point(object.id),
                    },
                );
            }
        }
        let curves: Vec<(ObjectId, Curve)> = evaluation
            .objects
            .iter()
            .filter(|object| object.state.is_valid())
            .filter_map(|object| {
                object
                    .value
                    .as_ref()
                    .and_then(|value| value.as_curve())
                    .map(|curve| (object.id, curve))
            })
            .collect();
        let mut branch_points: Vec<(ObjectId, ObjectId, u8, Point)> = Vec::new();
        for i in 0..curves.len() {
            for j in (i + 1)..curves.len() {
                if curves[i].0 == curves[j].0 {
                    continue;
                }
                let set = intersections(&curves[i].1, &curves[j].1);
                if set.condition == Condition::Coincident {
                    continue;
                }
                for (branch, point) in set.points.iter().enumerate() {
                    if branch > 1 && !(set.condition == Condition::Tangent) {
                        continue;
                    }
                    branch_points.push((curves[i].0, curves[j].0, branch as u8, *point));
                }
            }
        }
        for (a, b, branch, point) in branch_points {
            let screen = projection.world_to_screen(point);
            let distance = ((screen.0 - x).powi(2) + (screen.1 - y).powi(2)).sqrt();
            consider(
                distance,
                Snap {
                    world: point,
                    screen,
                    kind: SnapKind::Intersection { a, b, branch },
                },
            );
        }
        let grid_step = self.view.grid_step.unwrap_or_else(|| {
            if self.view.show_grid {
                nice_grid_step(projection.px_per_unit)
            } else {
                0.0
            }
        });
        if grid_step > 0.0 && grid_step.is_finite() {
            let world = projection.screen_to_world(x, y);
            let gx = (world.x / grid_step).round() * grid_step;
            let gy = (world.y / grid_step).round() * grid_step;
            let grid_point = Point::new(gx, gy);
            let screen = projection.world_to_screen(grid_point);
            let distance = ((screen.0 - x).powi(2) + (screen.1 - y).powi(2)).sqrt();
            consider(
                distance,
                Snap {
                    world: grid_point,
                    screen,
                    kind: SnapKind::Grid { step: grid_step },
                },
            );
        }
        let world = projection.screen_to_world(x, y);
        match best {
            Some((_, snap)) => snap,
            None => Snap {
                world,
                screen: (x, y),
                kind: SnapKind::Free,
            },
        }
    }
}

fn accessible_node(
    construction: &Construction,
    object: &EvaluatedObject,
    decimal_comma: bool,
    screen: Option<(f64, f64)>,
) -> AccessibleNode {
    let role = if object.unsupported {
        "unsupported".to_string()
    } else {
        object.role_hint()
    };
    let state = match &object.state {
        State::Valid => match object.condition {
            Condition::Normal => "valid".to_string(),
            Condition::Tangent => "valid (tangent)".to_string(),
            Condition::Coincident => "undefined (coincident)".to_string(),
            Condition::Degenerate => "undefined (degenerate)".to_string(),
            Condition::NearlyDegenerate => "valid (nearly degenerate)".to_string(),
        },
        State::Undefined => "undefined".to_string(),
        State::Failed(message) => format!("failed: {message}"),
    };
    let description = if object.dependencies.is_empty() {
        "free object".to_string()
    } else {
        format!(
            "depends on {}",
            object
                .dependencies
                .iter()
                .map(|id| construction
                    .object(*id)
                    .map(|dependency| dependency.name.clone())
                    .unwrap_or_else(|| format!("object {id}")))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    AccessibleNode {
        id: object.id,
        name: object.name.clone(),
        role,
        state,
        value: object.display_value(decimal_comma),
        description,
        dependencies: object.dependencies.clone(),
        screen,
    }
}

impl EvaluatedObject {
    fn role_hint(&self) -> String {
        match &self.value {
            Some(Value::Point(_)) => "point".to_string(),
            Some(Value::Scalar(_)) => "measurement".to_string(),
            Some(Value::Curve(curve)) => match curve {
                Curve::Segment { .. } => "segment".to_string(),
                Curve::Line { .. } => "line".to_string(),
                Curve::Ray { .. } => "ray".to_string(),
                Curve::Circle { .. } => "circle".to_string(),
                Curve::Arc { .. } => "arc".to_string(),
                Curve::Sector { .. } => "sector".to_string(),
                Curve::Polygon { .. } => "polygon".to_string(),
                Curve::Function { .. } => "function".to_string(),
                Curve::Locus { .. } => "locus".to_string(),
            },
            Some(Value::Region(_)) => "inequality".to_string(),
            None => "object".to_string(),
        }
    }
}

fn scalar_anchor(
    construction: &Construction,
    evaluation: &Evaluation,
    id: ObjectId,
    definition: Option<&Definition>,
) -> Option<Point> {
    match definition? {
        Definition::Distance { a, b } | Definition::Slope { a, b } => {
            let a = evaluation.point(*a)?;
            let b = evaluation.point(*b)?;
            Some(a.midpoint(b))
        }
        Definition::Angle { a, b, c } => {
            let _ = (a, c);
            evaluation.point(*b)
        }
        Definition::Length { object } | Definition::Area { object } => {
            let curve = evaluation.curve(*object)?;
            curve.point_at(0.5).or_else(|| {
                curve
                    .bounds()
                    .map(|(x0, x1, y0, y1)| Point::new((x0 + x1) / 2.0, (y0 + y1) / 2.0))
            })
        }
        Definition::Integral { curve, from, to } => {
            let curve = evaluation.curve(*curve)?;
            let scope = scalar_scope(evaluation);
            let from = folio_expr::eval_with_vars(from, false, &scope)?;
            let to = folio_expr::eval_with_vars(to, false, &scope)?;
            let mid = (from + to) / 2.0;
            let y = curve.eval_y(mid).unwrap_or(0.0);
            Some(Point::new(mid, y))
        }
        _ => {
            let _ = (construction, id);
            None
        }
    }
}

fn scalar_scope(evaluation: &Evaluation) -> Vec<(String, f64)> {
    evaluation
        .objects
        .iter()
        .filter_map(|object| match &object.state {
            State::Valid => match &object.value {
                Some(Value::Scalar(value)) => Some((object.name.to_lowercase(), *value)),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

fn representative_point(curve: &Curve, projection: &Projection) -> Option<(f64, f64)> {
    match curve {
        Curve::Segment { a, b } => Some(projection.world_to_screen(a.midpoint(*b))),
        Curve::Line { a, b } => {
            let clipped = clip_infinite_line(projection, *a, *b)?;
            Some((
                (clipped.0 .0 + clipped.1 .0) / 2.0,
                (clipped.0 .1 + clipped.1 .1) / 2.0,
            ))
        }
        Curve::Ray { a, b } => {
            let clipped = clip_ray(projection, *a, *b)?;
            Some((
                (clipped.0 .0 + clipped.1 .0) / 2.0,
                (clipped.0 .1 + clipped.1 .1) / 2.0,
            ))
        }
        Curve::Circle { center, radius } => {
            let angle = std::f64::consts::FRAC_PI_4;
            let point = Point::new(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            );
            Some(projection.world_to_screen(point))
        }
        Curve::Arc { .. } | Curve::Sector { .. } => {
            curve.point_at(0.5).map(|p| projection.world_to_screen(p))
        }
        Curve::Polygon { points } | Curve::Locus { points } => {
            if points.is_empty() {
                None
            } else {
                let sum = points
                    .iter()
                    .fold(Point::new(0.0, 0.0), |acc, point| acc.add(*point));
                let center = sum.scale(1.0 / points.len() as f64);
                Some(projection.world_to_screen(center))
            }
        }
        Curve::Function { .. } => {
            let (x_min, x_max, _, _) = projection.visible_world_bounds();
            let (domain_min, domain_max) = curve.function_domain()?;
            let start = x_min.max(domain_min);
            let end = x_max.min(domain_max);
            if end <= start {
                return None;
            }
            for step in (0..=100).rev() {
                let x = start + (end - start) * step as f64 / 100.0;
                if let Some(y) = curve.eval_y(x) {
                    let screen = projection.world_to_screen(Point::new(x, y));
                    if screen.1 >= 0.0 && screen.1 <= projection.height {
                        return Some(screen);
                    }
                }
            }
            None
        }
    }
}

fn draw_grid(list: &mut DisplayList, projection: &Projection, view: &View) {
    let (x_min, x_max, y_min, y_max) = projection.visible_world_bounds();
    let step = view
        .grid_step
        .unwrap_or_else(|| nice_grid_step(projection.px_per_unit));
    if step <= 0.0 || !step.is_finite() {
        return;
    }
    let style = StrokeStyle {
        color: [210, 214, 220],
        width: 1.0,
        pattern: LinePattern::Solid,
    };
    let start_x = (x_min / step).ceil() as i64;
    let end_x = (x_max / step).floor() as i64;
    if end_x - start_x <= 400 {
        for i in start_x..=end_x {
            let x = i as f64 * step;
            let screen = projection.world_to_screen(Point::new(x, 0.0));
            list.commands.push(DrawCommand::Polyline {
                id: 0,
                points: vec![(screen.0, 0.0), (screen.0, projection.height)],
                stroke: Some(style.clone()),
                fill: None,
                closed: false,
            });
        }
    }
    let start_y = (y_min / step).ceil() as i64;
    let end_y = (y_max / step).floor() as i64;
    if end_y - start_y <= 400 {
        for i in start_y..=end_y {
            let y = i as f64 * step;
            let screen = projection.world_to_screen(Point::new(0.0, y));
            list.commands.push(DrawCommand::Polyline {
                id: 0,
                points: vec![(0.0, screen.1), (projection.width, screen.1)],
                stroke: Some(style.clone()),
                fill: None,
                closed: false,
            });
        }
    }
}

fn draw_axes(list: &mut DisplayList, projection: &Projection, view: &View) {
    let style = StrokeStyle {
        color: [90, 96, 106],
        width: 1.4,
        pattern: LinePattern::Solid,
    };
    let origin = projection.world_to_screen(Point::new(0.0, 0.0));
    if origin.0 >= 0.0 && origin.0 <= projection.width {
        list.commands.push(DrawCommand::Polyline {
            id: 0,
            points: vec![(origin.0, 0.0), (origin.0, projection.height)],
            stroke: Some(style.clone()),
            fill: None,
            closed: false,
        });
    }
    if origin.1 >= 0.0 && origin.1 <= projection.height {
        list.commands.push(DrawCommand::Polyline {
            id: 0,
            points: vec![(0.0, origin.1), (projection.width, origin.1)],
            stroke: Some(style.clone()),
            fill: None,
            closed: false,
        });
    }
    let step = view
        .grid_step
        .unwrap_or_else(|| nice_grid_step(projection.px_per_unit));
    if step <= 0.0 || !step.is_finite() {
        return;
    }
    let (x_min, x_max, y_min, y_max) = projection.visible_world_bounds();
    let max_labels = 18i64;
    let mut i = (x_min / step).ceil() as i64;
    let mut count = 0;
    while (i as f64 * step) <= x_max && count < max_labels {
        let x = i as f64 * step;
        if i != 0 {
            let screen = projection.world_to_screen(Point::new(x, 0.0));
            let y = origin.1.clamp(14.0, projection.height - 18.0) + 15.0;
            list.commands.push(DrawCommand::Label {
                id: 0,
                label: LabelSpec {
                    at: (screen.0, y),
                    text: format_float(x),
                    size: 11.0,
                    color: [90, 96, 106],
                    anchor: TextAnchor::Middle,
                    bold: false,
                },
            });
            count += 1;
        }
        i += 1;
    }
    let mut j = (y_min / step).ceil() as i64;
    count = 0;
    while (j as f64 * step) <= y_max && count < max_labels {
        let y = j as f64 * step;
        if j != 0 {
            let screen = projection.world_to_screen(Point::new(0.0, y));
            let x = origin.0.clamp(20.0, projection.width - 24.0) - 8.0;
            list.commands.push(DrawCommand::Label {
                id: 0,
                label: LabelSpec {
                    at: (x, screen.1),
                    text: format_float(y),
                    size: 11.0,
                    color: [90, 96, 106],
                    anchor: TextAnchor::End,
                    bold: false,
                },
            });
            count += 1;
        }
        j += 1;
    }
}

fn draw_curve(
    list: &mut DisplayList,
    projection: &Projection,
    id: ObjectId,
    curve: &Curve,
    style: &Style,
    stroke_style: &StrokeStyle,
) -> Option<(f64, f64)> {
    match curve {
        Curve::Segment { a, b } => {
            let points = screen_points(projection, &[*a, *b]);
            list.commands.push(DrawCommand::Polyline {
                id,
                points: points.clone(),
                stroke: Some(stroke_style.clone()),
                fill: None,
                closed: false,
            });
            if style.ticks > 0 {
                draw_ticks(list, id, points[0], points[1], style.ticks, stroke_style);
            }
            Some((
                (points[0].0 + points[1].0) / 2.0,
                (points[0].1 + points[1].1) / 2.0,
            ))
        }
        Curve::Line { a, b } => {
            if let Some((p, q)) = clip_infinite_line(projection, *a, *b) {
                list.commands.push(DrawCommand::Polyline {
                    id,
                    points: vec![p, q],
                    stroke: Some(stroke_style.clone()),
                    fill: None,
                    closed: false,
                });
                if style.ticks > 0 {
                    draw_ticks(list, id, p, q, style.ticks, stroke_style);
                }
                return Some(((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0));
            }
            None
        }
        Curve::Ray { a, b } => {
            if let Some((p, q)) = clip_ray(projection, *a, *b) {
                list.commands.push(DrawCommand::Polyline {
                    id,
                    points: vec![p, q],
                    stroke: Some(stroke_style.clone()),
                    fill: None,
                    closed: false,
                });
                return Some(((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0));
            }
            None
        }
        Curve::Circle { center, radius } => {
            let center_screen = projection.world_to_screen(*center);
            let radius_px = radius * projection.px_per_unit;
            list.commands.push(DrawCommand::Circle {
                id,
                center: center_screen,
                radius: radius_px,
                stroke: Some(stroke_style.clone()),
                fill: style.fill,
            });
            let point = Point::new(
                center.x + radius * std::f64::consts::FRAC_1_SQRT_2,
                center.y + radius * std::f64::consts::FRAC_1_SQRT_2,
            );
            Some(projection.world_to_screen(point))
        }
        Curve::Arc {
            center,
            radius,
            start_angle,
            sweep,
        } => {
            let center_screen = projection.world_to_screen(*center);
            list.commands.push(DrawCommand::Arc {
                id,
                center: center_screen,
                radius: radius * projection.px_per_unit,
                start_angle: -start_angle,
                sweep: -sweep,
                stroke: Some(stroke_style.clone()),
                fill: None,
            });
            curve.point_at(0.5).map(|p| projection.world_to_screen(p))
        }
        Curve::Sector {
            center,
            radius,
            start_angle,
            sweep,
        } => {
            let center_screen = projection.world_to_screen(*center);
            let steps = ((sweep.abs() * 48.0).ceil() as usize).clamp(8, 512);
            let mut points = Vec::with_capacity(steps + 2);
            points.push(center_screen);
            for step in 0..=steps {
                let angle = start_angle + sweep * step as f64 / steps as f64;
                points.push((
                    center_screen.0 + radius * projection.px_per_unit * angle.cos(),
                    center_screen.1 + radius * projection.px_per_unit * angle.sin(),
                ));
            }
            list.commands.push(DrawCommand::Polyline {
                id,
                points: points.clone(),
                stroke: Some(stroke_style.clone()),
                fill: style.fill.or(Some([225, 232, 246])),
                closed: true,
            });
            curve.point_at(0.5).map(|p| projection.world_to_screen(p))
        }
        Curve::Polygon { points } => {
            let points = screen_points(projection, points);
            list.commands.push(DrawCommand::Polyline {
                id,
                points: points.clone(),
                stroke: Some(stroke_style.clone()),
                fill: style.fill.or(Some([225, 232, 246])),
                closed: true,
            });
            if points.is_empty() {
                None
            } else {
                let sum = points
                    .iter()
                    .fold((0.0, 0.0), |acc, point| (acc.0 + point.0, acc.1 + point.1));
                Some((sum.0 / points.len() as f64, sum.1 / points.len() as f64))
            }
        }
        Curve::Locus { points } => {
            let points = screen_points(projection, points);
            if points.len() >= 2 {
                list.commands.push(DrawCommand::Polyline {
                    id,
                    points: points.clone(),
                    stroke: Some(stroke_style.clone()),
                    fill: None,
                    closed: false,
                });
            }
            points.get(points.len() / 2).copied()
        }
        Curve::Function { .. } => {
            let runs = function_runs(curve, projection);
            let mut rep = None;
            for (index, run) in runs.into_iter().enumerate() {
                if run.len() >= 2 {
                    if index == 0 && rep.is_none() {
                        rep = Some(run[run.len() * 2 / 3]);
                    }
                    list.commands.push(DrawCommand::Polyline {
                        id,
                        points: run,
                        stroke: Some(stroke_style.clone()),
                        fill: None,
                        closed: false,
                    });
                }
            }
            rep
        }
    }
}

fn function_runs(curve: &Curve, projection: &Projection) -> Vec<Vec<(f64, f64)>> {
    let Some((domain_min, domain_max)) = curve.function_domain() else {
        return Vec::new();
    };
    let (visible_min, visible_max, _, _) = projection.visible_world_bounds();
    let start = visible_min.max(domain_min);
    let end = visible_max.min(domain_max);
    if end <= start {
        return Vec::new();
    }
    let samples = 600usize;
    let mut runs: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut current: Vec<(f64, f64)> = Vec::new();
    let mut previous_y: Option<f64> = None;
    for step in 0..=samples {
        let x = start + (end - start) * step as f64 / samples as f64;
        let Some(y) = curve.eval_y(x) else {
            if current.len() >= 2 {
                runs.push(std::mem::take(&mut current));
            } else {
                current.clear();
            }
            previous_y = None;
            continue;
        };
        if !y.is_finite() || y.abs() > 1e9 {
            if current.len() >= 2 {
                runs.push(std::mem::take(&mut current));
            } else {
                current.clear();
            }
            previous_y = None;
            continue;
        }
        let point = projection.world_to_screen(Point::new(x, y));
        if let Some(last_y) = previous_y {
            if (point.1 - last_y).abs() > projection.height * 3.0 {
                if current.len() >= 2 {
                    runs.push(std::mem::take(&mut current));
                } else {
                    current.clear();
                }
            }
        }
        current.push(point);
        previous_y = Some(point.1);
    }
    if current.len() >= 2 {
        runs.push(current);
    }
    runs
}

fn draw_ticks(
    list: &mut DisplayList,
    id: ObjectId,
    a: (f64, f64),
    b: (f64, f64),
    count: u8,
    style: &StrokeStyle,
) {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let length = (dx * dx + dy * dy).sqrt();
    if length <= 1e-6 {
        return;
    }
    let nx = -dy / length * 6.0;
    let ny = dx / length * 6.0;
    let count = count.clamp(1, 4) as usize;
    let gap = 5.0;
    for index in 0..count {
        let offset = (index as f64 - (count as f64 - 1.0) / 2.0) * gap;
        let px = (a.0 + b.0) / 2.0 + dx / length * offset;
        let py = (a.1 + b.1) / 2.0 + dy / length * offset;
        list.commands.push(DrawCommand::Polyline {
            id,
            points: vec![(px - nx, py - ny), (px + nx, py + ny)],
            stroke: Some(style.clone()),
            fill: None,
            closed: false,
        });
    }
}

fn draw_inequality_shading(
    list: &mut DisplayList,
    projection: &Projection,
    curve: &Curve,
    relation: Relation,
    color: [u8; 3],
    fill: Option<[u8; 3]>,
) {
    let runs = function_runs(curve, projection);
    let fill_color = fill.unwrap_or(color);
    let top = matches!(relation, Relation::Ge | Relation::Gt);
    for run in runs {
        if run.len() < 2 {
            continue;
        }
        let mut polygon = run.clone();
        if top {
            polygon.push((run.last().unwrap().0, projection.height));
            polygon.push((run[0].0, projection.height));
        } else {
            polygon.push((run.last().unwrap().0, 0.0));
            polygon.push((run[0].0, 0.0));
        }
        list.commands.push(DrawCommand::Region {
            id: 0,
            points: polygon,
            color: fill_color,
            alpha: 42,
        });
    }
}

fn draw_integral_shading(
    list: &mut DisplayList,
    projection: &Projection,
    evaluation: &Evaluation,
    curve: Curve,
    from: &str,
    to: &str,
    color: [u8; 3],
) {
    let scope = scalar_scope(evaluation);
    let Ok(from) = folio_expr::eval_with_vars(from, false, &scope)
        .or_else(|| folio_expr::eval_with_vars(from, true, &scope))
        .ok_or(())
    else {
        return;
    };
    let Ok(to) = folio_expr::eval_with_vars(to, false, &scope)
        .or_else(|| folio_expr::eval_with_vars(to, true, &scope))
        .ok_or(())
    else {
        return;
    };
    if to <= from {
        return;
    }
    let Some((domain_min, domain_max)) = curve.function_domain() else {
        return;
    };
    let start = from.max(domain_min);
    let end = to.min(domain_max);
    if end <= start {
        return;
    }
    let samples = 240usize;
    let mut polygon = Vec::with_capacity(samples + 2);
    let axis_y = projection.world_to_screen(Point::new(0.0, 0.0)).1;
    for step in 0..=samples {
        let x = start + (end - start) * step as f64 / samples as f64;
        if let Some(y) = curve.eval_y(x) {
            polygon.push(projection.world_to_screen(Point::new(x, y)));
        }
    }
    if polygon.len() < 2 {
        return;
    }
    polygon.push(projection.world_to_screen(Point::new(end, 0.0)));
    polygon.push(projection.world_to_screen(Point::new(start, 0.0)));
    let _ = axis_y;
    list.commands.push(DrawCommand::Region {
        id: 0,
        points: polygon,
        color,
        alpha: 50,
    });
}
