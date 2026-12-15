# Geometry branch handoff

Branch: `geometry`  
Plan: [geometry-plan.md](geometry-plan.md)  
Decisions: [geometry-decisions.md](geometry-decisions.md)  
Curriculum matrix: [curriculum-matrix.md](curriculum-matrix.md)  
Benchmarks: [geometry-benchmarks.md](geometry-benchmarks.md)

The plan's M0–M3 scope is implemented on this branch. This handoff records the
finished state and the places to look first.

## What is implemented

### Safety and decisions (M0)

- Unknown page items stay as exact raw JSON in `PreservedCanvasItem`, have canvas and
  export placeholders (`canvas-preserved-item`) and are included in blank-page/version
  checks.
- `Construction` keeps unknown object definitions as raw JSON (`unsupported_objects`),
  shows them as unsupported, reports dependants as failed, and `repair` validates ids,
  names, finite numbers and view settings without dropping the construction.
- Decisions are written down in `docs/geometry-decisions.md`: schema/versioning,
  deterministic branch selectors, `f64` tolerances and explicit tangent/coincident/
  degenerate states, fixed 1 unit = 1 cm at 96/2.54 px, fit for graphs, A4 landscape
  actual-size printing, and startup/size/no-geometry budgets.
- CI/README run workspace clippy, fmt and tests for `folio-expr`, `folio-geometry` and
  the binary. `docs/curriculum-matrix.md` maps collège/lycée topics to tools and 16
  exam-style tasks; `docs/geometry-benchmarks.md` defines drag/no-geometry budgets.

### Shared maths and engine (M1–M3)

- `crates/folio-expr` exposes `eval_with_vars`, `syntax_ok`, `identifiers` and the
  existing `answer` used by inline notes; geometry input normalises decimal commas and
  shares the same locale-aware evaluator.
- `crates/folio-geometry` owns `Construction`, serialisation, operations, evaluation
  caching (`Evaluator`), deterministic intersections, points on paths, transformations,
  sliders, loci, functions, inequalities, tables/trace, extrema, function tangents,
  integrals, snap/hit testing, accessibility nodes and a shared display list.
- The display list renders both on screen and in vector SVG (embedded Carlito glyph
  outlines, no browser `<text>`) and raster PNG. Fixed views export physical centimetres;
  fit views are marked not to scale.
- `Construction::input` covers every object type in English and French command names,
  point coordinates, function/inequality syntax and decimal commas.

### Folio integration

- `CanvasKind::Geometry { construction: Arc<Construction> }` is an ordinary page item;
  page undo snapshots share the immutable payload and edits replace it via
  `Arc::make_mut`. Item move/resize does not alter the view's mathematical scale.
- `src/geometry.rs` holds the drawer, tools/flyouts, shortcuts, object list, input line
  with its own text undo, properties, animation, trace, accessibility exposure, screen
  painting and interaction helpers.
- `src/canvas.rs` implements double-click/`Enter` editing, `Esc` precedence, click-click
  construction with snapping, drag previews committed once on release, arrow-key free
  point movement, page-wide undo ownership and ink staying page-level above constructions.
- `src/app.rs` gives the Geometry drawer its own side panel beside task panes, folds it
  to a rail in tight layouts, budgets its width in `fit_task_pane`, and renders it as a
  Full Page View overlay while editing.
- Insert › Geometry and Insert › Graph (and the page context menu) create constructions.
- `src/export.rs` draws geometry from the shared display list, emits vector SVG with
  outlined labels, and offers explicit print-scale choices (`GeometryPrintScale`):
  actual size with unscaled A4 landscape output, automatic/forced 1:1 tiling across A4
  sheets with 5 mm overlap and tile labels when larger than the 277×190 mm printable
  area, fit-to-page marked not to scale, explicit scaled percentages labelled not to
  scale, and preserved-item placeholders. The Backstage Print page exposes the choices.
- Geometry-only versions get readable summaries (`CanvasDoc::geometry_summary`, shown
  in the Versions pane).

## Validation

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace --all-targets`
- Engine tests cover M1 objects, deterministic branches after reopen/drag, tangent/
  coincident/degenerate/disappearing drags, transformations, sliders/loci, graph
  analysis, unknown-object round trips, deterministic serialization, incremental cache
  recomputation and fixed/fit scale.
- Binary tests cover geometry page/model round trips, unknown objects inside
  constructions through save/edit/version restore, geometry-only version summaries,
  vector/actual-size print output including tiling/fit/scaled choices, angle/ticks coding
  marks, preserved placeholders, and `egui_kittest` flows for notes beside geometry,
  drawer/task-pane coexistence, input-line undo, two constructions, Full Page View
  overlay, ink over geometry and accessible nodes.
- Executable performance/probe checks: `cargo bench -p folio-geometry --bench drag`
  passes D1–D5 p95 budgets with incremental-vs-fresh evaluation checks, and
  `cargo test --bin folio --features geometry-probe probe` plus the plain-page app-flow
  probe test assert zero geometry payload decodes/evaluations/display-list builds/draw
  calls on pages without constructions while counting real geometry work.

## Known limits

- This is the collège/lycée 2D and function-graph scope in the plan; 3D, CAS, statistics,
  spreadsheets and `.ggb` remain separate future work.
- Numeric evaluation is `f64` with documented tolerances; there is no symbolic algebra
  or exact algebraic-number system.
- The print actual-size path relies on browser CSS printing at 96 CSS px/inch and may
  tile pages larger than A4 across print sheets.
