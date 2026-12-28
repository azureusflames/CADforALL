//! The command engine: applies protocol commands to a `cad_model::Session`.
//!
//! [`Engine`] holds only tiny per-client state (active part studio, file
//! base directory, permissions); the session is passed in, so the same engine
//! drives a headless session (CLI/MCP) or the GUI's open document (live link).

mod ctx;
mod document;
mod features;
mod patch;
mod regen_report;
mod variables;

pub use ctx::{expr_err as ctx_expr_err, r6, Ctx};
pub use regen_report::RegenSnapshot;

use crate::protocol::{parse_request, response, CmdError, CmdResult, Command, ErrorCode, Outcome};
use cad_model::{ItemId, Session};
use serde_json::{json, Value};
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;

/// Per-client automation state.
#[derive(Clone, Debug)]
pub struct Engine {
    /// Active part studio (None = the first one).
    pub studio: Option<ItemId>,
    /// Relative paths are resolved against this directory (default: cwd).
    pub base_dir: Option<PathBuf>,
    /// May `new_document` / `open` replace the session? (false over the live link)
    pub allow_replace_document: bool,
}

impl Default for Engine {
    fn default() -> Self {
        Engine { studio: None, base_dir: None, allow_replace_document: true }
    }
}

impl Engine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Execute one raw JSON request and return the JSON response. Never panics.
    pub fn execute(&mut self, session: &mut Session, raw: &Value) -> Value {
        let (id, cmd) = parse_request(raw);
        let r = cmd.and_then(|c| self.run_guarded(session, c));
        response(id.as_ref(), r)
    }

    /// Execute a JSON text line (parse errors become error responses).
    pub fn execute_str(&mut self, session: &mut Session, line: &str) -> Value {
        match serde_json::from_str::<Value>(line) {
            Ok(v) => self.execute(session, &v),
            Err(e) => response(None, Err(CmdError::bad(format!("invalid JSON: {e}")))),
        }
    }

    /// Run a typed command, converting panics into `internal` errors.
    pub fn run_guarded(&mut self, session: &mut Session, cmd: Command) -> CmdResult<Outcome> {
        match std::panic::catch_unwind(AssertUnwindSafe(|| self.run(session, cmd))) {
            Ok(r) => r,
            Err(p) => {
                let msg = p
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_else(|| "unknown panic".into());
                Err(CmdError::new(ErrorCode::Internal, format!("internal error: {msg}"))
                    .with_hint("this is a bug in CADforALL; try `undo` and a different approach"))
            }
        }
    }

    /// Run a typed command.
    pub fn run(&mut self, session: &mut Session, cmd: Command) -> CmdResult<Outcome> {
        if let Command::Batch(b) = cmd {
            return self.batch(session, b.commands, b.stop_on_error);
        }
        if let Command::DescribeSchema(d) = &cmd {
            return crate::schema::describe(d).map(Outcome::new);
        }
        let read_only = cmd.is_read_only();
        let before = (!read_only).then(|| RegenSnapshot::take(session));
        let mut c = Ctx { engine: self, session };
        let result = c.dispatch(cmd)?;
        let changes = before.and_then(|b| b.diff(c.session));
        Ok(Outcome { result, changes })
    }

    fn batch(&mut self, session: &mut Session, commands: Vec<Value>, stop: bool) -> CmdResult<Outcome> {
        let mut results = Vec::new();
        let mut failed = None;
        for (i, raw) in commands.iter().enumerate() {
            if raw.get("cmd").and_then(|c| c.as_str()) == Some("batch") {
                results.push(response(None, Err(CmdError::bad("nested batch is not allowed"))));
                failed.get_or_insert(i);
                if stop {
                    break;
                }
                continue;
            }
            let r = self.execute(session, raw);
            let ok = r["ok"].as_bool().unwrap_or(false);
            results.push(r);
            if !ok {
                failed.get_or_insert(i);
                if stop {
                    break;
                }
            }
        }
        let n = results.len();
        let mut out = json!({"results": results, "completed": n, "total": commands.len()});
        if let Some(i) = failed {
            out["first_error_at"] = json!(i);
        }
        Ok(Outcome::new(out))
    }

    /// Resolve a user path against the base directory.
    pub fn path(&self, p: &str) -> PathBuf {
        let pb = PathBuf::from(p);
        match &self.base_dir {
            Some(b) if pb.is_relative() => b.join(pb),
            _ => pb,
        }
    }
}

impl Ctx<'_> {
    fn dispatch(&mut self, cmd: Command) -> CmdResult<Value> {
        use Command::*;
        match cmd {
            NewDocument(a) => self.new_document(a),
            Open(a) => self.open(a),
            Save(a) => self.save(a),
            Info(_) => self.info(),
            SetUnits(a) => self.set_units(a),
            SetResolution(a) => self.set_resolution(a),
            SetActiveStudio(a) => self.set_active_studio(a),
            ListFeatures(_) => self.list_features(),
            GetFeature(a) => self.get_feature(a),
            AddFeature(a) => self.add_feature_cmd(a),
            UpdateFeature(a) => self.update_feature_cmd(a),
            DeleteFeature(a) => self.delete_feature(a),
            RenameFeature(a) => self.rename_feature(a),
            Suppress(a) => self.suppress(a),
            SetRollback(a) => self.set_rollback(a),
            MoveFeature(a) => self.move_feature(a),
            Undo(_) => self.undo(),
            Redo(_) => self.redo(),
            SetVariable(a) => self.set_variable(a),
            ListVariables(_) => self.list_variables(),
            DeleteVariable(a) => self.delete_variable(a),
            CreateSketch(a) => self.create_sketch(a),
            AddSketchEntities(a) => self.add_sketch_entities(a),
            AddSketchConstraint(a) => self.add_sketch_constraint(a),
            GetSketch(a) => self.get_sketch(a),
            AddImageUnderlay(a) => self.add_image_underlay(a),
            Extrude(a) => self.extrude(*a),
            Revolve(a) => self.revolve(a),
            Fillet(a) => self.fillet(a),
            Chamfer(a) => self.chamfer(a),
            Shell(a) => self.shell(a),
            Pattern(a) => self.pattern(*a),
            Mirror(a) => self.mirror(a),
            Primitive(a) => self.primitive(*a),
            Boolean(a) => self.boolean(a),
            Gear(a) => self.gear(*a),
            Thread(a) => self.thread(*a),
            Hole(a) => self.hole(*a),
            OffsetFace(a) => self.offset_face(a),
            MoveFace(a) => self.move_face(a),
            DeleteFace(a) => self.delete_face(a),
            ReplaceFace(a) => self.replace_face(a),
            Draft(a) => self.draft(a),
            ListStandardParts(a) => self.list_standard_parts(a),
            InsertStandardPart(a) => self.insert_standard_part(*a),
            Fit(a) => self.fit(a),
            ListFaces(a) => self.list_faces(a),
            ListEdges(a) => self.list_edges(a),
            Select(a) => self.select_cmd(a),
            Measure(a) => self.measure(a),
            MassProperties(a) => self.mass_properties(a),
            BoundingBox(a) => self.bounding_box(a),
            Export(a) => self.export(a),
            Import(a) => self.import(a),
            RenderView(a) => self.render_view(*a),
            PrintCheck(a) => self.print_check(a),
            SuggestOrientation(a) => self.suggest_orientation(a),
            SplitForBed(a) => self.split_for_bed(a),
            DescribeSchema(_) | Batch(_) => Err(CmdError::bad("handled elsewhere")),
        }
    }
}

/// Convenience runner owning its session (CLI, MCP, tests).
#[derive(Default)]
pub struct Automation {
    pub engine: Engine,
    pub session: Session,
}

impl Automation {
    pub fn new(session: Session) -> Self {
        Automation { engine: Engine::default(), session }
    }
    pub fn execute(&mut self, raw: &Value) -> Value {
        self.engine.execute(&mut self.session, raw)
    }
    pub fn execute_str(&mut self, line: &str) -> Value {
        self.engine.execute_str(&mut self.session, line)
    }
}
