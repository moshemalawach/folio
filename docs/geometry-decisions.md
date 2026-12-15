# Geometry M0 decisions

Status: settled for M0, 2026-12-15. Implements the open decisions in
[geometry-plan.md](geometry-plan.md) and [geometry-handoff.md](geometry-handoff.md).

## Construction JSON schema

A Geometry page object stores one versioned geometry payload. The page item keeps its own
position, size, z-order and handles; the payload stores object definitions, names, styles and
view settings only. Evaluated coordinates, sampled curves, bounding boxes, display lists,
hit-test caches and previous pointer positions are never stored.

```json
{
  "version": 1,
  "objects": [
    { "id": 1, "name": "A", "type": "point", "x": -2.0, "y": 1.0, "style": { } },
    { "id": 2, "name": "B", "type": "point", "x": 4.0, "y": 1.0, "style": { } },
    { "id": 3, "name": "s", "type": "segment", "a": 1, "b": 2, "style": { } }
  ],
  "view": {
    "mode": "fixed",
    "center": [1.0, 1.0],
    "zoom": 1.0,
    "fit": null,
    "showAxes": false,
    "showGrid": true,
    "gridStep": null
  }
}
```

- `version` is the payload schema version, currently `1`.
- `objects` keeps insertion order. Each object has a numeric `id`, a display/input `name`, a
  flattened `type` discriminant plus its fields, and a `style` object. References use numeric
  ids, so renaming never breaks dependants. `next_id` is derived as `max(id) + 1`; repair
  reassigns zero/duplicate ids without dropping the construction.
- Generated names (`A`, `B`, …, then `P1`, `obj1`, …) are not note prose: search, word count
  and read-aloud only see user-written `style.label` captions.
- Version 1 definitions: `point`, `point_expr`, `point_on_path`, `segment`, `line`, `ray`,
  `midpoint`, `perpendicular`, `parallel`, `perpendicular_bisector`, `angle_bisector`,
  `circle`, `circle_radius`, `circle_three_points`, `arc`, `sector`, `polygon`, `intersection`,
  `distance`, `length`, `area`, `angle`, `slope`, `tangent`, `reflection`, `translation`,
  `rotation`, `dilation`, `slider`, `expression`, `function`, `inequality`, `extremum`,
  `function_tangent`, `integral`, `locus`. Function/inequality expressions are stored
  language-neutrally with decimal points and named parameter references; input normalises the
  interface's decimal comma.
- `view.mode` is `fixed` (default) or `fit`. Fixed uses `center`, `zoom > 0` and upward y; fit
  uses `fit: [xmin, xmax, ymin, ymax]` or auto-bounds from the evaluated objects. `show_axes`,
  `show_grid` and `grid_step` drive the optional graph grid/axes.
- Style fields: `color`, `fill`, `width`, `linePattern` (`solid`, `dashed`, `dotted`,
  `dashdot`), `pointSize`, `visible`, `showLabel`, optional `label`, `bold`, `ticks`,
  `angleMarks`, `pointShape`.
- Serialization is deterministic: fixed struct field order, no hash-map iteration, revisions
  kept outside the stored document. Page undo/versions compare these bytes.

### Canonical path parameterisation

- Segment: `P(t) = a + t(b-a)` for `t ∈ [0,1]`. Line: same for all real `t`. Ray: `t >= 0`.
- Circle: `P(t)` at angle `2πt` from +x, increasing counterclockwise. Arcs and sectors store a
  centre, start point, end point and counterclockwise flag, deriving start angle and sweep;
  `t ∈ [0,1]` runs from start to end.
- Polygon: perimeter edges in vertex order. Function: `t ∈ [0,1]` maps across the stored x
  domain. Locus: interpolated along its sampled points.
- On-path points store their parameter; dragging moves that stored parameter and never
  re-resolves which path owns the point.

## Unknown-object preservation

1. **Unknown page item kind** is kept as an exact `PreservedCanvasItem` raw JSON value. The
   canvas and export show a placeholder, search/editing/word count ignore it, and save writes
   the same bytes back. A `geometry` item whose payload does not have the expected versioned
   envelope is likewise preserved as an unsupported page item rather than silently emptied.
2. **Unknown construction object** (unknown `type`, missing/invalid known fields, or a future
   definition) is retained as a raw JSON value and re-emitted by serialization. It is listed as
   unsupported, is read-only, and its dependants evaluate as failed/undefined. Independent
   known objects still evaluate. Repair never drops the construction or unsupported objects.
3. **Repair** validates ids, non-empty unique names, finite view/numeric fields, slider bounds,
   polygon size, locus sample limits and grid steps without discarding objects. Dangling or
   cyclic references fail only the affected object and its dependants.
4. Deleting the page item is an explicit page transaction; no implicit cleanup path removes
   unsupported objects during repair, save, version restore, export or search.

## Deterministic intersection selectors

Every `intersection` definition stores `branch: u8`. A branch is an index into the canonical,
deterministic ordering of the two parent curves, never a cached coordinate or pointer history:

- Linear parents order intersections by the parameter along parent `a`'s stored `a → b`
  orientation (`t` ascending).
- Circles use angle from +x increasing counterclockwise; circles with arcs/sectors filter by
  the stored arc sweep.
- Function parents order roots by `x` ascending; function–line/circle roots are computed from a
  fixed sampling grid over the parent domain and refined by bisection, so order does not depend
  on viewport or drag history.
- Line–line has at most one branch (`0`); parallel/coincident lines are undefined with the
  coincident condition.
- At tangency both stored selectors `0` and `1` resolve to the same tangent point with state
  `Condition::Tangent`. When branches merge at tangency and separate again, each stored branch
  keeps its selector. Coincident circles/lines are undefined with `Condition::Coincident`.
- Function tangent `tangent`/`function_tangent` objects use a branch selector in the same way;
  extremum objects pick from extrema ordered by `x`. No branch coordinate is stored.

## Numeric tolerance policy

All geometry evaluation uses `f64`, positive world y upward, and cm world units. Numbers are
rounded only at display/print output, never in stored definitions.

| Rule | Value |
| --- | --- |
| Absolute length epsilon `ABS_EPS` | `1e-9` cm |
| Relative dimensionless epsilon `REL_EPS` | `1e-12` |
| Local length tolerance `tol(L)` | `ABS_EPS + REL_EPS * max(1, L)` |

`L` is the largest local operand length/radius/separation/extent involved in the predicate, not
the distance of the figure from world origin. This keeps predicates translation-invariant;
rotation-invariance uses normalised directions. Predicates compare invariants rather than raw
coordinates: distance to a line, `|sin angle| = |u × v| / (|u||v|)`, normalised circle
separations, and quadratic discriminants divided by their leading scale.

- **Structural facts are not tolerance tests.** Midpoints, points on paths, parallels and
  intersections are valid because of their definitions. Tolerance never decides whether a
  constructed midpoint "is on" its segment.
- **Degenerate inputs.** Zero-length direction or segment (`|b-a| <= ABS_EPS`), coincident
  defining points, zero-radius circle (`r <= ABS_EPS`) and similar cases produce `undefined`
  with reason `degenerate`. They become valid again if dragged apart.
- **Lines.** `|u×v| <= REL_EPS*|u||v|` means parallel. If parallel and the point-to-line
  distance is `<= tol(L)`, the lines are `coincident`; otherwise they are parallel with no
  intersection. Both states are `undefined`; no point is fabricated.
- **Line–circle.** Let `d` be centre-to-line distance and `L=max(r,d)`. If `d > r + tol(L)`,
  no intersection (`undefined`). If `|d-r| <= tol(L)`, report a `tangent` merged point at the
  foot of the perpendicular. Otherwise there are two points, ordered by the line parameter.
- **Circle–circle.** Let `d` be centre distance and `L=max(r1,r2,d)`. If `d <= tol(L)` and
  `|r1-r2| <= tol(L)`, the circles are `coincident` (`undefined`). If
  `d > r1+r2+tol(L)` or `d < |r1-r2|-tol(L)`, there is no intersection (`undefined`). If
  either boundary equality is within `tol(L)`, report the single tangent point as merged.
  Otherwise compute the two points and classify them by the stored centre-line side.
- **Segment/ray domains.** An intersection is inside a bounded path when its parameter lies in
  the path domain expanded by `tol(L)/|direction|`. Outside is `undefined` with reason
  `outside-domain`; an endpoint hit is valid and unique.
- **State priority.** `failed` covers unsupported/missing/cyclic dependencies, invalid schema
  values and non-finite results (NaN/overflow). `undefined` covers a well-formed construction
  with no unique finite value (degenerate, parallel, coincident, no intersection, outside
  domain). Every dependant of an `undefined` or `failed` object is `undefined`, never stale.
- **Exactness.** A numerical approximation is labelled as a numerical value. Simple exact
  rational display may be shown only when inputs and operations preserve it; tangent,
  coincident and merged states are explicit displayed/accessible states, not silent exact
  equality.
- **Snapping and hit targets.** Screen-space snap and pointer hit radii are UI settings in
  logical pixels and never enter this tolerance table or mathematical state decisions.

## Fixed scale versus fit

World coordinates are centimetres. At 100% zoom in fixed view, one world unit is exactly one
centimetre:

```text
PX_PER_CM = 96 / 2.54 = 37.79527559055118 logical px per cm
sx = frame.x + frame.w/2 + (x - center.x) * PX_PER_CM * zoom
sy = frame.y + frame.h/2 - (y - center.y) * PX_PER_CM * zoom
```

- Fixed view stores centre and zoom (1.0 = 100%). Moving or resizing the page item reveals or
  clips more of the construction; it never changes the projection scale. The Geometry drawer
  displays `1 unit = 1 cm` for fixed views and `Fit to frame (not to scale)` for fit views, with
  explicit Fixed scale / Fit buttons and zoom controls.
- Fit view preserves aspect ratio with a single uniform scale from `fit` bounds or evaluated
  object bounds, centring with letterboxing; circles stay circles. Graph views default to fit
  with axes and grid; geometry constructions default to fixed.
- Switching modes is explicit. Fit is never used to print geometry at actual size.

## Print scale contract

- `GeometryPrintScale` offers Actual size, Tile at actual size, Fit to page and explicit
  Scale(percent), selectable in Backstage › Print and through
  `print_page_with_scale`/`canvas_print_html_with_scale`.
- Actual size uses the dedicated unscaled path (`data-print-scale="actual"`,
  `data-print-choice="actual"`): no CSS fit transform shrinks the sheet and `@page` is A4
  landscape with 10 mm margins. Fixed geometry SVG declares physical centimetre
  `width`/`height` with a pixel `viewBox`, so a 5 cm segment prints at 5 cm.
- When page content exceeds the 277×190 mm printable area, Actual size produces 1:1 tiled
  A4 sheets (`data-print-tiled="true"`, row/column labels, `data-print-overlap-mm="5"`,
  5 mm alignment overlap) rather than shrinking; `TileAtActualSize` forces that layout.
- Fit to page uses the uniform fit transform and labels the output Not to scale
  (`data-print-scale="fit"`, `data-print-not-to-scale="true"`, nested SVG
  `data-scale="fit"`). Explicit `Scale(f)` uses `data-print-scale="scaled"`,
  `data-print-scale-factor`, a percentage label and not-to-scale marking.
- Vector labels are emitted as glyph outline paths from the embedded Carlito font
  (`data-label` retained for inspection), never as browser-fallback `<text>`. Screen, SVG and
  PNG render from the same display list. SVG/PNG output is deterministic for an unchanged
  document; PNG is also available from the Geometry drawer.
- Angle coding marks: `style.angle_marks` draws a second concentric arc and, with
  `style.ticks > 0`, radial tick marks across the angle in the shared display list, SVG and
  PNG; segment `ticks` render perpendicular coding ticks.

## Budgets

Budgets are release-build gates on Linux x86_64 with the repository release profile
(`opt-level = 3`, thin LTO, `strip = true`). The M0 baseline binary is `46,630,784` bytes
(`44.47 MiB`).

| Area | Budget | Measurement and gate |
| --- | --- | --- |
| Startup | Geometry adds at most `5 ms` median and `15 ms` p95 to cold launch to first usable frame; at most `2 MiB` RSS at first frame | 30 launches alternating M0 baseline and candidate on the same machine; no geometry work on startup unless the opened page has a Geometry item |
| Binary size | Cumulative geometry delta at most `3 MiB` (`3,145,728` bytes) over the M0 baseline per target; total Linux x86_64 binary at most `48 MiB` (`50,331,648` bytes) | Compare stripped release artifacts in CI; the same `3 MiB` delta budget applies to macOS and Windows artifacts |
| Pages without constructions | Zero geometry-engine calls, payload decodes, cache allocations, geometry draw calls or geometry threads; saved page JSON byte-identical to the M0 baseline; frame p95 within `0.05 ms` and `2%` of baseline; no more than `1 MiB` RSS growth after 50 plain pages | Probe counters on every page/render/save/print path in tests, plus a release frame benchmark; see [geometry-benchmarks.md](geometry-benchmarks.md) |

No geometry crate data, fonts, background worker or global cache initialises at process start.
Geometry is built lazily on first actual use of a construction, and the Geometry drawer's empty
state on a page without constructions does no engine work. CI runs format, clippy, tests and the
binary-size gate on every change; timing gates run on the release benchmark job and the
functional zero-work counters run on every change.
