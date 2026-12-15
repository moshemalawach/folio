use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::value::RawValue;

pub type ObjectId = u64;

pub const GEOMETRY_SCHEMA_VERSION: u32 = 1;
pub const PX_PER_CM: f64 = 96.0 / 2.54;
pub const EPS: f64 = 1e-9;
pub const HIT_POINT_PX: f64 = 10.0;
pub const HIT_CURVE_PX: f64 = 8.0;

static NEXT_REVISION: AtomicU64 = AtomicU64::new(1);

fn fresh_revision() -> u64 {
    NEXT_REVISION.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn add(self, other: Point) -> Point {
        Point::new(self.x + other.x, self.y + other.y)
    }

    #[allow(clippy::should_implement_trait)]
    pub fn sub(self, other: Point) -> Point {
        Point::new(self.x - other.x, self.y - other.y)
    }

    pub fn scale(self, factor: f64) -> Point {
        Point::new(self.x * factor, self.y * factor)
    }

    pub fn dot(self, other: Point) -> f64 {
        self.x * other.x + self.y * other.y
    }

    pub fn cross(self, other: Point) -> f64 {
        self.x * other.y - self.y * other.x
    }

    pub fn norm(self) -> f64 {
        self.x.hypot(self.y)
    }

    pub fn norm2(self) -> f64 {
        self.x * self.x + self.y * self.y
    }

    pub fn distance(self, other: Point) -> f64 {
        self.sub(other).norm()
    }

    pub fn normalized(self) -> Option<Point> {
        let n = self.norm();
        (n > EPS && n.is_finite()).then(|| self.scale(1.0 / n))
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    pub fn midpoint(self, other: Point) -> Point {
        Point::new((self.x + other.x) / 2.0, (self.y + other.y) / 2.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LinePattern {
    #[default]
    Solid,
    Dashed,
    Dotted,
    DashDot,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Style {
    pub color: [u8; 3],
    pub fill: Option<[u8; 3]>,
    pub width: f64,
    pub line_pattern: LinePattern,
    pub point_size: f64,
    pub visible: bool,
    pub show_label: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub bold: bool,
    pub ticks: u8,
    pub angle_marks: bool,
    pub point_shape: PointShape,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PointShape {
    #[default]
    Circle,
    Square,
    Cross,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            color: [36, 36, 36],
            fill: None,
            width: 1.8,
            line_pattern: LinePattern::Solid,
            point_size: 5.0,
            visible: true,
            show_label: true,
            label: None,
            bold: false,
            ticks: 0,
            angle_marks: false,
            point_shape: PointShape::Circle,
        }
    }
}

impl Style {
    pub fn with_color(mut self, color: [u8; 3]) -> Self {
        self.color = color;
        self
    }

    pub fn with_fill(mut self, fill: [u8; 3]) -> Self {
        self.fill = Some(fill);
        self
    }

    pub fn with_pattern(mut self, line_pattern: LinePattern) -> Self {
        self.line_pattern = line_pattern;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ViewMode {
    #[default]
    Fixed,
    Fit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct View {
    pub mode: ViewMode,
    pub center: [f64; 2],
    pub zoom: f64,
    pub fit: Option<[f64; 4]>,
    pub show_axes: bool,
    pub show_grid: bool,
    pub grid_step: Option<f64>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            mode: ViewMode::Fixed,
            center: [0.0, 0.0],
            zoom: 1.0,
            fit: None,
            show_axes: false,
            show_grid: false,
            grid_step: None,
        }
    }
}

impl View {
    pub fn graph(x_min: f64, x_max: f64, y_min: f64, y_max: f64) -> Self {
        Self {
            mode: ViewMode::Fit,
            center: [0.0, 0.0],
            zoom: 1.0,
            fit: Some([x_min, x_max, y_min, y_max]),
            show_axes: true,
            show_grid: true,
            grid_step: None,
        }
    }

    pub fn px_per_unit(&self) -> f64 {
        PX_PER_CM * self.zoom.clamp(0.05, 100.0)
    }

    pub fn fit_to(&mut self, x_min: f64, x_max: f64, y_min: f64, y_max: f64) {
        self.mode = ViewMode::Fit;
        self.fit = Some([x_min, x_max, y_min, y_max]);
    }

    pub fn set_fixed(&mut self) {
        self.mode = ViewMode::Fixed;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    Le,
    Ge,
    Lt,
    Gt,
}

impl Relation {
    pub fn holds(self, left: f64, right: f64, eps: f64) -> bool {
        match self {
            Relation::Le => left <= right + eps,
            Relation::Ge => left >= right - eps,
            Relation::Lt => left < right - eps,
            Relation::Gt => left > right + eps,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Relation::Le => "<=",
            Relation::Ge => ">=",
            Relation::Lt => "<",
            Relation::Gt => ">",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Definition {
    Point {
        x: f64,
        y: f64,
    },
    PointExpr {
        x: String,
        y: String,
    },
    PointOnPath {
        path: ObjectId,
        parameter: f64,
    },
    Segment {
        a: ObjectId,
        b: ObjectId,
    },
    Line {
        a: ObjectId,
        b: ObjectId,
    },
    Ray {
        a: ObjectId,
        b: ObjectId,
    },
    Midpoint {
        a: ObjectId,
        b: ObjectId,
    },
    Perpendicular {
        through: ObjectId,
        line: ObjectId,
    },
    Parallel {
        through: ObjectId,
        line: ObjectId,
    },
    PerpendicularBisector {
        a: ObjectId,
        b: ObjectId,
    },
    AngleBisector {
        a: ObjectId,
        b: ObjectId,
        c: ObjectId,
    },
    Circle {
        center: ObjectId,
        through: ObjectId,
    },
    CircleRadius {
        center: ObjectId,
        radius: String,
    },
    CircleThreePoints {
        a: ObjectId,
        b: ObjectId,
        c: ObjectId,
    },
    Arc {
        center: ObjectId,
        start: ObjectId,
        end: ObjectId,
        counterclockwise: bool,
    },
    Sector {
        center: ObjectId,
        start: ObjectId,
        end: ObjectId,
        counterclockwise: bool,
    },
    Polygon {
        points: Vec<ObjectId>,
    },
    Intersection {
        a: ObjectId,
        b: ObjectId,
        branch: u8,
    },
    Distance {
        a: ObjectId,
        b: ObjectId,
    },
    Length {
        object: ObjectId,
    },
    Area {
        object: ObjectId,
    },
    Angle {
        a: ObjectId,
        b: ObjectId,
        c: ObjectId,
    },
    Slope {
        a: ObjectId,
        b: ObjectId,
    },
    Tangent {
        point: ObjectId,
        curve: ObjectId,
        branch: u8,
    },
    Reflection {
        source: ObjectId,
        mirror: ObjectId,
    },
    Translation {
        source: ObjectId,
        dx: String,
        dy: String,
    },
    Rotation {
        source: ObjectId,
        center: ObjectId,
        angle_deg: String,
    },
    Dilation {
        source: ObjectId,
        center: ObjectId,
        factor: String,
    },
    Slider {
        min: f64,
        max: f64,
        value: f64,
    },
    Expression {
        expr: String,
    },
    Function {
        expr: String,
        variable: Option<String>,
        x_min: Option<f64>,
        x_max: Option<f64>,
    },
    Inequality {
        expr: String,
        relation: Relation,
        variable: Option<String>,
    },
    Extremum {
        curve: ObjectId,
        branch: u8,
        x_min: Option<f64>,
        x_max: Option<f64>,
    },
    FunctionTangent {
        curve: ObjectId,
        at: String,
    },
    Integral {
        curve: ObjectId,
        from: String,
        to: String,
    },
    Locus {
        point: ObjectId,
        driver: ObjectId,
        samples: u32,
    },
}

impl Definition {
    pub fn kind_key(&self) -> &'static str {
        match self {
            Definition::Point { .. } | Definition::PointExpr { .. } => "point",
            Definition::PointOnPath { .. } => "point-on-path",
            Definition::Segment { .. } => "segment",
            Definition::Line { .. } => "line",
            Definition::Ray { .. } => "ray",
            Definition::Midpoint { .. } => "midpoint",
            Definition::Perpendicular { .. } => "perpendicular",
            Definition::Parallel { .. } => "parallel",
            Definition::PerpendicularBisector { .. } => "perpendicular-bisector",
            Definition::AngleBisector { .. } => "angle-bisector",
            Definition::Circle { .. }
            | Definition::CircleRadius { .. }
            | Definition::CircleThreePoints { .. } => "circle",
            Definition::Arc { .. } => "arc",
            Definition::Sector { .. } => "sector",
            Definition::Polygon { .. } => "polygon",
            Definition::Intersection { .. } => "intersection",
            Definition::Distance { .. }
            | Definition::Length { .. }
            | Definition::Area { .. }
            | Definition::Angle { .. }
            | Definition::Slope { .. }
            | Definition::Expression { .. }
            | Definition::Slider { .. }
            | Definition::Integral { .. } => "measurement",
            Definition::Tangent { .. } => "tangent",
            Definition::Reflection { .. } => "reflection",
            Definition::Translation { .. } => "translation",
            Definition::Rotation { .. } => "rotation",
            Definition::Dilation { .. } => "dilation",
            Definition::Function { .. } => "function",
            Definition::Inequality { .. } => "inequality",
            Definition::Extremum { .. } => "extremum",
            Definition::FunctionTangent { .. } => "function-tangent",
            Definition::Locus { .. } => "locus",
        }
    }

    pub fn is_point(&self) -> bool {
        matches!(
            self,
            Definition::Point { .. }
                | Definition::PointExpr { .. }
                | Definition::PointOnPath { .. }
                | Definition::Midpoint { .. }
                | Definition::Intersection { .. }
                | Definition::Tangent { .. }
                | Definition::Reflection { .. }
                | Definition::Translation { .. }
                | Definition::Rotation { .. }
                | Definition::Dilation { .. }
                | Definition::Extremum { .. }
        )
    }

    pub fn is_free_point(&self) -> bool {
        matches!(
            self,
            Definition::Point { .. } | Definition::PointExpr { .. }
        )
    }

    pub fn is_curve(&self) -> bool {
        matches!(
            self,
            Definition::Segment { .. }
                | Definition::Line { .. }
                | Definition::Ray { .. }
                | Definition::Perpendicular { .. }
                | Definition::Parallel { .. }
                | Definition::PerpendicularBisector { .. }
                | Definition::AngleBisector { .. }
                | Definition::Circle { .. }
                | Definition::CircleRadius { .. }
                | Definition::CircleThreePoints { .. }
                | Definition::Arc { .. }
                | Definition::Sector { .. }
                | Definition::Polygon { .. }
                | Definition::Tangent { .. }
                | Definition::Function { .. }
                | Definition::FunctionTangent { .. }
                | Definition::Locus { .. }
        )
    }

    pub fn is_scalar(&self) -> bool {
        matches!(
            self,
            Definition::Distance { .. }
                | Definition::Length { .. }
                | Definition::Area { .. }
                | Definition::Angle { .. }
                | Definition::Slope { .. }
                | Definition::Slider { .. }
                | Definition::Expression { .. }
                | Definition::Integral { .. }
        )
    }

    pub fn direct_dependencies(&self) -> Vec<ObjectId> {
        match self {
            Definition::Point { .. }
            | Definition::PointExpr { .. }
            | Definition::Slider { .. }
            | Definition::Expression { .. }
            | Definition::Function { .. }
            | Definition::Inequality { .. } => Vec::new(),
            Definition::PointOnPath { path, .. } => vec![*path],
            Definition::Segment { a, b }
            | Definition::Line { a, b }
            | Definition::Ray { a, b }
            | Definition::Midpoint { a, b }
            | Definition::PerpendicularBisector { a, b }
            | Definition::Distance { a, b }
            | Definition::Slope { a, b }
            | Definition::Circle {
                center: a,
                through: b,
            } => vec![*a, *b],
            Definition::Perpendicular { through, line }
            | Definition::Parallel { through, line } => {
                vec![*through, *line]
            }
            Definition::AngleBisector { a, b, c } | Definition::Angle { a, b, c } => {
                vec![*a, *b, *c]
            }
            Definition::CircleRadius { center, .. } => vec![*center],
            Definition::CircleThreePoints { a, b, c } => vec![*a, *b, *c],
            Definition::Arc {
                center, start, end, ..
            }
            | Definition::Sector {
                center, start, end, ..
            } => vec![*center, *start, *end],
            Definition::Polygon { points } => points.clone(),
            Definition::Intersection { a, b, .. } => vec![*a, *b],
            Definition::Length { object } | Definition::Area { object } => vec![*object],
            Definition::Tangent { point, curve, .. } => vec![*point, *curve],
            Definition::Reflection { source, mirror } => vec![*source, *mirror],
            Definition::Translation { source, .. } => vec![*source],
            Definition::Rotation { source, center, .. }
            | Definition::Dilation { source, center, .. } => vec![*source, *center],
            Definition::Extremum { curve, .. }
            | Definition::FunctionTangent { curve, .. }
            | Definition::Integral { curve, .. } => vec![*curve],
            Definition::Locus { point, driver, .. } => vec![*point, *driver],
        }
    }
}

#[derive(Debug, Clone)]
pub struct GeometryObject {
    pub id: ObjectId,
    pub name: String,
    pub definition: Definition,
    pub style: Style,
    pub revision: u64,
    raw: Option<String>,
}

impl GeometryObject {
    pub fn new(id: ObjectId, name: impl Into<String>, definition: Definition) -> Self {
        Self {
            id,
            name: name.into(),
            definition,
            style: Style::default(),
            revision: fresh_revision(),
            raw: None,
        }
    }

    pub fn is_unsupported(&self) -> bool {
        self.raw.is_some()
    }

    pub fn raw_json(&self) -> Option<&str> {
        self.raw.as_deref()
    }

    pub fn touch(&mut self) {
        self.revision = fresh_revision();
    }
}

impl PartialEq for GeometryObject {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.name == other.name
            && self.definition == other.definition
            && self.style == other.style
            && self.raw == other.raw
    }
}

#[derive(Serialize)]
struct KnownObjectRef<'a> {
    id: ObjectId,
    name: &'a str,
    #[serde(flatten)]
    definition: &'a Definition,
    style: &'a Style,
}

impl Serialize for GeometryObject {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if let Some(raw) = &self.raw {
            let value = RawValue::from_string(raw.clone()).map_err(serde::ser::Error::custom)?;
            return value.serialize(serializer);
        }
        KnownObjectRef {
            id: self.id,
            name: &self.name,
            definition: &self.definition,
            style: &self.style,
        }
        .serialize(serializer)
    }
}

fn parse_known_object(
    raw: &str,
) -> Result<(ObjectId, String, Definition, Style), serde_json::Error> {
    let value: serde_json::Value = serde_json::from_str(raw)?;
    let id = value
        .get("id")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let name = value
        .get("name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_string();
    let definition: Definition = serde_json::from_value(value.clone())?;
    let style = value
        .get("style")
        .and_then(|style| serde_json::from_value(style.clone()).ok())
        .unwrap_or_default();
    Ok((id, name, definition, style))
}

impl<'de> Deserialize<'de> for GeometryObject {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;
        if !value.is_object() {
            return Err(D::Error::custom("geometry object is not an object"));
        }
        let text = serde_json::to_string(&value).map_err(D::Error::custom)?;
        match parse_known_object(&text) {
            Ok((id, name, definition, style)) => Ok(Self {
                id,
                name,
                definition,
                style,
                revision: fresh_revision(),
                raw: None,
            }),
            Err(_) => {
                let id = value
                    .get("id")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0);
                let name = value
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let style = value
                    .get("style")
                    .and_then(|style| serde_json::from_value(style.clone()).ok())
                    .unwrap_or_default();
                Ok(Self {
                    id,
                    name,
                    definition: Definition::Point { x: 0.0, y: 0.0 },
                    style,
                    revision: fresh_revision(),
                    raw: Some(text),
                })
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Construction {
    pub objects: Vec<GeometryObject>,
    pub view: View,
    pub version: u32,
}

impl Default for Construction {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for Construction {
    fn eq(&self, other: &Self) -> bool {
        self.objects == other.objects && self.view == other.view && self.version == other.version
    }
}

#[derive(Serialize)]
struct ConstructionRef<'a> {
    version: u32,
    #[serde(rename = "objects")]
    objects: &'a [GeometryObject],
    view: &'a View,
}

impl Serialize for Construction {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        ConstructionRef {
            version: self.version,
            objects: &self.objects,
            view: &self.view,
        }
        .serialize(serializer)
    }
}

#[derive(Deserialize)]
struct ConstructionOwned {
    #[serde(default = "default_geometry_version")]
    version: u32,
    #[serde(default)]
    objects: Vec<GeometryObject>,
    #[serde(default)]
    view: View,
}

fn default_geometry_version() -> u32 {
    GEOMETRY_SCHEMA_VERSION
}

impl<'de> Deserialize<'de> for Construction {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = ConstructionOwned::deserialize(deserializer)?;
        let mut construction = Construction {
            version: raw.version,
            objects: raw.objects,
            view: raw.view,
        };
        construction.repair();
        Ok(construction)
    }
}

impl Construction {
    pub fn new() -> Self {
        Self {
            objects: Vec::new(),
            view: View::default(),
            version: GEOMETRY_SCHEMA_VERSION,
        }
    }

    pub fn graph() -> Self {
        Self {
            objects: Vec::new(),
            view: View::graph(-10.0, 10.0, -6.0, 6.0),
            version: GEOMETRY_SCHEMA_VERSION,
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn from_json_lossy(json: &str) -> (Self, bool) {
        crate::probe::record_payload_decode();
        if json.trim().is_empty() {
            return (Self::new(), false);
        }
        #[derive(Deserialize)]
        struct RawConstruction<'a> {
            #[serde(default = "default_geometry_version")]
            version: u32,
            #[serde(default, borrow)]
            objects: Option<Vec<&'a RawValue>>,
            #[serde(default)]
            view: View,
        }
        let Ok(raw) = serde_json::from_str::<RawConstruction>(json) else {
            return (Self::new(), true);
        };
        let mut lossy = false;
        let mut objects = Vec::new();
        match raw.objects {
            Some(entries) => {
                for entry in entries {
                    let text = entry.get();
                    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
                        lossy = true;
                        continue;
                    };
                    if !value.is_object() {
                        lossy = true;
                        continue;
                    }
                    match parse_known_object(text) {
                        Ok((id, name, definition, style)) => objects.push(GeometryObject {
                            id,
                            name,
                            definition,
                            style,
                            revision: fresh_revision(),
                            raw: None,
                        }),
                        Err(_) => {
                            let id = value
                                .get("id")
                                .and_then(serde_json::Value::as_u64)
                                .unwrap_or(0);
                            let name = value
                                .get("name")
                                .and_then(serde_json::Value::as_str)
                                .unwrap_or("")
                                .to_string();
                            let style = value
                                .get("style")
                                .and_then(|style| serde_json::from_value(style.clone()).ok())
                                .unwrap_or_default();
                            objects.push(GeometryObject {
                                id,
                                name,
                                definition: Definition::Point { x: 0.0, y: 0.0 },
                                style,
                                revision: fresh_revision(),
                                raw: Some(text.to_string()),
                            });
                        }
                    }
                }
            }
            None => lossy = true,
        }
        let mut construction = Self {
            objects,
            view: raw.view,
            version: raw.version,
        };
        construction.repair();
        (construction, lossy)
    }

    pub fn object(&self, id: ObjectId) -> Option<&GeometryObject> {
        self.objects.iter().find(|object| object.id == id)
    }

    pub fn object_mut(&mut self, id: ObjectId) -> Option<&mut GeometryObject> {
        self.objects.iter_mut().find(|object| object.id == id)
    }

    pub fn object_by_name(&self, name: &str) -> Option<&GeometryObject> {
        self.objects.iter().find(|object| object.name == name)
    }

    pub fn object_by_name_ignore_case(&self, name: &str) -> Option<&GeometryObject> {
        self.objects
            .iter()
            .find(|object| object.name.eq_ignore_ascii_case(name))
    }

    pub fn object_by_name_mut(&mut self, name: &str) -> Option<&mut GeometryObject> {
        let id = self.object_by_name(name)?.id;
        self.object_mut(id)
    }

    pub fn next_id(&self) -> ObjectId {
        self.objects
            .iter()
            .map(|object| object.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1)
    }

    pub fn generate_name(&self, kind: &str) -> String {
        let point = matches!(
            kind,
            "point"
                | "midpoint"
                | "intersection"
                | "extremum"
                | "reflection"
                | "translation"
                | "rotation"
                | "dilation"
        );
        let prefixes: &[&str] = if point {
            &[
                "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P",
                "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
            ]
        } else if matches!(kind, "slider" | "measurement" | "expression") {
            &[
                "a", "b", "c", "d", "e", "f", "g", "h", "k", "m", "n", "p", "q", "r", "s", "t",
            ]
        } else if matches!(kind, "function" | "inequality") {
            &["f", "g", "h", "k", "m", "n"]
        } else {
            &[
                "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p",
            ]
        };
        for prefix in prefixes {
            let taken = self.objects.iter().any(|object| object.name == *prefix);
            if !taken {
                return (*prefix).to_string();
            }
        }
        for index in 1..100_000 {
            let base = prefixes[(index - 1) % prefixes.len()];
            let candidate = format!("{base}{}", index / prefixes.len() + 1);
            if !self.objects.iter().any(|object| object.name == candidate) {
                return candidate;
            }
        }
        format!("obj{}", self.next_id())
    }

    pub fn add(&mut self, definition: Definition) -> ObjectId {
        let name = self.generate_name(definition.kind_key());
        self.add_named(&name, definition)
            .expect("generated name is unique")
    }

    pub fn add_named(
        &mut self,
        name: &str,
        definition: Definition,
    ) -> Result<ObjectId, GeometryError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(GeometryError::InvalidInput("empty name".into()));
        }
        if self.object_by_name(name).is_some() {
            return Err(GeometryError::NameTaken(name.to_string()));
        }
        let id = self.next_id();
        let mut object = GeometryObject::new(id, name, definition);
        if object.definition.is_scalar() {
            object.style.show_label = true;
        }
        self.objects.push(object);
        Ok(id)
    }

    pub fn add_styled(
        &mut self,
        name: Option<&str>,
        definition: Definition,
        style: Style,
    ) -> Result<ObjectId, GeometryError> {
        let id = match name {
            Some(name) => self.add_named(name, definition)?,
            None => self.add(definition),
        };
        if let Some(object) = self.object_mut(id) {
            object.style = style;
        }
        Ok(id)
    }

    pub fn update(&mut self, id: ObjectId, definition: Definition) -> Result<(), GeometryError> {
        let Some(object) = self.object_mut(id) else {
            return Err(GeometryError::MissingObject(id));
        };
        object.definition = definition;
        object.touch();
        Ok(())
    }

    pub fn remove(&mut self, id: ObjectId) -> Option<GeometryObject> {
        let index = self.objects.iter().position(|object| object.id == id)?;
        Some(self.objects.remove(index))
    }

    pub fn dependants(&self, id: ObjectId) -> Vec<ObjectId> {
        let names = self.expression_names(id);
        self.objects
            .iter()
            .filter(|object| object.id != id)
            .filter(|object| {
                object.definition.direct_dependencies().contains(&id)
                    || self.depends_on_names(&object.definition, &names)
            })
            .map(|object| object.id)
            .collect()
    }

    fn expression_names(&self, id: ObjectId) -> Vec<String> {
        self.object(id)
            .map(|object| vec![object.name.to_lowercase()])
            .unwrap_or_default()
    }

    fn depends_on_names(&self, definition: &Definition, names: &[String]) -> bool {
        fn check(text: &str, names: &[String]) -> bool {
            folio_expr::identifiers(text, false)
                .into_iter()
                .any(|name| names.iter().any(|candidate| candidate == &name))
                || folio_expr::identifiers(text, true)
                    .into_iter()
                    .any(|name| names.iter().any(|candidate| candidate == &name))
        }
        match definition {
            Definition::PointExpr { x, y } | Definition::Translation { dx: x, dy: y, .. } => {
                check(x, names) || check(y, names)
            }
            Definition::CircleRadius { radius, .. } => check(radius, names),
            Definition::Rotation { angle_deg, .. } => check(angle_deg, names),
            Definition::Dilation { factor, .. } => check(factor, names),
            Definition::Expression { expr }
            | Definition::Function { expr, .. }
            | Definition::Inequality { expr, .. } => check(expr, names),
            Definition::FunctionTangent { at, .. } => check(at, names),
            Definition::Integral { from, to, .. } => check(from, names) || check(to, names),
            _ => false,
        }
    }

    pub fn remove_cascade(&mut self, id: ObjectId) -> Vec<GeometryObject> {
        let mut doomed = vec![id];
        let mut index = 0;
        while index < doomed.len() {
            let next = doomed[index];
            for dependant in self.dependants(next) {
                if !doomed.contains(&dependant) {
                    doomed.push(dependant);
                }
            }
            index += 1;
        }
        let mut removed = Vec::new();
        self.objects.retain(|object| {
            if doomed.contains(&object.id) {
                removed.push(object.clone());
                false
            } else {
                true
            }
        });
        removed
    }

    pub fn set_style(
        &mut self,
        id: ObjectId,
        apply: impl FnOnce(&mut Style),
    ) -> Result<(), GeometryError> {
        let Some(object) = self.object_mut(id) else {
            return Err(GeometryError::MissingObject(id));
        };
        apply(&mut object.style);
        object.touch();
        Ok(())
    }

    pub fn rename(&mut self, id: ObjectId, new_name: &str) -> Result<(), GeometryError> {
        let new_name = new_name.trim();
        if new_name.is_empty() {
            return Err(GeometryError::InvalidInput("empty name".into()));
        }
        if let Some(other) = self.object_by_name(new_name) {
            if other.id != id {
                return Err(GeometryError::NameTaken(new_name.to_string()));
            }
        }
        let Some(object) = self.object_mut(id) else {
            return Err(GeometryError::MissingObject(id));
        };
        object.name = new_name.to_string();
        object.touch();
        Ok(())
    }

    pub fn set_parameter(&mut self, id: ObjectId, value: f64) -> Result<(), GeometryError> {
        let Some(object) = self.object_mut(id) else {
            return Err(GeometryError::MissingObject(id));
        };
        match &mut object.definition {
            Definition::Slider {
                min,
                max,
                value: current,
            } => {
                if !value.is_finite() {
                    return Err(GeometryError::InvalidInput("non-finite value".into()));
                }
                *current = value.clamp(*min, *max);
                object.touch();
                Ok(())
            }
            Definition::PointOnPath { parameter, .. } => {
                if !value.is_finite() {
                    return Err(GeometryError::InvalidInput("non-finite value".into()));
                }
                *parameter = value.clamp(0.0, 1.0);
                object.touch();
                Ok(())
            }
            Definition::Point { x, y } => {
                if !value.is_finite() {
                    return Err(GeometryError::InvalidInput("non-finite value".into()));
                }
                *x = value;
                let _ = y;
                object.touch();
                Ok(())
            }
            _ => Err(GeometryError::InvalidInput("object is not movable".into())),
        }
    }

    pub fn move_free_point(&mut self, id: ObjectId, x: f64, y: f64) -> Result<(), GeometryError> {
        if !x.is_finite() || !y.is_finite() {
            return Err(GeometryError::InvalidInput("non-finite point".into()));
        }
        let Some(object) = self.object_mut(id) else {
            return Err(GeometryError::MissingObject(id));
        };
        match &mut object.definition {
            Definition::Point { x: px, y: py } => {
                *px = x;
                *py = y;
                object.touch();
                Ok(())
            }
            Definition::Slider {
                min,
                max,
                value: current,
            } => {
                *current = x.clamp(*min, *max);
                object.touch();
                Ok(())
            }
            Definition::PointOnPath { parameter, .. } => {
                *parameter = x.clamp(0.0, 1.0);
                object.touch();
                Ok(())
            }
            _ => Err(GeometryError::InvalidInput("object is not movable".into())),
        }
    }

    pub fn repair(&mut self) {
        self.version = self.version.max(GEOMETRY_SCHEMA_VERSION);
        let mut seen_ids = HashSet::new();
        let mut next_id = 1;
        let mut names: HashSet<String> = self
            .objects
            .iter()
            .map(|object| object.name.trim().to_string())
            .filter(|name| !name.is_empty())
            .collect();
        for object in &mut self.objects {
            if object.id == 0 || !seen_ids.insert(object.id) {
                while seen_ids.contains(&next_id) {
                    next_id += 1;
                }
                object.id = next_id;
                seen_ids.insert(next_id);
                object.touch();
            }
            next_id = next_id.max(object.id + 1);
        }
        for object in &mut self.objects {
            let mut name = object.name.trim().to_string();
            if name.is_empty() {
                let prefix = if object.is_unsupported() {
                    "Unsupported"
                } else if object.definition.is_point() {
                    "P"
                } else {
                    "obj"
                };
                let mut index = 1;
                loop {
                    let candidate = format!("{prefix}{index}");
                    if !names.contains(&candidate) {
                        name = candidate;
                        break;
                    }
                    index += 1;
                }
                names.insert(name.clone());
            }
            object.name = name;
            if !object.style.width.is_finite() {
                object.style.width = 1.8;
            }
            object.style.width = object.style.width.clamp(0.5, 24.0);
            if !object.style.point_size.is_finite() {
                object.style.point_size = 5.0;
            }
            object.style.point_size = object.style.point_size.clamp(2.0, 20.0);
            if let Some(label) = &object.style.label {
                if label.trim().is_empty() {
                    object.style.label = None;
                }
            }
            match &mut object.definition {
                Definition::Point { x, y } => {
                    if !x.is_finite() {
                        *x = 0.0;
                    }
                    if !y.is_finite() {
                        *y = 0.0;
                    }
                }
                Definition::PointOnPath { parameter, .. } => {
                    if !parameter.is_finite() {
                        *parameter = 0.5;
                    }
                    *parameter = parameter.clamp(0.0, 1.0);
                }
                Definition::Slider { min, max, value } => {
                    if !min.is_finite() {
                        *min = 0.0;
                    }
                    if !max.is_finite() {
                        *max = 1.0;
                    }
                    if *max < *min {
                        std::mem::swap(min, max);
                    }
                    if !value.is_finite() {
                        *value = *min;
                    }
                    *value = value.clamp(*min, *max);
                }
                Definition::Locus { samples, .. } => {
                    *samples = (*samples).clamp(8, 2000);
                }
                Definition::Function { x_min, x_max, .. }
                | Definition::Extremum { x_min, x_max, .. } => {
                    if x_min.is_some_and(|value| !value.is_finite()) {
                        *x_min = None;
                    }
                    if x_max.is_some_and(|value| !value.is_finite()) {
                        *x_max = None;
                    }
                    if let (Some(a), Some(b)) = (x_min.as_mut(), x_max.as_mut()) {
                        if *b < *a {
                            std::mem::swap(a, b);
                        }
                    }
                }
                Definition::Polygon { points } if points.len() > 512 => {
                    points.truncate(512);
                }
                _ => {}
            }
        }
        let mut unique_names = HashSet::new();
        for object in &mut self.objects {
            let base = object.name.clone();
            let mut candidate = base.clone();
            let mut suffix = object.id;
            while !unique_names.insert(candidate.clone()) {
                candidate = format!("{base}{suffix}");
                suffix += 1;
            }
            object.name = candidate;
        }
        if !self.view.zoom.is_finite() {
            self.view.zoom = 1.0;
        }
        self.view.zoom = self.view.zoom.clamp(0.05, 100.0);
        for value in &mut self.view.center {
            if !value.is_finite() {
                *value = 0.0;
            }
        }
        if let Some(fit) = &mut self.view.fit {
            for value in fit.iter_mut() {
                if !value.is_finite() {
                    *value = 0.0;
                }
            }
            if fit[1] < fit[0] {
                fit.swap(0, 1);
            }
            if fit[3] < fit[2] {
                fit.swap(2, 3);
            }
            if (fit[1] - fit[0]).abs() < 1e-6 {
                fit[1] = fit[0] + 1.0;
            }
            if (fit[3] - fit[2]).abs() < 1e-6 {
                fit[3] = fit[2] + 1.0;
            }
        }
        if let Some(step) = self.view.grid_step {
            if !step.is_finite() || step <= 0.0 {
                self.view.grid_step = None;
            }
        }
    }
    pub fn unsupported_objects(&self) -> Vec<&GeometryObject> {
        self.objects
            .iter()
            .filter(|object| object.is_unsupported())
            .collect()
    }

    pub fn plain_text(&self) -> String {
        self.objects
            .iter()
            .filter_map(|object| object.style.label.as_deref())
            .map(str::trim)
            .filter(|label| !label.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn summary(&self) -> String {
        if self.objects.is_empty() {
            return "Empty construction".to_string();
        }
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for object in &self.objects {
            *counts
                .entry(if object.is_unsupported() {
                    "unsupported"
                } else {
                    object.definition.kind_key()
                })
                .or_default() += 1;
        }
        counts
            .into_iter()
            .map(|(kind, count)| format!("{count} {kind}"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GeometryError {
    NameTaken(String),
    MissingObject(ObjectId),
    InvalidInput(String),
}

impl std::fmt::Display for GeometryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GeometryError::NameTaken(name) => write!(f, "the name {name} is already used"),
            GeometryError::MissingObject(id) => write!(f, "object {id} does not exist"),
            GeometryError::InvalidInput(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for GeometryError {}
