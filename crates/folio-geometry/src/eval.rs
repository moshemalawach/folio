use std::collections::{HashMap, HashSet};

use folio_expr::eval_with_vars;

use crate::types::*;

const DEFAULT_FUNCTION_X_MIN: f64 = -50.0;
const DEFAULT_FUNCTION_X_MAX: f64 = 50.0;
const INTERSECTION_SAMPLES: usize = 1200;

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Valid,
    Undefined,
    Failed(String),
}

impl State {
    pub fn is_valid(&self) -> bool {
        matches!(self, State::Valid)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Condition {
    #[default]
    Normal,
    Tangent,
    Coincident,
    Degenerate,
    NearlyDegenerate,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub curve: Box<Curve>,
    pub relation: Relation,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Curve {
    Segment {
        a: Point,
        b: Point,
    },
    Line {
        a: Point,
        b: Point,
    },
    Ray {
        a: Point,
        b: Point,
    },
    Circle {
        center: Point,
        radius: f64,
    },
    Arc {
        center: Point,
        radius: f64,
        start_angle: f64,
        sweep: f64,
    },
    Sector {
        center: Point,
        radius: f64,
        start_angle: f64,
        sweep: f64,
    },
    Polygon {
        points: Vec<Point>,
    },
    Function {
        expr: String,
        variable: String,
        x_min: f64,
        x_max: f64,
        params: Vec<(String, f64)>,
    },
    Locus {
        points: Vec<Point>,
    },
}

impl Curve {
    pub fn point_at(&self, t: f64) -> Option<Point> {
        if !t.is_finite() {
            return None;
        }
        match self {
            Curve::Segment { a, b } => Some(a.add(b.sub(*a).scale(t.clamp(0.0, 1.0)))),
            Curve::Line { a, b } => Some(a.add(b.sub(*a).scale(t))),
            Curve::Ray { a, b } => Some(a.add(b.sub(*a).scale(t.max(0.0)))),
            Curve::Circle { center, radius } => {
                if *radius <= 0.0 || !radius.is_finite() {
                    return None;
                }
                let angle = t * std::f64::consts::TAU;
                Some(Point::new(
                    center.x + radius * angle.cos(),
                    center.y + radius * angle.sin(),
                ))
            }
            Curve::Arc {
                center,
                radius,
                start_angle,
                sweep,
            }
            | Curve::Sector {
                center,
                radius,
                start_angle,
                sweep,
            } => {
                if *radius <= 0.0 || !radius.is_finite() || sweep.abs() < EPS {
                    return None;
                }
                let angle = start_angle + sweep * t.clamp(0.0, 1.0);
                Some(Point::new(
                    center.x + radius * angle.cos(),
                    center.y + radius * angle.sin(),
                ))
            }
            Curve::Polygon { points } => {
                if points.len() < 2 {
                    return None;
                }
                let clamped = t.rem_euclid(1.0);
                let mut lengths = Vec::with_capacity(points.len());
                let mut total = 0.0;
                for index in 0..points.len() {
                    let a = points[index];
                    let b = points[(index + 1) % points.len()];
                    let length = a.distance(b);
                    lengths.push(length);
                    total += length;
                }
                if total <= EPS {
                    return Some(points[0]);
                }
                let mut target = clamped * total;
                for (index, length) in lengths.into_iter().enumerate() {
                    if target <= length || index + 1 == points.len() {
                        let a = points[index];
                        let b = points[(index + 1) % points.len()];
                        return Some(
                            a.add(b.sub(a).scale((target / length.max(EPS)).clamp(0.0, 1.0))),
                        );
                    }
                    target -= length;
                }
                Some(points[0])
            }
            Curve::Function {
                expr,
                variable,
                x_min,
                x_max,
                params,
            } => {
                let x = x_min + (x_max - x_min) * t.clamp(0.0, 1.0);
                let y = eval_function(expr, variable, params.clone(), x)?;
                Some(Point::new(x, y))
            }
            Curve::Locus { points } => {
                if points.is_empty() {
                    return None;
                }
                let clamped = t.clamp(0.0, 1.0);
                let position = clamped * (points.len().saturating_sub(1)) as f64;
                let index = position.floor() as usize;
                let next = (index + 1).min(points.len() - 1);
                let fraction = position - index as f64;
                Some(
                    points[index]
                        .scale(1.0 - fraction)
                        .add(points[next].scale(fraction)),
                )
            }
        }
    }

    pub fn eval_y(&self, x: f64) -> Option<f64> {
        match self {
            Curve::Function {
                expr,
                variable,
                x_min,
                x_max,
                params,
            } => {
                if x < *x_min - EPS || x > *x_max + EPS {
                    return None;
                }
                eval_function(expr, variable, params.clone(), x)
            }
            _ => None,
        }
    }

    pub fn function_domain(&self) -> Option<(f64, f64)> {
        match self {
            Curve::Function { x_min, x_max, .. } => Some((*x_min, *x_max)),
            _ => None,
        }
    }

    pub fn parameter_of(&self, p: Point) -> f64 {
        match self {
            Curve::Segment { a, b } | Curve::Line { a, b } | Curve::Ray { a, b } => {
                let d = b.sub(*a);
                let n = d.norm2();
                if n <= EPS {
                    0.0
                } else {
                    p.sub(*a).dot(d) / n
                }
            }
            Curve::Circle { center, .. } => {
                let mut angle = (p.y - center.y).atan2(p.x - center.x);
                if angle < 0.0 {
                    angle += std::f64::consts::TAU;
                }
                angle / std::f64::consts::TAU
            }
            Curve::Arc {
                center,
                start_angle,
                sweep,
                ..
            }
            | Curve::Sector {
                center,
                start_angle,
                sweep,
                ..
            } => {
                if sweep.abs() <= EPS {
                    return 0.0;
                }
                let mut delta = (p.y - center.y).atan2(p.x - center.x) - start_angle;
                while delta < 0.0 {
                    delta += std::f64::consts::TAU;
                }
                while delta >= std::f64::consts::TAU {
                    delta -= std::f64::consts::TAU;
                }
                if *sweep < 0.0 {
                    delta = if delta <= EPS {
                        0.0
                    } else {
                        delta - std::f64::consts::TAU
                    };
                }
                (delta / sweep).clamp(0.0, 1.0)
            }
            Curve::Function { x_min, x_max, .. } => {
                ((p.x - x_min) / (x_max - x_min).max(EPS)).clamp(0.0, 1.0)
            }
            Curve::Polygon { points } | Curve::Locus { points } => {
                if points.len() < 2 {
                    return 0.0;
                }
                let closed = matches!(self, Curve::Polygon { .. });
                let count = if closed {
                    points.len()
                } else {
                    points.len() - 1
                };
                let mut best = (f64::INFINITY, 0.0);
                let mut total = 0.0;
                let mut lengths = Vec::new();
                for index in 0..count {
                    let a = points[index];
                    let b = points[(index + 1) % points.len()];
                    lengths.push(a.distance(b));
                    total += lengths[index];
                }
                let mut before = 0.0;
                for index in 0..count {
                    let a = points[index];
                    let b = points[(index + 1) % points.len()];
                    let d = b.sub(a);
                    let n = d.norm2();
                    let t = if n <= EPS {
                        0.0
                    } else {
                        (p.sub(a).dot(d) / n).clamp(0.0, 1.0)
                    };
                    let projection = a.add(d.scale(t));
                    let distance = projection.distance(p);
                    if distance < best.0 {
                        best = (distance, (before + lengths[index] * t) / total.max(EPS));
                    }
                    before += lengths[index];
                }
                if closed && best.1 >= 1.0 - EPS {
                    0.0
                } else {
                    best.1
                }
            }
        }
    }

    pub fn bounds(&self) -> Option<(f64, f64, f64, f64)> {
        let mut bounds = (
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        );
        match self {
            Curve::Segment { a, b } | Curve::Line { a, b } | Curve::Ray { a, b } => {
                extend(&mut bounds, *a);
                extend(&mut bounds, *b);
            }
            Curve::Circle { center, radius } => {
                extend(
                    &mut bounds,
                    Point::new(center.x - radius, center.y - radius),
                );
                extend(
                    &mut bounds,
                    Point::new(center.x + radius, center.y + radius),
                );
            }
            Curve::Arc {
                center,
                radius,
                start_angle,
                sweep,
            }
            | Curve::Sector {
                center,
                radius,
                start_angle,
                sweep,
            } => {
                for step in 0..=48 {
                    let angle = start_angle + sweep * step as f64 / 48.0;
                    extend(
                        &mut bounds,
                        Point::new(
                            center.x + radius * angle.cos(),
                            center.y + radius * angle.sin(),
                        ),
                    );
                }
            }
            Curve::Polygon { points } | Curve::Locus { points } => {
                for point in points {
                    extend(&mut bounds, *point);
                }
            }
            Curve::Function {
                expr,
                variable,
                x_min,
                x_max,
                params,
            } => {
                extend(&mut bounds, Point::new(*x_min, 0.0));
                extend(&mut bounds, Point::new(*x_max, 0.0));
                for step in 0..=256 {
                    let x = x_min + (x_max - x_min) * step as f64 / 256.0;
                    if let Some(y) = eval_function(expr, variable, params.clone(), x) {
                        extend(&mut bounds, Point::new(x, y));
                    }
                }
            }
        }
        if bounds.0.is_finite() {
            Some(bounds)
        } else {
            None
        }
    }
}

fn extend(bounds: &mut (f64, f64, f64, f64), point: Point) {
    if !point.is_finite() {
        return;
    }
    bounds.0 = bounds.0.min(point.x);
    bounds.1 = bounds.1.max(point.x);
    bounds.2 = bounds.2.min(point.y);
    bounds.3 = bounds.3.max(point.y);
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Point(Point),
    Scalar(f64),
    Curve(Curve),
    Region(Region),
}

impl Value {
    pub fn as_point(&self) -> Option<Point> {
        match self {
            Value::Point(point) => Some(*point),
            _ => None,
        }
    }

    pub fn as_scalar(&self) -> Option<f64> {
        match self {
            Value::Scalar(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_curve(&self) -> Option<Curve> {
        match self {
            Value::Curve(curve) => Some(curve.clone()),
            Value::Region(region) => Some((*region.curve).clone()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct EvaluatedObject {
    pub id: ObjectId,
    pub name: String,
    pub state: State,
    pub condition: Condition,
    pub value: Option<Value>,
    pub revision: u64,
    pub dependencies: Vec<ObjectId>,
    pub unsupported: bool,
}

impl EvaluatedObject {
    pub fn display_value(&self, decimal_comma: bool) -> String {
        match (&self.state, &self.value) {
            (State::Valid, Some(Value::Scalar(value))) => {
                folio_expr::format_number(*value, decimal_comma)
            }
            (State::Valid, Some(Value::Point(point))) => {
                let sep = if decimal_comma { " ; " } else { ", " };
                format!(
                    "({}{sep}{})",
                    folio_expr::format_number(point.x, decimal_comma),
                    folio_expr::format_number(point.y, decimal_comma)
                )
            }
            (State::Valid, Some(Value::Curve(_))) => "curve".to_string(),
            (State::Valid, Some(Value::Region(_))) => "region".to_string(),
            (State::Undefined, _) => "undefined".to_string(),
            (State::Failed(message), _) => message.clone(),
            _ => String::new(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct EvalStats {
    pub computed: usize,
    pub cached: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Evaluation {
    pub objects: Vec<EvaluatedObject>,
    pub stats: EvalStats,
}

impl Evaluation {
    pub fn object(&self, id: ObjectId) -> Option<&EvaluatedObject> {
        self.objects.iter().find(|object| object.id == id)
    }

    pub fn point(&self, id: ObjectId) -> Option<Point> {
        self.object(id)
            .and_then(|object| object.value.as_ref()?.as_point())
    }

    pub fn scalar(&self, id: ObjectId) -> Option<f64> {
        self.object(id)
            .and_then(|object| object.value.as_ref()?.as_scalar())
    }

    pub fn curve(&self, id: ObjectId) -> Option<Curve> {
        self.object(id)
            .and_then(|object| object.value.as_ref()?.as_curve())
    }

    pub fn value(&self, id: ObjectId) -> Option<&Value> {
        self.object(id).and_then(|object| object.value.as_ref())
    }
}

#[derive(Debug, Clone)]
struct EvalEntry {
    state: State,
    condition: Condition,
    value: Option<Value>,
    dependencies: Vec<ObjectId>,
}

impl EvalEntry {
    fn valid(value: Value) -> Self {
        Self {
            state: State::Valid,
            condition: Condition::Normal,
            value: Some(value),
            dependencies: Vec::new(),
        }
    }

    fn failed(message: impl Into<String>) -> Self {
        Self {
            state: State::Failed(message.into()),
            condition: Condition::Normal,
            value: None,
            dependencies: Vec::new(),
        }
    }

    fn is_valid(&self) -> bool {
        self.state.is_valid()
    }
}

struct EvalFailure {
    state: State,
    condition: Condition,
}

impl EvalFailure {
    fn undefined(condition: Condition) -> Self {
        Self {
            state: State::Undefined,
            condition,
        }
    }

    fn failed(message: impl Into<String>) -> Self {
        Self {
            state: State::Failed(message.into()),
            condition: Condition::Normal,
        }
    }

    fn into_entry(self) -> EvalEntry {
        EvalEntry {
            state: self.state,
            condition: self.condition,
            value: None,
            dependencies: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Evaluator {
    cache: HashMap<ObjectId, (u64, EvalEntry)>,
}

impl Evaluator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.cache.clear();
    }

    pub fn evaluate(&mut self, construction: &Construction) -> Evaluation {
        crate::probe::record_evaluation();
        let mut engine = Engine {
            construction,
            cache: Some(self),
            results: vec![None; construction.objects.len()],
            visiting: Vec::new(),
            overrides: HashMap::new(),
            stats: EvalStats::default(),
            fingerprints: HashMap::new(),
            fingerprint_visiting: HashSet::new(),
            index: construction
                .objects
                .iter()
                .enumerate()
                .map(|(index, object)| (object.id, index))
                .collect(),
        };
        for (index, object) in construction.objects.iter().enumerate() {
            engine.ensure_index(object.id, index);
        }
        let objects = construction
            .objects
            .iter()
            .enumerate()
            .map(|(index, object)| {
                let entry = engine.results[index]
                    .take()
                    .unwrap_or_else(|| EvalEntry::failed("not evaluated"));
                EvaluatedObject {
                    id: object.id,
                    name: object.name.clone(),
                    state: entry.state,
                    condition: entry.condition,
                    value: entry.value,
                    revision: object.revision,
                    dependencies: entry.dependencies,
                    unsupported: object.is_unsupported(),
                }
            })
            .collect();
        crate::probe::record_objects(engine.stats.computed, engine.stats.cached);
        Evaluation {
            objects,
            stats: engine.stats,
        }
    }
}

impl Construction {
    pub fn evaluate(&self) -> Evaluation {
        Evaluator::new().evaluate(self)
    }
}

struct Engine<'a> {
    construction: &'a Construction,
    cache: Option<&'a mut Evaluator>,
    results: Vec<Option<EvalEntry>>,
    visiting: Vec<ObjectId>,
    overrides: HashMap<ObjectId, f64>,
    stats: EvalStats,
    fingerprints: HashMap<ObjectId, u64>,
    fingerprint_visiting: HashSet<ObjectId>,
    index: HashMap<ObjectId, usize>,
}

impl<'a> Engine<'a> {
    fn resolve(&mut self, id: ObjectId) -> EvalEntry {
        let Some(&index) = self.index.get(&id) else {
            return EvalEntry::failed(format!("object {id} does not exist"));
        };
        self.ensure_index(id, index);
        self.results[index]
            .clone()
            .unwrap_or_else(|| EvalEntry::failed(format!("object {id} was not evaluated")))
    }

    fn ensure_index(&mut self, id: ObjectId, index: usize) {
        if self.results[index].is_some() {
            return;
        }
        if self.visiting.contains(&id) {
            self.results[index] = Some(EvalEntry::failed("cyclic dependency"));
            return;
        }
        let Some(object) = self.construction.objects.get(index) else {
            return;
        };
        if object.is_unsupported() {
            self.results[index] = Some(EvalEntry::failed("unsupported object"));
            return;
        }
        let fingerprint = if self.overrides.is_empty() {
            self.fingerprint(id)
        } else {
            0
        };
        if self.overrides.is_empty() {
            if let Some(cache) = self.cache.as_ref() {
                if let Some((cached_fingerprint, entry)) = cache.cache.get(&id) {
                    if *cached_fingerprint == fingerprint {
                        self.stats.cached += 1;
                        self.results[index] = Some(entry.clone());
                        return;
                    }
                }
            }
        }
        self.visiting.push(id);
        let mut entry = self.eval_definition(object);
        self.visiting.pop();
        if entry.dependencies.is_empty() {
            entry.dependencies = object.definition.direct_dependencies();
        }
        self.stats.computed += 1;
        if self.overrides.is_empty() {
            if let Some(cache) = self.cache.as_mut() {
                cache.cache.insert(id, (fingerprint, entry.clone()));
            }
        }
        self.results[index] = Some(entry);
    }

    fn fingerprint(&mut self, id: ObjectId) -> u64 {
        if let Some(value) = self.fingerprints.get(&id) {
            return *value;
        }
        if !self.fingerprint_visiting.insert(id) {
            return 0;
        }
        let Some(object) = self
            .index
            .get(&id)
            .and_then(|index| self.construction.objects.get(*index))
        else {
            return 0;
        };
        let revision = object.revision;
        let mut deps = object.definition.direct_dependencies();
        for name in expression_identifiers(&object.definition) {
            if let Some(dep) = self
                .construction
                .object_by_name(&name)
                .or_else(|| self.construction.object_by_name_ignore_case(&name))
            {
                deps.push(dep.id);
            }
        }
        deps.sort_unstable();
        deps.dedup();
        let mut value = revision.wrapping_mul(0x9e37_79b9_7f4a_7c15).wrapping_add(1);
        for dep in deps {
            let dep_value = self.fingerprint(dep);
            value ^= dep.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            value = value
                .rotate_left(29)
                .wrapping_add(dep_value.wrapping_mul(0xbf58_476d_1ce4_e5b9));
        }
        self.fingerprint_visiting.remove(&id);
        self.fingerprints.insert(id, value);
        value
    }

    fn dependency(&mut self, id: ObjectId) -> Result<EvalEntry, EvalFailure> {
        let entry = self.resolve(id);
        if entry.is_valid() {
            Ok(entry)
        } else {
            match entry.state {
                State::Undefined => Err(EvalFailure {
                    state: State::Undefined,
                    condition: entry.condition,
                }),
                State::Failed(message) => {
                    let name = self
                        .construction
                        .object(id)
                        .map(|object| object.name.as_str())
                        .unwrap_or("object");
                    if message == "unsupported object" {
                        Err(EvalFailure::failed(format!(
                            "depends on unsupported {name}"
                        )))
                    } else {
                        Err(EvalFailure::failed(format!("depends on failed {name}")))
                    }
                }
                State::Valid => unreachable!(),
            }
        }
    }

    fn dependency_value(&mut self, id: ObjectId) -> Result<Value, EvalFailure> {
        self.dependency(id)?
            .value
            .ok_or_else(|| EvalFailure::undefined(Condition::Degenerate))
    }

    fn point(&mut self, id: ObjectId) -> Result<Point, EvalFailure> {
        match self.dependency_value(id)? {
            Value::Point(point) if point.is_finite() => Ok(point),
            _ => Err(EvalFailure::failed("expected a point")),
        }
    }

    fn curve(&mut self, id: ObjectId) -> Result<Curve, EvalFailure> {
        self.dependency_value(id)?
            .as_curve()
            .ok_or_else(|| EvalFailure::failed("expected a curve"))
    }

    fn eval_text(
        &mut self,
        text: &str,
        current: ObjectId,
        extra: &[(String, f64)],
    ) -> Result<f64, EvalFailure> {
        let mut vars = extra.to_vec();
        let mut seen = HashSet::new();
        for name in folio_expr::identifiers(text, false) {
            if !seen.insert(name.clone()) {
                continue;
            }
            if vars
                .iter()
                .any(|(variable, _)| variable.eq_ignore_ascii_case(&name))
            {
                continue;
            }
            if let Some(object) = self.construction.object_by_name(&name) {
                if object.id == current {
                    return Err(EvalFailure::failed("cyclic expression"));
                }
                let entry = self.dependency(object.id)?;
                if let Some(Value::Scalar(value)) = entry.value {
                    vars.push((name.clone(), value));
                    continue;
                }
                if let Some(Value::Point(point)) = entry.value {
                    vars.push((format!("{}x", name), point.x));
                    vars.push((format!("{}y", name), point.y));
                    continue;
                }
            }
            if let Some(base) = name.strip_suffix('x').or_else(|| name.strip_suffix('y')) {
                let suffix_x = name.ends_with('x');
                if let Some(object) = self.construction.object_by_name_ignore_case(base) {
                    if object.definition.is_point() {
                        if object.id == current {
                            return Err(EvalFailure::failed("cyclic expression"));
                        }
                        let entry = self.dependency(object.id)?;
                        if let Some(Value::Point(point)) = entry.value {
                            let value = if suffix_x { point.x } else { point.y };
                            vars.push((name.clone(), value));
                            continue;
                        }
                    }
                }
            }
            if let Some(object) = self.construction.object_by_name_ignore_case(&name) {
                if object.id == current {
                    return Err(EvalFailure::failed("cyclic expression"));
                }
                if !object.definition.is_point() {
                    let entry = self.dependency(object.id)?;
                    if let Some(Value::Scalar(value)) = entry.value {
                        vars.push((name.clone(), value));
                    }
                }
            }
        }
        eval_with_vars(text, false, &vars)
            .or_else(|| eval_with_vars(text, true, &vars))
            .filter(|value| value.is_finite())
            .ok_or_else(|| {
                if folio_expr::syntax_ok(text, false) || folio_expr::syntax_ok(text, true) {
                    EvalFailure::undefined(Condition::Degenerate)
                } else {
                    EvalFailure::failed("invalid expression")
                }
            })
    }

    fn eval_definition(&mut self, object: &GeometryObject) -> EvalEntry {
        match self.eval_definition_inner(object) {
            Ok(mut entry) => {
                if entry.dependencies.is_empty() {
                    entry.dependencies = object.definition.direct_dependencies();
                }
                entry
            }
            Err(failure) => failure.into_entry(),
        }
    }

    fn eval_definition_inner(&mut self, object: &GeometryObject) -> Result<EvalEntry, EvalFailure> {
        let id = object.id;
        let mut condition = Condition::Normal;
        let value = match &object.definition {
            Definition::Point { x, y } => {
                if !x.is_finite() || !y.is_finite() {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                Value::Point(Point::new(*x, *y))
            }
            Definition::PointExpr { x, y } => {
                let px = self.eval_text(x, id, &[])?;
                let py = self.eval_text(y, id, &[])?;
                Value::Point(Point::new(px, py))
            }
            Definition::PointOnPath { path, parameter } => {
                let override_value = self.overrides.get(&id).copied();
                if let Some(value) = override_value {
                    let curve = self.curve(*path)?;
                    let point = curve
                        .point_at(value)
                        .ok_or_else(|| EvalFailure::undefined(Condition::Degenerate))?;
                    return Ok(EvalEntry::valid(Value::Point(point)));
                }
                let curve = self.curve(*path)?;
                let point = curve
                    .point_at(*parameter)
                    .ok_or_else(|| EvalFailure::undefined(Condition::Degenerate))?;
                Value::Point(point)
            }
            Definition::Segment { a, b } => {
                let (a, b) = (self.point(*a)?, self.point(*b)?);
                if a.distance(b) <= EPS {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                Value::Curve(Curve::Segment { a, b })
            }
            Definition::Line { a, b } => {
                let (a, b) = (self.point(*a)?, self.point(*b)?);
                if a.distance(b) <= EPS {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                Value::Curve(Curve::Line { a, b })
            }
            Definition::Ray { a, b } => {
                let (a, b) = (self.point(*a)?, self.point(*b)?);
                if a.distance(b) <= EPS {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                Value::Curve(Curve::Ray { a, b })
            }
            Definition::Midpoint { a, b } => {
                let (a, b) = (self.point(*a)?, self.point(*b)?);
                Value::Point(a.midpoint(b))
            }
            Definition::Perpendicular { through, line } => {
                let through = self.point(*through)?;
                let curve = self.curve(*line)?;
                let (origin, direction) = linear_direction(&curve)
                    .ok_or_else(|| EvalFailure::failed("perpendicular needs a line"))?;
                let dir = Point::new(-direction.y, direction.x);
                let _ = origin;
                Value::Curve(Curve::Line {
                    a: through,
                    b: through.add(dir),
                })
            }
            Definition::Parallel { through, line } => {
                let through = self.point(*through)?;
                let curve = self.curve(*line)?;
                let (_, direction) = linear_direction(&curve)
                    .ok_or_else(|| EvalFailure::failed("parallel needs a line"))?;
                Value::Curve(Curve::Line {
                    a: through,
                    b: through.add(direction),
                })
            }
            Definition::PerpendicularBisector { a, b } => {
                let (a, b) = (self.point(*a)?, self.point(*b)?);
                let d = b.sub(a);
                if d.norm() <= EPS {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                let mid = a.midpoint(b);
                let dir = Point::new(-d.y, d.x);
                Value::Curve(Curve::Line {
                    a: mid,
                    b: mid.add(dir),
                })
            }
            Definition::AngleBisector { a, b, c } => {
                let (a, vertex, c) = (self.point(*a)?, self.point(*b)?, self.point(*c)?);
                let u = a
                    .sub(vertex)
                    .normalized()
                    .ok_or_else(|| EvalFailure::undefined(Condition::Degenerate))?;
                let v = c
                    .sub(vertex)
                    .normalized()
                    .ok_or_else(|| EvalFailure::undefined(Condition::Degenerate))?;
                let dir = u.add(v);
                let dir = dir
                    .normalized()
                    .ok_or_else(|| EvalFailure::undefined(Condition::Coincident))?;
                Value::Curve(Curve::Line {
                    a: vertex,
                    b: vertex.add(dir),
                })
            }
            Definition::Circle { center, through } => {
                let (center, through) = (self.point(*center)?, self.point(*through)?);
                let radius = center.distance(through);
                if radius <= EPS {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                Value::Curve(Curve::Circle { center, radius })
            }
            Definition::CircleRadius { center, radius } => {
                let center = self.point(*center)?;
                let radius = self.eval_text(radius, id, &[])?;
                if radius < -EPS {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                if radius <= EPS {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                Value::Curve(Curve::Circle { center, radius })
            }
            Definition::CircleThreePoints { a, b, c } => {
                let (a, b, c) = (self.point(*a)?, self.point(*b)?, self.point(*c)?);
                let center = circumcenter(a, b, c)
                    .ok_or_else(|| EvalFailure::undefined(Condition::Coincident))?;
                let radius = center.distance(a);
                if radius <= EPS {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                Value::Curve(Curve::Circle { center, radius })
            }
            Definition::Arc {
                center,
                start,
                end,
                counterclockwise,
            } => {
                let (center, start, end) =
                    (self.point(*center)?, self.point(*start)?, self.point(*end)?);
                let (radius, start_angle, sweep, _arc_condition) =
                    arc_parameters(center, start, end, *counterclockwise)?;
                Value::Curve(Curve::Arc {
                    center,
                    radius,
                    start_angle,
                    sweep,
                })
            }
            Definition::Sector {
                center,
                start,
                end,
                counterclockwise,
            } => {
                let (center, start, end) =
                    (self.point(*center)?, self.point(*start)?, self.point(*end)?);
                let (radius, start_angle, sweep, _arc_condition) =
                    arc_parameters(center, start, end, *counterclockwise)?;
                Value::Curve(Curve::Sector {
                    center,
                    radius,
                    start_angle,
                    sweep,
                })
            }
            Definition::Polygon { points } => {
                if points.len() < 3 {
                    return Err(EvalFailure::failed("a polygon needs three points"));
                }
                let mut vertices = Vec::with_capacity(points.len());
                for point in points {
                    vertices.push(self.point(*point)?);
                }
                if polygon_area(&vertices).abs() <= EPS {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                Value::Curve(Curve::Polygon { points: vertices })
            }
            Definition::Intersection { a, b, branch } => {
                let (a, b) = (self.curve(*a)?, self.curve(*b)?);
                let set = intersections(&a, &b);
                if set.condition == Condition::Coincident {
                    return Err(EvalFailure::undefined(Condition::Coincident));
                }
                if set.condition == Condition::NearlyDegenerate
                    || set.condition == Condition::Tangent
                {
                    condition = set.condition;
                }
                if let Some(point) = set.select(*branch) {
                    Value::Point(point)
                } else {
                    return Err(EvalFailure::undefined(condition));
                }
            }
            Definition::Distance { a, b } => {
                let va = self.dependency_value(*a)?;
                let vb = self.dependency_value(*b)?;
                let distance = match (va, vb) {
                    (Value::Point(p), Value::Point(q)) => p.distance(q),
                    (Value::Point(p), Value::Curve(c)) | (Value::Curve(c), Value::Point(p)) => {
                        point_curve_distance(p, &c)
                    }
                    (Value::Point(p), Value::Region(r)) | (Value::Region(r), Value::Point(p)) => {
                        point_curve_distance(p, &r.curve)
                    }
                    _ => return Err(EvalFailure::failed("distance needs points or a curve")),
                };
                if !distance.is_finite() {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                Value::Scalar(distance)
            }
            Definition::Length { object } => {
                let curve = self.curve(*object)?;
                let length = curve_length(&curve)
                    .ok_or_else(|| EvalFailure::failed("length needs a curve"))?;
                Value::Scalar(length)
            }
            Definition::Area { object } => {
                let curve = self.curve(*object)?;
                let area = match curve {
                    Curve::Polygon { points } => polygon_area(&points).abs(),
                    Curve::Circle { radius, .. } => std::f64::consts::PI * radius * radius,
                    Curve::Sector { radius, sweep, .. } => 0.5 * radius * radius * sweep.abs(),
                    _ => {
                        return Err(EvalFailure::failed(
                            "area needs a polygon, circle or sector",
                        ))
                    }
                };
                Value::Scalar(area)
            }
            Definition::Angle { a, b, c } => {
                let (a, vertex, c) = (self.point(*a)?, self.point(*b)?, self.point(*c)?);
                let u = a.sub(vertex);
                let v = c.sub(vertex);
                if u.norm() <= EPS || v.norm() <= EPS {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                let cos = (u.dot(v) / (u.norm() * v.norm())).clamp(-1.0, 1.0);
                Value::Scalar(cos.acos().to_degrees())
            }
            Definition::Slope { a, b } => {
                let (a, b) = (self.point(*a)?, self.point(*b)?);
                let dx = b.x - a.x;
                if dx.abs() <= EPS {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                Value::Scalar((b.y - a.y) / dx)
            }
            Definition::Tangent {
                point,
                curve,
                branch,
            } => {
                let point = self.point(*point)?;
                let curve = self.curve(*curve)?;
                let set = tangents_from_point(&curve, point);
                if set.condition == Condition::Coincident {
                    return Err(EvalFailure::undefined(Condition::Coincident));
                }
                if set.condition == Condition::Tangent {
                    condition = Condition::Tangent;
                }
                let Some(line_point) = set.select(*branch) else {
                    return Err(EvalFailure::undefined(condition));
                };
                if line_point.distance(point) <= EPS {
                    if let Curve::Circle { center, .. } = curve {
                        let radius = Point::new(point.x - center.x, point.y - center.y);
                        let tangent = Point::new(-radius.y, radius.x);
                        if tangent.norm() <= EPS {
                            return Err(EvalFailure::undefined(Condition::Degenerate));
                        }
                        return Ok(EvalEntry {
                            state: State::Valid,
                            condition: Condition::Tangent,
                            value: Some(Value::Curve(Curve::Line {
                                a: point,
                                b: point.add(tangent),
                            })),
                            dependencies: object.definition.direct_dependencies(),
                        });
                    }
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                Value::Curve(Curve::Line {
                    a: point,
                    b: line_point,
                })
            }
            Definition::Reflection { source, mirror } => {
                let source = self.dependency_value(*source)?;
                let mirror = self.dependency_value(*mirror)?;
                match mirror {
                    Value::Point(m) => transform_value(
                        source,
                        |p| Point::new(2.0 * m.x - p.x, 2.0 * m.y - p.y),
                        1.0,
                        None,
                    )?,
                    Value::Curve(curve) => {
                        let (origin, direction) = linear_direction(&curve).ok_or_else(|| {
                            EvalFailure::failed("reflection needs a line or point")
                        })?;
                        let d = direction
                            .normalized()
                            .ok_or_else(|| EvalFailure::undefined(Condition::Degenerate))?;
                        transform_value(
                            source,
                            |p| {
                                let rel = p.sub(origin);
                                let projection = d.scale(rel.dot(d));

                                origin.add(projection).scale(2.0).sub(p)
                            },
                            1.0,
                            Some(d),
                        )?
                    }
                    _ => return Err(EvalFailure::failed("reflection needs a line or point")),
                }
            }
            Definition::Translation { source, dx, dy } => {
                let source = self.dependency_value(*source)?;
                let dx = self.eval_text(dx, id, &[])?;
                let dy = self.eval_text(dy, id, &[])?;
                transform_value(source, |p| Point::new(p.x + dx, p.y + dy), 1.0, None)?
            }
            Definition::Rotation {
                source,
                center,
                angle_deg,
            } => {
                let source = self.dependency_value(*source)?;
                let center = self.point(*center)?;
                let angle = self.eval_text(angle_deg, id, &[])?.to_radians();
                let (sin, cos) = angle.sin_cos();
                transform_value(
                    source,
                    |p| {
                        let rel = p.sub(center);
                        Point::new(
                            center.x + rel.x * cos - rel.y * sin,
                            center.y + rel.x * sin + rel.y * cos,
                        )
                    },
                    1.0,
                    None,
                )?
            }
            Definition::Dilation {
                source,
                center,
                factor,
            } => {
                let source = self.dependency_value(*source)?;
                let center = self.point(*center)?;
                let factor = self.eval_text(factor, id, &[])?;
                if factor.abs() <= EPS {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                transform_value(
                    source,
                    |p| center.add(p.sub(center).scale(factor)),
                    factor.abs(),
                    None,
                )?
            }
            Definition::Slider { min, max, value } => {
                let value = self.overrides.get(&id).copied().unwrap_or(*value);
                if !min.is_finite() || !max.is_finite() || max < min {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                let value = value.clamp(*min, *max);
                if !value.is_finite() {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                Value::Scalar(value)
            }
            Definition::Expression { expr } => {
                let value = self.eval_text(expr, id, &[])?;
                Value::Scalar(value)
            }
            Definition::Function {
                expr,
                variable,
                x_min,
                x_max,
            } => {
                if !folio_expr::syntax_ok(expr, false) && !folio_expr::syntax_ok(expr, true) {
                    return Err(EvalFailure::failed("invalid function expression"));
                }
                let variable = variable.clone().unwrap_or_else(|| "x".to_string());
                let (x_min, x_max) = function_domain(*x_min, *x_max)?;
                let params = self.resolve_params(expr, id, &variable)?;
                Value::Curve(Curve::Function {
                    expr: expr.clone(),
                    variable,
                    x_min,
                    x_max,
                    params,
                })
            }
            Definition::Inequality {
                expr,
                relation,
                variable,
            } => {
                if !folio_expr::syntax_ok(expr, false) && !folio_expr::syntax_ok(expr, true) {
                    return Err(EvalFailure::failed("invalid inequality expression"));
                }
                let variable = variable.clone().unwrap_or_else(|| "x".to_string());
                let params = self.resolve_params(expr, id, &variable)?;
                let curve = Curve::Function {
                    expr: expr.clone(),
                    variable,
                    x_min: DEFAULT_FUNCTION_X_MIN,
                    x_max: DEFAULT_FUNCTION_X_MAX,
                    params,
                };
                Value::Region(Region {
                    curve: Box::new(curve),
                    relation: *relation,
                })
            }
            Definition::Extremum {
                curve,
                branch,
                x_min,
                x_max,
            } => {
                let curve = self.curve(*curve)?;
                let points = extrema(&curve, *x_min, *x_max);
                let point = points
                    .get(*branch as usize)
                    .copied()
                    .ok_or_else(|| EvalFailure::undefined(Condition::Degenerate))?;
                Value::Point(point)
            }
            Definition::FunctionTangent { curve, at } => {
                let curve = self.curve(*curve)?;
                let x = self.eval_text(at, id, &[])?;
                let y = curve
                    .eval_y(x)
                    .ok_or_else(|| EvalFailure::undefined(Condition::Degenerate))?;
                let h = 1e-5 * (1.0 + x.abs());
                let (left, right) = (curve.eval_y(x - h), curve.eval_y(x + h));
                let slope = match (left, right) {
                    (Some(left), Some(right)) => (right - left) / (2.0 * h),
                    _ => return Err(EvalFailure::undefined(Condition::Degenerate)),
                };
                if !slope.is_finite() {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                let point = Point::new(x, y);
                Value::Curve(Curve::Line {
                    a: point,
                    b: point.add(Point::new(1.0, slope)),
                })
            }
            Definition::Integral { curve, from, to } => {
                let curve = self.curve(*curve)?;
                let from = self.eval_text(from, id, &[])?;
                let to = self.eval_text(to, id, &[])?;
                let area = integrate(&curve, from, to)
                    .ok_or_else(|| EvalFailure::undefined(Condition::Degenerate))?;
                Value::Scalar(area)
            }
            Definition::Locus {
                point,
                driver,
                samples,
            } => {
                let points = self.locus_points(*point, *driver, *samples)?;
                if points.len() < 2 {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                Value::Curve(Curve::Locus { points })
            }
        };
        Ok(EvalEntry {
            state: State::Valid,
            condition,
            value: Some(value),
            dependencies: object.definition.direct_dependencies(),
        })
    }

    fn resolve_params(
        &mut self,
        expr: &str,
        current: ObjectId,
        variable: &str,
    ) -> Result<Vec<(String, f64)>, EvalFailure> {
        let mut params = Vec::new();
        let mut seen = HashSet::new();
        for name in folio_expr::identifiers(expr, false) {
            if name.eq_ignore_ascii_case(variable) || !seen.insert(name.clone()) {
                continue;
            }
            let object = self
                .construction
                .object_by_name(&name)
                .or_else(|| self.construction.object_by_name_ignore_case(&name));
            let Some(object) = object else {
                continue;
            };
            if object.id == current {
                return Err(EvalFailure::failed("cyclic expression"));
            }
            if object.definition.is_point() {
                continue;
            }
            let entry = self.dependency(object.id)?;
            if let Some(Value::Scalar(value)) = entry.value {
                params.push((name, value));
            }
        }
        Ok(params)
    }

    fn locus_points(
        &mut self,
        target: ObjectId,
        driver: ObjectId,
        samples: u32,
    ) -> Result<Vec<Point>, EvalFailure> {
        let driver_object = self
            .construction
            .object(driver)
            .ok_or_else(|| EvalFailure::failed("missing locus driver"))?;
        let samples = samples.clamp(8, 2000) as usize;
        let mut points = Vec::with_capacity(samples + 1);
        match &driver_object.definition {
            Definition::Slider { min, max, .. } => {
                if !min.is_finite() || !max.is_finite() || max <= min {
                    return Err(EvalFailure::undefined(Condition::Degenerate));
                }
                for step in 0..=samples {
                    let value = min + (max - min) * step as f64 / samples as f64;
                    let mut overrides = HashMap::new();
                    overrides.insert(driver, value);
                    let mut engine = Engine {
                        construction: self.construction,
                        cache: None,
                        results: vec![None; self.construction.objects.len()],
                        visiting: Vec::new(),
                        overrides,
                        stats: EvalStats::default(),
                        fingerprints: HashMap::new(),
                        fingerprint_visiting: HashSet::new(),
                        index: self
                            .construction
                            .objects
                            .iter()
                            .enumerate()
                            .map(|(index, object)| (object.id, index))
                            .collect(),
                    };
                    let entry = engine.resolve(target);
                    if let Some(Value::Point(point)) = entry.value {
                        if point.is_finite() {
                            points.push(point);
                        }
                    }
                }
            }
            Definition::PointOnPath { .. } => {
                for step in 0..=samples {
                    let parameter = step as f64 / samples as f64;
                    let mut overrides = HashMap::new();
                    overrides.insert(driver, parameter);
                    let mut engine = Engine {
                        construction: self.construction,
                        cache: None,
                        results: vec![None; self.construction.objects.len()],
                        visiting: Vec::new(),
                        overrides,
                        stats: EvalStats::default(),
                        fingerprints: HashMap::new(),
                        fingerprint_visiting: HashSet::new(),
                        index: self
                            .construction
                            .objects
                            .iter()
                            .enumerate()
                            .map(|(index, object)| (object.id, index))
                            .collect(),
                    };
                    let entry = engine.resolve(target);
                    if let Some(Value::Point(point)) = entry.value {
                        if point.is_finite() {
                            points.push(point);
                        }
                    }
                }
            }
            _ => {
                return Err(EvalFailure::failed(
                    "locus driver must be a slider or point on path",
                ))
            }
        }
        Ok(points)
    }
}

fn expression_identifiers(definition: &Definition) -> Vec<String> {
    let mut out = Vec::new();
    let mut collect = |text: &str| {
        out.extend(folio_expr::identifiers(text, false));
        out.extend(folio_expr::identifiers(text, true));
    };
    match definition {
        Definition::PointExpr { x, y } | Definition::Translation { dx: x, dy: y, .. } => {
            collect(x);
            collect(y);
        }
        Definition::CircleRadius { radius, .. } => collect(radius),
        Definition::Rotation { angle_deg, .. } => collect(angle_deg),
        Definition::Dilation { factor, .. } => collect(factor),
        Definition::Expression { expr }
        | Definition::Function { expr, .. }
        | Definition::Inequality { expr, .. } => collect(expr),
        Definition::FunctionTangent { at, .. } => collect(at),
        Definition::Integral { from, to, .. } => {
            collect(from);
            collect(to);
        }
        _ => {}
    }
    out.sort();
    out.dedup();
    out
}

pub fn eval_function(
    expr: &str,
    variable: &str,
    params: Vec<(String, f64)>,
    x: f64,
) -> Option<f64> {
    let mut vars = params;
    vars.retain(|(name, _)| !name.eq_ignore_ascii_case(variable));
    vars.push((variable.to_string(), x));
    eval_with_vars(expr, false, &vars)
        .or_else(|| eval_with_vars(expr, true, &vars))
        .filter(|value| value.is_finite())
}

fn function_domain(x_min: Option<f64>, x_max: Option<f64>) -> Result<(f64, f64), EvalFailure> {
    let min = x_min.unwrap_or(DEFAULT_FUNCTION_X_MIN);
    let max = x_max.unwrap_or(DEFAULT_FUNCTION_X_MAX);
    if !min.is_finite() || !max.is_finite() || max <= min {
        return Err(EvalFailure::undefined(Condition::Degenerate));
    }
    Ok((min, max))
}

fn linear_direction(curve: &Curve) -> Option<(Point, Point)> {
    match curve {
        Curve::Line { a, b } | Curve::Ray { a, b } | Curve::Segment { a, b } => {
            Some((*a, b.sub(*a)))
        }
        _ => None,
    }
}

fn circumcenter(a: Point, b: Point, c: Point) -> Option<Point> {
    let d = 2.0 * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y));
    if d.abs() <= EPS {
        return None;
    }
    let a2 = a.x * a.x + a.y * a.y;
    let b2 = b.x * b.x + b.y * b.y;
    let c2 = c.x * c.x + c.y * c.y;
    Some(Point::new(
        (a2 * (b.y - c.y) + b2 * (c.y - a.y) + c2 * (a.y - b.y)) / d,
        (a2 * (c.x - b.x) + b2 * (a.x - c.x) + c2 * (b.x - a.x)) / d,
    ))
}

fn arc_parameters(
    center: Point,
    start: Point,
    end: Point,
    counterclockwise: bool,
) -> Result<(f64, f64, f64, Condition), EvalFailure> {
    let r1 = center.distance(start);
    let r2 = center.distance(end);
    if r1 <= EPS || r2 <= EPS {
        return Err(EvalFailure::undefined(Condition::Degenerate));
    }
    if (r1 - r2).abs() > EPS * (1.0 + r1.max(r2)) * 100.0 {
        return Err(EvalFailure::failed("arc endpoints are not on one circle"));
    }
    let start_angle = (start.y - center.y).atan2(start.x - center.x);
    let end_angle = (end.y - center.y).atan2(end.x - center.x);
    let mut sweep = end_angle - start_angle;
    let tau = std::f64::consts::TAU;
    if counterclockwise {
        while sweep <= EPS {
            sweep += tau;
        }
        if sweep >= tau - EPS {
            sweep = tau;
        }
    } else {
        while sweep >= -EPS {
            sweep -= tau;
        }
        if sweep <= -tau + EPS {
            sweep = -tau;
        }
    }
    let condition = if sweep.abs() >= tau - EPS {
        Condition::Coincident
    } else {
        Condition::Normal
    };
    Ok((r1, start_angle, sweep, condition))
}

fn polygon_area(points: &[Point]) -> f64 {
    let mut sum = 0.0;
    for index in 0..points.len() {
        let a = points[index];
        let b = points[(index + 1) % points.len()];
        sum += a.x * b.y - b.x * a.y;
    }
    sum / 2.0
}

fn curve_length(curve: &Curve) -> Option<f64> {
    match curve {
        Curve::Segment { a, b } => Some(a.distance(*b)),
        Curve::Polygon { points } => {
            let mut total = 0.0;
            for index in 0..points.len() {
                total += points[index].distance(points[(index + 1) % points.len()]);
            }
            Some(total)
        }
        Curve::Circle { radius, .. } => Some(std::f64::consts::TAU * radius),
        Curve::Arc { radius, sweep, .. } | Curve::Sector { radius, sweep, .. } => {
            Some(radius * sweep.abs())
        }
        Curve::Locus { points } => {
            let mut total = 0.0;
            for pair in points.windows(2) {
                total += pair[0].distance(pair[1]);
            }
            Some(total)
        }
        Curve::Function {
            expr,
            variable,
            x_min,
            x_max,
            params,
        } => {
            let steps = 2000;
            let mut length = 0.0;
            let mut last: Option<Point> = None;
            for step in 0..=steps {
                let x = x_min + (x_max - x_min) * step as f64 / steps as f64;
                if let Some(y) = eval_function(expr, variable, params.clone(), x) {
                    let point = Point::new(x, y);
                    if let Some(previous) = last {
                        length += previous.distance(point);
                    }
                    last = Some(point);
                } else {
                    last = None;
                }
            }
            Some(length)
        }
        Curve::Line { .. } | Curve::Ray { .. } => None,
    }
}

pub fn point_curve_distance(point: Point, curve: &Curve) -> f64 {
    match curve {
        Curve::Line { a, b } => {
            let d = b.sub(*a);
            let n = d.norm();
            if n <= EPS {
                point.distance(*a)
            } else {
                (d.cross(point.sub(*a))).abs() / n
            }
        }
        Curve::Ray { a, b } => {
            let d = b.sub(*a);
            let n2 = d.norm2();
            let t = if n2 <= EPS {
                0.0
            } else {
                (point.sub(*a).dot(d) / n2).max(0.0)
            };
            point.distance(a.add(d.scale(t)))
        }
        Curve::Circle { center, radius } => ((point.distance(*center) - radius).abs()).max(0.0),
        Curve::Arc {
            center,
            radius,
            start_angle,
            sweep,
        }
        | Curve::Sector {
            center,
            radius,
            start_angle,
            sweep,
        } => {
            let p = nearest_on_arc(point, *center, *radius, *start_angle, *sweep);
            point.distance(p)
        }
        Curve::Segment { a, b } => {
            let d = b.sub(*a);
            let n2 = d.norm2();
            let t = if n2 <= EPS {
                0.0
            } else {
                (point.sub(*a).dot(d) / n2).clamp(0.0, 1.0)
            };
            point.distance(a.add(d.scale(t)))
        }
        Curve::Polygon { points } | Curve::Locus { points } => {
            let closed = matches!(curve, Curve::Polygon { .. });
            if points.len() < 2 {
                return points.first().map_or(f64::INFINITY, |p| point.distance(*p));
            }
            let count = if closed {
                points.len()
            } else {
                points.len() - 1
            };
            let mut best = f64::INFINITY;
            for index in 0..count {
                let a = points[index];
                let b = points[(index + 1) % points.len()];
                let d = b.sub(a);
                let n2 = d.norm2();
                let t = if n2 <= EPS {
                    0.0
                } else {
                    (point.sub(a).dot(d) / n2).clamp(0.0, 1.0)
                };
                best = best.min(point.distance(a.add(d.scale(t))));
            }
            best
        }
        Curve::Function { .. } => {
            let t = curve.parameter_of(point);
            let nearest = curve.point_at(t);
            match nearest {
                Some(nearest) => {
                    let mut best = point.distance(nearest);
                    for index in 0..=200 {
                        if let Some(candidate) = curve.point_at(index as f64 / 200.0) {
                            best = best.min(point.distance(candidate));
                        }
                    }
                    best
                }
                None => f64::INFINITY,
            }
        }
    }
}

fn nearest_on_arc(point: Point, center: Point, radius: f64, start_angle: f64, sweep: f64) -> Point {
    let angle = (point.y - center.y).atan2(point.x - center.x);
    let mut delta = angle - start_angle;
    let tau = std::f64::consts::TAU;
    while delta < 0.0 {
        delta += tau;
    }
    while delta >= tau {
        delta -= tau;
    }
    let inside = if sweep >= 0.0 {
        delta <= sweep + EPS
    } else {
        delta - tau >= sweep - EPS
    };
    if inside {
        Point::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        )
    } else {
        let a = Point::new(
            center.x + radius * start_angle.cos(),
            center.y + radius * start_angle.sin(),
        );
        let end_angle = start_angle + sweep;
        let b = Point::new(
            center.x + radius * end_angle.cos(),
            center.y + radius * end_angle.sin(),
        );
        if point.distance(a) <= point.distance(b) {
            a
        } else {
            b
        }
    }
}

fn transform_value(
    value: Value,
    map: impl Fn(Point) -> Point + Copy,
    scale_factor: f64,
    mirror_dir: Option<Point>,
) -> Result<Value, EvalFailure> {
    match value {
        Value::Point(point) => Ok(Value::Point(map(point))),
        Value::Scalar(_) | Value::Region(_) => {
            Err(EvalFailure::failed("transformation needs a point or curve"))
        }
        Value::Curve(curve) => transform_curve(&curve, map, scale_factor, mirror_dir)
            .map(Value::Curve)
            .ok_or_else(|| EvalFailure::failed("this curve cannot be transformed")),
    }
}

fn transform_curve(
    curve: &Curve,
    map: impl Fn(Point) -> Point + Copy,
    scale_factor: f64,
    mirror_dir: Option<Point>,
) -> Option<Curve> {
    match curve {
        Curve::Segment { a, b } => Some(Curve::Segment {
            a: map(*a),
            b: map(*b),
        }),
        Curve::Line { a, b } => Some(Curve::Line {
            a: map(*a),
            b: map(*b),
        }),
        Curve::Ray { a, b } => Some(Curve::Ray {
            a: map(*a),
            b: map(*b),
        }),
        Curve::Circle { center, radius } => Some(Curve::Circle {
            center: map(*center),
            radius: radius * scale_factor.abs(),
        }),
        Curve::Arc {
            center,
            radius,
            start_angle,
            sweep,
        } => {
            let new_center = map(*center);
            let start = map(Point::new(
                center.x + radius * start_angle.cos(),
                center.y + radius * start_angle.sin(),
            ));
            let end_angle = start_angle + sweep;
            let _end = map(Point::new(
                center.x + radius * end_angle.cos(),
                center.y + radius * end_angle.sin(),
            ));
            Some(Curve::Arc {
                center: new_center,
                radius: radius * scale_factor.abs(),
                start_angle: (start.y - new_center.y).atan2(start.x - new_center.x),
                sweep: if mirror_dir.is_some() {
                    -*sweep
                } else {
                    *sweep
                },
            })
        }
        Curve::Sector {
            center,
            radius,
            start_angle,
            sweep,
        } => {
            let new_center = map(*center);
            let start = map(Point::new(
                center.x + radius * start_angle.cos(),
                center.y + radius * start_angle.sin(),
            ));
            Some(Curve::Sector {
                center: new_center,
                radius: radius * scale_factor.abs(),
                start_angle: (start.y - new_center.y).atan2(start.x - new_center.x),
                sweep: if mirror_dir.is_some() {
                    -*sweep
                } else {
                    *sweep
                },
            })
        }
        Curve::Polygon { points } => Some(Curve::Polygon {
            points: points.iter().map(|point| map(*point)).collect(),
        }),
        Curve::Locus { points } => Some(Curve::Locus {
            points: points.iter().map(|point| map(*point)).collect(),
        }),
        Curve::Function { .. } => None,
    }
}

fn integrate(curve: &Curve, from: f64, to: f64) -> Option<f64> {
    if !from.is_finite() || !to.is_finite() || (to - from).abs() <= EPS {
        return Some(0.0);
    }
    let steps = 1000usize;
    let h = (to - from) / steps as f64;
    let mut sum = 0.0;
    for index in 0..=steps {
        let x = from + h * index as f64;
        let y = curve.eval_y(x)?;
        let weight = if index == 0 || index == steps {
            1.0
        } else if index % 2 == 0 {
            2.0
        } else {
            4.0
        };
        sum += weight * y;
    }
    Some(sum * h / 3.0)
}

pub fn extrema(curve: &Curve, x_min: Option<f64>, x_max: Option<f64>) -> Vec<Point> {
    let Some((domain_min, domain_max)) = curve.function_domain() else {
        return Vec::new();
    };
    let min = x_min.unwrap_or(domain_min).max(domain_min);
    let max = x_max.unwrap_or(domain_max).min(domain_max);
    if !min.is_finite() || !max.is_finite() || max <= min {
        return Vec::new();
    }
    let f = |x: f64| curve.eval_y(x);
    let derivative = |x: f64| -> Option<f64> {
        let h = 1e-5 * (1.0 + x.abs());
        if x - h < domain_min || x + h > domain_max {
            return None;
        }
        let left = f(x - h)?;
        let right = f(x + h)?;
        let d = (right - left) / (2.0 * h);
        d.is_finite().then_some(d)
    };
    let samples = 2000usize;
    let mut brackets = Vec::new();
    let mut previous: Option<(f64, f64)> = None;
    for step in 0..=samples {
        let x = min + (max - min) * step as f64 / samples as f64;
        let Some(d) = derivative(x) else {
            previous = None;
            continue;
        };
        if let Some((px, pd)) = previous {
            if pd == 0.0 {
                brackets.push((px, px));
            } else if (pd < 0.0 && d > 0.0) || (pd > 0.0 && d < 0.0) {
                brackets.push((px, x));
            }
        }
        previous = Some((x, d));
    }
    let mut points = Vec::new();
    for (a, b) in brackets {
        let mut lo = a;
        let mut hi = b;
        let mut lo_d = derivative(lo).unwrap_or(0.0);
        if a != b && lo_d != 0.0 {
            for _ in 0..80 {
                let mid = (lo + hi) / 2.0;
                let Some(mid_d) = derivative(mid) else {
                    break;
                };
                if mid_d == 0.0 {
                    lo = mid;
                    hi = mid;
                    break;
                }
                if (lo_d < 0.0) == (mid_d < 0.0) {
                    lo = mid;
                    lo_d = mid_d;
                } else {
                    hi = mid;
                }
            }
        }
        let x = (lo + hi) / 2.0;
        if let Some(y) = f(x) {
            let point = Point::new(x, y);
            if !points
                .iter()
                .any(|existing: &Point| (existing.x - point.x).abs() < 1e-6)
            {
                points.push(point);
            }
        }
    }
    points.sort_by(|a, b| a.x.total_cmp(&b.x));
    points
}

#[derive(Debug, Clone)]
pub struct IntersectionSet {
    pub points: Vec<Point>,
    pub condition: Condition,
}

impl IntersectionSet {
    fn empty() -> Self {
        Self {
            points: Vec::new(),
            condition: Condition::Normal,
        }
    }

    pub fn select(&self, branch: u8) -> Option<Point> {
        if self.condition == Condition::Tangent && self.points.len() == 1 && branch <= 1 {
            return Some(self.points[0]);
        }
        self.points.get(branch as usize).copied()
    }
}

fn linear_curve(curve: &Curve) -> Option<(Point, Point, f64, f64)> {
    match curve {
        Curve::Line { a, b } => Some((*a, b.sub(*a), f64::NEG_INFINITY, f64::INFINITY)),
        Curve::Segment { a, b } => Some((*a, b.sub(*a), 0.0, 1.0)),
        Curve::Ray { a, b } => Some((*a, b.sub(*a), 0.0, f64::INFINITY)),
        _ => None,
    }
}

type CircleSpec = (Point, f64, Option<(f64, f64)>);

fn circle_curve(curve: &Curve) -> Option<CircleSpec> {
    match curve {
        Curve::Circle { center, radius } => Some((*center, *radius, None)),
        Curve::Arc {
            center,
            radius,
            start_angle,
            sweep,
        }
        | Curve::Sector {
            center,
            radius,
            start_angle,
            sweep,
        } => Some((*center, *radius, Some((*start_angle, *sweep)))),
        _ => None,
    }
}

fn polyline_points(curve: &Curve) -> Option<(Vec<Point>, bool)> {
    match curve {
        Curve::Polygon { points } => Some((points.clone(), true)),
        Curve::Locus { points } => Some((points.clone(), false)),
        _ => None,
    }
}

fn angle_in_arc(point: Point, center: Point, start: f64, sweep: f64) -> bool {
    if sweep.abs() >= std::f64::consts::TAU - EPS {
        return true;
    }
    let angle = (point.y - center.y).atan2(point.x - center.x);
    let mut delta = angle - start;
    let tau = std::f64::consts::TAU;
    if sweep >= 0.0 {
        while delta < -EPS {
            delta += tau;
        }
        while delta >= tau {
            delta -= tau;
        }
        delta <= sweep + EPS
    } else {
        while delta > EPS {
            delta -= tau;
        }
        while delta <= -tau {
            delta += tau;
        }
        delta >= sweep - EPS
    }
}

fn dedupe_points(points: &mut Vec<Point>) {
    let mut unique: Vec<Point> = Vec::new();
    for point in points.drain(..) {
        if !point.is_finite() {
            continue;
        }
        if !unique.iter().any(|existing| {
            existing.distance(point) <= 1e-7 * (1.0 + existing.norm().max(point.norm()))
        }) {
            unique.push(point);
        }
    }
    *points = unique;
}

pub fn intersections(a: &Curve, b: &Curve) -> IntersectionSet {
    let mut result = intersections_raw(a, b);
    if result.condition != Condition::Coincident {
        result
            .points
            .sort_by(|p, q| a.parameter_of(*p).total_cmp(&a.parameter_of(*q)));
        dedupe_points(&mut result.points);
    }
    result
}

fn intersections_raw(a: &Curve, b: &Curve) -> IntersectionSet {
    if let (Some(la), Some(lb)) = (linear_curve(a), linear_curve(b)) {
        return line_line(la, lb, a);
    }
    if let (Some(la), Some(cb)) = (linear_curve(a), circle_curve(b)) {
        return line_circle(la, cb, a, b, false);
    }
    if let (Some(ca), Some(lb)) = (circle_curve(a), linear_curve(b)) {
        return line_circle(lb, ca, b, a, true);
    }
    if let (Some(ca), Some(cb)) = (circle_curve(a), circle_curve(b)) {
        return circle_circle(ca, cb, a, b);
    }
    if let (Some(fa), Some(fb)) = (function_curve(a), function_curve(b)) {
        return function_function(&fa, &fb);
    }
    if let (Some(fa), Some(lb)) = (function_curve(a), linear_curve(b)) {
        return function_linear(&fa, lb, b, false);
    }
    if let (Some(la), Some(fb)) = (linear_curve(a), function_curve(b)) {
        return function_linear(&fb, la, a, true);
    }
    if let (Some(fa), Some(cb)) = (function_curve(a), circle_curve(b)) {
        return function_circle(&fa, cb, b, false);
    }
    if let (Some(ca), Some(fb)) = (circle_curve(a), function_curve(b)) {
        return function_circle(&fb, ca, a, true);
    }
    if let (Some(fa), Some((points, closed))) = (function_curve(a), polyline_points(b)) {
        let mut result = IntersectionSet::empty();
        for edge in polyline_edges(&points, closed) {
            let sub = function_linear(&fa, (edge.0, edge.1.sub(edge.0), 0.0, 1.0), b, false);
            if sub.condition == Condition::Tangent {
                result.condition = Condition::Tangent;
            }
            result.points.extend(sub.points);
        }
        return result;
    }
    if let (Some((points, closed)), Some(fb)) = (polyline_points(a), function_curve(b)) {
        let mut result = IntersectionSet::empty();
        for edge in polyline_edges(&points, closed) {
            let sub = function_linear(&fb, (edge.0, edge.1.sub(edge.0), 0.0, 1.0), a, false);
            if sub.condition == Condition::Tangent {
                result.condition = Condition::Tangent;
            }
            result.points.extend(sub.points);
        }
        return result;
    }
    if let Some((points, closed)) = polyline_points(a) {
        let mut result = IntersectionSet::empty();
        for edge in polyline_edges(&points, closed) {
            let segment = Curve::Segment {
                a: edge.0,
                b: edge.1,
            };
            let sub = intersections_raw(&segment, b);
            if sub.condition == Condition::Coincident {
                result.condition = Condition::Coincident;
            }
            if sub.condition == Condition::Tangent {
                result.condition = Condition::Tangent;
            }
            result.points.extend(sub.points);
        }
        return result;
    }
    if let Some((points, closed)) = polyline_points(b) {
        let mut result = IntersectionSet::empty();
        for edge in polyline_edges(&points, closed) {
            let segment = Curve::Segment {
                a: edge.0,
                b: edge.1,
            };
            let sub = intersections_raw(a, &segment);
            if sub.condition == Condition::Coincident {
                result.condition = Condition::Coincident;
            }
            if sub.condition == Condition::Tangent {
                result.condition = Condition::Tangent;
            }
            result.points.extend(sub.points);
        }
        return result;
    }
    IntersectionSet::empty()
}

fn polyline_edges(points: &[Point], closed: bool) -> Vec<(Point, Point)> {
    if points.len() < 2 {
        return Vec::new();
    }
    let count = if closed {
        points.len()
    } else {
        points.len() - 1
    };
    (0..count)
        .map(|index| (points[index], points[(index + 1) % points.len()]))
        .collect()
}

fn function_curve(curve: &Curve) -> Option<Curve> {
    match curve {
        Curve::Function { .. } => Some(curve.clone()),
        _ => None,
    }
}

fn line_line(
    la: (Point, Point, f64, f64),
    lb: (Point, Point, f64, f64),
    _first: &Curve,
) -> IntersectionSet {
    let (a, da, min_a, max_a) = la;
    let (b, db, min_b, max_b) = lb;
    let denom = da.cross(db);
    let scale = da.norm() * db.norm();
    if denom.abs() <= EPS * (1.0 + scale) {
        let cross = b.sub(a).cross(da);
        if cross.abs() <= EPS * (1.0 + da.norm() * b.sub(a).norm()) {
            let mut set = IntersectionSet::empty();
            set.condition = Condition::Coincident;
            return set;
        }
        return IntersectionSet::empty();
    }
    let t = b.sub(a).cross(db) / denom;
    let u = b.sub(a).cross(da) / denom;
    if t < min_a - EPS || t > max_a + EPS || u < min_b - EPS || u > max_b + EPS {
        return IntersectionSet::empty();
    }
    let mut set = IntersectionSet::empty();
    set.points.push(a.add(da.scale(t)));
    set
}

fn line_circle(
    line: (Point, Point, f64, f64),
    circle: (Point, f64, Option<(f64, f64)>),
    _line_curve: &Curve,
    _circle_curve: &Curve,
    _reversed: bool,
) -> IntersectionSet {
    let (origin, dir, min_t, max_t) = line;
    let (center, radius, arc) = circle;
    let d = dir;
    let f = origin.sub(center);
    let a = d.dot(d);
    if a <= EPS {
        return IntersectionSet::empty();
    }
    let b = 2.0 * f.dot(d);
    let c = f.dot(f) - radius * radius;
    let disc = b * b - 4.0 * a * c;
    let scale = b * b + (4.0 * a * c).abs() + 1.0;
    let mut set = IntersectionSet::empty();
    if disc < -EPS * scale {
        return set;
    }
    if disc.abs() <= EPS * scale * 100.0 {
        let t = -b / (2.0 * a);
        if t >= min_t - EPS && t <= max_t + EPS {
            let point = origin.add(d.scale(t));
            if arc.is_none_or(|(start, sweep)| angle_in_arc(point, center, start, sweep)) {
                set.points.push(point);
                set.condition = Condition::Tangent;
            }
        }
        return set;
    }
    if disc < 0.0 {
        return set;
    }
    if disc < 1e-4 * scale {
        set.condition = Condition::NearlyDegenerate;
    }
    let root = disc.sqrt();
    let t1 = (-b - root) / (2.0 * a);
    let t2 = (-b + root) / (2.0 * a);
    for t in [t1, t2] {
        if t >= min_t - EPS && t <= max_t + EPS {
            let point = origin.add(d.scale(t));
            if arc.is_none_or(|(start, sweep)| angle_in_arc(point, center, start, sweep)) {
                set.points.push(point);
            }
        }
    }
    set
}

fn circle_circle(
    ca: (Point, f64, Option<(f64, f64)>),
    cb: (Point, f64, Option<(f64, f64)>),
    _a: &Curve,
    _b: &Curve,
) -> IntersectionSet {
    let (c1, r1, arc1) = ca;
    let (c2, r2, arc2) = cb;
    let d = c1.distance(c2);
    let mut set = IntersectionSet::empty();
    if d <= EPS {
        if (r1 - r2).abs() <= EPS {
            set.condition = Condition::Coincident;
        }
        return set;
    }
    if d > r1 + r2 + EPS * (1.0 + r1 + r2) || d < (r1 - r2).abs() - EPS * (1.0 + r1 + r2) {
        return set;
    }
    let a = (r1 * r1 - r2 * r2 + d * d) / (2.0 * d);
    let h2 = r1 * r1 - a * a;
    let scale = r1 * r1 + d * d + 1.0;
    let ux = (c2.x - c1.x) / d;
    let uy = (c2.y - c1.y) / d;
    let base = Point::new(c1.x + a * ux, c1.y + a * uy);
    let tangent = h2.abs() <= EPS * scale * 100.0;
    if h2 < -EPS * scale {
        return set;
    }
    if tangent {
        if arc1.is_none_or(|(start, sweep)| angle_in_arc(base, c1, start, sweep))
            && arc2.is_none_or(|(start, sweep)| angle_in_arc(base, c2, start, sweep))
        {
            set.points.push(base);
            set.condition = Condition::Tangent;
        }
        return set;
    }
    if h2 < 1e-4 * scale {
        set.condition = Condition::NearlyDegenerate;
    }
    let h = h2.max(0.0).sqrt();
    let p1 = Point::new(base.x - uy * h, base.y + ux * h);
    let p2 = Point::new(base.x + uy * h, base.y - ux * h);
    for point in [p1, p2] {
        if arc1.is_none_or(|(start, sweep)| angle_in_arc(point, c1, start, sweep))
            && arc2.is_none_or(|(start, sweep)| angle_in_arc(point, c2, start, sweep))
        {
            set.points.push(point);
        }
    }
    set
}

fn function_linear(
    function: &Curve,
    line: (Point, Point, f64, f64),
    _line_curve: &Curve,
    _reversed: bool,
) -> IntersectionSet {
    let Some((x_min, x_max)) = function.function_domain() else {
        return IntersectionSet::empty();
    };
    let (origin, dir, min_t, max_t) = line;
    let mut set = IntersectionSet::empty();
    if dir.x.abs() <= EPS && dir.y.abs() > EPS {
        let x = origin.x;
        if x >= x_min - EPS && x <= x_max + EPS {
            if let Some(y) = function.eval_y(x) {
                let t = if dir.norm2() <= EPS {
                    0.0
                } else {
                    (x - origin.x) * dir.x + (y - origin.y) * dir.y
                } / dir.norm2().max(EPS);
                if t >= min_t - EPS && t <= max_t + EPS {
                    set.points.push(Point::new(x, y));
                }
            }
        }
        return set;
    }
    let mut samples = Vec::with_capacity(INTERSECTION_SAMPLES + 1);
    for step in 0..=INTERSECTION_SAMPLES {
        let x = x_min + (x_max - x_min) * step as f64 / INTERSECTION_SAMPLES as f64;
        samples.push((
            x,
            function.eval_y(x).map(|y| {
                let point = Point::new(x, y);
                let t = (point.sub(origin)).dot(dir) / dir.norm2().max(EPS);
                let inside = t >= min_t - EPS && t <= max_t + EPS;
                if inside {
                    point.sub(origin).cross(dir)
                } else {
                    let signed = point.sub(origin).cross(dir);
                    if signed.abs() <= 1e-12 {
                        f64::NAN
                    } else {
                        signed
                    }
                }
            }),
        ));
    }
    let mut roots = Vec::new();
    for pair in samples.windows(2) {
        let (xa, ya) = pair[0];
        let (xb, yb) = pair[1];
        if let (Some(va), Some(vb)) = (ya, yb) {
            if !va.is_finite() || !vb.is_finite() {
                continue;
            }
            if va.abs() <= 1e-9 {
                roots.push(xa);
                continue;
            }
            if va * vb < 0.0 {
                let mut lo = xa;
                let mut hi = xb;
                let mut lo_v = va;
                for _ in 0..70 {
                    let mid = (lo + hi) / 2.0;
                    let Some(mid_v) = function.eval_y(mid).map(|y| {
                        let point = Point::new(mid, y);
                        point.sub(origin).cross(dir)
                    }) else {
                        break;
                    };
                    if (lo_v < 0.0) == (mid_v < 0.0) {
                        lo = mid;
                        lo_v = mid_v;
                    } else {
                        hi = mid;
                    }
                }
                roots.push((lo + hi) / 2.0);
            }
        }
    }
    let no_roots = roots.is_empty();
    for x in roots {
        if x < x_min - EPS || x > x_max + EPS {
            continue;
        }
        if let Some(y) = function.eval_y(x) {
            let point = Point::new(x, y);
            let t = point.sub(origin).dot(dir) / dir.norm2().max(EPS);
            if t >= min_t - EPS
                && t <= max_t + EPS
                && point_curve_distance(point, _line_curve) <= 1e-6 * (1.0 + t.abs())
            {
                set.points.push(point);
            }
        }
    }
    if no_roots {
        set.condition = Condition::Normal;
    }
    set
}

fn function_circle(
    function: &Curve,
    circle: (Point, f64, Option<(f64, f64)>),
    circle_curve: &Curve,
    _reversed: bool,
) -> IntersectionSet {
    let Some((x_min, x_max)) = function.function_domain() else {
        return IntersectionSet::empty();
    };
    let (center, radius, arc) = circle;
    let g = |x: f64| -> Option<f64> {
        let y = function.eval_y(x)?;
        let value = (x - center.x).powi(2) + (y - center.y).powi(2) - radius * radius;
        value.is_finite().then_some(value)
    };
    let mut set = IntersectionSet::empty();
    let mut roots = Vec::new();
    let mut samples = Vec::with_capacity(INTERSECTION_SAMPLES + 1);
    for step in 0..=INTERSECTION_SAMPLES {
        let x = x_min + (x_max - x_min) * step as f64 / INTERSECTION_SAMPLES as f64;
        samples.push((x, g(x)));
    }
    for pair in samples.windows(2) {
        let (xa, ya) = pair[0];
        let (xb, yb) = pair[1];
        if let (Some(va), Some(vb)) = (ya, yb) {
            if va.abs() <= 1e-7 {
                roots.push(xa);
            }
            if va * vb < 0.0 {
                let mut lo = xa;
                let mut hi = xb;
                let mut lo_v = va;
                for _ in 0..70 {
                    let mid = (lo + hi) / 2.0;
                    let Some(mid_v) = g(mid) else { break };
                    if (lo_v < 0.0) == (mid_v < 0.0) {
                        lo = mid;
                        lo_v = mid_v;
                    } else {
                        hi = mid;
                    }
                }
                roots.push((lo + hi) / 2.0);
            }
        }
    }
    for x in roots {
        if let Some(y) = function.eval_y(x) {
            let point = Point::new(x, y);
            if arc.is_none_or(|(start, sweep)| angle_in_arc(point, center, start, sweep))
                && point_curve_distance(point, circle_curve) <= 1e-5 * (1.0 + radius)
            {
                set.points.push(point);
            }
        }
    }
    set
}

fn function_function(a: &Curve, b: &Curve) -> IntersectionSet {
    let Some((a_min, a_max)) = a.function_domain() else {
        return IntersectionSet::empty();
    };
    let Some((b_min, b_max)) = b.function_domain() else {
        return IntersectionSet::empty();
    };
    let min = a_min.max(b_min);
    let max = a_max.min(b_max);
    if max <= min {
        return IntersectionSet::empty();
    }
    let diff = |x: f64| -> Option<f64> {
        let ya = a.eval_y(x)?;
        let yb = b.eval_y(x)?;
        Some(ya - yb)
    };
    let mut samples = Vec::with_capacity(INTERSECTION_SAMPLES + 1);
    for step in 0..=INTERSECTION_SAMPLES {
        let x = min + (max - min) * step as f64 / INTERSECTION_SAMPLES as f64;
        samples.push((x, diff(x)));
    }
    let mut roots = Vec::new();
    let mut tangent = false;
    for pair in samples.windows(2) {
        let (xa, ya) = pair[0];
        let (xb, yb) = pair[1];
        if let (Some(va), Some(vb)) = (ya, yb) {
            if va.abs() <= 1e-9 {
                roots.push(xa);
            }
            if va * vb < 0.0 {
                let mut lo = xa;
                let mut hi = xb;
                let mut lo_v = va;
                for _ in 0..70 {
                    let mid = (lo + hi) / 2.0;
                    let Some(mid_v) = diff(mid) else { break };
                    if (lo_v < 0.0) == (mid_v < 0.0) {
                        lo = mid;
                        lo_v = mid_v;
                    } else {
                        hi = mid;
                    }
                }
                roots.push((lo + hi) / 2.0);
            }
        }
    }
    let mut set = IntersectionSet::empty();
    for x in roots {
        if let (Some(ya), Some(_yb)) = (a.eval_y(x), b.eval_y(x)) {
            set.points.push(Point::new(x, ya));
        }
    }
    if set.points.is_empty() {
        for (x, value) in &samples {
            if let Some(value) = value {
                if value.abs() <= 1e-6 * (1.0 + x.abs()) {
                    if let (Some(ya), Some(_yb)) = (a.eval_y(*x), b.eval_y(*x)) {
                        let point = Point::new(*x, ya);
                        if !set
                            .points
                            .iter()
                            .any(|existing| existing.distance(point) < 1e-4)
                        {
                            set.points.push(point);
                            tangent = true;
                        }
                    }
                }
            }
        }
    }
    if tangent {
        set.condition = Condition::Tangent;
    }
    set
}

fn tangents_from_point(circle_curve: &Curve, point: Point) -> IntersectionSet {
    let mut set = IntersectionSet::empty();
    let (center, radius) = match circle_curve {
        Curve::Circle { center, radius } => (*center, *radius),
        _ => return set,
    };
    let d = point.distance(center);
    if d < radius - EPS * (1.0 + radius) {
        return set;
    }
    if (d - radius).abs() <= EPS * (1.0 + radius) {
        let tangent_point = point;
        let dir = Point::new(tangent_point.x - center.x, tangent_point.y - center.y);
        let dir = Point::new(-dir.y, dir.x);
        set.points.push(tangent_point);
        let _ = dir;
        set.condition = Condition::Tangent;
        return set;
    }
    if d <= EPS {
        set.condition = Condition::Coincident;
        return set;
    }
    let base_angle = (point.y - center.y).atan2(point.x - center.x);
    let alpha = (radius / d).clamp(-1.0, 1.0).acos();
    for angle in [base_angle - alpha, base_angle + alpha] {
        set.points.push(Point::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        ));
    }
    set
}

pub fn nearest_point_on_curve(curve: &Curve, point: Point) -> (Point, f64, f64) {
    let mut best_t = 0.0;
    let mut best_point = curve.point_at(0.0).unwrap_or(point);
    let mut best_distance = point.distance(best_point);
    let samples = 400usize;
    for step in 0..=samples {
        let t = step as f64 / samples as f64;
        if let Some(candidate) = curve.point_at(t) {
            let distance = point.distance(candidate);
            if distance < best_distance {
                best_distance = distance;
                best_t = t;
                best_point = candidate;
            }
        }
    }
    let span = 1.0 / samples as f64;
    let mut lo = (best_t - span).max(0.0);
    let mut hi = (best_t + span).min(1.0);
    for _ in 0..60 {
        let m1 = lo + (hi - lo) / 3.0;
        let m2 = hi - (hi - lo) / 3.0;
        let d1 = curve
            .point_at(m1)
            .map_or(f64::INFINITY, |p| p.distance(point));
        let d2 = curve
            .point_at(m2)
            .map_or(f64::INFINITY, |p| p.distance(point));
        if d1 < d2 {
            hi = m2;
        } else {
            lo = m1;
        }
    }
    let t = (lo + hi) / 2.0;
    if let Some(candidate) = curve.point_at(t) {
        let distance = point.distance(candidate);
        if distance < best_distance {
            best_point = candidate;
            best_distance = distance;
            best_t = t;
        }
    }
    (best_point, best_t, best_distance)
}

impl Curve {
    pub fn table(&self, from: f64, to: f64, rows: usize) -> Vec<(f64, Option<f64>)> {
        if !from.is_finite() || !to.is_finite() || rows == 0 {
            return Vec::new();
        }
        let rows = rows.clamp(1, 10_000);
        let mut out = Vec::with_capacity(rows + 1);
        for index in 0..=rows {
            let x = from + (to - from) * index as f64 / rows as f64;
            out.push((x, self.eval_y(x)));
        }
        out
    }

    pub fn trace(&self, x: f64) -> Option<Point> {
        let y = self.eval_y(x)?;
        Some(Point::new(x, y))
    }
}

impl Evaluation {
    pub fn trace_function(&self, id: ObjectId, x: f64) -> Option<Point> {
        self.curve(id)?.trace(x)
    }

    pub fn function_table(
        &self,
        id: ObjectId,
        from: f64,
        to: f64,
        rows: usize,
    ) -> Vec<(f64, Option<f64>)> {
        self.curve(id)
            .map(|curve| curve.table(from, to, rows))
            .unwrap_or_default()
    }

    pub fn find_extrema(&self, id: ObjectId, x_min: Option<f64>, x_max: Option<f64>) -> Vec<Point> {
        self.curve(id)
            .map(|curve| extrema(&curve, x_min, x_max))
            .unwrap_or_default()
    }

    pub fn tangent_at(&self, id: ObjectId, x: f64) -> Option<Curve> {
        let curve = self.curve(id)?;
        let y = curve.eval_y(x)?;
        let h = 1e-5 * (1.0 + x.abs());
        let left = curve.eval_y(x - h)?;
        let right = curve.eval_y(x + h)?;
        let slope = (right - left) / (2.0 * h);
        if !slope.is_finite() {
            return None;
        }
        let point = Point::new(x, y);
        Some(Curve::Line {
            a: point,
            b: point.add(Point::new(1.0, slope)),
        })
    }

    pub fn integral(&self, id: ObjectId, from: f64, to: f64) -> Option<f64> {
        let curve = self.curve(id)?;
        integrate(&curve, from, to)
    }

    pub fn shade_integral(
        &self,
        id: ObjectId,
        from: f64,
        to: f64,
        samples: usize,
    ) -> Option<Vec<Point>> {
        let curve = self.curve(id)?;
        let samples = samples.clamp(2, 4000);
        let mut polygon = Vec::with_capacity(samples + 2);
        for index in 0..=samples {
            let x = from + (to - from) * index as f64 / samples as f64;
            let y = curve.eval_y(x)?;
            polygon.push(Point::new(x, y));
        }
        polygon.push(Point::new(to, 0.0));
        polygon.push(Point::new(from, 0.0));
        Some(polygon)
    }

    pub fn nearby_intersections(&self, a: ObjectId, b: ObjectId) -> Vec<Point> {
        match (self.curve(a), self.curve(b)) {
            (Some(a), Some(b)) => intersections(&a, &b).points,
            _ => Vec::new(),
        }
    }
}

impl Construction {
    pub fn trace_point(&self, id: ObjectId, x: f64) -> Option<Point> {
        self.evaluate().trace_function(id, x)
    }

    pub fn table(&self, id: ObjectId, from: f64, to: f64, rows: usize) -> Vec<(f64, Option<f64>)> {
        self.evaluate().function_table(id, from, to, rows)
    }

    pub fn extremum_points(
        &self,
        id: ObjectId,
        x_min: Option<f64>,
        x_max: Option<f64>,
    ) -> Vec<Point> {
        self.evaluate().find_extrema(id, x_min, x_max)
    }
}
