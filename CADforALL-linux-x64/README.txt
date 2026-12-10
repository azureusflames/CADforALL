CADforALL for Linux (x86-64)
================================

A standalone, fully local parametric CAD program. No installer, no account,
no internet connection needed.

Run
---
./cadforall   (try `./cadforall --demo-model` for a sample part)
Needs glibc 2.28+ and a Vulkan or OpenGL driver; runs on Wayland or X11.

Command-line / AI automation tool: ./cadforall-cli (see source/docs/AI_GUIDE.md).

Settings are stored per user in the normal config folder:
~/.config/cadforall

Source
------
The complete source code is in `source/`. Build it with Rust (stable):

    cargo build --release -p cad-app -p cad-automation

or see source/README.md.
