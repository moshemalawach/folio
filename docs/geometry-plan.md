# Native geometry constructions in Folio

Status: implemented on the `geometry` branch (M0–M3).

## Goal

Add live, interactive mathematics to ordinary Folio pages. A page can contain writing and one or more geometry constructions placed beside it. A dedicated tool drawer edits whichever construction is selected. The workflow should be familiar to a pupil who already uses GeoGebra, without copying GeoGebra's branding, artwork or code.

The first release targets the 2D geometry and function graphs needed from collège through lycée. It does not attempt to reproduce all of GeoGebra Classic.

### Delivered by this plan

- Live 2D geometry constructions placed as objects on any page.
- A Geometry tool drawer that targets the construction being edited.
- Construction, measurement, transformation, slider and locus tools used in secondary school geometry.
- Function graphs with the tables and numerical analysis taught alongside them.
- Printing and vector export at a defined physical scale.
- Keyboard, pointer and screen-reader paths from the first usable version.

### Deferred to separate plans

- A standalone computer algebra system.
- 3D geometry.
- Spreadsheets, statistics and probability.
- Accounts, cloud services, classroom features, JavaScript scripting, web applets and `.ggb` compatibility.

Conics are not assumed to be required. The curriculum matrix decides whether conic constructions belong in the 2D tool set; parabola and other function graphs remain part of graphing.

## Page object and tool drawer

A construction is a page object alongside notes, pictures and equations. It has a position, size, frame and handles. It can be moved, resized, copied, deleted, printed, exported and restored with page versions. A page can contain several independent constructions.

Moving or resizing the object never changes the mathematical definitions inside it. Its view tells the page how world coordinates map to the object's frame:

- Geometry views default to **fixed scale**, where one world unit is one centimetre at 100%.
- Graph views may use **fit**, where the visible region is scaled to the frame.
- Switching between these is explicit. The active scale and zoom are displayed where they affect a result.

### The Geometry drawer

The tools live in a dedicated Geometry drawer, not in Folio's transient task-pane slot. Opening Spelling, Versions or Search must not remove the geometry tools.

- In the normal page view, the drawer opens beside the page and can coexist with a task pane. It collapses to a tool rail when space is tight.
- In Full Page View, it appears as a collapsible overlay while a construction is being edited.
- At the minimum window size, it becomes a rail with flyouts. Its object list, input line and properties open as expandable sections rather than being squeezed into a fixed column.

The drawer contains grouped tools with flyouts, options for the active tool, and collapsible object-list, input and properties sections. Tools act on one active construction at a time.

Tool, selection and drawer state belong to application state outside the drawer's drawing code. Closing the drawer or hiding it because of a layout change never loses the selected tool.

Tool grouping and interaction should be recognisable to a GeoGebra user. Icons, labels and command vocabulary come from Folio and French programme terminology. No GeoGebra command or translation table is copied without checking its licence.

## Editing and undo

Page tools and geometry tools have explicit precedence.

1. With no construction in editing mode, page tools work normally: Select, Pen, Shape and page movement.
2. Double-clicking a construction, or pressing `Enter` with it selected, enters geometry editing. The selected geometry tool then owns clicks and drags inside its frame.
3. `Esc` leaves geometry editing: first active object or tool, then selected construction, then the page.
4. If a tool is active and another construction is clicked, that click selects the other construction but performs no construction action. The next click applies the tool.
5. Ink stays page content. Drawing over a construction puts ink above it; moving or deleting the construction does not carry the ink with it.

Inside a construction, the selected tool handles pointer actions. The frame and grab handle move or resize it as a page object. A Pan/Zoom tool moves the construction's own view.

Undo is page-wide:

- A completed tool action is one page transaction.
- Dragging previews continuously and commits once when released.
- Slider animation is transient: it never autosaves or versions each frame. Stopping or confirming creates one history step.
- Page undo snapshots retain the geometry payload through shared immutable storage. Editing the geometry replaces the payload rather than deep-copying it into every snapshot.
- Evaluated geometry and drawing caches live outside the page document and are invalidated by undo, redo, version restore and reopen.
- Typing in the input line has its own text undo while the field has focus. Submitting a construction is a page step. The two histories never cross.
- Versions compare serialized page documents, so serialization must be deterministic. Geometry-only versions receive a readable summary; otherwise they look identical in the versions pane.

## Mathematical model

Create workspace libraries without user-interface dependencies:

- `folio-geometry` owns constructions, dependency resolution, measurements, graph sampling, hit-test geometry and display-list generation.
- A shared numeric-expression library is extracted from the evaluator in `src/calc.rs`. Inline arithmetic in notes and expressions in geometry input must agree on operators, functions, locale and decimal commas.
- Geometry, input and drawing adapters remain in the Folio binary.

The existing equation renderer in `src/math.rs` remains a display parser. It is not the geometry evaluation engine.

### Constructions

A construction is a dependency graph of named objects:

- Free points store their coordinates.
- Points on paths store their position along the path.
- Constructed objects store their definition and parents.
- No calculated coordinate or sampled curve is authoritative. Derived values are recalculated and never saved as truth.
- Definitions are stored language-neutrally and rendered in the current interface language.

Each object has a state: valid, undefined, or failed. Dependants of an undefined object become undefined rather than retaining stale values. Caches are keyed by object revision so dragging recomputes only affected objects.

Adding, dragging and editing are transactions through one operations layer. The object list, input line, page renderer and later views all use that layer.

### Numeric policy

The geometry engine uses `f64` evaluation with documented tolerances.

- A relationship established by construction is structural. A midpoint is on its segment because it is constructed there, not because a rounded coordinate comparison says so.
- Mouse placement snaps in screen space to existing points, intersections and grid positions. Being near an object does not implicitly put a point on it. A point becomes constrained to a path only through a point-on-object construction or explicit snap.
- Simple rational results may retain an exact display form when the inputs and operations allow it. This is for display convenience; it is not a general algebraic-number system.
- Tangent, coincident, undefined and nearly degenerate configurations have explicit states. A numerical approximation is never presented as an exact result.
- Screen hit targets and mathematical tolerances are separate settings.

### Deterministic intersections

Intersection branches must not depend on drag history. If a figure can change after reopening, undo or printing, the displayed result is not reliable.

- Every branch has a stable selector based on its parents' stored orientation or parameterisation, or an explicit branch chosen when the object is created.
- The selector is part of the object definition.
- Merged branches that separate again follow the stored selector.
- Calculated branch coordinates and previous pointer positions are never needed to reconstruct the figure.

Points on paths use a stored parameter. No general geometric constraint solver is required.

## Data safety and storage

Older Folio versions must not silently delete content written by newer ones. This safety work ships before geometry itself.

### Unknown content survives

- A page document preserves unknown page-object kinds byte-for-byte as an opaque value.
- An older version displays an unsupported-item placeholder. It ignores that object for ordinary editing, search and printing content, and writes it back unchanged on save.
- The same rule applies inside a construction: unknown object definitions are retained, shown as unsupported, and left untouched. Their dependants report that they cannot be evaluated.
- Repair validates finite numbers and object references without discarding an entire construction. Unsupported raw definitions survive repair.

For example, a page containing a geometry item opened and saved by a build that predates geometry must still contain the item afterward. Tests use synthetic future page-object kinds and future construction objects to verify this round trip.

### Stored and rebuilt data

The geometry payload is versioned data inside the page object. It holds definitions, names, styles and view settings. It does not hold calculated coordinates, sampled curves, tessellation, textures or caches.

The source is compact enough to remain part of the page row, so page versions, recycle-bin restores and backups include it with existing mechanisms. Large datasets stored as separate attachments are outside this plan because page versions do not currently copy arbitrary attachment state.

Generated names such as `A` and `B` are not treated as note prose. Search, word count and read-aloud index only captions and labels written by the user.

## Printing, export and accessibility

These are required parts of the first usable version, not later polish.

### Physical scale

The model defines a physical scale contract:

- One world unit is one centimetre in a true-scale geometry view.
- Resizing a fixed-scale object reveals or clips more of the construction; it does not change its scale.
- Printing offers **Actual size** for geometry, without shrinking to fit. A construction larger than the printable area offers tiling or a clearly labelled scaling choice.
- **Fit to page** remains available for graphs and diagrams and is marked with its scale or as “not to scale”.
- Constructions are not split across pages where avoidable.

The current browser print path shrinks the whole sheet to fit its output size. Geometry therefore needs a dedicated unscaled print path. Tests verify physical dimensions in generated vector output, including a segment of five centimetres.

### Shared drawing output

The engine produces a display list shared by screen drawing, printing and export. Screen and SVG renderers draw from the same projected geometry.

Text labels need the same font metrics in screen and print output. The vector renderer embeds fonts or emits glyph outlines so browser fallback fonts cannot change placement. A short spike verifies text, line styles, clipping and physical dimensions before the vertical slice is committed.

Raster image export uses the same display list. Image export is new work, not an existing Folio feature.

### Keyboard and accessibility

The first audience includes a pupil working with an occupational therapist, and keyboard and pointer are peers in Folio.

- Every construction can be made with click-click placement and through the input line.
- Every tool and object-list action has a keyboard path, accessible name and shortcut.
- Selected free points move with the arrow keys.
- Handles and snap targets use large screen-space hit areas.
- Geometry objects expose accessibility nodes with name, role, displayed value or undefined state, and a description of their dependency.
- Tool flyouts and the object list are navigable without a pointer.

## Milestones

Each milestone includes the localization, accessibility, printing/export and tests needed by its features. The interface exposes only operations that are implemented.

### M0: Safety and decisions

- Ship unknown-page-item passthrough before any geometry writing.
- Define the schema and unknown-object rules for constructions.
- Settle deterministic branch selectors, numeric tolerances, fixed scale versus fit, and print scale.
- Update workspace configuration and CI to run formatting, clippy and tests across all new crates.
- Build the curriculum matrix and independently written exam-style tasks for collège and lycée.
- Prototype vector text/printing and the select/edit interaction.
- Set budgets for startup, binary size and pages without constructions.

### M1: Complete vertical slice

Build `folio-geometry`, the shared expression library and the page object. Add the dedicated tool drawer, editing precedence, object list, input line and accessible controls. Support click-click construction, snapping and arrow-key movement.

The first object set is points, segments, lines, circles, distance measurement and line–line or line–circle intersections with deterministic branches. Add vector print and image export at true scale.

M1 is complete when a page containing notes and a five-centimetre construction survives moving, resizing, note editing, dragging, undo, save/reopen, page-version restore and an accurately scaled printout.

### M2: Complete 2D school geometry

Add the remaining linear and circular constructions, angles, arcs, sectors, polygons, perpendiculars, parallels, bisectors, tangents and transformations. Add points on paths, sliders, transient animation, loci and user-visible coding marks.

Add labels, colours, line patterns distinguishable in black and white, visibility and properties. Object-list and input-line operations cover every tool. Dragging tests include tangent, coincident and disappearing configurations.

### M3: Functions and graphs

Add axes, grids, function and inequality plots, tables, trace, intersection and extremum finding, tangents, shaded integrals and parameters. Curves and geometric constructions share the same object model.

Exact results are limited to simple cases whose inputs and operations allow them. Everything else is a numerical result with its precision shown. No standalone CAS view is introduced.

### Later decisions

After M3, reassess separately:

- **3D geometry:** begin with a spike comparing CPU perspective drawing, including hidden edges and printing, with a custom wgpu viewport.
- **Data and probability:** requires its own formula engine, attachment storage and page-version design.
- **Symbolic school algebra:** requires a separately bounded expression and reasoning engine.

## Verification

- Engine tests cover construction identities, valid and undefined states, deterministic branches after reopen/undo, and drags through tangent and coincident configurations.
- Rotation and scaling invariance tests use the documented numeric tolerance.
- Compatibility tests cover unknown page objects and future construction definitions surviving open, edit and save.
- Page tests in `egui_kittest` cover note editing beside a construction, entering and leaving geometry editing, the page Pen over a construction, two constructions on one page, correct undo ownership, input-line undo, drawer visibility and Full Page View.
- Print and SVG tests verify physical dimensions, text placement and deterministic output.
- Version tests verify deterministic serialization and readable summaries of geometry changes.
- Benchmarks cover dragging large constructions and confirm that pages without constructions incur no geometry work.
- A curriculum task is complete only when it can be performed in Folio, printed, reopened and undone without leaving the page.

## Files affected in the repository

The exact split will follow the implementation, but the main integration points are:

- `Cargo.toml` and CI: workspace members and runs.
- `src/model.rs`: the geometry page object, versioned payload and repair.
- `src/db.rs`: deterministic saving, version summaries and restore.
- `src/canvas.rs`: page selection, editing precedence, interaction and page undo.
- `src/app.rs`: dedicated drawer placement, focus, keyboard handling and Full Page View.
- `src/export.rs`: the unscaled print path and vector output.
- `src/calc.rs`: shared expression evaluation after extraction.
- `PRODUCT.md` and `README.md`: remove the exclusion of embedded diagrams once the feature exists, and describe its scope.

No implementation is implied by this document until the corresponding milestone is undertaken.
