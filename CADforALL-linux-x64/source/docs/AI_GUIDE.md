# CADforALL — guide for AI agents

You are driving **CADforALL**, an offline parametric CAD program (like Onshape),
through a JSON command protocol. Over MCP every command is a tool with the same
name and the same arguments; over the CLI/REPL/live link you send
`{"cmd": "<name>", ...arguments}` and get one JSON object back. Call
`describe_schema` (or `describe_schema {"command": "extrude"}`) whenever you are
unsure of parameters. Humans: see [Connect a local AI](#connect-a-local-ai-for-humans) at the end.

## 1. Concepts (read this first)

* **Feature history.** A part is an ordered list of features (sketches, extrudes,
  fillets, …). Changing an early feature or a variable regenerates everything after
  it. `info` / `list_features` show the history with ids, names and errors.
* **Sketches → regions → solids.** A sketch is 2D geometry on a plane. Closed
  loops form **regions** (each with an id and area). `extrude` / `revolve` turn
  regions into solids. A rectangle with circles inside gives one region "plate
  with holes" plus one disc per circle; the default `regions: "auto"` skips the
  discs (they have `fills_hole: true`), so extruding gives a plate **with holes**.
* **Bodies** have numeric ids (= id of the feature that created them) and names
  ("Part 1"). New material is added to touching bodies by default (`op: "add"`);
  the very first solid uses `op: "new"`.
* **Persistent face/edge ids** look like `face:3:9f2c…` / `edge:3:41aa…`. They
  survive dimension changes (they are derived from what created the geometry),
  but may disappear when topology changes — re-query instead of guessing.
* **Selectors** let you name geometry without ids: `"top"`, `{"of_face": "top",
  "type": "circle"}`, `{"parallel_to": "Z"}` … (section 4). Use them wherever a
  command takes faces/edges. `select` / `list_faces` / `list_edges` show what a
  selector matches.
* **Units and expressions.** Every length/angle is an expression: `"10 mm"`,
  `"0.5 in"`, `"#width / 2 + 3 mm"`, `"30 deg"`. Bare numbers use the document
  units (default mm / deg). All reported values are in document units, rounded to
  6 decimals. Variables: `set_variable {"name": "width", "value": "80 mm"}`, then
  `"#width"` anywhere.
* **Undo.** Every mutating command (including each command inside a `batch`) is
  exactly one undo step. `undo` / `redo`.
* **Failures are atomic.** If a new/changed feature fails to regenerate, it is
  undone and you get `error.code = "feature_failed"` with a hint (pass
  `"keep_on_error": true` to keep it anyway). Changes that break *other* features
  succeed but list them in `changes.new_errors`.
* **Look at your work.** `render_view` returns a shaded PNG (over MCP: an image).
  Axis triad bottom-left: X red, Y green, Z blue. Highlight faces/edges in orange
  with `"highlight": {"faces": sel, "edges": sel}` to check a selector.

### Coordinate system

Right-handed, Z up, millimetres. Standard sketch planes (sketch x/y → world):

| plane   | sketch x | sketch y | normal | positive extrude goes |
|---------|----------|----------|--------|-----------------------|
| `Top`   | +X | +Y | +Z | up |
| `Front` | +X | +Z | −Y | toward −Y (use `symmetric` for centred parts) |
| `Right` | +Y | +Z | +X | toward +X |

A sketch on a face (`{"face": "top"}`) has its origin at the face centroid;
`create_sketch` returns `plane.origin/x_dir/y_dir` so you know the mapping.
`primitive` boxes are centred in X/Y on their plane and grow along the normal.

## 2. Responses and errors

```json
{"ok": true, "result": {...}, "changes": {"new_errors": [{"feature": 7, "name": "Fillet 1", "message": "..."}]}}
{"ok": false, "error": {"code": "not_found", "message": "no face matches selector \"top\"", "hint": "the model has 0 faces ..."}}
```

Codes: `bad_request` (unknown command/field, wrong type), `not_found`,
`invalid_value` (bad number/expression, ambiguous selector, over-constrained
sketch), `feature_failed`, `io`, `unsupported`, `busy` (GUI user is editing —
retry), `internal`. Always read `hint`. An `"id"` field in a request is echoed.

## 3. Command reference

Arguments marked `?` are optional. `Q` = quantity (expression or number),
`F` = feature id or name, `B` = body id or name, `FS`/`ES` = face/edge selector.

**Document**: `info` · `new_document {name?, units?}` · `open {path}` ·
`save {path?}` · `set_units {length?: mm|cm|m|in|ft, angle?: deg|rad}` ·
`set_active_studio {studio}`. (`new_document`/`open` are refused over the live GUI link.)

**History**: `list_features` · `get_feature {feature}` (full JSON definition) ·
`add_feature {definition, name?, keep_on_error?}` · `update_feature {feature,
definition? | patch?}` · `delete_feature {feature, with_dependents?}` ·
`rename_feature {feature, name}` · `suppress {feature, suppressed?}` ·
`set_rollback {index? | after?}` · `move_feature {feature, index}` · `undo` · `redo`.
`patch` is a JSON merge patch of the definition, e.g.
`{"feature": "Extrude 1", "patch": {"Extrude": {"end": {"Blind": "25 mm"}}}}`.
In `add_feature`, write face/edge references as `{"$face": FS}`, `{"$edge": ES}`,
or inside arrays `{"$faces": FS}` / `{"$edges": ES}`.

**Variables**: `set_variable {name, value}` · `list_variables` · `delete_variable {name}`.

**Sketches**:
* `create_sketch {plane?, entities, constraints?, name?}` — plane: `"Top"`
  (default), `"Front"`, `"Right"`, a face id, `{"face": FS}`, `{"feature": "Plane 1"}`,
  `{"offset": {"base": "Top", "distance": "20 mm"}}`, `{"three_points": [[..],[..],[..]]}`.
* Entities (document units, sketch 2D coords), exactly one shape each, optional `"construction": true`:
  `{"point": [x,y]}` · `{"line": [[x1,y1],[x2,y2]]}` ·
  `{"polyline": {"points": [[..],..], "closed": true}}` ·
  `{"rect": {"corner": [x,y] | "center": [x,y], "size": [w,h]}}` ·
  `{"circle": {"center": [x,y], "radius": r | "diameter": d}}` ·
  `{"arc": {"center": [x,y], "radius": r, "start_angle": 0, "end_angle": 90}}` (degrees, CCW; or `{start, mid, end}`; or `{center, start, end}`; `"clockwise": true`) ·
  `{"polygon": {"center": [x,y], "sides": 6, "radius": r, "inscribed": true, "angle": 0}}` ·
  `{"slot": {"start": [x,y], "end": [x,y], "width": w}}` ·
  `{"text": {"text": "LABEL", "position": [x,y], "height": Q, "font"?, "rotation"?, "bold"?, "italic"?, "align"?, "valign"?, "spacing"?}}` (see section 3a).
  End points that touch are joined automatically.
* Constraint references: an **index** into `entities` (its main entity), or
  `"<index>.<part>"`: line `start|end`; circle `center`; arc `center|start|end`;
  rect `bottom|right|top|left|side0..3|corner0..3` (lower-left, lower-right,
  upper-right, upper-left)`|center`; polygon `center|circle|side<i>|vertex<i>`;
  slot `arc0|arc1|side0|side1|center0|center1|centerline`; polyline `seg<i>|pt<i>`.
  Also `"id:<sketch entity id>"` (+`.start` …), `"origin"`, `"x_axis"`, `"y_axis"`.
* Constraints: `{"coincident": [a,b]}` `{"horizontal": a | [a,..]}` `{"vertical": ..}`
  `{"parallel": [a,b]}` `{"perpendicular": [a,b]}` `{"tangent": [a,b]}`
  `{"equal": [a,b,..]}` `{"concentric": [a,b]}` `{"collinear": [a,b]}`
  `{"midpoint": [point,line]}` `{"point_on": [point,curve]}`
  `{"symmetric": [a,b,axis_line]}` `{"fix": a}`. Dimensions add `"value": Q`:
  `{"distance": [a,b]}` `{"hdistance": [a,b] | line}` `{"vdistance": ..}`
  `{"length": line}` `{"radius": c}` `{"diameter": c}` `{"angle": [l1,l2]}`.
  A change that over-constrains the sketch is rejected (nothing changes).
* **Text (3a).** `height` is the cap height ("H" height), a number or expression
  (`"#h"`). `font`: `"Liberation Sans"` (default), `"Liberation Serif"`,
  `"Liberation Mono"` or an absolute .ttf/.otf path. `align` left|center|right,
  `valign` baseline|middle|top (relative to `position`), `rotation` in degrees,
  `spacing` extra letter spacing; `\n` starts a new line. Constraint part
  `"<i>.anchor"` is the anchor point; the text itself acts as its baseline
  direction (`{"horizontal": i}`, `{"angle": [line, i], "value": "30 deg"}`).
  Letters become regions (counters of O/A/B are holes). **Emboss / engrave:**
  `extrude {regions: "text", op: "add" | "remove", depth: "1 mm"}` on a sketch
  on a face (`plane: {"face": "top"}`); see `examples/ai/engraved_label.json`.
  `get_sketch` lists texts with `glyphs` and `frame`. Text on curved faces is
  not supported.
* `add_image_underlay {sketch?, path | base64, width?, center?, rotation?, opacity?,
  locked?, show_outside_edit?, calibrate?: {points: [[x1,y1],[x2,y2]], distance}}` —
  a PNG/JPEG reference picture on the sketch plane (embedded in the document,
  ≤ 8 MiB; reference only: no regions, not exported). `get_sketch` lists `underlays`.
* `add_sketch_entities {sketch, entities, constraints?}` — indices refer to the new entities.
* `add_sketch_constraint {sketch, constraints}` — here plain integers are **sketch entity ids** (from `get_sketch`).
* `get_sketch {sketch?}` — entities, constraints, `status.dof`, regions (`id`, `area`, `sample_point`, `fills_hole`), `open_chains`.

**Solid features** (all accept `name?`, `keep_on_error?`):
* `extrude {sketch?, regions?: "auto"|"all"|"text"|[ids], faces?: FS, depth?: Q, op?, direction?: auto|normal|reverse, symmetric?, through_all?, up_to?: FS, offset?, second_depth?, draft?, targets?}` — `auto` direction: add goes along the normal, remove/intersect go into the material, `through_all` cuts from a datum plane go both ways.
* `revolve {sketch?, regions?, axis, angle? (default 360 deg), symmetric?, reverse?, op?}` — axis: `"X"|"Y"|"Z"`, edge id, `{"edge": ES}`, `{"face": FS}` (cylinder axis), `{"sketch_line": <entity id>}`.
* `fillet {edges: ES, radius: Q}` · `chamfer {edges: ES, distance: Q, distance2? | angle?}`.
  Fillet extras: `radius_points?: [{at: 0..1, radius: Q}]` (variable radius along each
  tangent chain, `at` 0 = chain start), `smooth?` (cubic transitions), `setback?` (≥ 1,
  wider corner blends). Corners where three filleted edges meet get a sphere patch
  (equal radii) or a blended patch; `"edges": "all"` on a box gives a fully rounded box.
* **Direct face edits** (any body, also imported STEP/mesh; neighbours extend/trim, face
  ids stay the same; an edit that would change the topology fails with a message):
  `offset_face {faces: FS, distance: Q}` (positive = out of the material: a hole shrinks) ·
  `move_face {faces: FS, translate?: [Q,Q,Q], axis?, angle?}` (select all faces of a hole/boss) ·
  `delete_face {faces: FS}` (removes holes, pockets, bosses, fillets, chamfers and heals) ·
  `replace_face {faces: FS, target: FS, offset?: Q}` (flush with another face) ·
  `draft {faces: FS, neutral?: plane (default Top), angle: Q, flip?}` (part narrows along the
  neutral plane normal; planar faces and pull-parallel cylinders).
* `shell {faces?: FS (removed), body?, thickness: Q, outward?}`.
* `pattern {type: linear|circular, bodies?, direction?, spacing?, axis?, angle?, count, second_direction?, second_count?, second_spacing?, merge?}`.
* `mirror {bodies?, plane, merge?}` · `boolean {op: add|remove|intersect, targets, tools, keep_tools?}`.
* `primitive {shape: box|cylinder|sphere|cone|torus, size?: [x,y,z], radius?, height?, r1?, r2?, major?, minor?, plane?, position?: [x,y,z], op?}`.

**Geometry queries**: `list_faces {body?, select?: FS, limit?}` (id, type, area,
centroid, normal, radius/axis, created_by) · `list_edges {body?, select?: ES, limit?}`
(id, type, length, start/end, direction or centre/radius/axis, adjacent faces) ·
`select {faces?: FS, edges?: ES}` · `measure {a, b?}` (targets: ids, body names,
points `[x,y,z]`, `{"face": FS}`, `{"edge": ES}`, `{"plane": ..}`, `{"axis": ..}`) ·
`mass_properties {bodies?, density? (g/cm³)}` · `bounding_box {bodies?}`.

**Files & pictures**: `export {path, bodies?, sketch?, drawing?, quality?, chord_tol?, angle_tol?}` — `.stl .obj .3mf
.step .gltf .glb` (bodies), `.dxf .svg` (a `sketch`, or a drawing), `.pdf`
(automatic front/top/right/iso drawing). Mesh formats are rebuilt at the export
quality without changing the document: `quality` = `model` (as built), `draft`
(0.02 mm), `standard` (0.01 mm), `fine` (0.003 mm, **default**, well below a
0.01 mm printer resolution), `ultra` (0.001 mm), or `chord_tol` (mm, ≥ 0.0005)
/ `angle_tol` (degrees) for custom; the result reports `triangles`, `bytes`,
`watertight`. STEP is written with exact surfaces (spheres, tori, B-splines,
faces after booleans); `exact_faces` / `faces` / `faceted_fallback` say what
could not be.
**Resolution**: `set_resolution {preset?: coarse|normal|fine|ultra|custom, chord_tol?, angle_tol?}`
— the document's model resolution (display, booleans, measuring; stored in the
document, undoable; new documents use `fine`); `info` reports `resolution` · `import {path, plane?}` (`.step .stl
.obj .3mf .gltf .glb`, or `.dxf` → sketch) · `render_view {view?, width?, height?,
path?, edges?, sketches?, highlight?, section?, overlay?}` — views: `iso` (default), `iso_back`,
`iso_bottom`, `dimetric`, `front`, `back`, `top`, `bottom`, `left`, `right`, or
`[dx,dy,dz]` toward the eye.

**Gears & threads**:
* `gear {type?, teeth?, module? | diametral_pitch?, pressure_angle?, helix_angle?, hand?, profile_shift?, backlash?, face_width?, bore?, keyed?, key_width?, key_depth?, flat?, hub_diameter?, hub_length?, rim_diameter?, rack_height?, mate_teeth?, starts?, worm_diameter?, plane?, position?: [x, y], offset?, rotation?, op?}` —
  types `spur` (default) `helical` `herringbone` `internal` `rack` `bevel` `worm` `worm_wheel`. With no arguments you get
  a spur gear, 24 teeth, module 2 mm, 20°, 10 mm wide, 8 mm bore with a DIN 6885 keyway. The gear axis is the plane
  normal, its front face lies on the plane, tooth 0 points along the plane's +x. The result's `gear` object lists
  `pitch_diameter`, `outside_diameter`, `root_diameter`, `base_diameter`, `keyway` (and worm/bevel extras).
  **Meshing pair:** two external gears with the same module mesh at centre distance `m·(z1+z2)/2`; rotate the second
  by `180 deg - 180 deg / z2` so a tooth space faces the first gear's tooth (see `examples/ai/gear_pair.json`, which
  uses variables so changing `#z2` moves the wheel). Racks: teeth along x pointing +y, pitch line on y = 0 — put the
  rack at y = pitch radius. `op: "remove"` cuts a gear-shaped pocket into a part.
  **Worm drive:** the worm wheel is generated by its worm; the result's `mate_worm` gives the worm's placement
  (`plane: "Right"`, `position`, `offset`, `rotation_deg`) for a worm of `worm_length` (default 30 mm) with the same
  module / starts / worm_diameter / hand — see `examples/ai/worm_pair.json` (give the worm a little `backlash`).
  Options: `spiral_angle` (bevel), `tip_relief` + `tip_relief_start` + `tip_relief_type` (linear|parabolic),
  `spline` ("6x23x26" ISO 14 or "W25x1.25x18" DIN 5480) instead of the round bore.
* `thread {face, standard?, size?, pitch?, profile?, length?, internal?, hand?, starts?, mode?, flip?, chamfer?, runout?}` —
  `face` is a cylinder selector (e.g. `{"type": "cylinder", "radius": "4 mm"}`). A shaft gets an external thread, a hole
  an internal one. The size defaults to the closest standard size: external compares the major Ø with the face, internal
  the tap-drill Ø (so drill a 6.8 mm hole for M8). `mode: "cosmetic"` changes no geometry. The result's `thread` object
  reports the chosen size, pitch and depth; `warning` appears when the face does not match the size.

**Holes** (prefer this over sketch circles + cut extrude for screw holes):
* `hole {face?, points?, sketch?, type?, purpose?|tapped?, standard?, size?, fit?, head?, end?, depth?, flat_bottom?, tip_angle?, tap_depth?, thread?, flip?, targets?, <overrides>}` —
  one Hole feature with one hole per location. Locations: `face` (planar face selector, e.g. `"top"`) + `points`
  `[[x, y], …]` in the face frame (origin = world origin projected onto the face; on top/bottom faces x/y are world X/Y,
  on side faces x = Z × normal, y = up) or `[[x, y, z], …]` world points; without `points` one hole at the face centre.
  And/or `sketch`: its standalone points (else its circle centres); the hole starts on the sketch plane. Holes always
  go into the material (`flip` reverses). `type`: simple (default) | counterbore | countersink | counterdrill.
  `purpose`: clearance (default; ISO 273 / ASME B18.2.8, `fit` close|normal|loose → M3/M6/M10 normal = Ø3.4/6.6/11)
  | tapped (`"tapped": true`; tap drill M6 = Ø5 plus a thread, cosmetic by default, `"thread": "modeled"` cuts it)
  | custom (`diameter` only). `size`: "M6", "M10x1" (`standard: metric_fine`), "1/4-20" (UNC implied).
  Counterbore / countersink sizes follow `head` (socket_head ISO 4762: M6 Ø11 × 6.5; countersunk ISO 10642 90°:
  M6 Ø12.4; button_head, cheese_head); override with `cbore_diameter`, `cbore_depth`, `csink_diameter`,
  `csink_angle`, `cdrill_diameter|depth|angle`, `diameter`. `end`: through (default) | blind (implied by `depth`;
  118° drill point unless `flat_bottom`) | up_to_next (stops where it first leaves the material). `tap_depth`
  default: depth − 3 pitches. The result's `hole` object lists the resolved diameters and `callout`
  (e.g. "2X ⌀6.6 THRU, ⌴ ⌀11 ↧ 6.5", "⌀6.8 ↧ 10, M8x1.25 - 6H ↧ 8"). Example: `examples/ai/plate_with_hole_patterns.json`:
  `{"cmd": "hole", "face": "top", "points": [[45, 15], [45, 45]], "type": "counterbore", "size": "M6"}`.

**Standard parts and fits** (screws, nuts, washers, inserts, bearings, pins, standoffs, rod, collars, retaining rings; see `examples/ai/bolted_plate.json`):
* `list_standard_parts {part?, size?}` — no args: categories with every part keyword and its sizes; `{part}`: sizes;
  `{part, size}`: standard `lengths` and `dimensions` (head Ø, across flats, thread length, clearance hole ISO 273,
  tap drill, insert hole Ø, bearing d/D/B …). Parts: `socket_head_cap_screw` (ISO 4762), `hex_bolt` (4014),
  `hex_screw` (4017), `button_head_screw` (7380), `countersunk_screw` (10642), `set_screw` (4026), `hex_nut` (4032),
  `nylon_lock_nut` (7040/DIN 985), `flat_washer` (7089), `spring_washer` (DIN 127 B), `heat_set_insert` (M2–M10), `ball_bearing`
  (608, 6000–6005, 6200–6205, 623–627, 688/689, MR…), `dowel_pin` (ISO 8734, sizes "3", "4" …); metric sizes from M1.6.
  More screws: `hex_flange_bolt` (ISO 4162), `thumb_screw` (DIN 464), `plastic_screw_pan` / `plastic_screw_countersunk`
  (PT-style, sizes "2.2"–"5.0"; info gives the pilot hole). More nuts: `flange_nut` (ISO 4161), `square_nut` (DIN 557),
  `square_nut_thin` (DIN 562), `cap_nut` (DIN 1587), `wing_nut` (DIN 315), `tslot_nut_hammer` / `tslot_nut_block`
  (sizes "2020 M3" … "4040 M6"; z = 0 is the neck top, flush with the extrusion face, nut hangs below). Hardware:
  `standoff_male_female` / `standoff_female_female` (M2–M4, length = hex body), `threaded_rod` (DIN 976, any length),
  `shaft_collar` (DIN 705, size = bore "3"–"20"). Retaining rings: `circlip_external` (DIN 471, size = shaft Ø),
  `circlip_internal` (DIN 472, size = bore Ø), `e_clip` (DIN 6799, size = groove Ø) — their `dimensions` include the
  groove Ø / width / edge distance to cut the groove. Inch: `unc_socket_head_cap_screw`, `unc_button_head_screw`,
  `unc_flat_head_screw` (82°), `unc_hex_nut`, `unc_nylon_lock_nut`, `sae_flat_washer` (sizes "#2-56", "1/4-20" …).
  Screw `dimensions` also list the counterbore / countersink of the Hole feature. Standard numbers work too ("ISO 4762", "DIN 6923").
* `insert_standard_part {part, size?, length?, thread?, detailed?, plane?|hole?, position?, offset?, rotation?, flip?, op?, assembly?, at?}` —
  a parametric **StandardPart** feature, a separate part by default (`op: "new"`). The part's *insertion frame*: z = 0
  where it meets the face, +Z out of the face — screw heads sit on the face with the shank going in (countersunk and
  set screws, pins and inserts have their top at z = 0 and go in; nuts, washers and bearings sit on the face).
  **`hole`** (cylindrical face selector) centres the part on that hole at its open end — through holes: the end along
  the axis (usually the top); `flip: true` uses the other end (a nut under the plate). `offset` moves along the axis
  (e.g. `"1.6 mm"` = on top of an M6 washer). `thread: "modeled"` cuts a real ISO thread (slower); default cosmetic
  (a thread annotation, also drawn by `render_view`). `op: "remove"` cuts the part's shape (e.g. a nut pocket).
  With `assembly` (name or id) the part becomes an instance there (+ a mate connector "Insertion" on its insertion
  frame; fasten it to a hole's top-edge connector without flip); returns `instance` / `connector` ids.
* `fit {hole?, shaft?, preset?, gap?, side?}` — a **Fit** feature that offsets mating faces drawn at the same nominal
  size: `hole` = bore / slot faces, `shaft` = pin / tab faces (cylinders, or planes bounded by perpendicular faces;
  they may be on different parts). 3D-print presets give the gap **per side**: `press` 0, `tight` 0.1, `snug` 0.15
  (default), `sliding` 0.25, `loose` 0.4 mm, `custom` = `gap`; ISO 286 `H7/g6`, `H7/h6`, `H7/p6`, `H11/c11` use the
  middle of both tolerance zones for the nominal Ø (`side: "split"` = each part its own zone). `side`: `hole`
  (default, the hole grows) | `shaft` (shrinks) | `split`. The result's `fit` reports `hole_removal` / `shaft_removal`
  (radius change per side; negative = material added, e.g. a p6 press-fit shaft).

**Section views and 3D-print checks** (never change the model unless `apply`):
* `render_view {..., section}` cuts the picture without touching the model:
  `"section": "Front"` (or `"Top"`, `"Right"`), `{"plane": "Top" | {"face": FS},
  "offset": Q, "flip": true}`, `{"normal": [x,y,z], "origin": [x,y,z]}`, or up to
  three planes `{"planes": [..], "mode": "keep_inside" | "cut_corner"}`. The side the
  plane normal points to is removed (Front = −Y, Top = +Z, Right = +X); cut faces get
  solid hatched caps and the result has `section_area` (mm² in document units) — a
  quick way to measure a cross-section.
* `render_view {..., overlay: "overhang" | "thickness"}` colours faces needing support
  (orange = overhang, magenta = flat underside, blue = on the bed) or walls thinner
  than `min_wall` (red, yellow = < 1.5×; purple = hole/pin too small); use an object
  `{"type": "overhang", "build_direction": "-Z", "overhang_angle": 50}` for options.
  The `legend` comes back with the image. `view: "iso_bottom"` shows undersides.
* `print_check {bodies?, build_direction?, overhang_angle?, min_wall?, min_hole?,
  min_pin?, bed?, density?, filament_diameter?}` → per part: volume, `filament_m` /
  `filament_g` (solid, 100 % infill), `size` along the bed axes, `fits_bed`,
  `watertight`, `manifold`, `overhang.{support_area, faces}`, `thickness.{min,
  thin_area, faces}`, `small_features`, plain `warnings`; `printable` is true when
  there are no warnings. Defaults: +Z up, 45° from vertical, 0.8 mm walls (two
  0.4 mm lines), Ø2 mm holes/pins, 220×220×250 mm bed, PLA 1.24 g/cm³, 1.75 mm.
* `suggest_orientation {..., apply?: n, rotate?: true}` → top 3 `candidates` (each
  large flat face down + the 6 axis directions) with `build_direction`, `face_down`,
  support/height/bed contact and the rotation about X then Y. `apply: 1` adds
  Transform features so the part lies on z = 0 printed in +Z.
* `split_for_bed {..., bed?, apply?: true, dowels?: true | {diameter, length,
  clearance, per_island, pins}}` → `cuts` (each placed where the cross-section is
  smallest within its slack) and, when applied, one "Split for print" feature and the
  resulting `parts` with `fits_bed`. Dowels: holes on both halves (hole Ø = pin Ø +
  2 × clearance, default 4 mm pin, 12 mm long, 0.15 mm gap) plus the pins as parts.

Typical loop: `print_check` → if `fits_bed` is false `split_for_bed {"dowels": true}`;
if `support_area` is large try `suggest_orientation {"apply": 1}`; look with
`render_view {"overlay": "overhang", "view": "iso_bottom"}`.

**Meta**: `describe_schema {command?, all?}` · `batch {commands, stop_on_error?}`.

## 4. Selectors

**Faces** (`FS`): face id · `"top"|"bottom"|"front"|"back"|"left"|"right"` (the
outermost planar face facing +Z/−Z/−Y/+Y/+X/−X) · `"all"` · list = union ·
object, fields ANDed:

| field | meaning |
|---|---|
| `body` | only this body |
| `type` | `plane`, `cylinder`, `cone`, `sphere`, `torus`, `other` |
| `normal` | planar faces with this outward normal: `"+Z"`, `"-x"`, `[0,0,1]` (`tolerance_deg`, default 1) |
| `radius` | cylinder/sphere radius (torus: tube radius), ±1% |
| `created_by` | faces made by this feature; `role`: `start_cap`, `end_cap`, `side`, `fillet`, … |
| `extreme` | `"max"`/`"min"`: keep the faces furthest along `along` (default: `normal`, else +Z) |
| `largest` / `smallest` | keep one face by area |
| `near` | keep the single face closest to `[x,y,z]` |
| `or` | union of sub-selectors (other fields still filter) |

**Edges** (`ES`): edge id · `"all"` · list · object with `body`, `type` (`line`,
`circle` = circles and arcs, `arc`, `full_circle`, `other`), `radius`, `length`,
`parallel_to` (straight edges), `perpendicular_to`, `axis` (circle axis),
`of_face: FS` (edges bounding those faces), `between: [FS, FS]` (edges shared by
the two face sets), `created_by`, `near`, `extreme`/`along` (default +Z), `or`.

Examples: top outline edges `{"of_face": "top", "type": "line"}`; hole edges on the
top `{"of_face": "top", "type": "circle"}`; vertical edges `{"parallel_to": "Z"}`;
the edge between two faces `{"between": ["top", "front"]}`; the 5 mm holes
`{"type": "cylinder", "radius": "2.5 mm"}`. Commands needing exactly one face (sketch
plane, `up_to`) fail with the candidate ids when a selector is ambiguous — add
`near`, `largest` or `extreme`.

## 5. Worked example: L-bracket with holes and fillets

Same as `examples/ai/bracket_with_fillets.json` (run it with `cadforall-cli run`).

```json
{"cmd": "new_document", "name": "L bracket"}
{"cmd": "set_variable", "name": "t", "value": "8 mm"}
```
Draw the L profile on the Front plane (sketch x = world X, sketch y = world Z),
pin it to the origin and dimension it:
```json
{"cmd": "create_sketch", "name": "L profile", "plane": "Front",
 "entities": [{"polyline": {"points": [[0,0],[60,0],[60,8],[8,8],[8,50],[0,50]], "closed": true}}],
 "constraints": [
   {"coincident": ["0.pt0", "origin"]},
   {"horizontal": ["0.seg0", "0.seg2"]}, {"vertical": ["0.seg1", "0.seg3", "0.seg5"]},
   {"length": "0.seg0", "value": "60 mm"}, {"length": "0.seg5", "value": "50 mm"},
   {"length": "0.seg1", "value": "#t"}, {"hdistance": ["0.pt4", "0.pt5"], "value": "#t"}]}
```
The result lists one region. Extrude it 40 mm centred on the plane:
```json
{"cmd": "extrude", "name": "Bracket", "depth": "40 mm", "symmetric": true}
```
→ body volume 32640 mm³, bbox x 0..60, y −20..20, z 0..50. Two holes through the
base, drawn on the Top plane and cut through everything:
```json
{"cmd": "create_sketch", "name": "Base holes", "plane": "Top",
 "entities": [{"circle": {"center": [40, -10], "diameter": 6}}, {"circle": {"center": [40, 10], "diameter": 6}}]}
{"cmd": "extrude", "op": "remove", "through_all": true}
```
A hole through the upright from the Right plane (sketch x = Y, sketch y = Z):
```json
{"cmd": "create_sketch", "name": "Upright hole", "plane": "Right", "entities": [{"circle": {"center": [0, 32], "diameter": 8}}]}
{"cmd": "extrude", "op": "remove", "through_all": true}
```
Round the inside corner (concave → adds material) and the outside heel:
```json
{"cmd": "fillet", "edges": {"parallel_to": "Y", "near": [8, 0, 8]}, "radius": "5 mm"}
{"cmd": "fillet", "edges": {"parallel_to": "Y", "near": [0, 0, 0]}, "radius": "10 mm"}
```
Check and deliver:
```json
{"cmd": "render_view", "view": "iso", "highlight": {"edges": {"type": "circle"}}}
{"cmd": "mass_properties", "density": 2.7}
{"cmd": "save", "path": "bracket.cadfa"}
{"cmd": "export", "path": "bracket.step"}
{"cmd": "export", "path": "bracket.stl", "quality": "ultra"}
{"cmd": "export", "path": "bracket.3mf", "chord_tol": 0.002}
{"cmd": "export", "path": "bracket.pdf"}
```
Make it parametric afterwards: `set_variable {"name": "t", "value": "10 mm"}`
rebuilds everything; `changes` tells you if a feature broke.

## 6. Error recovery tips

* `feature_failed` → nothing was added. Read the hint: typically a cut misses the
  body (`"direction": "reverse"` or a different plane/depth), a fillet/shell is too
  large (smaller radius/thickness, fewer edges), or a reference vanished.
* `not_found` for a selector → run `list_faces`/`list_edges` (optionally with
  `select`) or `render_view` with `highlight` to see what exists.
* Ambiguous selector (`invalid_value`, "matches N faces") → add `near`,
  `largest`, `extreme`, or use one of the listed ids.
* Over-constrained sketch → drop the redundant constraint (rectangles already
  have horizontal/vertical constraints; `equal` + two dimensions conflicts).
* A sketch without regions → `get_sketch` shows `open_chains`; close them
  (polyline `"closed": true`, or coincident end points).
* `changes.new_errors` after an edit → fix those features (`get_feature`,
  `update_feature`) or `undo`.
* `busy` over the live link → the user has a dialog/sketch open; wait and retry.
* When lost: `info`, then `render_view`. Undo is always safe.

---

## Connect a local AI (for humans)

Everything runs on your computer; nothing is sent anywhere. Build the CLI once:

```sh
cargo build --release -p cad-automation          # → target/release/cadforall-cli
# Windows (cross): cargo build --release --target x86_64-pc-windows-gnu -p cad-automation
```

**MCP clients** (any MCP-capable chat app or agent that works with local models via
Ollama, LM Studio, llama.cpp, …) start the server as a subprocess over stdio. Most
use this `mcpServers` JSON format (LM Studio `mcp.json`, Claude-Desktop-style configs,
Cursor/Continue/Cline-style configs):

```json
{
  "mcpServers": {
    "cadforall": {
      "command": "/home/you/cadproject/target/release/cadforall-cli",
      "args": ["mcp"]
    }
  }
}
```

Windows:

```json
{
  "mcpServers": {
    "cadforall": {
      "command": "C:\\Tools\\CADforALL\\cadforall-cli.exe",
      "args": ["mcp"]
    }
  }
}
```

* `"args": ["mcp", "--doc", "/path/part.cadfa"]` starts from an existing document
  (the AI saves with the `save` tool).
* **Watch the AI work in the GUI:** in CADforALL open Settings → General, turn on
  **Allow local AI control** (off by default; listens on 127.0.0.1 only, port
  47820 by default) and use `"args": ["mcp", "--live"]`. The GUI writes a random
  token to `ai-link.json` in its config folder (path shown in the settings);
  the CLI reads it and must present it first. Every AI change appears in the
  feature tree and can be undone with Ctrl+Z. Opening/creating documents is
  refused over the link, and relative file paths are resolved against the GUI's working
  folder (use absolute paths). Turn the setting off to disconnect.
* Small models do better with fewer tools; the full list is ~45 tools. The
  `instructions` field and every tool description contain an example.

**Without MCP** (scripts, custom agents):

```sh
cadforall-cli run examples/ai/plate_with_holes.json --save plate.cadfa
cadforall-cli exec '{"cmd":"info"}' --doc plate.cadfa
cadforall-cli repl              # JSON lines in, one JSON response per line out
cadforall-cli repl --live       # same, against the running GUI
cadforall-cli export plate.cadfa plate.stl --quality ultra   # mesh quality: model/draft/standard/fine (default)/ultra, or --chord-tol MM
cadforall-cli schema            # every command's JSON schema
```
