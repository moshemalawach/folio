# Geometry benchmarks and verification

Status: implemented executable benchmarks and probes, 2026-12-15. Uses the tolerances and
budgets in [geometry-decisions.md](geometry-decisions.md).

## Harness and measurements

- **Fixtures** are generated deterministically in code from fixed seeds and parameters; no
  checked-in large JSON and no wall-clock randomness.
- **Drag input** is a deterministic 120-sample path. For `t = i/119`, the dragged free point
  moves by `dx = 2*sin(2*pi*t) cm`, `dy = 1.5*t cm` from its initial position. The same path is
  replayed by engine benchmarks and pointer events in `egui_kittest`.
- **Engine timings** cover affected evaluation, cache updates and display-list generation.
  **Frame timings** cover the full release app frame with `egui_kittest`, including drawing.
- **Probe counters** are compiled only under the `geometry-probe` Cargo feature (root and
  `folio-geometry` feature) on public geometry entrypoints and page-adapter hooks: payload
  decodes, object evaluations, computed/cached objects, display-list builds and geometry draw
  calls. They are thread-local so parallel tests stay isolated; production builds compile the
  probes out.
- **Timing protocol**: release build (`profile.release`), warm up 5 runs, record 30 runs, report
  median/p50, p95 and p99 on the same dedicated Linux x86_64 host as the M0 baseline. The host
  and commit are recorded with the result.

## Drag fixtures

| Fixture | Objects | Topology | Dragged point affects |
| --- | ---: | --- | ---: |
| `islands(1000)` | 5,000 | 1,000 independent clusters of 5: `P`, `Q`, segment `PQ`, midpoint `PQ`, circle `P` through `Q` | 4 (`P`, segment, midpoint, circle) |
| `fan(500)` | 2,001 | Free `P` plus 500 each of `Q_i`, segments `PQ_i`, midpoints `PQ_i`, circles `P` through `Q_i` | 1,501 |
| `tree(10)` | 2,047 | Free root `P`; 1,023 midpoint nodes in a balanced binary tree (each midpoint of parent and its own fixed anchor); 1,023 fixed anchors | 1,024 (root plus all midpoints) |
| `intersections(400)` | 1,604 | Free mover `P`; 400 fixed anchors `Q_i`; 400 lines `P→Q_i`; one fixed circle centre `O(0,0)` through `R(5,0)`; two branch points (`min`/`max`) per line–circle pair | 1,201 (`P`, 400 lines, 800 branch points) |
| `curves(20, 600)` | 21 definitions, 12,000 samples | One slider `k`; 20 functions depending on `k`; each sampled at the display list's 600 points in view | 1 slider, 20 functions, 12,000 samples |

`intersections` keeps `P` within 2 cm of `O`, inside the radius-5 circle, so all 400 lines have
two intersections on every sample.

### Scenarios and budgets

| Scenario | Fixture and checks | Budget |
| --- | --- | --- |
| D1 — disconnected drag | `islands(1000)`, drag cluster 0 `P`; affected count is exactly 4 each frame, the other 4,996 revisions never change | Engine update p95 `<= 1 ms`; full frame p95 `<= 16.7 ms` |
| D2 — wide propagation | `fan(500)`; affected count exactly 1,501 each frame, no extra evaluations | Engine p95 `<= 8 ms`; full frame p95 `<= 16.7 ms` |
| D3 — deep tree | `tree(10)`; affected count exactly 1,024; traversal has no recursion overflow or duplicate revisions | Engine p95 `<= 8 ms`; full frame p95 `<= 16.7 ms` |
| D4 — dense branches | `intersections(400)`; all 800 intersections stay valid and keep their stored selectors; no NaN/undefined on the path | Engine p95 `<= 12 ms`; full frame p95 `<= 33.3 ms`, p99 `<= 50 ms` |
| D5 — sampled graphs | `curves(20, 600)`, drag slider `k`; sampling/decimation stays inside view and updates all 20 curves | Engine p95 `<= 12 ms`; full frame p95 `<= 33.3 ms` |
| D6 — slider animation | 120 transient slider frames, then stop; no database write or page version during preview; stopping creates one page step | Zero saves/version rows while previewing; one undo step on stop |
| D7 — drag commit | Any D1–D5 fixture: 120 preview frames then release | Zero saves/versions during preview; exactly one page undo entry on release |
| D8 — branch correctness | Line–circle and circle–circle fixtures dragged through merging tangency, separation, concentric/coincident and disjoint states; replay path forwards, backwards and after undo/reopen/print | Stored definitions unchanged except free point coordinates; selectors unchanged; resolved coordinates absent from JSON; recomputed values match from-scratch evaluation within tolerance |

Every 10th frame (plus the last frame) of D1–D5 compares the incremental result with a
from-scratch evaluation of the same serialized document: every object's state, undefined/failed
reason and finite values must match within the documented numeric tolerance. Branch objects
must also resolve to the same selected branch as the stored selector. The drag correctness
checkpoint is part of the release benchmark and a smaller version runs in normal tests.

## Pages without constructions

Fixtures: `plain_note` (notes, outline, table, equation, picture, ink, shape and a preserved
synthetic future page item) and `plain_notebook` (50 pages with no Geometry item). The test
sequence runs: launch with the plain page open → render 120 frames → edit notes/table → select
and move ink/shapes → page undo/redo → create and restore a page version → search, word count
and read-aloud index → print preview/HTML/vector export → save and reopen → open and close the
Geometry drawer's empty state.

Required assertions on every step:

- Probe counters are all `0`: geometry payload decodes, evaluations, affected/unchanged
  objects, display-list builds, geometry draw calls, geometry cache allocations/bytes and
  geometry worker threads.
- No geometry branch runs in page repair, save, version summary/comparison, restore, search,
  print or export for these pages. Saved page JSON is byte-identical to the M0 baseline
  captures, apart from the test's own note edit.
- Opening or closing the geometry drawer with no construction does no engine work.
- In the release frame benchmark, warm frame p95 is within `0.05 ms` and `2%` of the M0
  baseline for the same plain-page fixture, with no more than `1 MiB` RSS growth after opening
  the 50 plain pages.

## Startup and binary-size gates

- **Startup**: 30 launches alternating M0 baseline and candidate release binaries on one host,
  with a plain page as the last page. Geometry adds at most `5 ms` median and `15 ms` p95 to
  first usable frame and at most `2 MiB` RSS at first frame.
- **Binary size**: strip release artifacts on Linux x86_64; compare with M0 baseline
  `46,630,784` bytes. Geometry's cumulative delta is at most `3 MiB`; the total is at most
  `48 MiB`. The same `3 MiB` delta is checked for macOS and Windows artifacts.

## Execution

- Every change: format/clippy/tests, deterministic D1–D8 correctness assertions, no-geometry
  probe assertions and the binary-size gate.
- Release/nightly benchmark job: D1–D6 timings, startup comparison, plain-page frame benchmark
  and RSS. Fail on any budget above, or on a p95 regression greater than `20%` against the
  rolling green benchmark on the same host; include counters and p50/p95/p99 in the report.
- Implemented commands:
  - `cargo test --workspace --all-targets`
  - `cargo test --release --features geometry-probe` (probe assertions:
    `export::tests::plain_pages_report_zero_geometry_probe_counters_and_geometry_is_counted`,
    `ui_tests::plain_page_app_flow_does_no_geometry_work`,
    `ui_tests::geometry_page_app_flow_is_counted_by_probes`)
  - `cargo bench -p folio-geometry --bench drag` (executable harness in
    `crates/folio-geometry/benches/drag.rs`, scenarios D1–D5 with incremental-vs-fresh
    evaluation checks and p95 budget exits)

Recorded local run (`cargo bench -p folio-geometry --bench drag`, release profile):

```text
D1 islands       objects=5000  p50=0.681ms p95=0.727ms p99=0.991ms budget=1.0ms  affected=4    PASS
D2 fan           objects=2001  p50=0.415ms p95=0.432ms p99=0.444ms budget=8.0ms  affected=1501 PASS
D3 tree          objects=2047  p50=0.347ms p95=0.362ms p99=0.378ms budget=8.0ms  affected=1024 PASS
D4 intersections objects=1604  p50=0.387ms p95=0.402ms p99=0.418ms budget=12.0ms affected=1201 PASS
D5 curves        objects=21    p50=5.297ms p95=5.552ms p99=6.777ms budget=12.0ms affected=21   PASS
```
