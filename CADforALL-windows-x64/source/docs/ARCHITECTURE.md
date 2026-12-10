# CADforALL Architecture

```
cad-app (GUI, egui/wgpu)
   │  uses Session API, renders tessellations, edits features
cad-model ── document, feature history, regen engine, undo, native file, measure
   ├── cad-mech ──── gears (involute, rack, bevel, worm) + threads → solids via cad-kernel
   ├── cad-kernel ── B-rep solids, feature builders, tessellation, fillet/chamfer/shell
   │      ├── cad-geom ── curves (2D/3D), surfaces, NURBS, profiles (Region2)
   │      └── cad-mesh ── triangle meshes, robust booleans, BVH, queries
   ├── cad-sketch ── constrained 2D sketches, solver, region detection, text, image underlays
   │      └── cad-text ── fonts + glyph outlines (text → Curve2 loops)
   ├── cad-expr ──── variables, unit-aware expressions
   ├── cad-assembly ─ instances, mate connectors, mate solver
   └── cad-drawing ── projected/section views, HLR, dimensions, SVG/DXF/PDF
cad-io ── STL, OBJ, 3MF, STEP, glTF/GLB, DXF, SVG
cad-inspect ── section views (clip planes, caps, hatch) + 3D-print checks (overhang, wall thickness, orientation, split for bed)
cad-automation ── JSON command protocol over Session; cadforall-cli, MCP server, GUI live link (docs/AI_GUIDE.md)
cad-core ── math, Plane/Axis, units, tolerances, persistent names (used by all)
```

## Data flow
1. The user edits the **Document** through the **Session** (every edit = one undo step).
2. **Regeneration** replays the active features (up to the rollback bar). Each feature
   executor resolves its references (planes, regions, faces, edges by persistent tag),
   evaluates its expressions, calls the kernel, and combines results into bodies.
   The state after each feature is cached; only features after a change re-run.
   Regeneration runs inside the document's model resolution
   (`cad_kernel::with_resolution`, ADR-025); mesh exports regenerate a copy at
   the export quality on a worker thread.
3. The GUI takes each body's built mesh (`cad_kernel::tessellate`) as display mesh whose
   triangles carry face ids → used for picking faces; B-rep edges are drawn and picked
   as polylines carrying `EdgeTag`s.

## Key conventions
* Units: mm and radians internally.
* Persistent names: see ADR-004 in `DECISIONS.md`.
* Every crate documents its public contract at the top of `lib.rs`.
