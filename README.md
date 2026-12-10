# CADforALL

A standalone, fully local, Onshape-style **parametric CAD** program written in Rust.
No installer, no account, no internet connection — one portable executable.

## Download / run
| Platform | Folder | Run |
|---|---|---|
| Windows 11 (x64) | [`CADforALL-windows-x64/`](CADforALL-windows-x64) | `CADforALL.exe` |
| Linux (x86-64, glibc 2.28+, Wayland or X11) | [`CADforALL-linux-x64/`](CADforALL-linux-x64) | `./cadforall` (try `--demo-model`) |

Each folder also contains `cadforall-cli` (headless/scripting + MCP server for local AI tools) and the complete source code in `source/`.

## Highlights
Feature history with rollback, constrained sketcher (with text and image underlays), extrude/revolve/sweep/loft,
fillets (incl. variable radius) and chamfers, shell, booleans, patterns, holes (counterbore/countersink/tapped),
gears (spur, helical, herringbone, internal, rack, bevel, worm), threads, standard parts library, print fits,
direct face edits, section view, 3D-print analysis, assemblies with mates, 2D drawings,
STEP/STL/3MF/OBJ/glTF/DXF import & export, fully customizable themes and keybindings.

## License
Apache-2.0 — see [LICENSE](LICENSE).
