//! `cadforall-cli`: headless CADforALL (scripts, REPL, MCP server). See `cad_automation::cli`.

fn main() {
    let code = cad_automation::cli::main_with_args(std::env::args().skip(1).collect());
    std::process::exit(code);
}
