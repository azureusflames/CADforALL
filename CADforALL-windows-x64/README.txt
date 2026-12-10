CADforALL for Windows 10/11 (x86-64)
================================

A standalone, fully local parametric CAD program. No installer, no account,
no internet connection needed.

Run
---
Double-click CADforALL.exe (try `CADforALL.exe --demo-model` for a sample part).
No Visual C++ runtime or other install is needed.

Command-line / AI automation tool: cadforall-cli.exe (see source/docs/AI_GUIDE.md).

Settings are stored per user in the normal config folder:
%APPDATA%\CADforALL\CADforALL\config

Source
------
The complete source code is in `source/`. Build it with Rust (stable):

    cargo build --release -p cad-app -p cad-automation

or see source/README.md.
