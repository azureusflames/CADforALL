//! Standard part dialog: category → part → size → length (standard list or
//! custom), thread representation, placement (plane or hole axis) and op.
//! The viewport shows the part live while the dialog is open.

use super::fields::*;
use super::Built;
use crate::icons::Icon;
use crate::scene::pick_result::SelectKind;
use crate::ui::widgets::dialog::{FeatureDialog, FieldKind, QuantityKind};
use cad_model::feature::{PartKind, StandardPartFeature, ThreadDisplay};
use cad_model::{Expr, FeatureKind, PlaneRef, Selection};
use cad_parts::{Category, PartSpec};

const THREADS: &[&str] = &["Cosmetic (fast, thread annotation)", "Modeled (real helical thread)"];
pub const CUSTOM_LENGTH: &str = "Custom…";

pub fn dialog() -> FeatureDialog {
    use QuantityKind::{Angle as A, Length as L};
    let cats: Vec<&str> = Category::ALL.iter().map(|c| c.label()).collect();
    let d = FeatureDialog::new("standard_part", "Standard part", Icon::StandardPart)
        .heading("h_part", "Part")
        .choice("category", "Category", &cats)
        .choice("part", "Part", &[])
        .choice("size", "Size", &[])
        .choice("length", "Length", &[])
        .quantity("length_custom", "Custom length", L, "20 mm")
        .choice("thread", "Thread", THREADS)
        .toggle("detailed", "Rings and balls (detailed bearing)", false)
        .info("dims", "", "")
        .heading("h_place", "Placement")
        .selection("hole", "Hole or shaft to centre on (optional)", &[SelectKind::Face], Some(1))
        .optional()
        .tip("Pick a cylindrical face: the part sits on the hole's open end, on its axis")
        .selection("plane", "Plane or planar face (empty = Top)", &[SelectKind::Plane, SelectKind::Face], Some(1))
        .optional()
        .quantity("pos_x", "Position X", L, "0 mm")
        .quantity("pos_y", "Position Y", L, "0 mm")
        .quantity("offset", "Offset along the axis", L, "0 mm")
        .quantity("rotation", "Rotation about the axis", A, "0 deg")
        .toggle("flip", "Flip (other end of a through hole / point the other way)", false)
        .heading("h_op", "Operation");
    with_targets(with_op(d))
}

pub fn options(d: &FeatureDialog, key: &str) -> Vec<String> {
    match d.field(key).map(|f| &f.kind) {
        Some(FieldKind::Choice { options, .. }) => options.clone(),
        _ => Vec::new(),
    }
}

fn set_text(d: &mut FeatureDialog, key: &str, v: &str) {
    if let Some(FieldKind::Info { text, .. }) = d.field_mut(key).map(|f| &mut f.kind) {
        *text = v.to_string();
    }
}

fn category(d: &FeatureDialog) -> Category {
    Category::ALL[choice(d, "category").min(Category::ALL.len() - 1)]
}

/// The selected part kind.
pub fn part_of(d: &FeatureDialog) -> PartKind {
    let parts = category(d).parts();
    parts.get(choice(d, "part")).copied().unwrap_or(parts[0])
}

fn size_of(d: &FeatureDialog) -> String {
    options(d, "size").get(choice(d, "size")).cloned().unwrap_or_default()
}

/// Rebuild a choice list if it changed; select `want` (by label) or `fallback`.
fn sync_options(d: &mut FeatureDialog, key: &str, opts: Vec<String>, want: Option<&str>) {
    if options(d, key) == opts {
        return;
    }
    let sel = want.and_then(|w| opts.iter().position(|o| o == w)).unwrap_or(0);
    d.set_options(key, opts, sel);
}

fn length_label(kind: PartKind, size: &str, mm: f64) -> Option<String> {
    kind.lengths(size).into_iter().find(|o| (o.mm - mm).abs() < 1e-6).map(|o| o.label)
}

/// Spec as currently shown (custom length read when parsable).
pub fn spec_of(d: &FeatureDialog) -> PartSpec {
    let kind = part_of(d);
    let size = size_of(d);
    let mut spec = PartSpec::new(kind);
    spec.size = size.clone();
    let opts = options(d, "length");
    let label = opts.get(choice(d, "length")).cloned().unwrap_or_default();
    spec.length = if label == CUSTOM_LENGTH {
        d.value("length_custom").unwrap_or(spec.length)
    } else {
        kind.lengths(&size).into_iter().find(|o| o.label == label).map(|o| o.mm).unwrap_or(spec.length)
    };
    spec.thread = if choice(d, "thread") == 1 { ThreadDisplay::Modeled } else { ThreadDisplay::Cosmetic };
    spec.detailed = flag(d, "detailed");
    spec
}

/// Keep part / size / length lists consistent with the selections above
/// them, then update visibility and the dimension read-out.
pub fn refresh(d: &mut FeatureDialog) {
    let parts: Vec<String> = category(d).parts().iter().map(|k| k.label().to_string()).collect();
    sync_options(d, "part", parts, None);
    let kind = part_of(d);
    let sizes: Vec<String> = kind.sizes().iter().map(|s| s.to_string()).collect();
    sync_options(d, "size", sizes, Some(kind.default_size()));
    let size = size_of(d);
    let mut lengths: Vec<String> = kind.lengths(&size).into_iter().map(|o| o.label).collect();
    if kind.has_length() {
        lengths.push(CUSTOM_LENGTH.into());
    }
    let default_len = kind.default_length(&size).and_then(|l| length_label(kind, &size, l));
    sync_options(d, "length", lengths, default_len.as_deref());
    let custom = options(d, "length").get(choice(d, "length")).is_some_and(|l| l == CUSTOM_LENGTH);
    for (k, v) in [
        ("length", kind.has_length()),
        ("length_custom", kind.has_length() && custom),
        ("thread", kind.has_thread()),
        ("detailed", kind == PartKind::BallBearing),
    ] {
        set_visible(d, k, v);
    }
    refresh_targets(d);
    let spec = spec_of(d);
    let dims = match cad_parts::part_info(&spec) {
        Ok(lines) => format!("{}\n{}", spec.designation(), lines.iter().map(|l| format!("{}: {}", l.label, l.text)).collect::<Vec<_>>().join("\n")),
        Err(e) => e.to_string(),
    };
    set_text(d, "dims", &dims);
}

/// Put a stored definition into the part / size / length fields.
pub fn prefill_part(d: &mut FeatureDialog, p: &StandardPartFeature) {
    let kind = p.part;
    set_choice(d, "category", Category::ALL.iter().position(|c| *c == kind.category()).unwrap_or(0));
    let parts = kind.category().parts();
    d.set_options("part", parts.iter().map(|k| k.label().to_string()).collect(), parts.iter().position(|k| *k == kind).unwrap_or(0));
    let sizes: Vec<String> = kind.sizes().iter().map(|s| s.to_string()).collect();
    let si = sizes.iter().position(|s| s.eq_ignore_ascii_case(&p.size)).unwrap_or(0);
    let size = sizes.get(si).cloned().unwrap_or_default();
    d.set_options("size", sizes, si);
    let mut lengths: Vec<String> = kind.lengths(&size).into_iter().map(|o| o.label).collect();
    if kind.has_length() {
        lengths.push(CUSTOM_LENGTH.into());
    }
    // A plain "<n> mm" matching a standard length selects it; anything else is custom.
    let mm = p.length.as_str().trim().strip_suffix("mm").and_then(|v| v.trim().parse::<f64>().ok());
    let li = match mm.and_then(|v| length_label(kind, &size, v)) {
        Some(l) => lengths.iter().position(|x| *x == l).unwrap_or(0),
        None if kind.has_length() && !p.length.as_str().trim().is_empty() => {
            set_expr(d, "length_custom", &p.length);
            lengths.len() - 1
        }
        None => kind.default_length(&size).and_then(|l| length_label(kind, &size, l)).and_then(|l| lengths.iter().position(|x| *x == l)).unwrap_or(0),
    };
    d.set_options("length", lengths, li);
    set_choice(d, "thread", usize::from(p.thread == ThreadDisplay::Modeled));
    set_flag(d, "detailed", p.detailed);
}

pub fn build(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = dialog();
    let mut refs = FieldRefs::new();
    match prefill {
        Some(FeatureKind::StandardPart(p)) => {
            prefill_part(&mut d, p);
            if let Some(h) = p.hole {
                refs.insert("hole".into(), vec![Selection::Face(h)]);
            }
            if p.plane != PlaneRef::Top {
                refs.insert("plane".into(), vec![plane_sel(&p.plane)]);
            }
            set_expr(&mut d, "pos_x", &p.position[0]);
            set_expr(&mut d, "pos_y", &p.position[1]);
            set_expr(&mut d, "offset", &p.offset);
            set_expr(&mut d, "rotation", &p.rotation);
            set_flag(&mut d, "flip", p.flip);
            set_choice(&mut d, "op", op_index(p.op.kind));
            refs.insert("targets".into(), body_sels(&p.op.targets));
        }
        _ => {
            prefill_part(&mut d, &StandardPartFeature::default());
            refs.insert("plane".into(), pre_filter(pre, |s| matches!(s, Selection::Plane(_) | Selection::Face(_))).into_iter().take(1).collect());
        }
    }
    Built { dialog: d, refs }
}

pub fn to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let spec = spec_of(d);
    let custom = options(d, "length").get(choice(d, "length")).is_some_and(|l| l == CUSTOM_LENGTH);
    let length = if !spec.kind.has_length() {
        Expr::default()
    } else if custom {
        expr(d, "length_custom")?
    } else {
        Expr::new(format!("{} mm", spec.length))
    };
    let f = StandardPartFeature {
        part: spec.kind,
        size: spec.size,
        length,
        thread: spec.thread,
        detailed: spec.detailed,
        plane: plane(refs(r, "plane")).unwrap_or(PlaneRef::Top),
        hole: faces(refs(r, "hole")).first().copied(),
        position: [expr(d, "pos_x")?, expr(d, "pos_y")?],
        offset: expr(d, "offset")?,
        rotation: expr(d, "rotation")?,
        flip: flag(d, "flip"),
        op: read_op(d, r),
    };
    Ok(FeatureKind::StandardPart(f))
}
