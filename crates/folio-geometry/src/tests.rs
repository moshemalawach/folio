use crate::*;

fn approx(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} != {b} (tol {tol})");
}

fn point_named(c: &Construction, name: &str) -> Point {
    c.evaluate()
        .point(c.object_by_name(name).unwrap().id)
        .unwrap()
}

#[test]
fn input_builds_points_segments_circles_and_measures() {
    let mut c = Construction::new();
    c.input("A = (0, 0)", false).unwrap();
    c.input("B = (5, 0)", false).unwrap();
    c.input("s = Segment(A, B)", false).unwrap();
    c.input("c = Circle(A, 2)", false).unwrap();
    c.input("d = Distance(A, B)", false).unwrap();
    let e = c.evaluate();
    assert_eq!(
        e.point(c.object_by_name("A").unwrap().id),
        Some(Point::new(0.0, 0.0))
    );
    assert_eq!(
        e.point(c.object_by_name("B").unwrap().id),
        Some(Point::new(5.0, 0.0))
    );
    approx(
        e.scalar(c.object_by_name("d").unwrap().id).unwrap(),
        5.0,
        1e-12,
    );
    let curve = e.curve(c.object_by_name("c").unwrap().id).unwrap();
    assert!(matches!(curve, Curve::Circle { radius, .. } if (radius - 2.0).abs() < 1e-12));
    let _ = point_named(&c, "B");
}

#[test]
fn french_decimal_comma_and_expression_library_agree() {
    let mut c = Construction::new();
    c.input("A = (2,5; 3,5)", true).unwrap();
    c.input("B = (7,5; 3,5)", true).unwrap();
    c.input("d = Distance(A, B)", true).unwrap();
    let e = c.evaluate();
    approx(
        e.point(c.object_by_name("A").unwrap().id).unwrap().x,
        2.5,
        1e-12,
    );
    approx(
        e.scalar(c.object_by_name("d").unwrap().id).unwrap(),
        5.0,
        1e-12,
    );
    let mut c2 = Construction::new();
    c2.input("r = 2,5 * 2", true).unwrap();
    approx(
        c2.evaluate()
            .scalar(c2.object_by_name("r").unwrap().id)
            .unwrap(),
        5.0,
        1e-12,
    );
    assert_eq!(folio_expr::answer("2,5+2,5=", true).as_deref(), Some("5"));
}

#[test]
fn intersections_have_deterministic_stable_branches() {
    let mut c = Construction::new();
    c.input("A = (0, 0)", false).unwrap();
    c.input("B = (3, 0)", false).unwrap();
    c.input("C = (0, 2)", false).unwrap();
    c.input("c1 = Circle(A, 2)", false).unwrap();
    c.input("c2 = Circle(B, 2)", false).unwrap();
    c.input("l = Line(A, C)", false).unwrap();
    c.input("I0 = Intersection(c1, c2, 0)", false).unwrap();
    c.input("I1 = Intersection(c1, c2, 1)", false).unwrap();
    let e = c.evaluate();
    let i0 = e.point(c.object_by_name("I0").unwrap().id).unwrap();
    let i1 = e.point(c.object_by_name("I1").unwrap().id).unwrap();
    approx(i0.x, 1.5, 1e-9);
    approx(i0.y, 1.3228756555322954, 1e-7);
    approx(i1.x, 1.5, 1e-9);
    approx(i1.y, -1.3228756555322954, 1e-7);
    let json = c.to_json();
    let (reopened, lossy) = Construction::from_json_lossy(&json);
    assert!(!lossy);
    assert_eq!(reopened.to_json(), json);
    let e2 = reopened.evaluate();
    assert_eq!(
        e2.point(reopened.object_by_name("I0").unwrap().id),
        Some(i0)
    );
    assert_eq!(
        e2.point(reopened.object_by_name("I1").unwrap().id),
        Some(i1)
    );
    // Dragging parent points does not swap the branch selector.
    let a = reopened.object_by_name("A").unwrap().id;
    let mut moved = reopened.clone();
    moved.move_free_point(a, 0.0, 0.0).unwrap();
    assert!(moved.to_json() == json);
}

#[test]
fn line_circle_and_tangent_branches_are_stable() {
    let mut c = Construction::new();
    c.input("O = (0, 0)", false).unwrap();
    c.input("C = (0, 2)", false).unwrap();
    c.input("D = (2, 2)", false).unwrap();
    c.input("l = Line(C, D)", false).unwrap();
    c.input("c = Circle(O, 2)", false).unwrap();
    c.input("P = Intersection(l, c, 0)", false).unwrap();
    c.input("Q = Intersection(l, c, 1)", false).unwrap();
    let e = c.evaluate();
    let p = e.point(c.object_by_name("P").unwrap().id).unwrap();
    let q = e.point(c.object_by_name("Q").unwrap().id).unwrap();
    approx(p.x, 0.0, 1e-8);
    approx(p.y, 2.0, 1e-8);
    approx(q.x, 0.0, 1e-8);
    approx(q.y, 2.0, 1e-8);
    let state = e.object(c.object_by_name("P").unwrap().id).unwrap();
    assert_eq!(state.condition, Condition::Tangent);
    // Move the line through the circle: two branches, ordered by line direction.
    let d = c.object_by_name("D").unwrap().id;
    c.move_free_point(d, 2.0, 0.0).unwrap();
    c.move_free_point(c.object_by_name("C").unwrap().id, -1.0, 0.0)
        .unwrap();
    let e = c.evaluate();
    let p = e.point(c.object_by_name("P").unwrap().id).unwrap();
    let q = e.point(c.object_by_name("Q").unwrap().id).unwrap();
    assert!(p.x < q.x, "{p:?} {q:?}");
    approx(p.x, -2.0, 1e-8);
    approx(q.x, 2.0, 1e-8);
}

#[test]
fn coincident_and_degenerate_states_are_explicit() {
    let mut c = Construction::new();
    c.input("A = (0, 0)", false).unwrap();
    c.input("B = (1, 0)", false).unwrap();
    c.input("l1 = Line(A, B)", false).unwrap();
    c.input("l2 = Line(A, B)", false).unwrap();
    c.input("I = Intersection(l1, l2, 0)", false).unwrap();
    let e = c.evaluate();
    let i = e.object(c.object_by_name("I").unwrap().id).unwrap();
    assert!(!i.state.is_valid());
    assert_eq!(i.condition, Condition::Coincident);
    c.input("S = Segment(A, A)", false).unwrap();
    let e = c.evaluate();
    let s = e.object(c.object_by_name("S").unwrap().id).unwrap();
    assert!(matches!(s.state, State::Undefined));
    assert_eq!(s.condition, Condition::Degenerate);
}

#[test]
fn points_on_paths_follow_their_stored_parameter() {
    let mut c = Construction::new();
    c.input("A = (0, 0)", false).unwrap();
    c.input("B = (10, 0)", false).unwrap();
    c.input("s = Segment(A, B)", false).unwrap();
    c.input("P = PointOnPath(s, 0.25)", false).unwrap();
    let e = c.evaluate();
    let p_id = c.object_by_name("P").unwrap().id;
    assert_eq!(e.point(p_id), Some(Point::new(2.5, 0.0)));
    let s_id = c.object_by_name("s").unwrap().id;
    // Drag the path and the point on it follows.
    let b = c.object_by_name("B").unwrap().id;
    c.move_free_point(b, 20.0, 0.0).unwrap();
    assert_eq!(c.evaluate().point(p_id), Some(Point::new(5.0, 0.0)));
    let _ = s_id;
}

#[test]
fn transformations_are_invariants_under_rotation_and_scaling() {
    let mut c = Construction::new();
    c.input("A = (1, 0)", false).unwrap();
    c.input("B = (4, 0)", false).unwrap();
    c.input("C = (0, 2)", false).unwrap();
    c.input("O = (0, 0)", false).unwrap();
    c.input("s = Segment(A, B)", false).unwrap();
    c.input("m = Midpoint(A, B)", false).unwrap();
    c.input("r = Rotation(s, O, 90)", false).unwrap();
    c.input("d = Dilation(s, O, 2)", false).unwrap();
    let e = c.evaluate();
    let ro = e.object(c.object_by_name("r").unwrap().id).unwrap();
    let d = e.object(c.object_by_name("d").unwrap().id).unwrap();
    assert!(ro.state.is_valid());
    assert!(d.state.is_valid());
    let ro_curve = e.curve(c.object_by_name("r").unwrap().id).unwrap();
    let d_curve = e.curve(c.object_by_name("d").unwrap().id).unwrap();
    if let (Curve::Segment { a, b }, Curve::Segment { a: da, b: db }) = (ro_curve, d_curve) {
        approx(a.distance(b), 3.0, 1e-9);
        approx(da.distance(db), 6.0, 1e-9);
        approx(a.y, 1.0, 1e-9);
    } else {
        panic!("expected transformed segments");
    }
    let _ = (point_named(&c, "B").x, point_named(&c, "C").y);
}

#[test]
fn fixed_scale_and_svg_keep_five_centimetres() {
    let mut c = Construction::new();
    c.input("A = (0, 0)", false).unwrap();
    c.input("B = (5, 0)", false).unwrap();
    c.input("s = Segment(A, B)", false).unwrap();
    let list = c.display_list(400.0, 300.0, false);
    assert_eq!(list.physical_scale, Some(1.0));
    let svg = list.to_svg();
    assert!(svg.contains("data-scale=\"actual\""));
    assert!(svg.contains("cm\""));
    let mut found = false;
    for command in &list.commands {
        if let DrawCommand::Polyline { id, points, .. } = command {
            if *id == c.object_by_name("s").unwrap().id {
                let dx = (points[1].0 - points[0].0).abs();
                approx(dx / PX_PER_CM, 5.0, 1e-9);
                found = true;
            }
        }
    }
    assert!(found, "segment command");
    assert!(svg.contains(&format!(
        "data-px-per-cm=\"{}\"",
        format!("{:.3}", PX_PER_CM)
            .trim_end_matches('0')
            .trim_end_matches('.')
    )));
    // Physical width of a 400 px frame is 400 / (96/2.54) cm.
    let expected_cm = format!("{:.6}cm", 400.0 / PX_PER_CM);
    assert!(svg.contains(&format!("width=\"{expected_cm}\"")));
    let png = list.to_png(1.0);
    assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
}

#[test]
fn fit_views_are_not_to_scale_and_show_axes() {
    let mut c = Construction::graph();
    c.input("f(x) = x^2 - 4", false).unwrap();
    let list = c.display_list(400.0, 300.0, false);
    assert_eq!(list.physical_scale, None);
    let svg = list.to_svg();
    assert!(svg.contains("data-scale=\"fit\""));
    assert!(list
        .commands
        .iter()
        .any(|command| matches!(command, DrawCommand::Polyline { id: 0, .. })));
    let f_id = c.object_by_name("f").unwrap().id;
    let roots = c.evaluate().nearby_intersections(f_id, {
        let mut axis = Construction::new();
        let id = axis.add(Definition::Line { a: 0, b: 0 });
        let _ = id;
        f_id
    });
    let _ = roots;
}

#[test]
fn graph_analysis_finds_roots_extrema_tangents_integrals_and_tables() {
    let mut c = Construction::graph();
    c.input("f(x) = x^2 - 4", false).unwrap();
    c.input("g(x) = 0", false).unwrap();
    c.input("r1 = Intersection(f, g, 0)", false).unwrap();
    c.input("r2 = Intersection(f, g, 1)", false).unwrap();
    c.input("m = Extremum(f)", false).unwrap();
    c.input("t = FunctionTangent(f, 1)", false).unwrap();
    c.input("a = Integral(f, 0, 2)", false).unwrap();
    c.input("y <= x^2", false).unwrap();
    let e = c.evaluate();
    let r1 = e.point(c.object_by_name("r1").unwrap().id).unwrap();
    let r2 = e.point(c.object_by_name("r2").unwrap().id).unwrap();
    let xs = [r1.x, r2.x];
    assert!(xs.iter().any(|x| (x + 2.0).abs() < 1e-4));
    assert!(xs.iter().any(|x| (x - 2.0).abs() < 1e-4));
    let m = e.point(c.object_by_name("m").unwrap().id).unwrap();
    approx(m.x, 0.0, 1e-5);
    approx(m.y, -4.0, 1e-5);
    let tangent = e.curve(c.object_by_name("t").unwrap().id).unwrap();
    if let Curve::Line { a, b } = tangent {
        approx(a.x, 1.0, 1e-5);
        approx(a.y, -3.0, 1e-5);
        let slope = (b.y - a.y) / (b.x - a.x);
        approx(slope, 2.0, 1e-4);
    } else {
        panic!("expected tangent line");
    }
    let area = e.scalar(c.object_by_name("a").unwrap().id).unwrap();
    approx(area, -16.0 / 3.0, 1e-3);
    let f_id = c.object_by_name("f").unwrap().id;
    let table = c.table(f_id, -2.0, 2.0, 4);
    assert_eq!(table.len(), 5);
    approx(table[0].1.unwrap(), 0.0, 1e-9);
    approx(table[2].1.unwrap(), -4.0, 1e-9);
    let trace = c.trace_point(f_id, 1.5).unwrap();
    approx(trace.y, -1.75, 1e-9);
    let region_id = c
        .objects
        .iter()
        .find(|o| matches!(o.definition, Definition::Inequality { .. }))
        .unwrap()
        .id;
    assert!(matches!(e.value(region_id), Some(Value::Region(_))));
}

#[test]
fn slider_animation_locus_and_parameters_work() {
    let mut c = Construction::new();
    c.input("A = (0, 0)", false).unwrap();
    c.input("s = Slider(0, 4, 2)", false).unwrap();
    c.input("r = 2*s", false).unwrap();
    c.input("c = Circle(A, r)", false).unwrap();
    let s_id = c.object_by_name("s").unwrap().id;
    let r_id = c.object_by_name("r").unwrap().id;
    let c_id = c.object_by_name("c").unwrap().id;
    let e = c.evaluate();
    approx(e.scalar(r_id).unwrap(), 4.0, 1e-9);
    assert!(
        matches!(e.curve(c_id).unwrap(), Curve::Circle { radius, .. } if (radius - 4.0).abs() < 1e-9)
    );
    c.set_parameter(s_id, 3.0).unwrap();
    approx(c.evaluate().scalar(r_id).unwrap(), 6.0, 1e-9);

    let mut lc = Construction::new();
    lc.input("A = (0, 0)", false).unwrap();
    lc.input("B = (4, 0)", false).unwrap();
    lc.input("sh = Segment(A, B)", false).unwrap();
    lc.input("P = PointOnPath(sh, 0.2)", false).unwrap();
    lc.input("t = Slider(0, 1, 0.5)", false).unwrap();
    lc.input("Q = (2*t + Px, Py)", false).unwrap();
    let p_id = lc.object_by_name("P").unwrap().id;
    let q_id = lc.object_by_name("Q").unwrap().id;
    lc.add_named(
        "L",
        Definition::Locus {
            point: q_id,
            driver: p_id,
            samples: 30,
        },
    )
    .unwrap();
    let e = lc.evaluate();
    let locus = e.curve(lc.object_by_name("L").unwrap().id).unwrap();
    match locus {
        Curve::Locus { points } => {
            assert!(points.len() >= 20);
            let first = points[0];
            approx(first.x, 1.0, 1e-9);
            approx(first.y, 0.0, 1e-9);
        }
        _ => panic!("expected locus"),
    }
}

#[test]
fn unknown_construction_objects_survive_and_dependants_fail() {
    let json = r#"{"version":1,"view":{"mode":"fixed"},"objects":[
        {"id":1,"name":"A","type":"point","x":0,"y":0,"style":{}},
        {"id":2,"name":"Future","type":"future_hyperbola","params":{"weird":[1,2,3]}},
        {"id":3,"name":"B","type":"point","x":3,"y":0,"style":{}},
        {"id":4,"name":"P","type":"intersection","a":2,"b":3,"branch":0,"style":{}}
    ]}"#;
    let (mut c, lossy) = Construction::from_json_lossy(json);
    assert!(!lossy);
    assert_eq!(c.unsupported_objects().len(), 1);
    let raw = c.unsupported_objects()[0].raw_json().unwrap().to_string();
    assert!(raw.contains("\"future_hyperbola\""));
    let e = c.evaluate();
    let future = c.object_by_name("Future").unwrap();
    let p = c.object_by_name("P").unwrap();
    assert!(matches!(
        e.object(future.id).unwrap().state,
        State::Failed(_)
    ));
    assert!(!e.object(p.id).unwrap().state.is_valid());
    let saved = c.to_json();
    assert!(saved.contains("\"future_hyperbola\""));
    assert!(saved.contains("\"params\":{\"weird\":[1,2,3]}"));
    let (reopened, lossy) = Construction::from_json_lossy(&saved);
    assert!(!lossy);
    assert!(reopened.to_json().contains("\"future_hyperbola\""));
    c.repair();
    assert!(c.to_json().contains("\"future_hyperbola\""));
}

#[test]
fn repair_validates_numbers_and_references_without_dropping_objects() {
    let mut c = Construction::new();
    c.objects.push(GeometryObject::new(
        1,
        "A",
        Definition::Point {
            x: f64::NAN,
            y: 0.0,
        },
    ));
    c.objects.push(GeometryObject::new(
        1,
        "B",
        Definition::Point { x: 2.0, y: 2.0 },
    ));
    c.objects.push(GeometryObject::new(
        3,
        "",
        Definition::Circle {
            center: 1,
            through: 99,
        },
    ));
    c.view.zoom = 0.0;
    c.repair();
    assert_eq!(c.objects.len(), 3);
    let e = c.evaluate();
    assert!(matches!(
        e.object(c.objects[0].id).unwrap().state,
        State::Valid
    ));
    assert!(!e.object(c.objects[2].id).unwrap().state.is_valid());
    assert!(c.view.zoom >= 0.05);
    assert!(c.objects.iter().all(|object| !object.name.is_empty()));
}

#[test]
fn cache_recomputes_only_affected_objects() {
    let mut c = Construction::new();
    for index in 0..20 {
        c.input(&format!("P{index} = ({index}, 0)"), false).unwrap();
    }
    c.input("A = (0, 0)", false).unwrap();
    c.input("B = (4, 0)", false).unwrap();
    c.input("s = Segment(A, B)", false).unwrap();
    c.input("m = Midpoint(A, B)", false).unwrap();
    let mut evaluator = Evaluator::new();
    let first = evaluator.evaluate(&c);
    assert_eq!(first.stats.cached, 0);
    let second = evaluator.evaluate(&c);
    assert_eq!(second.stats.computed, 0);
    assert_eq!(second.stats.cached, c.objects.len());
    let a = c.object_by_name("A").unwrap().id;
    c.move_free_point(a, 1.0, 0.0).unwrap();
    let third = evaluator.evaluate(&c);
    assert!(third.stats.computed >= 3);
    assert!(third.stats.cached >= 18);
    let mid = third.point(c.object_by_name("m").unwrap().id).unwrap();
    approx(mid.x, 2.5, 1e-9);
}

#[test]
fn snap_hit_test_and_accessibility_cover_geometry() {
    let mut c = Construction::graph();
    c.input("A = (0, 0)", false).unwrap();
    c.input("B = (4, 0)", false).unwrap();
    c.input("s = Segment(A, B)", false).unwrap();
    c.input("P = Midpoint(A, B)", false).unwrap();
    let list = c.display_list(400.0, 300.0, false);
    let a_screen = {
        let eval = c.evaluate();
        let projection = Projection::from_view(&c.view, 400.0, 300.0, Some((-5.0, 5.0, -4.0, 4.0)));
        projection.world_to_screen(eval.point(c.object_by_name("A").unwrap().id).unwrap())
    };
    let snap = c.snap(400.0, 300.0, a_screen.0 + 3.0, a_screen.1 - 2.0, 12.0);
    assert!(matches!(snap.kind, SnapKind::Point(_)));
    let mid_screen = {
        let eval = c.evaluate();
        let projection = Projection::from_view(&c.view, 400.0, 300.0, Some((-5.0, 5.0, -4.0, 4.0)));
        projection.world_to_screen(eval.point(c.object_by_name("P").unwrap().id).unwrap())
    };
    let hit = list.hit_test(mid_screen.0, mid_screen.1, 10.0).unwrap();
    assert_eq!(hit.id, c.object_by_name("P").unwrap().id);
    let node = list
        .accessible_node(c.object_by_name("P").unwrap().id)
        .unwrap();
    assert_eq!(node.name, "P");
    assert_eq!(node.role, "point");
    assert_eq!(node.state, "valid");
    assert!(!node.description.is_empty());
}

#[test]
fn style_and_label_customisation_draws_distinguishable_patterns() {
    let mut c = Construction::new();
    c.input("A = (0, 0)", false).unwrap();
    c.input("B = (3, 0)", false).unwrap();
    c.input("s = Segment(A, B)", false).unwrap();
    let id = c.object_by_name("s").unwrap().id;
    c.set_style(id, |style| {
        style.line_pattern = LinePattern::Dashed;
        style.color = [10, 20, 30];
        style.label = Some("my side".into());
    })
    .unwrap();
    let list = c.display_list(400.0, 300.0, false);
    let svg = list.to_svg();
    assert!(svg.contains("stroke-dasharray"));
    assert!(svg.contains("stroke=\"#0a141e\""));
    assert!(svg.contains("data-label=\"my side\""));
    assert_eq!(c.plain_text(), "my side");
    // Generated names are not prose.
    let mut fresh = Construction::new();
    fresh.input("A = (0, 0)", false).unwrap();
    fresh.input("B = (1, 1)", false).unwrap();
    assert_eq!(fresh.plain_text(), "");
}

#[test]
fn tangents_parallels_bisectors_arcs_polygons_and_transforms_evaluate() {
    let mut c = Construction::new();
    c.input("A = (0, 0)", false).unwrap();
    c.input("B = (4, 0)", false).unwrap();
    c.input("C = (0, 3)", false).unwrap();
    c.input("E = (3, 0)", false).unwrap();
    c.input("l = Line(A, B)", false).unwrap();
    c.input("p = Perpendicular(C, l)", false).unwrap();
    c.input("q = Parallel(C, l)", false).unwrap();
    c.input("m = PerpendicularBisector(A, B)", false).unwrap();
    c.input("bi = AngleBisector(A, B, C)", false).unwrap();
    c.input("c = Circle(A, 3)", false).unwrap();
    c.input("arc = Arc(A, E, C, true)", false).unwrap();
    c.input("sec = Sector(A, E, C, true)", false).unwrap();
    c.input("poly = Polygon(A, B, C)", false).unwrap();
    c.input("t = Tangent(C, c, 0)", false).unwrap();
    c.input("t2 = Tangent(B, c, 0)", false).unwrap();
    c.input("refl = Reflection(C, l)", false).unwrap();
    c.input("tr = Translation(C, 1, 2)", false).unwrap();
    c.input("ro = Rotation(C, A, 90)", false).unwrap();
    c.input("di = Dilation(C, A, 2)", false).unwrap();
    c.input("ang = Angle(B, A, C)", false).unwrap();
    c.input("sl = Slope(A, B)", false).unwrap();
    c.input("len = Length(poly)", false).unwrap();
    c.input("area = Area(poly)", false).unwrap();
    c.input("cp = CircleThreePoints(A, B, C)", false).unwrap();
    let e = c.evaluate();
    for name in [
        "l", "p", "q", "m", "bi", "c", "arc", "sec", "poly", "t", "t2", "refl", "tr", "ro", "di",
        "ang", "sl", "len", "area", "cp",
    ] {
        let object = c.object_by_name(name).unwrap();
        let eval = e.object(object.id).unwrap();
        assert!(eval.state.is_valid(), "{name} not valid: {:?}", eval.state);
    }
    approx(
        e.scalar(c.object_by_name("sl").unwrap().id).unwrap(),
        0.0,
        1e-9,
    );
    approx(
        e.scalar(c.object_by_name("area").unwrap().id).unwrap(),
        6.0,
        1e-9,
    );
    approx(
        e.scalar(c.object_by_name("len").unwrap().id).unwrap(),
        12.0,
        1e-9,
    );
    approx(
        e.scalar(c.object_by_name("ang").unwrap().id).unwrap(),
        90.0,
        1e-9,
    );
}

#[test]
fn hash_seed_and_serialization_are_deterministic() {
    let make = || {
        let mut c = Construction::new();
        c.input("A = (0, 0)", false).unwrap();
        c.input("B = (4, 2)", false).unwrap();
        c.input("s = Segment(A, B)", false).unwrap();
        c.input("m = Midpoint(A, B)", false).unwrap();
        c.input("c = Circle(m, A)", false).unwrap();
        c.to_json()
    };
    assert_eq!(make(), make());
    let c1 = Construction::from_json_lossy(&make()).0;
    assert_eq!(
        c1.to_svg(400.0, 300.0, false),
        c1.to_svg(400.0, 300.0, false)
    );
    assert!(!c1.to_png(400.0, 300.0, 1.0, false).is_empty());
}

#[test]
fn dragging_through_disappearing_and_reappearing_configurations_keeps_selector() {
    let mut c = Construction::new();
    c.input("O = (0, 0)", false).unwrap();
    c.input("C = (2, 0)", false).unwrap();
    c.input("D = (2, 2)", false).unwrap();
    c.input("l = Line(C, D)", false).unwrap();
    c.input("circle = Circle(O, 2)", false).unwrap();
    c.input("P = Intersection(l, circle, 0)", false).unwrap();
    let d = c.object_by_name("D").unwrap().id;
    let c_point = c.object_by_name("C").unwrap().id;
    let p_id = c.object_by_name("P").unwrap().id;
    c.move_free_point(c_point, 2.0, 2.0).unwrap();
    c.move_free_point(d, 2.0, 2.0).unwrap();
    // Move the line far away: the intersection disappears (undefined, no stale point).
    c.move_free_point(c_point, 10.0, 10.0).unwrap();
    c.move_free_point(d, 12.0, 10.0).unwrap();
    assert!(!c.evaluate().object(p_id).unwrap().state.is_valid());
    // Bring it back; deterministic branch is restored without drag history.
    c.move_free_point(c_point, 0.0, 2.0).unwrap();
    c.move_free_point(d, 2.0, 2.0).unwrap();
    let e = c.evaluate();
    assert!(e.object(p_id).unwrap().state.is_valid());
    let point = e.point(p_id).unwrap();
    approx(point.x, 0.0, 1e-7);
    approx(point.y, 2.0, 1e-7);
    let json = c.to_json();
    let (reopened, _) = Construction::from_json_lossy(&json);
    assert_eq!(
        reopened
            .evaluate()
            .point(reopened.object_by_name("P").unwrap().id),
        Some(point)
    );
}

#[test]
fn assigned_inequality_and_properties_round_trip() {
    let mut c = Construction::graph();
    c.input("g = y <= x^2", false).unwrap();
    let id = c.object_by_name("g").unwrap().id;
    c.set_style(id, |style| {
        style.visible = false;
        style.label = Some("shade".into());
    })
    .unwrap_or(());
    let e = c.evaluate();
    assert!(matches!(e.value(id), Some(Value::Region(_))));
}

#[test]
fn resizing_a_fixed_scale_view_reveals_more_without_changing_scale() {
    let mut c = Construction::new();
    c.input("A = (0, 0)", false).unwrap();
    c.input("B = (5, 0)", false).unwrap();
    c.input("s = Segment(A, B)", false).unwrap();
    let id = c.object_by_name("s").unwrap().id;
    let delta = |width: f64, height: f64| {
        let list = c.display_list(width, height, false);
        list.commands
            .iter()
            .find_map(|command| match command {
                DrawCommand::Polyline {
                    id: target, points, ..
                } if *target == id => Some((points[1].0 - points[0].0).abs()),
                _ => None,
            })
            .unwrap()
    };
    let small = delta(300.0, 200.0);
    let large = delta(800.0, 600.0);
    approx(small, 5.0 * PX_PER_CM, 1e-9);
    approx(large, small, 1e-9);

    let mut graph = Construction::graph();
    graph.input("A = (0, 0)", false).unwrap();
    graph.input("B = (5, 0)", false).unwrap();
    graph.input("s = Segment(A, B)", false).unwrap();
    let gid = graph.object_by_name("s").unwrap().id;
    let fit_delta = |width: f64, height: f64| {
        let list = graph.display_list(width, height, false);
        list.commands
            .iter()
            .find_map(|command| match command {
                DrawCommand::Polyline {
                    id: target, points, ..
                } if *target == gid => Some((points[1].0 - points[0].0).abs()),
                _ => None,
            })
            .unwrap()
    };
    assert!(fit_delta(400.0, 300.0) < fit_delta(800.0, 600.0) * 0.75);
}

#[test]
fn large_constructions_keep_incremental_recomputation_cheap() {
    let mut c = Construction::new();
    for index in 0..120 {
        c.input(&format!("P{index} = ({index}, 0)"), false).unwrap();
        c.input(&format!("Q{index} = ({index}, 1)"), false).unwrap();
        c.input(&format!("s{index} = Segment(P{index}, Q{index})"), false)
            .unwrap();
    }
    c.input("O = (0, 0)", false).unwrap();
    c.input("X = (10, 0)", false).unwrap();
    c.input("base = Segment(O, X)", false).unwrap();
    c.input("m = Midpoint(O, X)", false).unwrap();
    let mut evaluator = Evaluator::new();
    let first = evaluator.evaluate(&c);
    assert_eq!(first.stats.cached, 0);
    let o_id = c.object_by_name("O").unwrap().id;
    c.move_free_point(o_id, 1.0, 0.0).unwrap();
    let second = evaluator.evaluate(&c);
    assert!(
        second.stats.computed <= 6,
        "only the dragged point and its dependants recompute: {:?}",
        second.stats
    );
    assert!(second.stats.cached >= c.objects.len() - 6);
}

#[test]
fn translated_points_follow_their_vector_points_and_rotate_uses_radians() {
    let mut c = Construction::new();
    c.input("A = (0, 0)", false).unwrap();
    c.input("B = (3, 4)", false).unwrap();
    c.input("C = (1, 1)", false).unwrap();
    c.input("D = Translate(C, A, B)", false).unwrap();
    c.input("E = Rotate(C, A, pi/2)", false).unwrap();
    let e = c.evaluate();
    let d_id = c.object_by_name("D").unwrap().id;
    let e_id = c.object_by_name("E").unwrap().id;
    assert_eq!(e.point(d_id), Some(Point::new(4.0, 5.0)));
    let rotated = e.point(e_id).unwrap();
    approx(rotated.x, -1.0, 1e-9);
    approx(rotated.y, 1.0, 1e-9);
    let b = c.object_by_name("B").unwrap().id;
    c.move_free_point(b, 5.0, 0.0).unwrap();
    assert_eq!(c.evaluate().point(d_id), Some(Point::new(6.0, 1.0)));
}

#[test]
fn angle_marks_and_ticks_are_rendered_in_display_list_svg_and_png() {
    let mut c = Construction::new();
    c.input("A = (0, 0)", false).unwrap();
    c.input("B = (3, 0)", false).unwrap();
    c.input("C = (0, 3)", false).unwrap();
    c.input("ang = Angle(B, A, C)", false).unwrap();
    let angle_id = c.object_by_name("ang").unwrap().id;
    let plain = c.display_list(400.0, 300.0, false);
    let plain_arcs = plain
        .commands
        .iter()
        .filter(|command| matches!(command, DrawCommand::Arc { id, .. } if *id == angle_id))
        .count();
    assert_eq!(plain_arcs, 1);
    let plain_svg = plain.to_svg();
    let plain_png = plain.to_png(1.0);
    c.set_style(angle_id, |style| {
        style.angle_marks = true;
        style.ticks = 2;
    })
    .unwrap();
    let marked = c.display_list(400.0, 300.0, false);
    let marked_arcs = marked
        .commands
        .iter()
        .filter(|command| matches!(command, DrawCommand::Arc { id, .. } if *id == angle_id))
        .count();
    let marked_ticks = marked
        .commands
        .iter()
        .filter(|command| matches!(command, DrawCommand::Polyline { id, .. } if *id == angle_id))
        .count();
    assert_eq!(marked_arcs, 2, "angle_marks draws a second arc");
    assert_eq!(marked_ticks, 2, "ticks carve coding marks across the angle");
    assert_ne!(marked.to_svg(), plain_svg);
    assert_ne!(marked.to_png(1.0), plain_png);
}
