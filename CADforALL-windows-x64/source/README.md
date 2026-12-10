# CADforALL

A standalone, fully local, Onshape-style **parametric CAD** program written in Rust.
No installer, no accounts, no internet — one portable executable for Linux and Windows 11.

![CADforALL](docs/screenshot-demo.png)

## Features
- Feature history tree with rollback bar, suppress, reorder, edit-in-place, undo/redo
- Constrained 2D sketcher: lines, rectangles, circles, arcs, ellipses, splines, polygons, slots;
  trim/extend/offset/fillet/chamfer/mirror/patterns; all geometric constraints and dimensions with live solving
- Sketch text: any string in Liberation Sans/Serif/Mono (bundled, OFL) or an installed font, cap height (or a variable), bold/italic, alignment, rotation, spacing; letters are regions → emboss (Extrude Add) / engrave (Extrude Remove)
- Image underlays: PNG/JPEG reference pictures on a sketch plane (stored in the file), opacity, lock, two-point scale calibration
- Variables and unit-aware expressions everywhere (`#width / 2 + 3 mm`)
- Extrude (blind / symmetric / up-to-face / through-all, two-sided, draft), revolve, sweep, loft
- Direct face edits on any body (also imported STEP): offset, move, replace, delete with heal, draft
- Fillet (variable radius, sphere/setback corner blends), chamfer, shell, booleans, linear/circular patterns, mirror, transform, split, primitives
- Gears (one Gear button: spur, helical, herringbone, internal/ring, rack, bevel, worm, worm wheel; involute teeth with undercut, bore with DIN 6885 keyway / D-flat, hub) and threads (ISO metric coarse/fine, UNC, UNF, custom; internal/external, modeled or cosmetic)
- Hole feature: simple / counterbore / countersink / counterdrill, clearance (ISO 273, ASME B18.2.8; close/normal/loose fit) or tapped (ISO metric, UNC/UNF; cosmetic or modeled thread), counterbore/countersink sized from the screw head (ISO 4762, ISO 7380, ISO 1207, ISO 10642), blind (118° drill point or flat) / up to next / through all, many holes per feature at sketch points or clicked face points; drawing hole callouts ("⌀6.6 THRU, ⌴ ⌀11 ↧ 6.5")
- Standard parts library (Standard part button / Insert menu): ISO 4762/4014/4017/7380/10642/4026 screws, ISO 4032/7040 nuts, ISO 7089 and DIN 127 washers, heat-set inserts, ball bearings (6xx/60xx/62xx/MR), ISO 8734 dowels, UNC screws/nuts/SAE washers, plus flange bolts/nuts, square, wing, cap and T-slot nuts, thumb screws, screws for plastics, hex standoffs, threaded rod, circlips, E-clips, shaft collars and inch button/flat heads (M1.6 and up) — size and standard length lists, cosmetic or modeled threads, placed on a plane or centred in a hole; into assemblies with a ready mate connector
- Fit feature: 3D-print clearance presets (press/tight/snug/sliding/loose, calibrated in Settings) and ISO 286 fits (H7/g6, H7/h6, H7/p6, H11/c11) applied to mating holes/pins or slots/tabs
- Construction planes and axes, sketch on faces
- Assemblies with mate connectors and mates (fastened, revolute, slider, cylindrical, planar, ball, pin-slot, parallel, tangent), animation, interference, BOM, exploded view
- 2D drawings: base/projected/section/detail views with hidden lines, dimensions, notes; SVG/DXF/PDF export
- Measure and mass properties
- Live section view (View → Section view, Alt+X): up to three cut planes (default planes, a face, or custom), drag the arrow in the viewport to move the cut, solid hatched caps, box section; picking ignores the cut-away part; the model is not changed
- Analyze for printing (Tools): overhang map for any build direction, wall-thickness map, too-small holes/pins, volume and filament use, watertightness, best-orientation suggestions (apply = rotate the part onto the bed), split for the bed with alignment dowel holes and pins
- Import/export: STEP, STL, OBJ, 3MF, glTF/GLB, DXF (sketches), SVG
- Output fineness: per-document model resolution (Tools → Model resolution…), mesh exports at a chosen quality (default Print (fine): ≤ 0.003 mm surface deviation, down to 0.0005 mm), exact STEP surfaces also after booleans
- **AI friendly, fully offline:** JSON command protocol, headless `cadforall-cli` (scripts, REPL), MCP server for local AI clients, optional live link so an AI drives the open GUI while you watch (see `docs/AI_GUIDE.md`)
- Settings window for everything: UI scale, fonts, units, colours, fully editable themes (Dark & Light built in), keybindings, mouse, viewport, quality

## Build
```bash
./scripts/build-linux.sh      # → dist/cadforall + dist/cadforall-cli
./scripts/build-windows.sh    # → dist/CADforALL.exe + dist/cadforall-cli.exe (needs mingw-w64-gcc)
cargo test --workspace
```
Try `dist/cadforall --demo-model` for a sample parametric part.

## Documentation
- `docs/ARCHITECTURE.md` — crate map and data flow
- `docs/DECISIONS.md` — every design decision and why
- `docs/DEVLOG.md` — development journal: problems hit and fixes
- `docs/AI_GUIDE.md` — for AI agents (and how to connect a local AI); examples in `examples/ai/`

## License
CADforALL is licensed under the [Apache License, Version 2.0](LICENSE).
Bundled Liberation fonts are under the SIL Open Font License 1.1 (`assets/fonts/liberation/LICENSE-OFL-1.1.txt`).
