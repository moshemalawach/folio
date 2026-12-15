use std::borrow::Cow;

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, Key, Modifiers, Painter, Pos2, Rect, Shape,
    Stroke, StrokeKind, Ui,
};
use folio_geometry::{
    intersections, nearest_point_on_curve, Condition, Construction, Curve, Definition, DisplayList,
    DrawCommand, Evaluator, GeometryObject, HitPart, LinePattern, ObjectId, Point, PointShape,
    Snap, SnapKind, ViewMode,
};

use crate::canvas::CanvasState;
use crate::i18n::{self, t, Lang};
use crate::icons;
use crate::model::{CanvasDoc, Page};
use crate::theme::{self, Tokens};
use crate::widgets;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolGroup {
    Select,
    Points,
    Lines,
    Circles,
    Measures,
    Transform,
    Graphs,
    View,
}

impl ToolGroup {
    pub const ALL: [ToolGroup; 8] = [
        ToolGroup::Select,
        ToolGroup::Points,
        ToolGroup::Lines,
        ToolGroup::Circles,
        ToolGroup::Measures,
        ToolGroup::Transform,
        ToolGroup::Graphs,
        ToolGroup::View,
    ];

    pub fn label(self) -> Cow<'static, str> {
        match self {
            ToolGroup::Select => t!("geometry-group-select"),
            ToolGroup::Points => t!("geometry-group-points"),
            ToolGroup::Lines => t!("geometry-group-lines"),
            ToolGroup::Circles => t!("geometry-group-circles"),
            ToolGroup::Measures => t!("geometry-group-measures"),
            ToolGroup::Transform => t!("geometry-group-transform"),
            ToolGroup::Graphs => t!("geometry-group-graphs"),
            ToolGroup::View => t!("geometry-group-view"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GeometryTool {
    #[default]
    Select,
    Point,
    PointOnPath,
    Midpoint,
    Intersection,
    Segment,
    Line,
    Ray,
    Perpendicular,
    Parallel,
    PerpendicularBisector,
    AngleBisector,
    Polygon,
    Circle,
    CircleRadius,
    CircleThreePoints,
    Arc,
    Sector,
    Tangent,
    Distance,
    Length,
    Area,
    Angle,
    Slope,
    Reflection,
    Translation,
    Rotation,
    Dilation,
    Slider,
    Locus,
    Function,
    Inequality,
    Extremum,
    FunctionTangent,
    Integral,
    Trace,
    PanZoom,
}

impl GeometryTool {
    pub fn label(self) -> Cow<'static, str> {
        match self {
            GeometryTool::Select => t!("geometry-tool-select"),
            GeometryTool::Point => t!("geometry-tool-point"),
            GeometryTool::PointOnPath => t!("geometry-tool-point-on-path"),
            GeometryTool::Midpoint => t!("geometry-tool-midpoint"),
            GeometryTool::Intersection => t!("geometry-tool-intersection"),
            GeometryTool::Segment => t!("geometry-tool-segment"),
            GeometryTool::Line => t!("geometry-tool-line"),
            GeometryTool::Ray => t!("geometry-tool-ray"),
            GeometryTool::Perpendicular => t!("geometry-tool-perpendicular"),
            GeometryTool::Parallel => t!("geometry-tool-parallel"),
            GeometryTool::PerpendicularBisector => t!("geometry-tool-perpendicular-bisector"),
            GeometryTool::AngleBisector => t!("geometry-tool-angle-bisector"),
            GeometryTool::Polygon => t!("geometry-tool-polygon"),
            GeometryTool::Circle => t!("geometry-tool-circle"),
            GeometryTool::CircleRadius => t!("geometry-tool-circle-radius"),
            GeometryTool::CircleThreePoints => t!("geometry-tool-circle-three-points"),
            GeometryTool::Arc => t!("geometry-tool-arc"),
            GeometryTool::Sector => t!("geometry-tool-sector"),
            GeometryTool::Tangent => t!("geometry-tool-tangent"),
            GeometryTool::Distance => t!("geometry-tool-distance"),
            GeometryTool::Length => t!("geometry-tool-length"),
            GeometryTool::Area => t!("geometry-tool-area"),
            GeometryTool::Angle => t!("geometry-tool-angle"),
            GeometryTool::Slope => t!("geometry-tool-slope"),
            GeometryTool::Reflection => t!("geometry-tool-reflection"),
            GeometryTool::Translation => t!("geometry-tool-translation"),
            GeometryTool::Rotation => t!("geometry-tool-rotation"),
            GeometryTool::Dilation => t!("geometry-tool-dilation"),
            GeometryTool::Slider => t!("geometry-tool-slider"),
            GeometryTool::Locus => t!("geometry-tool-locus"),
            GeometryTool::Function => t!("geometry-tool-function"),
            GeometryTool::Inequality => t!("geometry-tool-inequality"),
            GeometryTool::Extremum => t!("geometry-tool-extremum"),
            GeometryTool::FunctionTangent => t!("geometry-tool-function-tangent"),
            GeometryTool::Integral => t!("geometry-tool-integral"),
            GeometryTool::Trace => t!("geometry-tool-trace"),
            GeometryTool::PanZoom => t!("geometry-tool-pan-zoom"),
        }
    }

    pub fn hint(self) -> Cow<'static, str> {
        match self {
            GeometryTool::Select => t!("geometry-hint-select"),
            GeometryTool::Point => t!("geometry-hint-point"),
            GeometryTool::PointOnPath => t!("geometry-hint-point-on-path"),
            GeometryTool::Midpoint => t!("geometry-hint-two-points"),
            GeometryTool::Intersection => t!("geometry-hint-two-curves"),
            GeometryTool::Segment => t!("geometry-hint-segment"),
            GeometryTool::Line => t!("geometry-hint-line"),
            GeometryTool::Ray => t!("geometry-hint-ray"),
            GeometryTool::Perpendicular => t!("geometry-hint-point-line"),
            GeometryTool::Parallel => t!("geometry-hint-point-line"),
            GeometryTool::PerpendicularBisector => t!("geometry-hint-two-points"),
            GeometryTool::AngleBisector => t!("geometry-hint-three-points"),
            GeometryTool::Polygon => t!("geometry-hint-polygon"),
            GeometryTool::Circle => t!("geometry-hint-circle"),
            GeometryTool::CircleRadius => t!("geometry-hint-circle-radius"),
            GeometryTool::CircleThreePoints => t!("geometry-hint-three-points"),
            GeometryTool::Arc => t!("geometry-hint-arc"),
            GeometryTool::Sector => t!("geometry-hint-sector"),
            GeometryTool::Tangent => t!("geometry-hint-tangent"),
            GeometryTool::Distance => t!("geometry-hint-distance"),
            GeometryTool::Length => t!("geometry-hint-length"),
            GeometryTool::Area => t!("geometry-hint-area"),
            GeometryTool::Angle => t!("geometry-hint-angle"),
            GeometryTool::Slope => t!("geometry-hint-slope"),
            GeometryTool::Reflection => t!("geometry-hint-reflection"),
            GeometryTool::Translation => t!("geometry-hint-translation"),
            GeometryTool::Rotation => t!("geometry-hint-rotation"),
            GeometryTool::Dilation => t!("geometry-hint-dilation"),
            GeometryTool::Slider => t!("geometry-hint-slider"),
            GeometryTool::Locus => t!("geometry-hint-locus"),
            GeometryTool::Function => t!("geometry-hint-function"),
            GeometryTool::Inequality => t!("geometry-hint-inequality"),
            GeometryTool::Extremum => t!("geometry-hint-extremum"),
            GeometryTool::FunctionTangent => t!("geometry-hint-function-tangent"),
            GeometryTool::Integral => t!("geometry-hint-integral"),
            GeometryTool::Trace => t!("geometry-hint-trace"),
            GeometryTool::PanZoom => t!("geometry-hint-pan-zoom"),
        }
    }

    pub fn shortcut(self) -> Option<Key> {
        match self {
            GeometryTool::Select => Some(Key::V),
            GeometryTool::Point => Some(Key::P),
            GeometryTool::PointOnPath => Some(Key::O),
            GeometryTool::Segment => Some(Key::S),
            GeometryTool::Line => Some(Key::L),
            GeometryTool::Ray => Some(Key::Comma),
            GeometryTool::Perpendicular => Some(Key::E),
            GeometryTool::Parallel => Some(Key::R),
            GeometryTool::PerpendicularBisector => Some(Key::B),
            GeometryTool::AngleBisector => Some(Key::Z),
            GeometryTool::Polygon => Some(Key::G),
            GeometryTool::Tangent => Some(Key::N),
            GeometryTool::Circle => Some(Key::C),
            GeometryTool::CircleRadius => Some(Key::U),
            GeometryTool::CircleThreePoints => Some(Key::J),
            GeometryTool::Arc => Some(Key::Q),
            GeometryTool::Sector => Some(Key::W),
            GeometryTool::Midpoint => Some(Key::M),
            GeometryTool::Intersection => Some(Key::I),
            GeometryTool::Distance => Some(Key::D),
            GeometryTool::Length => Some(Key::X),
            GeometryTool::Area => Some(Key::Y),
            GeometryTool::Angle => Some(Key::A),
            GeometryTool::Slope => Some(Key::H),
            GeometryTool::Slider => Some(Key::K),
            GeometryTool::Locus => Some(Key::Num5),
            GeometryTool::Reflection => Some(Key::Num1),
            GeometryTool::Translation => Some(Key::Num2),
            GeometryTool::Rotation => Some(Key::Num3),
            GeometryTool::Dilation => Some(Key::Num4),
            GeometryTool::Function => Some(Key::F),
            GeometryTool::Inequality => Some(Key::Num6),
            GeometryTool::Extremum => Some(Key::Num7),
            GeometryTool::FunctionTangent => Some(Key::Num8),
            GeometryTool::Integral => Some(Key::Num9),
            GeometryTool::Trace => Some(Key::T),
            GeometryTool::PanZoom => Some(Key::Num0),
        }
    }

    pub fn group(self) -> ToolGroup {
        match self {
            GeometryTool::Select => ToolGroup::Select,
            GeometryTool::Point
            | GeometryTool::PointOnPath
            | GeometryTool::Midpoint
            | GeometryTool::Intersection => ToolGroup::Points,
            GeometryTool::Segment
            | GeometryTool::Line
            | GeometryTool::Ray
            | GeometryTool::Perpendicular
            | GeometryTool::Parallel
            | GeometryTool::PerpendicularBisector
            | GeometryTool::AngleBisector
            | GeometryTool::Polygon
            | GeometryTool::Tangent => ToolGroup::Lines,
            GeometryTool::Circle
            | GeometryTool::CircleRadius
            | GeometryTool::CircleThreePoints
            | GeometryTool::Arc
            | GeometryTool::Sector => ToolGroup::Circles,
            GeometryTool::Distance
            | GeometryTool::Length
            | GeometryTool::Area
            | GeometryTool::Angle
            | GeometryTool::Slope
            | GeometryTool::Slider
            | GeometryTool::Locus => ToolGroup::Measures,
            GeometryTool::Reflection
            | GeometryTool::Translation
            | GeometryTool::Rotation
            | GeometryTool::Dilation => ToolGroup::Transform,
            GeometryTool::Function
            | GeometryTool::Inequality
            | GeometryTool::Extremum
            | GeometryTool::FunctionTangent
            | GeometryTool::Integral
            | GeometryTool::Trace => ToolGroup::Graphs,
            GeometryTool::PanZoom => ToolGroup::View,
        }
    }

    pub fn group_tools(group: ToolGroup) -> Vec<GeometryTool> {
        let all = [
            GeometryTool::Select,
            GeometryTool::Point,
            GeometryTool::PointOnPath,
            GeometryTool::Midpoint,
            GeometryTool::Intersection,
            GeometryTool::Segment,
            GeometryTool::Line,
            GeometryTool::Ray,
            GeometryTool::Perpendicular,
            GeometryTool::Parallel,
            GeometryTool::PerpendicularBisector,
            GeometryTool::AngleBisector,
            GeometryTool::Polygon,
            GeometryTool::Tangent,
            GeometryTool::Circle,
            GeometryTool::CircleRadius,
            GeometryTool::CircleThreePoints,
            GeometryTool::Arc,
            GeometryTool::Sector,
            GeometryTool::Distance,
            GeometryTool::Length,
            GeometryTool::Area,
            GeometryTool::Angle,
            GeometryTool::Slope,
            GeometryTool::Slider,
            GeometryTool::Locus,
            GeometryTool::Reflection,
            GeometryTool::Translation,
            GeometryTool::Rotation,
            GeometryTool::Dilation,
            GeometryTool::Function,
            GeometryTool::Inequality,
            GeometryTool::Extremum,
            GeometryTool::FunctionTangent,
            GeometryTool::Integral,
            GeometryTool::Trace,
            GeometryTool::PanZoom,
        ];
        all.into_iter()
            .filter(|tool| tool.group() == group)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PendingClick {
    pub world: Point,
    pub object: Option<ObjectId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragKind {
    Point(ObjectId),
    Slider(ObjectId),
    Pan,
}

#[derive(Debug, Clone)]
pub struct GeometryDrag {
    pub item: u64,
    pub kind: DragKind,
    pub before: CanvasDoc,
    pub last_world: Point,
    pub changed: bool,
}

#[derive(Debug, Clone)]
pub struct SliderAnimation {
    pub item: u64,
    pub slider: ObjectId,
    pub started: f64,
    pub duration: f64,
    pub value: f64,
    pub playing: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TraceState {
    pub curve: ObjectId,
    pub x: f64,
}

#[derive(Debug, Clone)]
pub struct GeometryUiState {
    pub drawer_open: bool,
    pub editing: Option<u64>,
    pub active_item: Option<u64>,
    pub tool: GeometryTool,
    pub active_object: Option<ObjectId>,
    pub pending: Vec<PendingClick>,
    pub pending_objects: Vec<ObjectId>,
    pub input_line: String,
    pub input_error: String,
    pub input_history: Vec<String>,
    pub input_redo: Vec<String>,
    pub object_list_open: bool,
    pub input_open: bool,
    pub properties_open: bool,
    pub drag: Option<GeometryDrag>,
    pub animation: Option<SliderAnimation>,
    pub trace: Option<TraceState>,
    pub message: String,
    pub error: bool,
    pub evaluator: Evaluator,
}

impl Default for GeometryUiState {
    fn default() -> Self {
        Self {
            drawer_open: false,
            editing: None,
            active_item: None,
            tool: GeometryTool::Select,
            active_object: None,
            pending: Vec::new(),
            pending_objects: Vec::new(),
            input_line: String::new(),
            input_error: String::new(),
            input_history: Vec::new(),
            input_redo: Vec::new(),
            object_list_open: true,
            input_open: true,
            properties_open: true,
            drag: None,
            animation: None,
            trace: None,
            message: String::new(),
            error: false,
            evaluator: Evaluator::new(),
        }
    }
}

impl GeometryUiState {
    pub fn reset_for_page(&mut self) {
        self.editing = None;
        self.active_item = None;
        self.active_object = None;
        self.pending.clear();
        self.pending_objects.clear();
        self.drag = None;
        self.animation = None;
        self.trace = None;
        self.evaluator.clear();
        self.input_error.clear();
        self.message.clear();
    }

    pub fn enter_editing(&mut self, item: u64) {
        self.editing = Some(item);
        self.active_item = Some(item);
        self.drawer_open = true;
        self.active_object = None;
        self.pending.clear();
        self.pending_objects.clear();
    }

    pub fn exit_editing(&mut self) {
        self.editing = None;
        self.active_object = None;
        self.pending.clear();
        self.pending_objects.clear();
        self.drag = None;
        self.trace = None;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ToolOutcome {
    None,
    Pending,
    Changed(Vec<ObjectId>),
}

fn hit_object_id(
    snap: &Snap,
    hit: Option<&folio_geometry::Hit>,
    points_only: bool,
) -> Option<ObjectId> {
    if let SnapKind::Point(id) = snap.kind {
        if !points_only {
            return Some(id);
        }
    }
    let hit = hit?;
    match hit.part {
        HitPart::Point => Some(hit.id),
        HitPart::Curve | HitPart::Label if !points_only => Some(hit.id),
        _ => None,
    }
}

fn hit_point_id(
    construction: &Construction,
    snap: &Snap,
    hit: Option<&folio_geometry::Hit>,
) -> Option<ObjectId> {
    if let SnapKind::Point(id) = snap.kind {
        if construction
            .object(id)
            .is_some_and(|object| object.definition.is_point())
        {
            return Some(id);
        }
    }
    if let Some(hit) = hit {
        if hit.part == HitPart::Point {
            if let Some(object) = construction.object(hit.id) {
                if object.definition.is_point() {
                    return Some(hit.id);
                }
            }
        }
    }
    None
}

fn hit_curve_id(
    construction: &Construction,
    hit: Option<&folio_geometry::Hit>,
) -> Option<ObjectId> {
    let hit = hit?;
    if matches!(hit.part, HitPart::Curve | HitPart::Label) {
        if let Some(object) = construction.object(hit.id) {
            if !object.definition.is_point() {
                return Some(hit.id);
            }
        }
    }
    None
}

fn ensure_point(construction: &mut Construction, click: &PendingClick) -> ObjectId {
    if let Some(id) = click.object {
        if construction.object(id).is_some() {
            return id;
        }
    }
    construction.add(Definition::Point {
        x: click.world.x,
        y: click.world.y,
    })
}

fn point_of(construction: &Construction, id: ObjectId) -> Option<Point> {
    let evaluation = construction.evaluate();
    evaluation.point(id)
}

impl GeometryUiState {
    pub fn click(
        &mut self,
        construction: &mut Construction,
        item_id: u64,
        snap: &Snap,
        hit: Option<&folio_geometry::Hit>,
        world: Point,
        _decimal_comma: bool,
    ) -> ToolOutcome {
        if self.editing != Some(item_id) {
            return ToolOutcome::None;
        }
        let tool = self.tool;
        if tool == GeometryTool::Select {
            let selected = if let Some(hit) = hit {
                Some(hit.id)
            } else if let SnapKind::Point(id) = snap.kind {
                Some(id)
            } else {
                None
            };
            self.active_object = selected;
            self.trace = None;
            return ToolOutcome::None;
        }
        if tool == GeometryTool::Trace {
            let Some(curve_id) = hit_curve_id(construction, hit) else {
                self.message = t!("geometry-need-curve").into_owned();
                self.error = true;
                return ToolOutcome::None;
            };
            let is_function = construction
                .object(curve_id)
                .is_some_and(|object| matches!(object.definition, Definition::Function { .. }));
            if !is_function {
                self.message = t!("geometry-need-function").into_owned();
                self.error = true;
                return ToolOutcome::None;
            }
            self.trace = Some(TraceState {
                curve: curve_id,
                x: world.x,
            });
            self.message = String::new();
            self.error = false;
            return ToolOutcome::Pending;
        }
        if tool == GeometryTool::PanZoom {
            return ToolOutcome::None;
        }
        let pending_point = PendingClick {
            world: snap.world,
            object: hit_point_id(construction, snap, hit),
        };
        let clicked_object = hit_object_id(snap, hit, false);
        let clicked_curve =
            hit_curve_id(construction, hit).or(if let SnapKind::Point(id) = snap.kind {
                Some(id)
            } else {
                None
            });
        let fail = |state: &mut GeometryUiState, key: &str| {
            state.message = match key {
                "geometry-need-circle" => t!("geometry-need-circle").into_owned(),
                "geometry-need-curve" => t!("geometry-need-curve").into_owned(),
                "geometry-need-function" => t!("geometry-need-function").into_owned(),
                "geometry-need-line" => t!("geometry-need-line").into_owned(),
                "geometry-need-object" => t!("geometry-need-object").into_owned(),
                "geometry-need-point" => t!("geometry-need-point").into_owned(),
                "geometry-need-point-or-circle" => t!("geometry-need-point-or-circle").into_owned(),
                "geometry-need-point-or-line" => t!("geometry-need-point-or-line").into_owned(),
                "geometry-need-two-curves" => t!("geometry-need-two-curves").into_owned(),
                _ => key.to_string(),
            };
            state.error = true;
            state.pending.clear();
            state.pending_objects.clear();
            ToolOutcome::None
        };
        match tool {
            GeometryTool::Select | GeometryTool::PanZoom | GeometryTool::Trace => ToolOutcome::None,
            GeometryTool::Point => {
                let id = construction.add(Definition::Point {
                    x: snap.world.x,
                    y: snap.world.y,
                });
                self.active_object = Some(id);
                ToolOutcome::Changed(vec![id])
            }
            GeometryTool::PointOnPath => {
                if self.pending.is_empty() {
                    let Some(path) = clicked_curve else {
                        return fail(self, "geometry-need-curve");
                    };
                    if construction
                        .object(path)
                        .is_none_or(|object| object.definition.is_point())
                    {
                        return fail(self, "geometry-need-curve");
                    }
                    self.pending_objects.push(path);
                    self.pending.push(pending_point);
                    self.message = t!("geometry-hint-point-on-path").into_owned();
                    self.error = false;
                    return ToolOutcome::Pending;
                }
                let path = self.pending_objects[0];
                let Some(curve) = construction.evaluate().curve(path) else {
                    return fail(self, "geometry-need-curve");
                };
                let (_, parameter, _) = nearest_point_on_curve(&curve, world);
                let id = construction.add(Definition::PointOnPath { path, parameter });
                self.pending.clear();
                self.pending_objects.clear();
                self.active_object = Some(id);
                ToolOutcome::Changed(vec![id])
            }
            GeometryTool::Midpoint
            | GeometryTool::Segment
            | GeometryTool::Line
            | GeometryTool::Ray
            | GeometryTool::PerpendicularBisector
            | GeometryTool::AngleBisector
            | GeometryTool::Circle
            | GeometryTool::CircleRadius
            | GeometryTool::CircleThreePoints
            | GeometryTool::Arc
            | GeometryTool::Sector
            | GeometryTool::Angle
            | GeometryTool::Slope => {
                self.pending.push(pending_point);
                let needed = match tool {
                    GeometryTool::AngleBisector
                    | GeometryTool::CircleThreePoints
                    | GeometryTool::Arc
                    | GeometryTool::Sector
                    | GeometryTool::Angle => 3,
                    _ => 2,
                };
                if tool == GeometryTool::Midpoint && self.pending.len() == 1 {
                    if let Some(curve_id) = clicked_curve {
                        if let Some(Curve::Segment { a, b }) =
                            construction.evaluate().curve(curve_id)
                        {
                            let a_id = construction.add(Definition::Point { x: a.x, y: a.y });
                            let b_id = construction.add(Definition::Point { x: b.x, y: b.y });
                            let mid = construction.add(Definition::Midpoint { a: a_id, b: b_id });
                            self.pending.clear();
                            self.pending_objects.clear();
                            self.active_object = Some(mid);
                            return ToolOutcome::Changed(vec![a_id, b_id, mid]);
                        }
                    }
                }
                if self.pending.len() < needed {
                    self.message = tool.hint().into_owned();
                    self.error = false;
                    return ToolOutcome::Pending;
                }
                let clicks = std::mem::take(&mut self.pending);
                self.pending_objects.clear();
                let ids: Vec<ObjectId> = clicks
                    .iter()
                    .map(|click| ensure_point(construction, click))
                    .collect();
                let definition = match tool {
                    GeometryTool::Midpoint => Definition::Midpoint {
                        a: ids[0],
                        b: ids[1],
                    },
                    GeometryTool::Segment => Definition::Segment {
                        a: ids[0],
                        b: ids[1],
                    },
                    GeometryTool::Line => Definition::Line {
                        a: ids[0],
                        b: ids[1],
                    },
                    GeometryTool::Ray => Definition::Ray {
                        a: ids[0],
                        b: ids[1],
                    },
                    GeometryTool::PerpendicularBisector => Definition::PerpendicularBisector {
                        a: ids[0],
                        b: ids[1],
                    },
                    GeometryTool::AngleBisector => Definition::AngleBisector {
                        a: ids[0],
                        b: ids[1],
                        c: ids[2],
                    },
                    GeometryTool::Circle => Definition::Circle {
                        center: ids[0],
                        through: ids[1],
                    },
                    GeometryTool::CircleRadius => {
                        let Some(center) = point_of(construction, ids[0]) else {
                            return fail(self, "geometry-need-point");
                        };
                        let Some(through) = point_of(construction, ids[1]) else {
                            return fail(self, "geometry-need-point");
                        };
                        let radius = center.distance(through);
                        Definition::CircleRadius {
                            center: ids[0],
                            radius: folio_expr::format_number(radius, false),
                        }
                    }
                    GeometryTool::CircleThreePoints => Definition::CircleThreePoints {
                        a: ids[0],
                        b: ids[1],
                        c: ids[2],
                    },
                    GeometryTool::Arc => Definition::Arc {
                        center: ids[0],
                        start: ids[1],
                        end: ids[2],
                        counterclockwise: true,
                    },
                    GeometryTool::Sector => Definition::Sector {
                        center: ids[0],
                        start: ids[1],
                        end: ids[2],
                        counterclockwise: true,
                    },
                    GeometryTool::Angle => Definition::Angle {
                        a: ids[0],
                        b: ids[1],
                        c: ids[2],
                    },
                    GeometryTool::Slope => Definition::Slope {
                        a: ids[0],
                        b: ids[1],
                    },
                    _ => unreachable!(),
                };
                let id = construction.add(definition);
                self.active_object = Some(id);
                let mut created = ids;
                created.push(id);
                ToolOutcome::Changed(created)
            }
            GeometryTool::Polygon => {
                if self.pending.len() >= 3 {
                    let closes = self
                        .pending
                        .first()
                        .and_then(|first| first.object)
                        .zip(pending_point.object)
                        .is_some_and(|(a, b)| a == b)
                        || self
                            .pending
                            .first()
                            .is_some_and(|first| first.world.distance(snap.world) <= 0.08);
                    if closes {
                        return self.finish_pending(construction);
                    }
                }
                self.pending.push(pending_point);
                self.message = t!("geometry-hint-polygon").into_owned();
                self.error = false;
                ToolOutcome::Pending
            }
            GeometryTool::Perpendicular | GeometryTool::Parallel => {
                let Some(object) = clicked_object else {
                    return fail(self, "geometry-need-point-or-line");
                };
                self.pending_objects.push(object);
                self.pending.push(pending_point);
                if self.pending.len() < 2 {
                    return ToolOutcome::Pending;
                }
                let objects = std::mem::take(&mut self.pending_objects);
                let clicks = std::mem::take(&mut self.pending);
                let is_point = |id: ObjectId| {
                    construction
                        .object(id)
                        .is_some_and(|object| object.definition.is_point())
                };
                let (point_click, line_id) =
                    if is_point(objects[0]) || clicks[0].object.is_some_and(is_point) {
                        (clicks[0].clone(), objects[1])
                    } else {
                        (clicks[1].clone(), objects[0])
                    };
                if construction
                    .object(line_id)
                    .is_none_or(|object| object.definition.is_point())
                {
                    return fail(self, "geometry-need-line");
                }
                let point_id = ensure_point(construction, &point_click);
                let definition = if tool == GeometryTool::Perpendicular {
                    Definition::Perpendicular {
                        through: point_id,
                        line: line_id,
                    }
                } else {
                    Definition::Parallel {
                        through: point_id,
                        line: line_id,
                    }
                };
                let id = construction.add(definition);
                self.active_object = Some(id);
                ToolOutcome::Changed(vec![point_id, id])
            }
            GeometryTool::Intersection => {
                let Some(curve) = clicked_curve else {
                    return fail(self, "geometry-need-curve");
                };
                if self.pending_objects.is_empty() {
                    self.pending_objects.push(curve);
                    self.message = t!("geometry-hint-two-curves").into_owned();
                    self.error = false;
                    return ToolOutcome::Pending;
                }
                let first = self.pending_objects[0];
                if first == curve {
                    return fail(self, "geometry-need-two-curves");
                }
                let evaluation = construction.evaluate();
                let branch = match (evaluation.curve(first), evaluation.curve(curve)) {
                    (Some(a), Some(b)) => {
                        let set = intersections(&a, &b);
                        set.points
                            .iter()
                            .enumerate()
                            .min_by(|(_, p), (_, q)| {
                                p.distance(world).total_cmp(&q.distance(world))
                            })
                            .map_or(0, |(index, _)| index as u8)
                    }
                    _ => 0,
                };
                let id = construction.add(Definition::Intersection {
                    a: first,
                    b: curve,
                    branch,
                });
                self.pending_objects.clear();
                self.pending.clear();
                self.active_object = Some(id);
                ToolOutcome::Changed(vec![id])
            }
            GeometryTool::Tangent => {
                let Some(object) = clicked_object.or(clicked_curve) else {
                    return fail(self, "geometry-need-point-or-circle");
                };
                self.pending_objects.push(object);
                self.pending.push(pending_point);
                if self.pending.len() < 2 {
                    return ToolOutcome::Pending;
                }
                let objects = std::mem::take(&mut self.pending_objects);
                let clicks = std::mem::take(&mut self.pending);
                let is_point = |id: ObjectId| {
                    construction
                        .object(id)
                        .is_some_and(|object| object.definition.is_point())
                };
                let (point_click, curve_id) = if clicks
                    .first()
                    .and_then(|click| click.object)
                    .is_some_and(is_point)
                    || is_point(objects[0])
                {
                    (clicks[0].clone(), objects[1])
                } else {
                    (clicks[1].clone(), objects[0])
                };
                if construction
                    .object(curve_id)
                    .is_none_or(|object| object.definition.is_point())
                {
                    return fail(self, "geometry-need-circle");
                }
                let point_id = ensure_point(construction, &point_click);
                let id = construction.add(Definition::Tangent {
                    point: point_id,
                    curve: curve_id,
                    branch: 0,
                });
                self.active_object = Some(id);
                ToolOutcome::Changed(vec![point_id, id])
            }
            GeometryTool::Distance | GeometryTool::Reflection | GeometryTool::Locus => {
                let Some(object) = clicked_object.or(clicked_curve) else {
                    return fail(self, "geometry-need-object");
                };
                self.pending_objects.push(object);
                self.pending.push(pending_point);
                if self.pending.len() < 2 {
                    return ToolOutcome::Pending;
                }
                let objects = std::mem::take(&mut self.pending_objects);
                self.pending.clear();
                let definition = match tool {
                    GeometryTool::Distance => Definition::Distance {
                        a: objects[0],
                        b: objects[1],
                    },
                    GeometryTool::Reflection => Definition::Reflection {
                        source: objects[0],
                        mirror: objects[1],
                    },
                    GeometryTool::Locus => Definition::Locus {
                        point: objects[0],
                        driver: objects[1],
                        samples: 120,
                    },
                    _ => unreachable!(),
                };
                let id = construction.add(definition);
                self.active_object = Some(id);
                ToolOutcome::Changed(vec![id])
            }
            GeometryTool::Length | GeometryTool::Area => {
                let Some(curve) = clicked_curve else {
                    return fail(self, "geometry-need-curve");
                };
                if construction
                    .object(curve)
                    .is_some_and(|object| object.definition.is_point())
                {
                    return fail(self, "geometry-need-curve");
                }
                let definition = if tool == GeometryTool::Length {
                    Definition::Length { object: curve }
                } else {
                    Definition::Area { object: curve }
                };
                let id = construction.add(definition);
                self.active_object = Some(id);
                ToolOutcome::Changed(vec![id])
            }
            GeometryTool::Translation => {
                if self.pending.is_empty() {
                    let Some(object) = clicked_object.or(clicked_curve) else {
                        return fail(self, "geometry-need-object");
                    };
                    self.pending_objects.push(object);
                    self.pending.push(pending_point);
                    return ToolOutcome::Pending;
                }
                self.pending.push(pending_point);
                if self.pending.len() < 3 {
                    return ToolOutcome::Pending;
                }
                let source = self.pending_objects[0];
                let from_id = ensure_point(construction, &self.pending[1]);
                let to_id = ensure_point(construction, &self.pending[2]);
                let from = point_of(construction, from_id).unwrap_or(Point::new(0.0, 0.0));
                let to = point_of(construction, to_id).unwrap_or(Point::new(0.0, 0.0));
                self.pending.clear();
                self.pending_objects.clear();
                let id = construction.add(Definition::Translation {
                    source,
                    dx: folio_expr::format_number(to.x - from.x, false),
                    dy: folio_expr::format_number(to.y - from.y, false),
                });
                self.active_object = Some(id);
                ToolOutcome::Changed(vec![id])
            }
            GeometryTool::Rotation | GeometryTool::Dilation => {
                if self.pending.is_empty() {
                    let Some(object) = clicked_object.or(clicked_curve) else {
                        return fail(self, "geometry-need-object");
                    };
                    self.pending_objects.push(object);
                    self.pending.push(pending_point);
                    return ToolOutcome::Pending;
                }
                self.pending.push(pending_point);
                if self.pending.len() < 2 {
                    return ToolOutcome::Pending;
                }
                let source = self.pending_objects[0];
                let center_world = self.pending[1].world;
                let center_id = ensure_point(construction, &self.pending[1]);
                self.pending.clear();
                self.pending_objects.clear();
                let definition = if tool == GeometryTool::Rotation {
                    Definition::Rotation {
                        source,
                        center: center_id,
                        angle_deg: "90".to_string(),
                    }
                } else {
                    let _ = center_world;
                    Definition::Dilation {
                        source,
                        center: center_id,
                        factor: "2".to_string(),
                    }
                };
                let id = construction.add(definition);
                self.active_object = Some(id);
                ToolOutcome::Changed(vec![center_id, id])
            }
            GeometryTool::Slider => {
                let id = construction.add(Definition::Slider {
                    min: 0.0,
                    max: 10.0,
                    value: 5.0,
                });
                self.active_object = Some(id);
                ToolOutcome::Changed(vec![id])
            }
            GeometryTool::Function => {
                let id = construction.add(Definition::Function {
                    expr: "x^2".to_string(),
                    variable: Some("x".to_string()),
                    x_min: None,
                    x_max: None,
                });
                self.active_object = Some(id);
                self.tool = GeometryTool::Select;
                ToolOutcome::Changed(vec![id])
            }
            GeometryTool::Inequality => {
                let id = construction.add(Definition::Inequality {
                    expr: "x^2".to_string(),
                    relation: folio_geometry::Relation::Le,
                    variable: None,
                });
                self.active_object = Some(id);
                self.tool = GeometryTool::Select;
                ToolOutcome::Changed(vec![id])
            }
            GeometryTool::Extremum | GeometryTool::FunctionTangent | GeometryTool::Integral => {
                let Some(curve) = clicked_curve else {
                    return fail(self, "geometry-need-function");
                };
                if !construction
                    .object(curve)
                    .is_some_and(|object| matches!(object.definition, Definition::Function { .. }))
                {
                    return fail(self, "geometry-need-function");
                }
                let definition = match tool {
                    GeometryTool::Extremum => Definition::Extremum {
                        curve,
                        branch: 0,
                        x_min: None,
                        x_max: None,
                    },
                    GeometryTool::FunctionTangent => Definition::FunctionTangent {
                        curve,
                        at: folio_expr::format_number(world.x, false),
                    },
                    GeometryTool::Integral => Definition::Integral {
                        curve,
                        from: folio_expr::format_number(world.x - 1.0, false),
                        to: folio_expr::format_number(world.x + 1.0, false),
                    },
                    _ => unreachable!(),
                };
                let id = construction.add(definition);
                self.active_object = Some(id);
                ToolOutcome::Changed(vec![id])
            }
        }
    }

    pub fn finish_pending(&mut self, construction: &mut Construction) -> ToolOutcome {
        if self.tool == GeometryTool::Polygon && self.pending.len() >= 3 {
            let clicks = std::mem::take(&mut self.pending);
            self.pending_objects.clear();
            let mut ids = Vec::new();
            for click in &clicks {
                let id = ensure_point(construction, click);
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            if ids.len() < 3 {
                return ToolOutcome::None;
            }
            let id = construction.add(Definition::Polygon {
                points: ids.clone(),
            });
            ids.push(id);
            self.active_object = Some(id);
            self.message.clear();
            self.error = false;
            return ToolOutcome::Changed(ids);
        }
        if !self.pending.is_empty() || !self.pending_objects.is_empty() {
            self.pending.clear();
            self.pending_objects.clear();
            return ToolOutcome::Pending;
        }
        ToolOutcome::None
    }

    pub fn cancel_pending(&mut self) -> bool {
        if self.pending.is_empty() && self.pending_objects.is_empty() {
            return false;
        }
        self.pending.clear();
        self.pending_objects.clear();
        self.message.clear();
        self.error = false;
        true
    }

    pub fn drag_kind(
        &mut self,
        construction: &Construction,
        item_id: u64,
        hit: Option<&folio_geometry::Hit>,
        _world: Point,
        slider: Option<(ObjectId, f64)>,
    ) -> Option<DragKind> {
        if self.editing != Some(item_id) {
            return None;
        }
        match self.tool {
            GeometryTool::Select => {
                if let Some((id, _)) = slider {
                    return Some(DragKind::Slider(id));
                }
                let hit = hit?;
                let object = construction.object(hit.id)?;
                if hit.part == HitPart::Point || hit.part == HitPart::Curve {
                    match &object.definition {
                        Definition::Point { .. } => {
                            if hit.part == HitPart::Point {
                                self.active_object = Some(hit.id);
                                return Some(DragKind::Point(hit.id));
                            }
                        }
                        Definition::PointOnPath { path, .. } => {
                            if hit.part == HitPart::Point {
                                let _ = path;
                                self.active_object = Some(hit.id);
                                return Some(DragKind::Point(hit.id));
                            }
                        }
                        Definition::Slider { .. } => {
                            self.active_object = Some(hit.id);
                            return Some(DragKind::Slider(hit.id));
                        }
                        _ => {}
                    }
                }
                None
            }
            GeometryTool::PanZoom => Some(DragKind::Pan),
            _ => None,
        }
    }

    pub fn drag_update(
        &mut self,
        construction: &mut Construction,
        kind: DragKind,
        world: Point,
    ) -> bool {
        match kind {
            DragKind::Point(id) => {
                let Some(object) = construction.object(id) else {
                    return false;
                };
                if let Definition::PointOnPath { path, .. } = object.definition {
                    let Some(curve) = construction.evaluate().curve(path) else {
                        return false;
                    };
                    let (_, parameter, _) = nearest_point_on_curve(&curve, world);
                    return construction.set_parameter(id, parameter).is_ok();
                }
                construction.move_free_point(id, world.x, world.y).is_ok()
            }
            DragKind::Slider(_) => false,
            DragKind::Pan => false,
        }
    }

    pub fn nudge(&mut self, construction: &mut Construction, dx: f64, dy: f64) -> bool {
        let Some(id) = self.active_object else {
            return false;
        };
        let Some(object) = construction.object(id) else {
            return false;
        };
        match object.definition {
            Definition::Point { x, y } => construction.move_free_point(id, x + dx, y + dy).is_ok(),
            Definition::Slider { min, max, value } => {
                let delta = if dx != 0.0 {
                    dx * (max - min) * 0.02
                } else {
                    -dy * (max - min) * 0.02
                };
                construction.set_parameter(id, value + delta).is_ok()
            }
            Definition::PointOnPath { parameter, .. } => {
                let delta = dx * 0.01 - dy * 0.01;
                construction.set_parameter(id, parameter + delta).is_ok()
            }
            _ => false,
        }
    }

    pub fn delete_active(&mut self, construction: &mut Construction) -> bool {
        let Some(id) = self.active_object.take() else {
            return false;
        };
        if construction.remove_cascade(id).is_empty() {
            return false;
        }
        if let Some(animation) = self.animation.take() {
            if animation.slider == id || construction.object(animation.slider).is_none() {
                self.animation = None;
            }
        }
        self.trace = None;
        true
    }

    pub fn tick_animation(&mut self, now: f64) -> bool {
        let Some(animation) = self.animation.as_mut() else {
            return false;
        };
        if !animation.playing {
            return false;
        }
        let elapsed = (now - animation.started).max(0.0);
        let phase = (elapsed / animation.duration.max(0.1)) % 1.0;
        let triangle = if phase < 0.5 {
            phase * 2.0
        } else {
            2.0 - phase * 2.0
        };
        animation.value = triangle;
        true
    }

    pub fn stop_animation(&mut self) -> Option<(u64, ObjectId, f64)> {
        let animation = self.animation.take()?;
        Some((animation.item, animation.slider, animation.value))
    }
}

pub fn paint_display_list(
    painter: &Painter,
    rect: Rect,
    list: &DisplayList,
    t: Tokens,
    selected: Option<ObjectId>,
    editing: bool,
    ui: &Ui,
) {
    folio_geometry::probe::record_draw_call();
    let to_pos = |x: f64, y: f64| pos2(rect.left() + x as f32, rect.top() + y as f32);
    let map_color = |color: [u8; 3]| -> Color32 {
        if t.dark && color.iter().all(|channel| *channel < 90) {
            t.ink
        } else {
            Color32::from_rgb(color[0], color[1], color[2])
        }
    };
    let draw_stroke = |points: Vec<Pos2>,
                       closed: bool,
                       style: &folio_geometry::StrokeStyle,
                       fill: Option<[u8; 3]>| {
        if points.len() < 2 {
            return;
        }
        let color = map_color(style.color);
        let width = (style.width as f32).max(0.75);
        let fill_color = fill.map_or(Color32::TRANSPARENT, |c| {
            let c = map_color(c);
            Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 60)
        });
        if style.pattern == LinePattern::Solid {
            if closed && fill.is_some() {
                painter.add(Shape::convex_polygon(
                    points,
                    fill_color,
                    Stroke::new(width, color),
                ));
            } else {
                painter.add(Shape::Path(egui::epaint::PathShape {
                    points,
                    closed,
                    fill: fill_color,
                    stroke: Stroke::new(width, color).into(),
                }));
            }
            return;
        }
        if closed && fill.is_some() {
            painter.add(Shape::convex_polygon(
                points.clone(),
                fill_color,
                Stroke::NONE,
            ));
        }
        let dash = match style.pattern {
            LinePattern::Dashed => (7.0, 5.0),
            LinePattern::Dotted => (1.5, 4.0),
            LinePattern::DashDot => (9.0, 4.0),
            LinePattern::Solid => (10.0, 0.0),
        };
        let count = if closed {
            points.len()
        } else {
            points.len() - 1
        };
        for index in 0..count {
            let a = points[index];
            let b = points[(index + 1) % points.len()];
            let delta = b - a;
            let length = delta.length();
            if length <= 0.01 {
                continue;
            }
            let mut at = 0.0;
            let mut draw = true;
            let mut guard = 0;
            while at < length && guard < 1000 {
                guard += 1;
                let step = if draw { dash.0 } else { dash.1 };
                let end = (at + step).min(length);
                if draw {
                    painter.line_segment(
                        [a + delta * (at / length), a + delta * (end / length)],
                        Stroke::new(width, color),
                    );
                }
                at = end;
                draw = !draw;
            }
        }
    };
    for command in &list.commands {
        match command {
            DrawCommand::Polyline {
                points,
                stroke,
                fill,
                closed,
                ..
            } => {
                let content: Vec<Pos2> = points.iter().map(|(x, y)| to_pos(*x, *y)).collect();
                if let Some(style) = stroke {
                    draw_stroke(content, *closed, style, *fill);
                } else if let Some(fill) = fill {
                    let color = map_color(*fill);
                    painter.add(Shape::convex_polygon(
                        content,
                        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 60),
                        Stroke::NONE,
                    ));
                }
            }
            DrawCommand::Region {
                points,
                color,
                alpha,
                ..
            } => {
                let content: Vec<Pos2> = points.iter().map(|(x, y)| to_pos(*x, *y)).collect();
                let color = map_color(*color);
                let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), *alpha);
                if content.len() >= 3 {
                    painter.add(Shape::convex_polygon(content, fill, Stroke::NONE));
                }
            }
            DrawCommand::Circle {
                id,
                center,
                radius,
                stroke,
                fill,
            } => {
                let center = to_pos(center.0, center.1);
                let radius = *radius as f32;
                let fill = fill.map(|color| {
                    let color = map_color(color);
                    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 60)
                });
                if let Some(fill) = fill {
                    painter.circle_filled(center, radius, fill);
                }
                if let Some(style) = stroke {
                    let color = map_color(style.color);
                    let color = if selected == Some(*id) && editing {
                        t.accent
                    } else {
                        color
                    };
                    let width = (style.width as f32).max(0.75);
                    if style.pattern == LinePattern::Solid {
                        painter.circle_stroke(center, radius, Stroke::new(width, color));
                    } else {
                        let segments = ((radius * 1.5) as usize).clamp(24, 240);
                        let mut points = Vec::with_capacity(segments + 1);
                        for step in 0..=segments {
                            let angle = std::f32::consts::TAU * step as f32 / segments as f32;
                            points.push(center + vec2(radius * angle.cos(), radius * angle.sin()));
                        }
                        for index in 0..segments {
                            if index % 3 == 0 {
                                painter.line_segment(
                                    [points[index], points[index + 1]],
                                    Stroke::new(width, color),
                                );
                            }
                        }
                    }
                }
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
                let center = to_pos(center.0, center.1);
                let radius = *radius as f32;
                let steps = ((sweep.abs() * 48.0).ceil() as usize).clamp(8, 512);
                let mut points = Vec::with_capacity(steps + 2);
                points.push(center);
                for step in 0..=steps {
                    let angle = *start_angle as f32 + *sweep as f32 * step as f32 / steps as f32;
                    points.push(center + vec2(radius * angle.cos(), radius * angle.sin()));
                }
                if fill.is_some() {
                    let color = map_color(fill.unwrap_or([220, 228, 240]));
                    painter.add(Shape::convex_polygon(
                        points.clone(),
                        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 55),
                        Stroke::NONE,
                    ));
                }
                if let Some(style) = stroke {
                    let color = if selected == Some(*id) && editing {
                        t.accent
                    } else {
                        map_color(style.color)
                    };
                    painter.add(Shape::Path(egui::epaint::PathShape {
                        points,
                        closed: fill.is_some(),
                        fill: Color32::TRANSPARENT,
                        stroke: Stroke::new(style.width as f32, color).into(),
                    }));
                }
            }
            DrawCommand::Point {
                id,
                at,
                radius,
                color,
                shape,
            } => {
                let center = to_pos(at.0, at.1);
                let color = if selected == Some(*id) && editing {
                    t.accent
                } else {
                    map_color(*color)
                };
                let radius = (*radius as f32).max(2.5);
                match shape {
                    PointShape::Circle => {
                        painter.circle_filled(center, radius, color);
                        painter.circle_stroke(center, radius, Stroke::new(1.0, t.raised));
                    }
                    PointShape::Square => {
                        painter.rect_filled(
                            Rect::from_center_size(center, vec2(radius * 2.0, radius * 2.0)),
                            CornerRadius::same(1),
                            color,
                        );
                    }
                    PointShape::Cross => {
                        painter.line_segment(
                            [center - vec2(radius, 0.0), center + vec2(radius, 0.0)],
                            Stroke::new(2.0, color),
                        );
                        painter.line_segment(
                            [center - vec2(0.0, radius), center + vec2(0.0, radius)],
                            Stroke::new(2.0, color),
                        );
                    }
                }
            }
            DrawCommand::Label { id, label } => {
                let color = if selected == Some(*id) && editing {
                    t.accent
                } else {
                    map_color(label.color)
                };
                let anchor = match label.anchor {
                    folio_geometry::TextAnchor::Start => Align2::LEFT_CENTER,
                    folio_geometry::TextAnchor::Middle => Align2::CENTER_CENTER,
                    folio_geometry::TextAnchor::End => Align2::RIGHT_CENTER,
                };
                painter.text(
                    to_pos(label.at.0, label.at.1),
                    anchor,
                    &label.text,
                    theme::body(label.size as f32),
                    color,
                );
            }
            DrawCommand::Slider {
                id,
                rect: slider,
                min,
                max,
                value,
                label,
                color,
            } => {
                let track = Rect::from_min_size(
                    to_pos(slider.0, slider.1),
                    vec2(slider.2 as f32, slider.3 as f32),
                );
                let mid = track.center().y;
                let fraction = if max > min {
                    ((value - min) / (max - min)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let knob_x = track.left() + 8.0 + fraction as f32 * (track.width() - 16.0).max(1.0);
                let color = map_color(*color);
                painter.line_segment(
                    [
                        pos2(track.left() + 8.0, mid),
                        pos2(track.right() - 8.0, mid),
                    ],
                    Stroke::new(2.0, color),
                );
                painter.circle_filled(pos2(knob_x, mid), 6.0, color);
                painter.text(
                    pos2(track.left() + 8.0, track.top() - 2.0),
                    Align2::LEFT_BOTTOM,
                    label,
                    theme::body(12.0),
                    t.ink,
                );
                let _ = id;
            }
        }
    }
    if editing {
        painter.rect_stroke(
            rect,
            CornerRadius::same(3),
            Stroke::new(1.0, t.accent),
            StrokeKind::Inside,
        );
    }
    let _ = ui;
}

fn local_to_scene(rect: Rect, local: Pos2) -> Pos2 {
    rect.min + local.to_vec2()
}

pub fn set_tool(state: &mut GeometryUiState, tool: GeometryTool) {
    state.tool = tool;
    state.pending.clear();
    state.pending_objects.clear();
    state.message = tool.hint().into_owned();
    state.error = false;
}

pub fn handle_shortcuts(ctx: &egui::Context, page: &mut Page, state: &mut CanvasState) -> bool {
    if state.covered || ctx.egui_wants_keyboard_input() {
        return false;
    }
    let Some(item_id) = state.geometry.editing else {
        return false;
    };
    if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter)) {
        let before = page.canvas.clone();
        let outcome = page
            .canvas
            .item_mut(item_id)
            .and_then(|item| item.kind.geometry_mut())
            .map(|construction| state.geometry.finish_pending(construction))
            .unwrap_or(ToolOutcome::None);
        if let ToolOutcome::Changed(_) = outcome {
            state.push_snapshot(&before);
            return true;
        }
        return false;
    }
    if state.geometry.active_object.is_some()
        && (ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Backspace))
            || ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Delete)))
    {
        let before = page.canvas.clone();
        let changed = page
            .canvas
            .item_mut(item_id)
            .and_then(|item| item.kind.geometry_mut())
            .is_some_and(|construction| state.geometry.delete_active(construction));
        if changed {
            state.push_snapshot(&before);
            state.far = None;
            return true;
        }
        return false;
    }
    let mut moved = false;
    let step = if ctx.input(|input| input.modifiers.shift) {
        1.0
    } else {
        0.1
    };
    let mut delta = Point::new(0.0, 0.0);
    if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowLeft)) {
        delta.x -= step;
    }
    if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowRight)) {
        delta.x += step;
    }
    if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowUp)) {
        delta.y += step;
    }
    if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowDown)) {
        delta.y -= step;
    }
    if delta.x != 0.0 || delta.y != 0.0 {
        let before = page.canvas.clone();
        if let Some(construction) = page
            .canvas
            .item_mut(item_id)
            .and_then(|item| item.kind.geometry_mut())
        {
            moved = state.geometry.nudge(construction, delta.x, delta.y);
        }
        if moved {
            state.push_snapshot(&before);
            state.far = None;
            return true;
        }
    }
    let up = ctx.input_mut(|input| input.consume_key(Modifiers::ALT, Key::ArrowUp));
    let down = ctx.input_mut(|input| input.consume_key(Modifiers::ALT, Key::ArrowDown));
    if up || down {
        let Some(construction) = page
            .canvas
            .item(item_id)
            .and_then(|item| item.kind.geometry())
        else {
            return false;
        };
        let ids: Vec<ObjectId> = construction
            .objects
            .iter()
            .map(|object| object.id)
            .collect();
        if !ids.is_empty() {
            let current = state
                .geometry
                .active_object
                .and_then(|id| ids.iter().position(|candidate| *candidate == id));
            let next = match current {
                Some(index) if up => index.saturating_sub(1),
                Some(index) if down => (index + 1) % ids.len(),
                _ => 0,
            };
            let id = ids[next];
            state.geometry.active_object = Some(id);
            state.geometry.message = format!(
                "{} {}",
                t!("geometry-object-selected"),
                construction
                    .object(id)
                    .map(|object| object.name.as_str())
                    .unwrap_or("")
            );
            state.geometry.error = false;
        }
    }
    if ctx.input_mut(|input| input.consume_key(Modifiers::ALT, Key::H)) {
        if let Some(id) = state.geometry.active_object {
            let before = page.canvas.clone();
            let changed = page
                .canvas
                .item_mut(item_id)
                .and_then(|item| item.kind.geometry_mut())
                .is_some_and(|construction| {
                    let visible = construction
                        .object(id)
                        .map(|object| object.style.visible)
                        .unwrap_or(true);
                    construction
                        .set_style(id, |style| style.visible = !visible)
                        .is_ok()
                });
            if changed {
                state.push_snapshot(&before);
                state.far = None;
                return true;
            }
        }
    }
    for tool in [
        GeometryTool::Select,
        GeometryTool::Point,
        GeometryTool::PointOnPath,
        GeometryTool::Midpoint,
        GeometryTool::Intersection,
        GeometryTool::Segment,
        GeometryTool::Line,
        GeometryTool::Ray,
        GeometryTool::Perpendicular,
        GeometryTool::Parallel,
        GeometryTool::PerpendicularBisector,
        GeometryTool::AngleBisector,
        GeometryTool::Polygon,
        GeometryTool::Tangent,
        GeometryTool::Circle,
        GeometryTool::CircleRadius,
        GeometryTool::CircleThreePoints,
        GeometryTool::Arc,
        GeometryTool::Sector,
        GeometryTool::Distance,
        GeometryTool::Length,
        GeometryTool::Area,
        GeometryTool::Angle,
        GeometryTool::Slope,
        GeometryTool::Slider,
        GeometryTool::Locus,
        GeometryTool::Reflection,
        GeometryTool::Translation,
        GeometryTool::Rotation,
        GeometryTool::Dilation,
        GeometryTool::Function,
        GeometryTool::Inequality,
        GeometryTool::Extremum,
        GeometryTool::FunctionTangent,
        GeometryTool::Integral,
        GeometryTool::Trace,
        GeometryTool::PanZoom,
    ] {
        if let Some(key) = tool.shortcut() {
            if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key)) {
                set_tool(&mut state.geometry, tool);
                ctx.request_repaint();
                return false;
            }
        }
    }
    false
}

pub fn handle_escape(state: &mut CanvasState) -> bool {
    if state.geometry.editing.is_none() && state.geometry.pending.is_empty() {
        return false;
    }
    if state.geometry.cancel_pending() {
        return false;
    }
    let left_tool = state.geometry.tool != GeometryTool::Select;
    if left_tool {
        state.geometry.tool = GeometryTool::Select;
        state.geometry.message.clear();
        state.geometry.error = false;
        return false;
    }
    if state.geometry.active_object.take().is_some() {
        return false;
    }
    if state.geometry.editing.take().is_some() {
        state.geometry.trace = None;
        return false;
    }
    false
}

fn kind_label(definition: &Definition) -> Cow<'static, str> {
    match definition.kind_key() {
        "point" => t!("geometry-kind-point"),
        "point-on-path" => t!("geometry-kind-point-on-path"),
        "segment" => t!("geometry-kind-segment"),
        "line" => t!("geometry-kind-line"),
        "ray" => t!("geometry-kind-ray"),
        "midpoint" => t!("geometry-kind-midpoint"),
        "perpendicular" => t!("geometry-kind-perpendicular"),
        "parallel" => t!("geometry-kind-parallel"),
        "perpendicular-bisector" => t!("geometry-kind-perpendicular-bisector"),
        "angle-bisector" => t!("geometry-kind-angle-bisector"),
        "circle" => t!("geometry-kind-circle"),
        "arc" => t!("geometry-kind-arc"),
        "sector" => t!("geometry-kind-sector"),
        "polygon" => t!("geometry-kind-polygon"),
        "intersection" => t!("geometry-kind-intersection"),
        "measurement" => t!("geometry-kind-measurement"),
        "tangent" => t!("geometry-kind-tangent"),
        "reflection" => t!("geometry-kind-reflection"),
        "translation" => t!("geometry-kind-translation"),
        "rotation" => t!("geometry-kind-rotation"),
        "dilation" => t!("geometry-kind-dilation"),
        "function" => t!("geometry-kind-function"),
        "inequality" => t!("geometry-kind-inequality"),
        "extremum" => t!("geometry-kind-extremum"),
        "function-tangent" => t!("geometry-kind-function-tangent"),
        "locus" => t!("geometry-kind-locus"),
        _ => Cow::Borrowed("object"),
    }
}

pub fn drawer(ui: &mut Ui, t: Tokens, page: &mut Page, canvas: &mut CanvasState, now: f64) -> bool {
    let mut geom = std::mem::take(&mut canvas.geometry);
    let changed = egui::ScrollArea::vertical()
        .id_salt(("geometry-drawer-scroll", page.id.as_str()))
        .auto_shrink([false, false])
        .show(ui, |ui| drawer_inner(ui, t, page, canvas, &mut geom, now))
        .inner;
    canvas.geometry = geom;
    changed
}

fn active_geometry_item(page: &Page, geom: &GeometryUiState) -> Option<u64> {
    geom.active_item
        .filter(|id| {
            page.canvas
                .item(*id)
                .is_some_and(|item| item.kind.is_geometry())
        })
        .or_else(|| {
            page.canvas
                .items
                .iter()
                .find(|item| item.kind.is_geometry())
                .map(|item| item.id)
        })
}

fn push_change(canvas: &mut CanvasState, before: &CanvasDoc) {
    canvas.push_snapshot(before);
}

fn drawer_inner(
    ui: &mut Ui,
    t: Tokens,
    page: &mut Page,
    canvas: &mut CanvasState,
    geom: &mut GeometryUiState,
    now: f64,
) -> bool {
    let mut changed = false;
    for item in page.canvas.items.iter() {
        if item.kind.is_geometry() && geom.active_item.is_none() {
            geom.active_item = Some(item.id);
        }
    }
    let active = active_geometry_item(page, geom);
    if geom.active_item != active {
        geom.active_item = active;
    }
    geom.drawer_open = true;
    let width = ui.available_width();
    ui.horizontal(|ui| {
        ui.label(
            eframe::egui::RichText::new(t!("geometry-drawer-title"))
                .font(theme::ui(14.0))
                .strong()
                .color(t.ink),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::icon_button_sized(ui, icons::X, &t!("geometry-drawer-close"), 24.0, 12.0, t)
                .clicked()
            {
                geom.drawer_open = false;
            }
        });
    });
    if !geom.drawer_open {
        return changed;
    }
    let Some(item_id) = active else {
        ui.label(
            eframe::egui::RichText::new(t!("geometry-no-construction"))
                .font(theme::ui(12.5))
                .color(t.muted),
        );
        return changed;
    };
    geom.active_item = Some(item_id);
    let Some(item) = page.canvas.item(item_id) else {
        return changed;
    };
    let decimal_comma = i18n::lang() == Lang::Fr;
    let view_mode = item
        .kind
        .geometry()
        .map(|construction| construction.view.mode)
        .unwrap_or(ViewMode::Fixed);
    let rail = width < 190.0;
    ui.add_space(4.0);

    ui.horizontal_wrapped(|ui| {
        for group in ToolGroup::ALL {
            let label = group.label();
            ui.menu_button(label, |ui| {
                for tool in GeometryTool::group_tools(group) {
                    let label = tool.shortcut().map_or_else(
                        || tool.label().into_owned(),
                        |key| format!("{} ({})", tool.label(), key.name()),
                    );
                    let selected = geom.tool == tool;
                    if ui
                        .add(egui::Button::new(label).selected(selected))
                        .on_hover_text(tool.hint())
                        .clicked()
                    {
                        set_tool(geom, tool);
                        ui.close();
                    }
                }
            });
        }
    });
    if !rail {
        ui.horizontal_wrapped(|ui| {
            for tool in GeometryTool::group_tools(geom.tool.group()) {
                let label = tool.shortcut().map_or_else(
                    || tool.label().into_owned(),
                    |key| format!("{} ({})", tool.label(), key.name()),
                );
                let selected = geom.tool == tool;
                let button =
                    egui::Button::new(eframe::egui::RichText::new(label).font(theme::ui(11.5)))
                        .selected(selected)
                        .wrap_mode(egui::TextWrapMode::Extend);
                if ui.add(button).on_hover_text(tool.hint()).clicked() {
                    set_tool(geom, tool);
                }
            }
        });
    }
    ui.add_space(4.0);
    ui.label(
        eframe::egui::RichText::new(format!("{} · {}", geom.tool.label(), geom.tool.hint()))
            .font(theme::ui(11.5))
            .color(t.muted),
    );
    if !geom.message.is_empty() {
        ui.label(
            eframe::egui::RichText::new(&geom.message)
                .font(theme::ui(11.5))
                .color(if geom.error { t.danger } else { t.accent }),
        );
    }
    ui.separator();

    let scale_label = match view_mode {
        ViewMode::Fixed => t!("geometry-scale-fixed"),
        ViewMode::Fit => t!("geometry-scale-fit"),
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(
            eframe::egui::RichText::new(scale_label)
                .font(theme::ui(11.5))
                .color(t.muted),
        );
        let fixed_selected = view_mode == ViewMode::Fixed;
        if ui
            .add(egui::Button::new(t!("geometry-view-fixed")).selected(fixed_selected))
            .clicked()
            && !fixed_selected
        {
            let before = page.canvas.clone();
            if let Some(construction) = page
                .canvas
                .item_mut(item_id)
                .and_then(|item| item.kind.geometry_mut())
            {
                construction.view.set_fixed();
                push_change(canvas, &before);
                changed = true;
            }
        }
        let fit_selected = view_mode == ViewMode::Fit;
        if ui
            .add(egui::Button::new(t!("geometry-view-fit")).selected(fit_selected))
            .clicked()
            && !fit_selected
        {
            let before = page.canvas.clone();
            if let Some(construction) = page
                .canvas
                .item_mut(item_id)
                .and_then(|item| item.kind.geometry_mut())
            {
                construction.view.fit_to(-10.0, 10.0, -6.0, 6.0);
                push_change(canvas, &before);
                changed = true;
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        let (axes, grid) = page
            .canvas
            .item(item_id)
            .and_then(|item| item.kind.geometry())
            .map(|construction| (construction.view.show_axes, construction.view.show_grid))
            .unwrap_or((false, false));
        if ui
            .checkbox(&mut { axes }, t!("geometry-show-axes"))
            .changed()
        {
            let before = page.canvas.clone();
            if let Some(construction) = page
                .canvas
                .item_mut(item_id)
                .and_then(|item| item.kind.geometry_mut())
            {
                construction.view.show_axes = !axes;
                push_change(canvas, &before);
                changed = true;
            }
        }
        if ui
            .checkbox(&mut { grid }, t!("geometry-show-grid"))
            .changed()
        {
            let before = page.canvas.clone();
            if let Some(construction) = page
                .canvas
                .item_mut(item_id)
                .and_then(|item| item.kind.geometry_mut())
            {
                construction.view.show_grid = !grid;
                push_change(canvas, &before);
                changed = true;
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button(t!("geometry-zoom-out")).clicked() {
            let before = page.canvas.clone();
            if let Some(construction) = page
                .canvas
                .item_mut(item_id)
                .and_then(|item| item.kind.geometry_mut())
            {
                construction.view.zoom = (construction.view.zoom / 1.2).clamp(0.05, 100.0);
                push_change(canvas, &before);
                changed = true;
            }
        }
        if ui.button(t!("geometry-zoom-in")).clicked() {
            let before = page.canvas.clone();
            if let Some(construction) = page
                .canvas
                .item_mut(item_id)
                .and_then(|item| item.kind.geometry_mut())
            {
                construction.view.zoom = (construction.view.zoom * 1.2).clamp(0.05, 100.0);
                push_change(canvas, &before);
                changed = true;
            }
        }
        if ui.button(t!("geometry-export-svg")).clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name("construction.svg")
                .save_file()
            {
                if let Some(item) = page.canvas.item(item_id) {
                    if let Some(construction) = item.kind.geometry() {
                        let svg = construction.to_svg(
                            item.width as f64,
                            item.height as f64,
                            decimal_comma,
                        );
                        if std::fs::write(&path, svg).is_ok() {
                            geom.message =
                                t!("geometry-exported", path = path.display().to_string())
                                    .into_owned();
                            geom.error = false;
                        }
                    }
                }
            }
        }
        if ui.button(t!("geometry-export-png")).clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name("construction.png")
                .save_file()
            {
                if let Some(item) = page.canvas.item(item_id) {
                    if let Some(construction) = item.kind.geometry() {
                        let png = construction.to_png(
                            item.width as f64,
                            item.height as f64,
                            2.0,
                            decimal_comma,
                        );
                        if std::fs::write(&path, png).is_ok() {
                            geom.message =
                                t!("geometry-exported", path = path.display().to_string())
                                    .into_owned();
                            geom.error = false;
                        }
                    }
                }
            }
        }
    });
    ui.separator();

    if geom.object_list_open {
        egui::CollapsingHeader::new(t!("geometry-objects"))
            .default_open(geom.object_list_open)
            .show(ui, |ui| {
                let evaluation = page
                    .canvas
                    .item(item_id)
                    .and_then(|item| item.kind.geometry())
                    .map(Construction::evaluate);
                let Some(evaluation) = evaluation else {
                    return;
                };
                let list = page.canvas.item(item_id).unwrap();
                let _ = list;
                let rows: Vec<(GeometryObject, String, String, bool)> = page
                    .canvas
                    .item(item_id)
                    .and_then(|item| item.kind.geometry())
                    .map(|construction| {
                        construction
                            .objects
                            .iter()
                            .map(|object| {
                                let eval = evaluation.object(object.id);
                                let value = eval
                                    .map(|eval| eval.display_value(decimal_comma))
                                    .unwrap_or_default();
                                let state = eval
                                    .map(|eval| match &eval.state {
                                        folio_geometry::State::Valid => match eval.condition {
                                            Condition::Normal => "valid",
                                            Condition::Tangent => "tangent",
                                            Condition::Coincident => "coincident",
                                            Condition::Degenerate => "degenerate",
                                            Condition::NearlyDegenerate => "nearly-degenerate",
                                        },
                                        folio_geometry::State::Undefined => "undefined",
                                        folio_geometry::State::Failed(_) => "failed",
                                    })
                                    .unwrap_or("unknown");
                                (
                                    object.clone(),
                                    value,
                                    state.to_string(),
                                    object.is_unsupported(),
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let mut requested_delete: Option<ObjectId> = None;
                let mut requested_select: Option<ObjectId> = None;
                let mut requested_visibility: Option<(ObjectId, bool)> = None;
                for (object, value, state, unsupported) in rows {
                    let selected = geom.active_object == Some(object.id);
                    ui.horizontal(|ui| {
                        let mut visible = object.style.visible;
                        if unsupported {
                            ui.label(icons::MATH_OPERATIONS);
                        } else if ui.checkbox(&mut visible, "").changed() {
                            requested_visibility = Some((object.id, visible));
                        }
                        let label = if unsupported {
                            format!("{} (unsupported)", object.name)
                        } else if value.is_empty() {
                            format!("{} · {}", object.name, state)
                        } else {
                            format!("{} = {}", object.name, value)
                        };
                        let button = ui.add(
                            egui::Button::new(
                                eframe::egui::RichText::new(label).font(theme::ui(12.0)),
                            )
                            .selected(selected),
                        );
                        if button.clicked() {
                            requested_select = Some(object.id);
                        }
                        if !unsupported {
                            let delete_label = format!("{} {}", t!("common-delete"), object.name);
                            if ui
                                .add_enabled(true, egui::Button::new(icons::TRASH).small())
                                .on_hover_text(delete_label)
                                .clicked()
                            {
                                requested_delete = Some(object.id);
                            }
                        }
                    });
                }
                if let Some(id) = requested_select {
                    geom.active_object = Some(id);
                    geom.message.clear();
                    geom.error = false;
                }
                if let Some((id, visible)) = requested_visibility {
                    let before = page.canvas.clone();
                    if let Some(construction) = page
                        .canvas
                        .item_mut(item_id)
                        .and_then(|item| item.kind.geometry_mut())
                    {
                        if construction
                            .set_style(id, |style| style.visible = visible)
                            .is_ok()
                        {
                            push_change(canvas, &before);
                            changed = true;
                        }
                    }
                }
                if let Some(id) = requested_delete {
                    let before = page.canvas.clone();
                    if let Some(construction) = page
                        .canvas
                        .item_mut(item_id)
                        .and_then(|item| item.kind.geometry_mut())
                    {
                        construction.remove_cascade(id);
                        if geom.active_object == Some(id) {
                            geom.active_object = None;
                        }
                        push_change(canvas, &before);
                        changed = true;
                    }
                }
            });
    }
    if geom.input_open {
        egui::CollapsingHeader::new(t!("geometry-input"))
            .default_open(geom.input_open)
            .show(ui, |ui| {
                let field_id = egui::Id::unique(("geometry-input-line", page.id.as_str()));
                let response = ui.add(
                    egui::TextEdit::singleline(&mut geom.input_line)
                        .id(field_id)
                        .hint_text(t!("geometry-input-hint"))
                        .desired_width(ui.available_width()),
                );
                let enter =
                    response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                if enter || ui.button(t!("geometry-input-add")).clicked() {
                    let line = geom.input_line.trim().to_string();
                    if !line.is_empty() {
                        let before = page.canvas.clone();
                        let result = page
                            .canvas
                            .item_mut(item_id)
                            .and_then(|item| item.kind.geometry_mut())
                            .map(|construction| construction.input(&line, decimal_comma));
                        match result {
                            Some(Ok(outcome)) => {
                                if !outcome.ids.is_empty() {
                                    geom.input_history.push(line.clone());
                                    geom.input_redo.clear();
                                    geom.input_line.clear();
                                    if let Some(first) = outcome.ids.first() {
                                        geom.active_object = Some(*first);
                                    }
                                    push_change(canvas, &before);
                                    geom.input_error.clear();
                                    changed = true;
                                }
                            }
                            Some(Err(error)) => {
                                geom.input_error = error.to_string();
                            }
                            None => {}
                        }
                    }
                }
                if !geom.input_error.is_empty() {
                    ui.label(
                        eframe::egui::RichText::new(&geom.input_error)
                            .font(theme::ui(11.5))
                            .color(t.danger),
                    );
                }
                ui.label(
                    eframe::egui::RichText::new(t!("geometry-input-help"))
                        .font(theme::ui(11.0))
                        .color(t.muted),
                );
            });
    }
    if geom.properties_open {
        egui::CollapsingHeader::new(t!("geometry-properties"))
            .default_open(geom.properties_open)
            .show(ui, |ui| {
                let Some(active_id) = geom.active_object else {
                    ui.label(
                        eframe::egui::RichText::new(t!("geometry-select-object"))
                            .font(theme::ui(12.0))
                            .color(t.muted),
                    );
                    return;
                };
                let Some(construction) = page
                    .canvas
                    .item(item_id)
                    .and_then(|item| item.kind.geometry())
                    .cloned()
                else {
                    return;
                };
                let Some(object) = construction.object(active_id) else {
                    geom.active_object = None;
                    return;
                };
                let mut before = page.canvas.clone();
                let mut mutate = false;
                let mut style = object.style.clone();
                let name = object.name.clone();
                let definition = object.definition.clone();
                let evaluation = construction.evaluate();
                let eval = evaluation.object(active_id);
                ui.horizontal(|ui| {
                    ui.label(
                        eframe::egui::RichText::new(format!(
                            "{} · {}",
                            name,
                            kind_label(&definition)
                        ))
                        .font(theme::ui(12.5))
                        .color(t.ink),
                    );
                });
                if let Some(eval) = eval {
                    ui.label(
                        eframe::egui::RichText::new(format!(
                            "{} · {}",
                            eval.display_value(decimal_comma),
                            match &eval.state {
                                folio_geometry::State::Valid =>
                                    t!("geometry-state-valid").into_owned(),
                                folio_geometry::State::Undefined =>
                                    t!("geometry-state-undefined").into_owned(),
                                folio_geometry::State::Failed(_) =>
                                    t!("geometry-state-failed").into_owned(),
                            }
                        ))
                        .font(theme::ui(11.5))
                        .color(if eval.state.is_valid() {
                            t.muted
                        } else {
                            t.danger
                        }),
                    );
                }
                ui.horizontal(|ui| {
                    ui.label(t!("geometry-label"));
                    let mut label = style.label.clone().unwrap_or_default();
                    if ui
                        .add(egui::TextEdit::singleline(&mut label).desired_width(120.0))
                        .changed()
                    {
                        style.label = if label.trim().is_empty() {
                            None
                        } else {
                            Some(label.trim().to_string())
                        };
                        mutate = true;
                    }
                });
                ui.horizontal(|ui| {
                    if ui
                        .checkbox(&mut style.visible, t!("geometry-visible"))
                        .changed()
                    {
                        mutate = true;
                    }
                    if ui
                        .checkbox(&mut style.show_label, t!("geometry-show-label"))
                        .changed()
                    {
                        mutate = true;
                    }
                    if ui.checkbox(&mut style.bold, t!("geometry-bold")).changed() {
                        mutate = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(t!("geometry-color"));
                    let mut rgb = [
                        style.color[0] as f32 / 255.0,
                        style.color[1] as f32 / 255.0,
                        style.color[2] as f32 / 255.0,
                    ];
                    if ui.color_edit_button_rgb(&mut rgb).changed() {
                        style.color = [
                            (rgb[0] * 255.0).round() as u8,
                            (rgb[1] * 255.0).round() as u8,
                            (rgb[2] * 255.0).round() as u8,
                        ];
                        mutate = true;
                    }
                    let pattern_label = match style.line_pattern {
                        LinePattern::Solid => t!("geometry-pattern-solid"),
                        LinePattern::Dashed => t!("geometry-pattern-dashed"),
                        LinePattern::Dotted => t!("geometry-pattern-dotted"),
                        LinePattern::DashDot => t!("geometry-pattern-dashdot"),
                    };
                    egui::ComboBox::from_id_salt("geometry-pattern")
                        .selected_text(pattern_label)
                        .show_ui(ui, |ui| {
                            for pattern in [
                                LinePattern::Solid,
                                LinePattern::Dashed,
                                LinePattern::Dotted,
                                LinePattern::DashDot,
                            ] {
                                let label = match pattern {
                                    LinePattern::Solid => t!("geometry-pattern-solid"),
                                    LinePattern::Dashed => t!("geometry-pattern-dashed"),
                                    LinePattern::Dotted => t!("geometry-pattern-dotted"),
                                    LinePattern::DashDot => t!("geometry-pattern-dashdot"),
                                };
                                if ui
                                    .selectable_label(style.line_pattern == pattern, label)
                                    .clicked()
                                {
                                    style.line_pattern = pattern;
                                    mutate = true;
                                }
                            }
                        });
                });
                ui.add(egui::Slider::new(&mut style.width, 0.5..=10.0).text(t!("geometry-width")))
                    .changed()
                    .then(|| mutate = true);
                ui.horizontal(|ui| {
                    let mut ticks = style.ticks.min(4) as i32;
                    ui.label(t!("geometry-ticks"));
                    if ui
                        .add(egui::DragValue::new(&mut ticks).range(0..=4))
                        .changed()
                    {
                        style.ticks = ticks.clamp(0, 4) as u8;
                        mutate = true;
                    }
                    if ui
                        .checkbox(&mut style.angle_marks, t!("geometry-angle-marks"))
                        .changed()
                    {
                        mutate = true;
                    }
                });
                if definition.is_point() {
                    ui.horizontal(|ui| {
                        ui.label(t!("geometry-point-shape"));
                        let shape_label = match style.point_shape {
                            PointShape::Circle => t!("geometry-point-circle"),
                            PointShape::Square => t!("geometry-point-square"),
                            PointShape::Cross => t!("geometry-point-cross"),
                        };
                        egui::ComboBox::from_id_salt("geometry-point-shape")
                            .selected_text(shape_label)
                            .show_ui(ui, |ui| {
                                for shape in
                                    [PointShape::Circle, PointShape::Square, PointShape::Cross]
                                {
                                    let label = match shape {
                                        PointShape::Circle => t!("geometry-point-circle"),
                                        PointShape::Square => t!("geometry-point-square"),
                                        PointShape::Cross => t!("geometry-point-cross"),
                                    };
                                    if ui
                                        .selectable_label(style.point_shape == shape, label)
                                        .clicked()
                                    {
                                        style.point_shape = shape;
                                        mutate = true;
                                    }
                                }
                            });
                    });
                }
                match &definition {
                    Definition::Slider { min, max, value } => {
                        ui.horizontal(|ui| {
                            let (mut min, mut max, mut value) = (*min, *max, *value);
                            let mut def_changed = false;
                            ui.label(t!("geometry-min"));
                            def_changed |=
                                ui.add(egui::DragValue::new(&mut min).speed(0.1)).changed();
                            ui.label(t!("geometry-max"));
                            def_changed |=
                                ui.add(egui::DragValue::new(&mut max).speed(0.1)).changed();
                            ui.label(t!("geometry-value"));
                            def_changed |= ui
                                .add(egui::DragValue::new(&mut value).speed(0.1))
                                .changed();
                            if def_changed && max > min {
                                let before_clone = page.canvas.clone();
                                let _ = before_clone;
                                let current_before = page.canvas.clone();
                                if let Some(construction) = page
                                    .canvas
                                    .item_mut(item_id)
                                    .and_then(|item| item.kind.geometry_mut())
                                {
                                    let _ = construction.update(
                                        active_id,
                                        Definition::Slider {
                                            min,
                                            max,
                                            value: value.clamp(min, max),
                                        },
                                    );
                                    push_change(canvas, &current_before);
                                    changed = true;
                                }
                                before = page.canvas.clone();
                            }
                        });
                        let playing = geom.animation.as_ref().is_some_and(|animation| {
                            animation.slider == active_id && animation.playing
                        });
                        ui.horizontal(|ui| {
                            if playing {
                                if ui.button(t!("geometry-animation-stop")).clicked() {
                                    if let Some((animation_item, slider, value)) =
                                        geom.stop_animation()
                                    {
                                        let before_stop = page.canvas.clone();
                                        if let Some(construction) = page
                                            .canvas
                                            .item_mut(animation_item)
                                            .and_then(|item| item.kind.geometry_mut())
                                        {
                                            let actual = match construction
                                                .object(slider)
                                                .map(|object| &object.definition)
                                            {
                                                Some(Definition::Slider { min, max, .. }) => {
                                                    min + (max - min) * value.clamp(0.0, 1.0)
                                                }
                                                _ => value,
                                            };
                                            let _ = construction.set_parameter(slider, actual);
                                            push_change(canvas, &before_stop);
                                            changed = true;
                                        }
                                    }
                                }
                            } else if ui.button(t!("geometry-animation-start")).clicked() {
                                geom.animation = Some(SliderAnimation {
                                    item: item_id,
                                    slider: active_id,
                                    started: now,
                                    duration: 4.0,
                                    value: 0.0,
                                    playing: true,
                                });
                            }
                            if ui.button(t!("geometry-animation-step")).clicked() {
                                let before_step = page.canvas.clone();
                                if let Some(construction) = page
                                    .canvas
                                    .item_mut(item_id)
                                    .and_then(|item| item.kind.geometry_mut())
                                {
                                    let next = value + (max - min) * 0.05;
                                    let next = if next > *max { *min } else { next };
                                    if construction.set_parameter(active_id, next).is_ok() {
                                        push_change(canvas, &before_step);
                                        changed = true;
                                    }
                                }
                            }
                        });
                    }
                    Definition::Function { .. } => {
                        ui.label(
                            eframe::egui::RichText::new(t!("geometry-function-help"))
                                .font(theme::ui(11.0))
                                .color(t.muted),
                        );
                        if let Some(curve) = evaluation.curve(active_id) {
                            let [x0, x1, _, _] =
                                construction.view.fit.unwrap_or([-5.0, 5.0, -4.0, 4.0]);
                            let rows = curve.table(x0, x1, 8);
                            egui::Grid::new("geometry-table")
                                .num_columns(2)
                                .striped(true)
                                .show(ui, |ui| {
                                    ui.label("x");
                                    ui.label("f(x)");
                                    ui.end_row();
                                    for (x, y) in rows {
                                        ui.label(folio_expr::format_number(x, decimal_comma));
                                        ui.label(
                                            y.map(|value| {
                                                folio_expr::format_number(value, decimal_comma)
                                            })
                                            .unwrap_or_else(|| "—".to_string()),
                                        );
                                        ui.end_row();
                                    }
                                });
                        }
                    }
                    _ => {}
                }
                if mutate {
                    let before_mutate = page.canvas.clone();
                    let _ = before;
                    if let Some(construction) = page
                        .canvas
                        .item_mut(item_id)
                        .and_then(|item| item.kind.geometry_mut())
                    {
                        if construction
                            .set_style(active_id, |target| *target = style)
                            .is_ok()
                        {
                            push_change(canvas, &before_mutate);
                            changed = true;
                        }
                    }
                }
            });
    }
    changed
}

pub fn animation_preview(
    construction: &Construction,
    geom: &GeometryUiState,
    item_id: u64,
) -> Option<Construction> {
    let animation = geom.animation.as_ref()?;
    if animation.item != item_id {
        return None;
    }
    let mut preview = construction.clone();
    let (min, max) = match &preview.object(animation.slider)?.definition {
        Definition::Slider { min, max, .. } => (*min, *max),
        _ => return None,
    };
    let value = min + (max - min) * animation.value.clamp(0.0, 1.0);
    preview.set_parameter(animation.slider, value).ok()?;
    Some(preview)
}

pub fn expose_accessibility(ui: &Ui, page_id: &str, item_id: u64, rect: Rect, list: &DisplayList) {
    for node in &list.accessibility {
        let Some((x, y)) = node.screen else {
            continue;
        };
        let center = pos2(rect.left() + x as f32, rect.top() + y as f32);
        let area = Rect::from_center_size(center, vec2(8.0, 8.0));
        let response = ui.interact(
            area,
            egui::Id::unique(("geometry-a11y", page_id, item_id, node.id)),
            egui::Sense::hover(),
        );
        let value = if node.value.is_empty() {
            node.state.clone()
        } else {
            format!("{} {}", node.state, node.value)
        };
        let label = format!(
            "{} {}: {} ({})",
            node.name, node.role, value, node.description
        );
        response.widget_info(|| {
            let mut info = egui::WidgetInfo::labeled(egui::Role::Label, true, &label);
            info.label = Some(label.clone());
            info
        });
    }
    for command in &list.commands {
        if let DrawCommand::Slider {
            id,
            rect: slider,
            min,
            max,
            value,
            label,
            ..
        } = command
        {
            let area = Rect::from_min_size(
                pos2(rect.left() + slider.0 as f32, rect.top() + slider.1 as f32),
                vec2(slider.2 as f32, slider.3 as f32),
            );
            let response = ui.interact(
                area,
                egui::Id::unique(("geometry-slider-a11y", page_id, item_id, id)),
                egui::Sense::click_and_drag(),
            );
            response.widget_info(|| {
                let mut info = egui::WidgetInfo::labeled(egui::Role::Slider, true, label);
                let _ = (min, max);
                info.value = Some(*value);
                info
            });
        }
    }
}

pub fn paint_trace(
    painter: &Painter,
    rect: Rect,
    list: &DisplayList,
    evaluation: &folio_geometry::Evaluation,
    geom: &GeometryUiState,
    t: Tokens,
    decimal_comma: bool,
) {
    if let Some(animation) = &geom.animation {
        let _ = animation;
    }
    let Some(trace) = &geom.trace else {
        return;
    };
    let Some(curve) = evaluation.curve(trace.curve) else {
        return;
    };
    let Some(point) = curve.trace(trace.x) else {
        return;
    };
    let projection = list.projection();
    let (x, y) = projection.world_to_screen(point);
    let center = pos2(rect.left() + x as f32, rect.top() + y as f32);
    painter.circle_filled(center, 5.0, t.accent);
    painter.text(
        center + vec2(8.0, -8.0),
        Align2::LEFT_CENTER,
        format!(
            "({}, {})",
            folio_expr::format_number(point.x, decimal_comma),
            folio_expr::format_number(point.y, decimal_comma)
        ),
        theme::body(11.0),
        t.accent,
    );
    let _ = local_to_scene;
}
