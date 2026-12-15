use crate::types::*;

#[derive(Debug, Clone, PartialEq)]
pub struct InputResult {
    pub ids: Vec<ObjectId>,
    pub updated: bool,
}

impl Construction {
    pub fn input(&mut self, line: &str, decimal_comma: bool) -> Result<InputResult, GeometryError> {
        let line = line.trim();
        if line.is_empty() {
            return Err(GeometryError::InvalidInput("empty input".into()));
        }
        if let Some((left, right)) = split_assignment(line) {
            let left = left.trim();
            let right = right.trim();
            if let Some((name, variable)) = split_function_signature(left) {
                let name = name.trim();
                let variable = variable.trim();
                if variable.is_empty() || !variable.chars().all(|c| c.is_alphabetic() || c == '_') {
                    return Err(GeometryError::InvalidInput(
                        "invalid function variable".into(),
                    ));
                }
                let expr = normalize_expr(right, decimal_comma)?;
                validate_expr(&expr)?;
                let definition = Definition::Function {
                    expr,
                    variable: Some(variable.to_string()),
                    x_min: None,
                    x_max: None,
                };
                let id = self.add_or_update_named(name, definition)?;
                return Ok(InputResult {
                    ids: vec![id],
                    updated: self
                        .object_by_name(name)
                        .is_some_and(|object| object.name == name),
                });
            }
            let name = left.trim();
            if !valid_name(name) {
                return Err(GeometryError::InvalidInput(format!("invalid name: {name}")));
            }
            if let Some((relation, expr)) = split_inequality(right) {
                let expr = normalize_expr(expr, decimal_comma)?;
                validate_expr(&expr)?;
                let definition = Definition::Inequality {
                    expr,
                    relation,
                    variable: None,
                };
                let updated = self.object_by_name(name).is_some();
                let id = self.add_or_update_named(name, definition)?;
                return Ok(InputResult {
                    ids: vec![id],
                    updated,
                });
            }
            let definition = self.parse_value(right, decimal_comma)?;
            let updated = self.object_by_name(name).is_some();
            let id = self.add_or_update_named(name, definition)?;
            return Ok(InputResult {
                ids: vec![id],
                updated,
            });
        }
        if let Some((relation, expr)) = split_inequality(line) {
            let expr = normalize_expr(expr, decimal_comma)?;
            validate_expr(&expr)?;
            let id = self.add(Definition::Inequality {
                expr,
                relation,
                variable: None,
            });
            return Ok(InputResult {
                ids: vec![id],
                updated: false,
            });
        }
        let definition = self.parse_value(line, decimal_comma)?;
        let id = self.add(definition);
        Ok(InputResult {
            ids: vec![id],
            updated: false,
        })
    }

    fn add_or_update_named(
        &mut self,
        name: &str,
        definition: Definition,
    ) -> Result<ObjectId, GeometryError> {
        if let Some(existing) = self.object_by_name(name) {
            let id = existing.id;
            if existing.is_unsupported() {
                return Err(GeometryError::NameTaken(name.to_string()));
            }
            self.update(id, definition)?;
            Ok(id)
        } else {
            self.add_named(name, definition)
        }
    }

    fn parse_value(
        &mut self,
        text: &str,
        decimal_comma: bool,
    ) -> Result<Definition, GeometryError> {
        let text = text.trim();
        if text.starts_with('(') && text.ends_with(')') {
            let inner = &text[1..text.len() - 1];
            let Some((x, y)) = split_coords(inner, decimal_comma) else {
                return Err(GeometryError::InvalidInput("expected (x, y)".into()));
            };
            let x = normalize_expr(x, decimal_comma)?;
            let y = normalize_expr(y, decimal_comma)?;
            validate_expr(&x)?;
            validate_expr(&y)?;
            let px = folio_expr::eval_with_vars(&x, false, &[]);
            let py = folio_expr::eval_with_vars(&y, false, &[]);
            if let (Some(px), Some(py)) = (px, py) {
                return Ok(Definition::Point { x: px, y: py });
            }
            return Ok(Definition::PointExpr { x, y });
        }
        if let Some((relation, expr)) = split_inequality(text) {
            let expr = normalize_expr(expr, decimal_comma)?;
            validate_expr(&expr)?;
            return Ok(Definition::Inequality {
                expr,
                relation,
                variable: None,
            });
        }
        let Some((name, args_text)) = split_call(text) else {
            let expr = normalize_expr(text, decimal_comma)?;
            validate_expr(&expr)?;
            return Ok(Definition::Expression { expr });
        };
        let args = split_args(args_text, decimal_comma);
        let op = name.trim().to_lowercase();
        fn resolve_object(
            construction: &Construction,
            value: &str,
        ) -> Result<ObjectId, GeometryError> {
            let value = value.trim();
            construction
                .object_by_name(value)
                .map(|object| object.id)
                .ok_or_else(|| GeometryError::InvalidInput(format!("unknown object: {value}")))
        }
        let point_arg = |construction: &mut Construction,
                         value: &str|
         -> Result<ObjectId, GeometryError> {
            let trimmed = value.trim();
            if trimmed.starts_with('(') && trimmed.ends_with(')') {
                let definition = construction.parse_value(trimmed, decimal_comma)?;
                Ok(construction.add(definition))
            } else {
                let found = construction.object_by_name(trimmed).map(|object| object.id);
                found
                    .ok_or_else(|| GeometryError::InvalidInput(format!("unknown point: {trimmed}")))
            }
        };
        let expect_args = |args: &[&str], count: usize| -> Result<(), GeometryError> {
            if args.len() != count {
                Err(GeometryError::InvalidInput(format!(
                    "{name} takes {count} argument(s)"
                )))
            } else {
                Ok(())
            }
        };
        let definition = match op.as_str() {
            "point" => {
                expect_args(&args, 2)?;
                let x = normalize_expr(args[0], decimal_comma)?;
                let y = normalize_expr(args[1], decimal_comma)?;
                validate_expr(&x)?;
                validate_expr(&y)?;
                if let (Some(px), Some(py)) = (
                    folio_expr::eval_with_vars(&x, false, &[]),
                    folio_expr::eval_with_vars(&y, false, &[]),
                ) {
                    Definition::Point { x: px, y: py }
                } else {
                    Definition::PointExpr { x, y }
                }
            }
            "pointonpath" | "pointon" | "pointsur" | "point_on_path" | "point_sur" => {
                expect_args(&args, 2)?;
                let path = resolve_object(self, args[0])?;
                let parameter = parse_number(&normalize_expr(args[1], decimal_comma)?)?;
                Definition::PointOnPath {
                    path,
                    parameter: parameter.clamp(0.0, 1.0),
                }
            }
            "segment" => {
                expect_args(&args, 2)?;
                Definition::Segment {
                    a: point_arg(self, args[0])?,
                    b: point_arg(self, args[1])?,
                }
            }
            "line" | "droite" => {
                expect_args(&args, 2)?;
                Definition::Line {
                    a: point_arg(self, args[0])?,
                    b: point_arg(self, args[1])?,
                }
            }
            "ray" | "demi_droite" | "demidroite" => {
                expect_args(&args, 2)?;
                Definition::Ray {
                    a: point_arg(self, args[0])?,
                    b: point_arg(self, args[1])?,
                }
            }
            "midpoint" | "milieu" => {
                expect_args(&args, 2)?;
                Definition::Midpoint {
                    a: resolve_object(self, args[0])?,
                    b: resolve_object(self, args[1])?,
                }
            }
            "perpendicular" | "perpendiculaire" => {
                expect_args(&args, 2)?;
                let first = resolve_object(self, args[0])?;
                let second = resolve_object(self, args[1])?;
                let first_point = self
                    .object(first)
                    .is_some_and(|object| object.definition.is_point());
                let (through, line) = if first_point {
                    (first, second)
                } else {
                    (second, first)
                };
                Definition::Perpendicular { through, line }
            }
            "parallel" | "parallele" | "parallèle" => {
                expect_args(&args, 2)?;
                let first = resolve_object(self, args[0])?;
                let second = resolve_object(self, args[1])?;
                let first_point = self
                    .object(first)
                    .is_some_and(|object| object.definition.is_point());
                let (through, line) = if first_point {
                    (first, second)
                } else {
                    (second, first)
                };
                Definition::Parallel { through, line }
            }
            "perpendicularbisector" | "perpbisector" | "mediatrice" | "médiatrice" => {
                expect_args(&args, 2)?;
                Definition::PerpendicularBisector {
                    a: resolve_object(self, args[0])?,
                    b: resolve_object(self, args[1])?,
                }
            }
            "anglebisector" | "bissectrice" => {
                expect_args(&args, 3)?;
                Definition::AngleBisector {
                    a: resolve_object(self, args[0])?,
                    b: resolve_object(self, args[1])?,
                    c: resolve_object(self, args[2])?,
                }
            }
            "circle" | "cercle" => {
                expect_args(&args, 2)?;
                let center = resolve_object(self, args[0])?;
                let second = args[1].trim();
                if let Some(through) = self.object_by_name(second).map(|object| object.id) {
                    if self
                        .object(through)
                        .is_some_and(|object| object.definition.is_point())
                    {
                        Definition::Circle { center, through }
                    } else {
                        let radius = normalize_expr(second, decimal_comma)?;
                        validate_expr(&radius)?;
                        Definition::CircleRadius { center, radius }
                    }
                } else {
                    let radius = normalize_expr(second, decimal_comma)?;
                    validate_expr(&radius)?;
                    Definition::CircleRadius { center, radius }
                }
            }
            "circleradius" | "cerclerayon" => {
                expect_args(&args, 2)?;
                let radius = normalize_expr(args[1], decimal_comma)?;
                validate_expr(&radius)?;
                Definition::CircleRadius {
                    center: resolve_object(self, args[0])?,
                    radius,
                }
            }
            "circlethreepoints" | "cercle3points" | "cercletroispoints" => {
                expect_args(&args, 3)?;
                Definition::CircleThreePoints {
                    a: resolve_object(self, args[0])?,
                    b: resolve_object(self, args[1])?,
                    c: resolve_object(self, args[2])?,
                }
            }
            "arc" => {
                if args.len() != 3 && args.len() != 4 {
                    return Err(GeometryError::InvalidInput(
                        "Arc takes 3 or 4 arguments".into(),
                    ));
                }
                let counterclockwise = args
                    .get(3)
                    .map(|value| parse_bool(value))
                    .transpose()?
                    .unwrap_or(true);
                Definition::Arc {
                    center: resolve_object(self, args[0])?,
                    start: resolve_object(self, args[1])?,
                    end: resolve_object(self, args[2])?,
                    counterclockwise,
                }
            }
            "sector" | "secteur" => {
                if args.len() != 3 && args.len() != 4 {
                    return Err(GeometryError::InvalidInput(
                        "Sector takes 3 or 4 arguments".into(),
                    ));
                }
                let counterclockwise = args
                    .get(3)
                    .map(|value| parse_bool(value))
                    .transpose()?
                    .unwrap_or(true);
                Definition::Sector {
                    center: resolve_object(self, args[0])?,
                    start: resolve_object(self, args[1])?,
                    end: resolve_object(self, args[2])?,
                    counterclockwise,
                }
            }
            "polygon" | "polygone" => {
                if args.len() < 3 {
                    return Err(GeometryError::InvalidInput(
                        "Polygon needs at least three points".into(),
                    ));
                }
                let points = args
                    .iter()
                    .map(|value| resolve_object(self, value))
                    .collect::<Result<Vec<_>, _>>()?;
                Definition::Polygon { points }
            }
            "intersection" => {
                if args.len() != 2 && args.len() != 3 {
                    return Err(GeometryError::InvalidInput(
                        "Intersection takes 2 or 3 arguments".into(),
                    ));
                }
                let branch = args
                    .get(2)
                    .map(|value| parse_branch(value))
                    .transpose()?
                    .unwrap_or(0);
                Definition::Intersection {
                    a: resolve_object(self, args[0])?,
                    b: resolve_object(self, args[1])?,
                    branch,
                }
            }
            "distance" => {
                expect_args(&args, 2)?;
                Definition::Distance {
                    a: resolve_object(self, args[0])?,
                    b: resolve_object(self, args[1])?,
                }
            }
            "length" | "longueur" | "perimeter" | "perimetre" | "périmètre" => {
                expect_args(&args, 1)?;
                Definition::Length {
                    object: resolve_object(self, args[0])?,
                }
            }
            "area" | "aire" => {
                expect_args(&args, 1)?;
                Definition::Area {
                    object: resolve_object(self, args[0])?,
                }
            }
            "angle" => {
                expect_args(&args, 3)?;
                Definition::Angle {
                    a: resolve_object(self, args[0])?,
                    b: resolve_object(self, args[1])?,
                    c: resolve_object(self, args[2])?,
                }
            }
            "slope" | "pente" => {
                expect_args(&args, 2)?;
                Definition::Slope {
                    a: resolve_object(self, args[0])?,
                    b: resolve_object(self, args[1])?,
                }
            }
            "tangent" | "tangente" => {
                if args.len() != 2 && args.len() != 3 {
                    return Err(GeometryError::InvalidInput(
                        "Tangent takes 2 or 3 arguments".into(),
                    ));
                }
                let branch = args
                    .get(2)
                    .map(|value| parse_branch(value))
                    .transpose()?
                    .unwrap_or(0);
                Definition::Tangent {
                    point: resolve_object(self, args[0])?,
                    curve: resolve_object(self, args[1])?,
                    branch,
                }
            }
            "reflection" | "reflect" | "symetrie" | "symétrie" | "symetrieaxiale"
            | "symétrieaxiale" | "symetriecentrale" | "symétriecentrale" => {
                expect_args(&args, 2)?;
                Definition::Reflection {
                    source: resolve_object(self, args[0])?,
                    mirror: resolve_object(self, args[1])?,
                }
            }
            "translation" | "translate" => {
                expect_args(&args, 3)?;
                let source = resolve_object(self, args[0])?;
                let from_point = self
                    .object_by_name(args[1].trim())
                    .filter(|object| object.definition.is_point())
                    .map(|object| object.id);
                let to_point = self
                    .object_by_name(args[2].trim())
                    .filter(|object| object.definition.is_point())
                    .map(|object| object.id);
                let (dx, dy) = if let (Some(from), Some(to)) = (from_point, to_point) {
                    let from_name = self
                        .object(from)
                        .map(|object| object.name.clone())
                        .unwrap_or_else(|| "A".to_string());
                    let to_name = self
                        .object(to)
                        .map(|object| object.name.clone())
                        .unwrap_or_else(|| "B".to_string());
                    (
                        format!("{to_name}x - {from_name}x"),
                        format!("{to_name}y - {from_name}y"),
                    )
                } else {
                    let dx = normalize_expr(args[1], decimal_comma)?;
                    let dy = normalize_expr(args[2], decimal_comma)?;
                    validate_expr(&dx)?;
                    validate_expr(&dy)?;
                    (dx, dy)
                };
                Definition::Translation { source, dx, dy }
            }
            "rotation" | "rotate" => {
                expect_args(&args, 3)?;
                let angle = normalize_expr(args[2], decimal_comma)?;
                validate_expr(&angle)?;
                let angle_deg = if op == "rotate" {
                    format!("deg({angle})")
                } else {
                    angle
                };
                Definition::Rotation {
                    source: resolve_object(self, args[0])?,
                    center: resolve_object(self, args[1])?,
                    angle_deg,
                }
            }
            "halfturn" | "half_turn" | "demi_tour" => {
                expect_args(&args, 2)?;
                Definition::Rotation {
                    source: resolve_object(self, args[0])?,
                    center: resolve_object(self, args[1])?,
                    angle_deg: "180".to_string(),
                }
            }
            "dilation" | "homothetie" | "homothétie" | "homothety" => {
                expect_args(&args, 3)?;
                let factor = normalize_expr(args[2], decimal_comma)?;
                validate_expr(&factor)?;
                Definition::Dilation {
                    source: resolve_object(self, args[0])?,
                    center: resolve_object(self, args[1])?,
                    factor,
                }
            }
            "slider" | "curseur" => {
                if !(2..=4).contains(&args.len()) {
                    return Err(GeometryError::InvalidInput(
                        "Slider takes 2 to 4 arguments".into(),
                    ));
                }
                let min = parse_number(&normalize_expr(args[0], decimal_comma)?)?;
                let max = parse_number(&normalize_expr(args[1], decimal_comma)?)?;
                if max <= min {
                    return Err(GeometryError::InvalidInput(
                        "slider maximum must be larger than minimum".into(),
                    ));
                }
                let value = if args.len() == 4 {
                    parse_number(&normalize_expr(args[3], decimal_comma)?)?
                } else if let Some(value) = args.get(2) {
                    parse_number(&normalize_expr(value, decimal_comma)?)?
                } else {
                    (min + max) / 2.0
                };
                Definition::Slider {
                    min,
                    max,
                    value: value.clamp(min, max),
                }
            }
            "expression" => {
                expect_args(&args, 1)?;
                let expr = normalize_expr(args[0], decimal_comma)?;
                validate_expr(&expr)?;
                Definition::Expression { expr }
            }
            "inequality" | "inequation" | "inéquation" => {
                if args.is_empty() || args.len() > 2 {
                    return Err(GeometryError::InvalidInput(
                        "Inequality takes an expression".into(),
                    ));
                }
                let expr = normalize_expr(args[0], decimal_comma)?;
                validate_expr(&expr)?;
                Definition::Inequality {
                    expr,
                    relation: Relation::Le,
                    variable: None,
                }
            }
            "extremum" => {
                if args.is_empty() || args.len() > 4 {
                    return Err(GeometryError::InvalidInput(
                        "Extremum takes 1 to 4 arguments".into(),
                    ));
                }
                let branch = args
                    .get(1)
                    .map(|value| parse_branch(value))
                    .transpose()?
                    .unwrap_or(0);
                let x_min = args
                    .get(2)
                    .map(|value| parse_number(&normalize_expr(value, decimal_comma)?))
                    .transpose()?;
                let x_max = args
                    .get(3)
                    .map(|value| parse_number(&normalize_expr(value, decimal_comma)?))
                    .transpose()?;
                Definition::Extremum {
                    curve: resolve_object(self, args[0])?,
                    branch,
                    x_min,
                    x_max,
                }
            }
            "functiontangent" | "tangentefonction" => {
                expect_args(&args, 2)?;
                let at = normalize_expr(args[1], decimal_comma)?;
                validate_expr(&at)?;
                Definition::FunctionTangent {
                    curve: resolve_object(self, args[0])?,
                    at,
                }
            }
            "integral" | "integrale" | "intégrale" => {
                expect_args(&args, 3)?;
                let from = normalize_expr(args[1], decimal_comma)?;
                let to = normalize_expr(args[2], decimal_comma)?;
                validate_expr(&from)?;
                validate_expr(&to)?;
                Definition::Integral {
                    curve: resolve_object(self, args[0])?,
                    from,
                    to,
                }
            }
            "locus" | "lieu" => {
                if args.len() != 2 && args.len() != 3 {
                    return Err(GeometryError::InvalidInput(
                        "Locus takes 2 or 3 arguments".into(),
                    ));
                }
                let samples = args
                    .get(2)
                    .map(|value| {
                        parse_number(&normalize_expr(value, decimal_comma)?)
                            .map(|number| number.clamp(8.0, 2000.0) as u32)
                    })
                    .transpose()?
                    .unwrap_or(120);
                Definition::Locus {
                    point: resolve_object(self, args[0])?,
                    driver: resolve_object(self, args[1])?,
                    samples,
                }
            }
            _ => {
                if let Some(found) = self.object_by_name(name) {
                    if found.definition.is_point() && args.len() == 1 {
                        Definition::PointExpr {
                            x: normalize_expr(&format!("{}x", found.name), decimal_comma)?,
                            y: normalize_expr(&format!("{}y", found.name), decimal_comma)?,
                        }
                    } else {
                        return Err(GeometryError::InvalidInput(format!(
                            "unknown command: {name}"
                        )));
                    }
                } else {
                    return Err(GeometryError::InvalidInput(format!(
                        "unknown command: {name}"
                    )));
                }
            }
        };
        Ok(definition)
    }
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_alphabetic() || first == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_' || c == '\'')
}

fn split_assignment(line: &str) -> Option<(&str, &str)> {
    let bytes = line.as_bytes();
    let mut depth = 0i32;
    let mut index = 0usize;
    while index < bytes.len() {
        let ch = line[index..].chars().next()?;
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            '=' if depth == 0 => {
                let previous = line[..index].chars().next_back();
                let next = line[index + 1..].chars().next();
                if matches!(previous, Some('<' | '>' | '!' | '=')) || next == Some('=') {
                    index += 1;
                    continue;
                }
                return Some((&line[..index], &line[index + 1..]));
            }
            _ => {}
        }
        index += ch.len_utf8();
    }
    None
}

fn split_function_signature(left: &str) -> Option<(&str, &str)> {
    let open = left.find('(')?;
    let close = left.rfind(')')?;
    if close != left.len() - 1 || close <= open {
        return None;
    }
    let name = &left[..open];
    let variable = &left[open + 1..close];
    if variable.contains(',') {
        return None;
    }
    Some((name, variable))
}

fn split_inequality(text: &str) -> Option<(Relation, &str)> {
    let mut depth = 0i32;
    let mut index = 0usize;
    while index < text.len() {
        let ch = text[index..].chars().next()?;
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            '<' | '>' if depth == 0 => {
                let two = text[index..].chars().take(2).collect::<String>();
                let (relation, len) = match two.as_str() {
                    "<=" | "≤" => (Relation::Le, two.len()),
                    ">=" | "≥" => (Relation::Ge, two.len()),
                    "<" => (Relation::Lt, 1),
                    ">" => (Relation::Gt, 1),
                    _ => (Relation::Le, 1),
                };
                return Some((relation, &text[index + len..]));
            }
            _ => {}
        }
        index += ch.len_utf8();
    }
    None
}

fn split_coords(text: &str, decimal_comma: bool) -> Option<(&str, &str)> {
    let parts = split_top_level(text, if decimal_comma { ';' } else { ',' });
    if parts.len() == 2 {
        return Some((parts[0], parts[1]));
    }
    if decimal_comma {
        let parts = split_top_level(text, ',');
        if parts.len() == 2 {
            return Some((parts[0], parts[1]));
        }
    } else {
        let parts = split_top_level(text, ';');
        if parts.len() == 2 {
            return Some((parts[0], parts[1]));
        }
    }
    None
}

fn split_args(text: &str, decimal_comma: bool) -> Vec<&str> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let semicolons = split_top_level(trimmed, ';');
    if (semicolons.len() > 1 || decimal_comma) && semicolons.len() > 1 {
        return semicolons.into_iter().map(str::trim).collect();
    }
    split_top_level(trimmed, ',')
        .into_iter()
        .map(str::trim)
        .collect()
}

fn split_top_level(text: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (index, ch) in text.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            c if c == separator && depth == 0 => {
                parts.push(&text[start..index]);
                start = index + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

fn split_call(text: &str) -> Option<(&str, &str)> {
    let open = text.find('(')?;
    if !text.ends_with(')') {
        return None;
    }
    let name = &text[..open];
    if name.trim().is_empty() || !name.chars().all(|c| c.is_alphabetic() || c == '_') {
        return None;
    }
    Some((name, &text[open + 1..text.len() - 1]))
}

fn normalize_expr(text: &str, decimal_comma: bool) -> Result<String, GeometryError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(GeometryError::InvalidInput("empty expression".into()));
    }
    if !decimal_comma {
        return Ok(text.to_string());
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (index, ch) in chars.iter().copied().enumerate() {
        match ch {
            ';' => out.push(','),
            ',' => {
                let before = chars.get(index.wrapping_sub(1)).copied();
                let after = chars.get(index + 1).copied();
                if before.is_some_and(|c| c.is_ascii_digit())
                    && after.is_some_and(|c| c.is_ascii_digit())
                {
                    out.push('.');
                } else {
                    out.push(',');
                }
            }
            other => out.push(other),
        }
    }
    Ok(out)
}

fn validate_expr(expr: &str) -> Result<(), GeometryError> {
    if folio_expr::syntax_ok(expr, false) || folio_expr::syntax_ok(expr, true) {
        Ok(())
    } else {
        Err(GeometryError::InvalidInput(format!(
            "invalid expression: {expr}"
        )))
    }
}

fn parse_number(text: &str) -> Result<f64, GeometryError> {
    let value = folio_expr::eval_with_vars(text, false, &[])
        .or_else(|| folio_expr::eval_with_vars(text, true, &[]))
        .ok_or_else(|| GeometryError::InvalidInput(format!("expected a number: {text}")))?;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(GeometryError::InvalidInput("number is not finite".into()))
    }
}

fn parse_branch(text: &str) -> Result<u8, GeometryError> {
    match text.trim().to_lowercase().as_str() {
        "min" | "first" | "left" | "below" => return Ok(0),
        "max" | "second" | "right" | "above" => return Ok(1),
        _ => {}
    }
    let value = parse_number(text)?;
    if value < 0.0 || value > 255.0 || value.fract() != 0.0 {
        return Err(GeometryError::InvalidInput(
            "branch must be an integer".into(),
        ));
    }
    Ok(value as u8)
}

fn parse_bool(text: &str) -> Result<bool, GeometryError> {
    match text.trim().to_lowercase().as_str() {
        "true" | "vrai" | "1" | "oui" => Ok(true),
        "false" | "faux" | "0" | "non" => Ok(false),
        _ => Err(GeometryError::InvalidInput("expected true or false".into())),
    }
}
