# Geometry curriculum matrix

Status: implemented coverage matrix, 2026-12-15. Pairs the M1–M3 operations in
[geometry-plan.md](geometry-plan.md) with collège and lycée topics, concrete Folio input
commands, and 16 independent exam-style tasks.

## Input syntax and commands

Geometry input uses `folio-expr`, so operators, functions, decimal commas and locale rules
match inline note calculations.

```text
Name = Command(argument, ...)
A = (expression, expression)
f(x) = expression
y <= expression
Name = y <= expression
```

In English, `,` or `;` separates arguments. With a French decimal comma, `;` separates
arguments (`Point(2,5 ; 3,5)` or `A = (2,5; 3,5)`). Commands are case-insensitive and accept
English and French names (`Point`/`PointSur`, `Segment`, `Droite`, `DemiDroite`, `Cercle`,
`Milieu`, `Perpendiculaire`, `Parallele`/`Parallèle`, `Mediatrice`/`Médiatrice`,
`Bissectrice`, `Intersection`, `Distance`, `Longueur`/`Périmètre`, `Aire`, `Angle`, `Pente`,
`Polygone`, `Arc`, `Secteur`, `Tangente`, `Symetrie`/`SymétrieAxiale`, `Translation`,
`Rotation`, `Homothetie`/`Homothétie`, `Curseur`, `Lieu`, `Inequation`/`Inéquation`,
`Extremum`, `Integrale`/`Intégrale`).

| Command | Result / object | Notes |
| --- | --- | --- |
| `Point(x, y)` or `A = (x, y)` | Free point | World cm, y upward; assignment accepts scalar names (`A = (a, b)`). |
| `PointOnPath(path, t)` / `PointOn(path, t)` | Point on a path | Segment `t ∈ [0,1]`; line `a+t(b-a)`; circle `t` is a CCW turn fraction from +x; arc start→end; function across x domain. |
| `Segment(a,b)`, `Line(a,b)`, `Ray(a,b)` | Linear objects | Orientation is `a → b`; inline point coordinates create the points. |
| `Circle(center, pointOrRadius)`, `CircleRadius(center, r)`, `CircleThreePoints(a,b,c)` | Circle | Radius from a point or numeric/expression value; three-point circle is undefined when collinear. |
| `Midpoint(a,b)`, `PerpendicularBisector(a,b)` / `PerpBisector(a,b)` | Point / line | Structural definitions. |
| `Perpendicular(point,line)` / `Perpendicular(line,point)`, `Parallel(...)` | Line | Through the point, perpendicular/parallel to the line. |
| `AngleBisector(a,vertex,b)` | Line | Interior bisector; opposite rays give the coincident/undefined state. |
| `Intersection(a,b[,branch])` | Branch point | Branch `0`/`1` (or `min`/`max`, `left`/`right`) into canonical ordering: line parameter, circle CCW angle, function x ascending. Tangency maps both branches to the tangent point. |
| `Distance(a,b)`, `Length(obj)`, `Area(obj)`, `Angle(a,vertex,b)`, `Slope(a,b)` | Measurements | Derived values, never stored as truth; angle displays in degrees. |
| `Polygon(a,b,c,...)`, `Arc(c,start,end[,ccw])`, `Sector(c,start,end[,ccw])` | Polygon / arc / sector | Polygon vertices in order; arc/sector default counterclockwise. |
| `Tangent(point,circle[,branch])`, `FunctionTangent(f,x)` | Tangent line | Circle tangent branches ordered as above; function tangent uses numeric derivative. |
| `Reflection(obj,mirror)` / `Reflect`, `HalfTurn(obj,center)`, `Translation(obj,dx,dy)` / `Translate(obj,from,to)`, `Rotation(obj,center,deg)` / `Rotate(obj,center,rad)`, `Dilation(obj,center,k)` / `Homothety` | Transformed point or curve | `Translate(obj,fromPoint,toPoint)` stores coordinate dependencies; `Rotation` takes degrees, `Rotate` takes radians. |
| `Slider(min,max[,value])`, `Slider(min,max,step,value)`, `Locus(point,driver[,samples])` | Slider / locus | Slider drag and animation are transient; release/confirm is one page step. |
| `f(x) = expression`, `y <= expression`, `Inequality(expr)`, `Integral(f,a,b)` | Function, region, integral | Graphs default to fit view with axes and grid; region shades below `y <= f(x)` (or above `>=`). |
| `Extremum(f[,branch,xmin,xmax])`, `Intersection(f,g,branch)` | Graph analysis points | Extrema ordered by x; branches stored as explicit selector integers. |

Tables, trace and numerical analysis are exposed from the Geometry drawer and engine:
`Construction::table`, `Evaluation::trace_function`, `Evaluation::find_extrema`,
`Evaluation::tangent_at`, `Evaluation::integral`, `Evaluation::shade_integral`. Keyboard path:
input line commands; `Tab`/buttons through the drawer and object list (`Alt+↑`/`Alt+↓` select
objects, `Alt+H` toggles visibility, Delete deletes the active object); free points move with
arrow keys (`0.1 cm`, `Shift` = `1 cm`); tools have letter/number shortcuts shown in their
flyouts; `Esc` steps out active object/tool → construction → page.

## Coverage matrix

| Level | Topic | Folio tools / objects | Input commands | Task |
| --- | --- | --- | --- | --- |
| Collège | Coordinates, segment, length, midpoint | Point, Segment, Midpoint, Distance | `Point`, `Segment`, `Midpoint`, `Distance` | C1 |
| Collège | Circle, radius, chord, point on circle | Circle, Point on path, Segment, Distance | `Circle`, `PointOnPath`, `Distance` | C2 |
| Collège | Perpendicular, parallel, right angle | Line, Perpendicular, Parallel, Intersection, Angle | `Line`, `Perpendicular`, `Parallel`, `Intersection`, `Angle` | C3 |
| Collège | Perpendicular bisector and equidistance | Segment, PerpendicularBisector, Point on path, Distance | `Midpoint`, `PerpendicularBisector`, `PointOnPath`, `Distance` | C4 |
| Collège | Axial symmetry and image figure | Polygon, Reflection | `Polygon`, `Line`, `Reflection` | C5 |
| Collège | Translation, rotation, isometries | Polygon, Translation, Rotation | `Translate`, `Rotate`, `Polygon` | C6 |
| Collège | Proportionality, linear/affine functions, table | Function, graph table, trace | `f(x)=...`, table panel | C7 |
| Collège | Right triangle, Pythagoras, trigonometry | Perpendicular, Point on path, Polygon, Distance, Angle | `Perpendicular`, `PointOnPath`, `Distance`, `Angle` | C8 |
| Lycée | Second degree, roots, variations, extremum | Function, table, Intersection, Extremum, trace | `Intersection(f,g,0)`, `Extremum(f)` | L1 |
| Lycée | Line equations, parallel/perpendicular, distance | Line, Parallel, Perpendicular, Intersection, Distance | `Line`, `Parallel`, `Perpendicular`, `Distance` | L2 |
| Lycée | Circle and relative positions with a line | Circle, Line, Intersection branches, tangent state | `Circle`, `Intersection(l,c,0)` | L3 |
| Lycée | Trigonometric circle, 30° reference angle | Circle, Point on path, Perpendicular, Distance, Angle | `PointOnPath`, `Perpendicular`, `Angle` | L4 |
| Lycée | Parameter, tangent line, integral, table | Slider, Function, FunctionTangent, Integral, table | `Slider`, `FunctionTangent`, `Integral` | L5 |
| Lycée | Inequalities, sign table, intersections | Function, table, Intersection, Inequality | `y <= x^2`, `Intersection`, `Integral` | L6 |
| Lycée | Homothety, enlargement/reduction, area ratio | Slider, Polygon, Dilation, Distance, Area | `Dilation`, `Distance`, `Area` | L7 |
| Lycée | Vectors via translation, parallelogram, coordinates | Translation, Segment, Midpoint, Distance | `Translate`, `Midpoint`, `Distance` | L8 |

## Exam-style independent tasks

### C1 — Milieu et longueur

Place `A(-2;1)` and `B(4;1)`, construct midpoint `M`, and measure `AM`, `MB`, `AB`.

```text
A = Point(-2, 1)
B = Point(4, 1)
M = Midpoint(A, B)
AM = Distance(A, M)
MB = Distance(M, B)
AB = Distance(A, B)
```

Acceptance: **Construct** gives `M(1;1)`, `AM = MB = 3 cm`, `AB = 6 cm`. **Print** actual size
shows a 6 cm segment. **Reopen** keeps `M` dependent on `A` and `B`. **Undo** a drag of `B`
restores `M` and all lengths in one step. **Keyboard** creates each object in the input line and
moves `B` by arrows.

### C2 — Cercle, rayon, corde

Draw a 4 cm circle centred at `O(0;0)`, place `P` on it and measure `OP` and chord `PQ`.

```text
O = Point(0, 0)
P = PointOnPath(circle, 0.25)
Q = PointOnPath(circle, 0.75)
circle = Circle(O, 4)
OP = Distance(O, P)
PQ = Distance(P, Q)
```

Acceptance: **Construct** gives `OP = 4 cm` at any parameter, chord `8 cm` for the quarter
points. **Print** actual size measures the radius as `40 mm`. **Reopen** keeps parameters.
**Undo** a drag along the circle restores the parameter in one step. **Keyboard** selects the
circle with `Alt+↓` and edits its point with arrows.

### C3 — Perpendiculaire, parallèle, angle droit

Given `A(0;0)`, `B(4;0)`, `C(1;3)`, draw perpendicular through `C` to `(AB)`, parallel through
`C`, and measure angle `BCA`.

```text
A = Point(0, 0)
B = Point(4, 0)
C = Point(1, 3)
d = Line(A, B)
p = Perpendicular(C, d)
q = Parallel(C, d)
ang = Angle(B, C, A)
```

Acceptance: **Construct** shows both lines through `C`, `p` perpendicular and `q` parallel;
`ang` is `90°` only when the configuration makes it so and updates on drag. **Print** actual
size preserves the construction. **Reopen** keeps perpendicular/parallel dependencies.
**Undo** moving `C` restores both lines in one step. **Keyboard** toggles `d` with `Alt+H` and
uses the perpendicular/parallel shortcuts.

### C4 — Médiatrice et équidistance

Given `A(-3;0)` and `B(3;0)`, construct their perpendicular bisector, a moving point `P` on it
and distances `PA`, `PB`.

```text
A = Point(-3, 0)
B = Point(3, 0)
m = PerpendicularBisector(A, B)
P = PointOnPath(m, 0.35)
PA = Distance(P, A)
PB = Distance(P, B)
```

Acceptance: **Construct** always shows `PA = PB` and `m` passing through `(0,0)`. **Print**
actual size shows the segment. **Reopen** keeps `P` on `m`. **Undo** dragging `P` is one step.
**Keyboard** moves `P` along the path with arrows and reads accessible values for `PA`, `PB`.

### C5 — Symétrie axiale

Reflect triangle `ABC` across line `d`, verify lengths and area are unchanged.

```text
A = Point(-2, 1)
B = Point(3, 1)
C = Point(0, -3)
D = Point(0, 4)
E = Point(1, 4)
d = Line(D, E)
F = Reflection(C, d)
A2 = Reflection(A, d)
B2 = Reflection(B, d)
C2 = Reflection(C, d)
tri = Polygon(A, B, C)
img = Polygon(A2, B2, C2)
```

Acceptance: **Construct** gives image vertices at equal distances across `d`; side lengths and
areas match. **Print** actual size measures 5 cm segments as 50 mm. **Reopen** keeps
reflection dependencies. **Undo** a drag of `C` moves original and image together and undoes
in one step. **Keyboard** creates the reflection from input and edits `E` with arrows.

### C6 — Translation et rotation

Translate triangle `ABC` by vector `PQ` and rotate the original by `π/2` about `O`.

```text
A = Point(1, 0)
B = Point(2, 0)
C = Point(1, 1)
P = Point(3, 2)
Q = Point(5, 2)
O = Point(0, 0)
A1 = Translate(A, P, Q)
B1 = Translate(B, P, Q)
C1 = Translate(C, P, Q)
A2 = Rotate(A, O, pi/2)
B2 = Rotate(B, O, pi/2)
C2 = Rotate(C, O, pi/2)
tri = Polygon(A, B, C)
tr = Polygon(A1, B1, C1)
rot = Polygon(A2, B2, C2)
```

Acceptance: **Construct** gives `A'(3;0)`, `B'(4;0)`, `C'(3;1)` and rotated `A''(0;1)`,
`B''(0;2)`, `C''(-1;1)`; lengths and areas are invariant. **Print** actual size measures
`AB = 10 mm`. **Reopen** restores dependencies, including moving `Q` updating `A1`. **Undo**
moving `Q` restores the translated triangle in one step. **Keyboard** creates both
transformations via input and arrows move `Q`.

### C7 — Fonctions linéaire et affine

Graph `f(x) = 1.5x + 2` and `g(x) = 1.5x`; display the table and trace both.

```text
f(x) = 1.5*x + 2
g(x) = 1.5*x
```

Acceptance: **Construct** shows parallel curves with `f(0)=2`; the table panel lists values for
the visible range. **Print** is marked fit/not to scale. **Reopen** restores functions and view.
**Undo** edits to `g` in one step. **Keyboard** selects `f` with `Alt+↓` and uses trace
shortcut `T`.

### C8 — Triangle rectangle et trigonométrie

Build a right triangle, its altitude, lengths and angles.

```text
A = Point(0, 0)
B = Point(4, 0)
C = Point(4, 3)
s1 = Segment(A, B)
s2 = Segment(B, C)
s3 = Segment(C, A)
h = Perpendicular(B, s3)
AB = Distance(A, B)
BC = Distance(B, C)
AC = Distance(A, C)
ang = Angle(C, B, A)
```

Acceptance: **Construct** gives `AB = 4`, `BC = 3`, `AC = 5`, right angle at `B`. **Print**
actual size shows exact centimetres. **Reopen** recomputes all from points. **Undo** dragging
`C` updates lengths/angles together. **Keyboard** moves `C` with arrows and reads accessible
values.

### L1 — Second degré, racines et extremum

Graph `f(x) = x^2 - 4`, find its intersection with the x-axis and its minimum.

```text
f(x) = x^2 - 4
g(x) = 0
r1 = Intersection(f, g, 0)
r2 = Intersection(f, g, 1)
m = Extremum(f)
```

Acceptance: **Construct** gives roots `(-2;0)`, `(2;0)` in x order and minimum `(0;-4)`.
**Print** fit view is labelled not to scale. **Reopen** restores branches and extremum.
**Undo** edits `f` to `x^2 - 9` and moves roots/extremum in one step. **Keyboard** creates all
objects in input and navigates the table/trace controls.

### L2 — Droites, parallèles, perpendiculaires et distances

Given points `A`, `B`, `C`, construct two lines, parallels/perpendiculars and distances.

```text
A = Point(0, 0)
B = Point(4, 1)
C = Point(1, 3)
l = Line(A, B)
p = Perpendicular(C, l)
q = Parallel(C, l)
d = Distance(C, l)
```

Acceptance: **Construct** shows the perpendicular distance `d` and updates when `C` moves.
**Print** actual size preserves lengths. **Reopen** keeps all definitions. **Undo** dragging
`C` restores lines and distance in one step. **Keyboard** selects lines with `Alt+↑/↓`.

### L3 — Cercle et positions relatives d'une droite

Intersect a circle with a line and drag in/out of tangent and disjoint positions.

```text
O = Point(0, 0)
A = Point(-3, 2)
B = Point(3, 2)
l = Line(A, B)
c = Circle(O, 2)
P = Intersection(l, c, 0)
Q = Intersection(l, c, 1)
```

Acceptance: **Construct** shows two points, tangent points both at `(0;2)` at tangency, and
undefined points (no stale coordinates) when the line is far away. **Print** actual size keeps
the circle true scale. **Reopen** restores branch selectors. **Undo** each drag is one step.
**Keyboard** moves `A`/`B` with arrows and sees explicit tangent/undefined states.

### L4 — Cercle trigonométrique et angle de 30°

Place a unit circle, points on it and a perpendicular to measure coordinates and angles.

```text
O = Point(0, 0)
U = Point(1, 0)
c = Circle(O, 1)
P = PointOnPath(c, 1/12)
d = Line(P, U)
ang = Angle(P, O, U)
```

Acceptance: **Construct** at parameter `1/12` gives angle `30°`; distances and coordinates
update along the circle. **Print** actual size shows a 2 cm diameter. **Reopen** keeps the
stored parameter. **Undo** a parameter drag restores one step. **Keyboard** changes the
parameter with arrows and reads accessible angle/value.

### L5 — Paramètre, tangente, intégrale et tableau

Let `k` be a slider and study `f(x) = k*x^2 - 1`.

```text
f(x) = k*x^2 - 1
k = Slider(-1, 2, 0.5)
t = FunctionTangent(f, 1)
a = Integral(f, 0, 2)
```

Acceptance: **Construct** shows the moving parabola, tangent at `x = 1` and shaded integral
with signed area; at `k = 1`, `a = -2/3`. **Print** fit view is marked not to scale. **Reopen**
restores `k`, tangent and integral. **Undo** slider animation/drag does not autosave each frame;
stop/release commits one step and undo restores the prior `k`. **Keyboard** steps `k` and
starts/stops animation from the drawer.

### L6 — Inéquation et tableau de valeurs

Graph `f(x) = x^2 - 4` and `g(x) = x + 2`, find intersections, shade `y <= x^2 - 4`, use the
table for the visible range.

```text
f(x) = x^2 - 4
g(x) = x + 2
I1 = Intersection(f, g, 0)
I2 = Intersection(f, g, 1)
y <= x^2 - 4
```

Acceptance: **Construct** gives intersections `(-2;0)` and `(3;5)` by x order and shades below
`f`. **Print** fit view shows region and not-to-scale marking. **Reopen** restores inequality and
branches. **Undo** editing `g` moves intersections in one step. **Keyboard** enters functions
and inequality in the input line and navigates the table.

### L7 — Homothétie et rapport d'aires

Dilate triangle `ABC` from `O` by slider factor `k`, comparing lengths and areas.

```text
A = Point(2, 0)
B = Point(4, 0)
C = Point(2, 2)
O = Point(0, 0)
k = Slider(-1, 2, 0.5)
A2 = Dilation(A, O, k)
B2 = Dilation(B, O, k)
C2 = Dilation(C, O, k)
tri = Polygon(A, B, C)
tri2 = Polygon(A2, B2, C2)
AB = Distance(A, B)
A2B2 = Distance(A2, B2)
area1 = Area(tri)
area2 = Area(tri2)
```

Acceptance: **Construct** gives length ratio `|k|` and area ratio `k^2` (at `k=0.5`, 0.5 and
0.25). **Print** actual size shows lengths in millimetres. **Reopen** restores `k` and image.
**Undo** slider changes commit once per step. **Keyboard** adjusts `k` and reads accessible
ratio values.

### L8 — Translation, vecteurs et parallélogramme

Translate `C` by vector `AB`, build `[AB]`, `[CD]` and the shared midpoint of diagonals.

```text
A = Point(-2, 1)
B = Point(3, 3)
C = Point(1, -1)
D = Translate(C, A, B)
s1 = Segment(A, B)
s2 = Segment(C, D)
AB = Distance(A, B)
CD = Distance(C, D)
M1 = Midpoint(A, D)
M2 = Midpoint(B, C)
```

Acceptance: **Construct** gives `D(6;1)`, `AB = CD = sqrt(29)`, parallel vectors, and
`M1 = M2`. **Print** actual size measures `sqrt(29) cm` correctly. **Reopen** recomputes `D`
with moving `A`/`B`. **Undo** moving `B` updates `D` and midpoints in one step. **Keyboard**
creates the translation via `Translate(C, A, B)` and moves `B` with arrows.
