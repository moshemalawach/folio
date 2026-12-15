use std::time::Instant;

use folio_geometry::{
    Construction, Curve, Definition, Evaluation, Evaluator, GeometryObject, Value, View, ViewMode,
};

const SAMPLES: usize = 120;

fn push(objects: &mut Vec<GeometryObject>, name: impl Into<String>, definition: Definition) -> u64 {
    let id = objects.len() as u64 + 1;
    let object = GeometryObject::new(id, name, definition);
    objects.push(object);
    id
}

fn finish(objects: Vec<GeometryObject>, graph: bool) -> Construction {
    let mut construction = Construction {
        objects,
        view: if graph {
            View {
                mode: ViewMode::Fit,
                fit: Some([-5.0, 5.0, -3.5, 3.5]),
                show_axes: true,
                show_grid: true,
                ..View::default()
            }
        } else {
            View::default()
        },
        version: 1,
    };
    construction.repair();
    construction
}

fn islands() -> (Construction, u64) {
    let mut objects = Vec::new();
    let mut dragged = 0;
    for cluster in 0..1000u32 {
        let x = (cluster % 40) as f64 * 3.0;
        let y = (cluster / 40) as f64 * 3.0;
        let p = push(
            &mut objects,
            format!("P{cluster}"),
            Definition::Point { x, y },
        );
        let q = push(
            &mut objects,
            format!("Q{cluster}"),
            Definition::Point { x: x + 1.0, y },
        );
        push(
            &mut objects,
            format!("s{cluster}"),
            Definition::Segment { a: p, b: q },
        );
        push(
            &mut objects,
            format!("m{cluster}"),
            Definition::Midpoint { a: p, b: q },
        );
        push(
            &mut objects,
            format!("c{cluster}"),
            Definition::Circle {
                center: p,
                through: q,
            },
        );
        if cluster == 0 {
            dragged = p;
        }
    }
    (finish(objects, false), dragged)
}

fn fan() -> (Construction, u64) {
    let mut objects = Vec::new();
    let p = push(&mut objects, "P", Definition::Point { x: 0.0, y: 0.0 });
    for index in 0..500u32 {
        let angle = std::f64::consts::TAU * index as f64 / 500.0;
        let q = push(
            &mut objects,
            format!("Q{index}"),
            Definition::Point {
                x: 6.0 * angle.cos(),
                y: 6.0 * angle.sin(),
            },
        );
        push(
            &mut objects,
            format!("s{index}"),
            Definition::Segment { a: p, b: q },
        );
        push(
            &mut objects,
            format!("m{index}"),
            Definition::Midpoint { a: p, b: q },
        );
        push(
            &mut objects,
            format!("c{index}"),
            Definition::Circle {
                center: p,
                through: q,
            },
        );
    }
    (finish(objects, false), p)
}

fn tree() -> (Construction, u64) {
    let mut objects = Vec::new();
    let root = push(&mut objects, "P", Definition::Point { x: 0.0, y: 0.0 });
    for index in 0..1023u32 {
        let anchor = push(
            &mut objects,
            format!("A{index}"),
            Definition::Point {
                x: (index as f64).sin() + 2.0,
                y: (index as f64).cos() + 2.0,
            },
        );
        let parent = if index == 0 {
            root
        } else {
            3 + 2 * ((index - 1) / 2) as u64
        };
        push(
            &mut objects,
            format!("M{index}"),
            Definition::Midpoint {
                a: parent,
                b: anchor,
            },
        );
    }
    (finish(objects, false), root)
}

fn intersections() -> (Construction, u64) {
    let mut objects = Vec::new();
    let mover = push(&mut objects, "P", Definition::Point { x: 0.0, y: 0.0 });
    let center = push(&mut objects, "O", Definition::Point { x: 0.0, y: 0.0 });
    let rim = push(&mut objects, "R", Definition::Point { x: 5.0, y: 0.0 });
    let circle = push(
        &mut objects,
        "circle",
        Definition::Circle {
            center,
            through: rim,
        },
    );
    for index in 0..400u32 {
        let angle = std::f64::consts::TAU * index as f64 / 400.0;
        let q = push(
            &mut objects,
            format!("Q{index}"),
            Definition::Point {
                x: 4.0 * angle.cos(),
                y: 4.0 * angle.sin(),
            },
        );
        let line = push(
            &mut objects,
            format!("l{index}"),
            Definition::Line { a: mover, b: q },
        );
        push(
            &mut objects,
            format!("I{index}a"),
            Definition::Intersection {
                a: line,
                b: circle,
                branch: 0,
            },
        );
        push(
            &mut objects,
            format!("I{index}b"),
            Definition::Intersection {
                a: line,
                b: circle,
                branch: 1,
            },
        );
    }
    (finish(objects, false), mover)
}

fn curves() -> (Construction, u64) {
    let mut objects = Vec::new();
    let slider = push(
        &mut objects,
        "k",
        Definition::Slider {
            min: -2.0,
            max: 2.0,
            value: 1.0,
        },
    );
    for index in 0..20u32 {
        push(
            &mut objects,
            format!("f{index}"),
            Definition::Function {
                expr: format!("k*x^2 + {index}*x"),
                variable: Some("x".to_string()),
                x_min: Some(-5.0),
                x_max: Some(5.0),
            },
        );
    }
    (finish(objects, true), slider)
}

fn drag_world(t: f64) -> (f64, f64) {
    (2.0 * (std::f64::consts::TAU * t).sin(), 1.5 * t)
}

fn values_match(a: &Option<Value>, b: &Option<Value>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(Value::Point(p)), Some(Value::Point(q))) => {
            p.distance(*q) <= 1e-8 * (1.0 + p.norm().max(q.norm()))
        }
        (Some(Value::Scalar(x)), Some(Value::Scalar(y))) => {
            (x - y).abs() <= 1e-7 * (1.0 + x.abs().max(y.abs()))
        }
        (
            Some(Value::Curve(Curve::Line { a: a0, b: a1 })),
            Some(Value::Curve(Curve::Line { a: b0, b: b1 })),
        )
        | (
            Some(Value::Curve(Curve::Segment { a: a0, b: a1 })),
            Some(Value::Curve(Curve::Segment { a: b0, b: b1 })),
        ) => a0.distance(*b0) <= 1e-7 && a1.distance(*b1) <= 1e-7,
        (
            Some(Value::Curve(Curve::Circle {
                center: a,
                radius: ar,
            })),
            Some(Value::Curve(Curve::Circle {
                center: b,
                radius: br,
            })),
        ) => a.distance(*b) <= 1e-7 && (ar - br).abs() <= 1e-7,
        (Some(Value::Curve(a)), Some(Value::Curve(b))) => a == b,
        (Some(Value::Region(a)), Some(Value::Region(b))) => a == b,
        _ => false,
    }
}

fn evaluations_match(a: &Evaluation, b: &Evaluation) -> bool {
    a.objects.len() == b.objects.len()
        && a.objects.iter().zip(&b.objects).all(|(left, right)| {
            left.id == right.id
                && left.state == right.state
                && left.condition == right.condition
                && values_match(&left.value, &right.value)
        })
}

#[derive(Debug, Clone, Copy)]
struct Summary {
    p50_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let index = ((sorted.len() as f64 - 1.0) * fraction).ceil() as usize;
    sorted[index.min(sorted.len() - 1)]
}

fn run_scenario(
    name: &str,
    (construction, driver): (Construction, u64),
    graph_display: bool,
    expected_affected: usize,
    budget_ms: f64,
) -> bool {
    let mut evaluator = Evaluator::new();
    let baseline = evaluator.evaluate(&construction);
    let start = construction
        .object(driver)
        .map(|object| match &object.definition {
            Definition::Point { x, y } => (*x, *y),
            _ => (0.0, 0.0),
        })
        .unwrap_or((0.0, 0.0));
    let mut construction = construction;
    for warmup in 0..5 {
        let t = warmup as f64 / 5.0;
        let (dx, dy) = drag_world(t);
        match construction.object(driver).map(|object| &object.definition) {
            Some(Definition::Point { .. }) => {
                construction
                    .move_free_point(driver, start.0 + dx, start.1 + dy)
                    .unwrap();
            }
            Some(Definition::Slider { min, max, .. }) => {
                let value = min + (max - min) * (t * 2.0 % 1.0);
                construction.set_parameter(driver, value).unwrap();
            }
            _ => {}
        }
        let evaluation = evaluator.evaluate(&construction);
        if graph_display {
            let _ = std::hint::black_box(construction.display_list_with(
                &evaluation,
                640.0,
                420.0,
                false,
            ));
        }
    }
    let mut timings = Vec::with_capacity(SAMPLES);
    let mut correctness = true;
    let mut last_stats = folio_geometry::EvalStats::default();
    for sample in 0..SAMPLES {
        let t = sample as f64 / (SAMPLES - 1) as f64;
        let (dx, dy) = drag_world(t);
        let frame_start = Instant::now();
        match construction.object(driver).map(|object| &object.definition) {
            Some(Definition::Point { .. }) => {
                construction
                    .move_free_point(driver, start.0 + dx, start.1 + dy)
                    .unwrap();
            }
            Some(Definition::Slider { min, max, .. }) => {
                let value = min + (max - min) * (t * 2.0 % 1.0);
                construction.set_parameter(driver, value).unwrap();
            }
            _ => {}
        }
        let evaluation = evaluator.evaluate(&construction);
        if graph_display {
            let _ = std::hint::black_box(construction.display_list_with(
                &evaluation,
                640.0,
                420.0,
                false,
            ));
        }
        let elapsed = frame_start.elapsed().as_secs_f64() * 1000.0;
        timings.push(elapsed);
        last_stats = evaluation.stats.clone();
        if sample % 10 == 0 || sample + 1 == SAMPLES {
            let fresh = Construction::from_json_lossy(&construction.to_json())
                .0
                .evaluate();
            if !evaluations_match(&evaluation, &fresh) {
                eprintln!("{name}: incremental mismatch with fresh evaluation at sample {sample}");
                correctness = false;
            }
        }
    }
    let affected = last_stats.computed;
    timings.sort_by(f64::total_cmp);
    let summary = Summary {
        p50_ms: percentile(&timings, 0.50),
        p95_ms: percentile(&timings, 0.95),
        p99_ms: percentile(&timings, 0.99),
    };
    let affected_ok = affected == expected_affected;
    let enforce_budget =
        !cfg!(debug_assertions) && std::env::args().any(|argument| argument == "--bench");
    let budget_ok = !enforce_budget || summary.p95_ms <= budget_ms;
    println!(
        "{name:<16} objects={:<5} p50={:.3}ms p95={:.3}ms p99={:.3}ms budget={:.1}ms ({}) affected={} expected={} cache_hits={} {}",
        construction.objects.len(),
        summary.p50_ms,
        summary.p95_ms,
        summary.p99_ms,
        budget_ms,
        if enforce_budget { "enforced" } else { "release only" },
        affected,
        expected_affected,
        last_stats.cached,
        if correctness && affected_ok && budget_ok { "PASS" } else { "FAIL" }
    );
    let _ = baseline;
    correctness && affected_ok && budget_ok
}

fn main() {
    let mut ok = true;
    ok &= run_scenario("D1 islands", islands(), false, 4, 1.0);
    ok &= run_scenario("D2 fan", fan(), false, 1501, 8.0);
    ok &= run_scenario("D3 tree", tree(), false, 1024, 8.0);
    ok &= run_scenario("D4 intersections", intersections(), false, 1201, 12.0);
    ok &= run_scenario("D5 curves", curves(), true, 21, 12.0);
    if !ok {
        std::process::exit(1);
    }
}
