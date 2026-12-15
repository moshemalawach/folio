# Geometry branch handoff

Branch: `geometry`  
Plan: [geometry-plan.md](geometry-plan.md)

This handoff records the state deliberately committed as work in progress. The full plan is
not implemented yet; M1–M3 remain.

## What is implemented in this commit

### Shared expression crate and workspace foundation

- Root `Cargo.toml` is now a workspace with `crates/folio-expr` as a member. The root package
  remains the Folio binary and keeps `target/release/folio`, `build.rs`, bundle metadata and
  profiles.
- `crates/folio-expr` now owns the numeric expression tokenizer, parser, function table,
  evaluator, number formatting and tests that previously lived in `src/calc.rs`.
- `src/calc.rs` is a three-line adapter re-exporting `folio_expr::answer`, so inline note
  calculations keep their existing call site and behaviour.
- CI and README use workspace-wide clippy/tests, and the binary depends on `folio-expr` by path.

Validation completed locally:

```text
$ cargo +1.95.0 test -p folio-expr
7 passed; 0 failed

$ cargo +1.95.0 fmt --all -- --check
(clean)
```

### M0: unknown page canvas items are preserved

`src/model.rs` now keeps page objects written by a future Folio as
`PreservedCanvasItem` values instead of skipping them:

- Unknown item kinds are parsed out of the raw `items` array and stored with their exact raw
  JSON text plus id, position, size, z and kind for later placeholder handling.
- `CanvasDoc` has custom serialization that writes typed items followed by preserved raw items,
  and lossy loading reports unknown kinds as preserved rather than as loss.
- Known-but-malformed items and strokes are still dropped and reported as lossy.
- `CanvasDoc::add` and `repair` account for preserved ids/z values.
- `CanvasDoc::preserved_items()` exposes the preserved entries so the canvas/export can draw
  placeholders and avoid losing them in later work.
- `db::is_blank_page` counts preserved items, so a page containing only a future object is not
  treated as blank for versioning.
- New model and database tests cover unknown kinds beside known notes, exact raw JSON survival,
  repair, save/reload, editing and saving again, search/word-count exclusion, page versions and
  restore.

The database tests were added but could not be executed in this environment: the binary crate
does not build because `alsa-sys` cannot find the system ALSA development package
(`alsa.pc`). Install the README's Linux build dependencies (`libasound2-dev`) or use CI before
relying on those tests. `cargo +1.95.0 fmt --all -- --check` is clean.

## Known gaps in this commit

- No `folio-geometry` crate, no Geometry page object, no Geometry drawer, no geometry UI,
  interaction, print/export, accessibility, 2D toolkit, animation/loci, or graph/analysis work
  is implemented yet. Those are M1–M3 of the plan.
- Unknown preserved items are data-safe but have no drawn placeholder yet. Add placeholder
  drawing/export and copy/version tests before Geometry editing lands.
- M0 decisions still open from the plan: deterministic intersection branch selectors, numeric
  tolerance policy, fixed-scale vs fit contract, exact-scale print path/vector text spike, and
  the curriculum coverage matrix.
- The workspace currently has only `crates/folio-expr`; add `crates/folio-geometry` when M1
  starts and keep `default-members = ["."]`/release build paths in mind.

## Architecture map for the next implementation pass

### Page model and storage

- `src/model.rs`: `CanvasKind` (around lines 214–283), `CanvasItem` (395–415),
  `CanvasDoc` (new custom serde around 497–845), `CanvasDoc::repair`, `Page`, `PageVersion`.
  Adding `Geometry` requires updating exhaustive matches in `CanvasKind::label` and
  `plain_text`, and checking `attachment` helpers.
- `src/db.rs`: `stored_canvas` uses `from_json_lossy`; `get_page` repairs; `save_page`
  serializes `CanvasDoc::to_json`; `keep_version` compares raw JSON strings; `restore_version`
  writes raw JSON back. Geometry payload ordering must be deterministic for version comparison.
  `is_blank_page` now includes preserved items. `page_attachment_ids`/remap paths matter only
  if Geometry ever owns attachments.

### Canvas item flow

- `src/canvas.rs`: exhaustive `CanvasKind` matching in `object_item` around 7183 and
  `MenuKind::of` around 6752; draw dispatch in `canvas_contents` around 5838. Also wire
  double-click/Enter (`edit_item` around 4312, `object_item` around 7328), selection/repair
  (`repair_selection` around 1437), context menus, item chrome/resize minimums, hit testing,
  and `ribbon_snapshot`.
- Page undo in `CanvasState` is whole-`CanvasDoc` snapshots (80 deep) via `push_undo` /
  `push_snapshot`; geometry drags should preview and push one page transaction on release.
  Editor text has its own undo and `canvas_keys` skips page shortcuts when
  `ctx.egui_wants_keyboard_input()`; a geometry input line needs its own text undo boundary.
- Transient state should live in `CanvasState`/`FolioApp`, not in a task-pane value, and must be
  cleaned in `repair_selection`/`finish_editing`/delete paths.

### App layout, task panes, focus

- `src/app.rs`: task panes (`TaskPane`, `open_task_pane`, `fit_task_pane`, `PaneFold`)
  are one-at-a-time and evicted by Versions/Spelling/Results. The plan requires a separate
  Geometry tool drawer/panel rather than adding a `TaskPane` variant. Insert an independent
  side panel in `draw()` around lines 4962–4990, budget its width in the panel fitter, and
  render a full-page overlay/drawer when `full_page` is true (task panes are hidden there).
- Keep drawer/tool/editing state in `FolioApp` fields beside `task_pane`/`tags_pane` around
  1435–1441. Press/Esc precedence is coordinated in `canvas_keys` and app `shortcut_keys`
  (global keys run before canvas keys; full-page Escape is handled in `shortcut_keys`).
- Ribbon contextual tabs use `RibbonTab`/`ShellHost::contextual` and `Cmd`; add geometry
  commands there only when their engine operations exist.

### Export, print, localization, CI

- `src/export.rs`: print/web export builds HTML with one fit-to-1080×720 transform and A4
  landscape CSS; matching `CanvasKind::Geometry` must emit a vector snapshot and a dedicated
  unscaled print path is still required. Existing helper `svg_shape` is only for shapes.
  Labels need deterministic font metrics/embedded fonts or outlines.
- `crates/folio-expr` is now the single inline/expression evaluator; geometry input should reuse
  it. `src/math.rs` remains display-only.
- Locale files are `assets/locales/{en,fr}/`. `src/i18n.rs` tests require identical IDs and
  variables across languages and scan literal `t!` IDs in `src/*.rs`. Add `item-geometry` etc.
  to both languages. French typography tests are strict.
- CI now runs `cargo clippy --workspace --all-targets -- -D warnings` and
  `cargo test --workspace --all-targets`. Keep any new crates in the workspace and ensure
  locale scanner coverage if new message IDs are generated dynamically.

## Suggested next steps

1. Get the binary test suite running in an environment with ALSA headers and confirm the M0
   tests; fix any issues before stacking geometry on them.
2. Add placeholder drawing/export for `preserved_items()` and a copy/version test for unknown
   page objects. Fill out interior unknown-object preservation in the eventual geometry
   payload.
3. Finalize M0 decisions (branch selectors, tolerances, scale contract) and spike the vector
   text/print path.
4. Create `crates/folio-geometry` and implement M1 vertical slice per the plan, then the page
   object, independent tool drawer, editing precedence, input undo, and page-level undo.
5. Land M2 and M3 feature groups with tests and update the plan/handoff as each milestone
   completes.
