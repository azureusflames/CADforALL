//! `hole` command docs.

use super::CmdDoc;
use crate::schema::build::*;
use serde_json::json;

pub fn hole_cmds() -> Vec<CmdDoc> {
    vec![CmdDoc {
        name: "hole",
        summary: "Hole feature: one or more holes at points on a planar face (`face` + `points` [[x, y], …] in the face frame = world X/Y on top/bottom faces, or [x, y, z] world points; default the face centre) and/or at the standalone points (else circle centres) of a `sketch`. Direction: into the material (`flip` to reverse). Sizes come from tables: clearance ISO 273 (metric) / ASME B18.2.8 (inch) with fit close/normal/loose (M6 normal = Ø6.6), tapped = tap drill + thread (M6: Ø5, cosmetic by default), counterbore/countersink from the screw head (socket head ISO 4762: M6 cbore Ø11 × 6.5; countersunk ISO 10642: M6 Ø12.4 × 90°). Every derived value can be overridden. End: through (default), blind (`depth`, 118° drill point unless flat_bottom) or up_to_next. The result's `hole.callout` is the drawing callout, e.g. \"4X ⌀6.6 THRU, ⌴ ⌀11 ↧ 6.5\".",
        schema: || {
            obj(&[
                ("face", any(FACE_SEL), false),
                ("points", array(json!({"type": "array", "items": {"type": "number"}}), "Points on the face: [x, y] (face frame) or [x, y, z] (world)"), false),
                ("sketch", feature("Sketch (id or name) whose points / circle centres are the hole locations"), false),
                ("type", enum_s(&["simple", "counterbore", "countersink", "counterdrill"], "Default simple"), false),
                ("purpose", enum_s(&["clearance", "tapped", "custom"], "Default clearance; custom = plain `diameter`"), false),
                ("tapped", boolean("Shorthand for purpose tapped"), false),
                ("standard", enum_s(&["metric", "metric_fine", "unc", "unf"], "Default metric (inch sizes like \"1/4-20\" imply unc)"), false),
                ("size", string("\"M6\", \"M10x1\", \"1/4-20\" (default M6)"), false),
                ("fit", enum_s(&["close", "normal", "loose"], "Clearance fit (default normal)"), false),
                ("head", enum_s(&["socket_head", "button_head", "cheese_head", "countersunk"], "Screw head that sizes the counterbore / countersink"), false),
                ("diameter", qty("Hole Ø override (alone: custom hole)"), false),
                ("cbore_diameter", qty("Counterbore Ø override"), false),
                ("cbore_depth", qty("Counterbore depth override"), false),
                ("csink_diameter", qty("Countersink Ø override"), false),
                ("csink_angle", qty("Countersink angle override (e.g. \"82 deg\")"), false),
                ("cdrill_diameter", qty("Counterdrill Ø"), false),
                ("cdrill_depth", qty("Counterdrill depth"), false),
                ("cdrill_angle", qty("Counterdrill angle (118°)"), false),
                ("end", enum_s(&["through", "blind", "up_to_next"], "Default through (blind when depth is given)"), false),
                ("depth", qty("Blind depth of the full diameter"), false),
                ("flat_bottom", boolean("Flat bottom instead of the drill point"), false),
                ("tip_angle", qty("Drill point angle (default 118 deg)"), false),
                ("tap_depth", qty("Thread length (default: depth − 3 pitches, or the full hole)"), false),
                ("thread", enum_s(&["cosmetic", "modeled"], "Tapped holes: default cosmetic"), false),
                ("flip", boolean("Reverse the direction"), false),
                ("targets", bodies("Bodies to drill (default: all touched)"), false),
                ("name", string("Feature name"), false),
                ("keep_on_error", boolean("Keep the feature even if it fails"), false),
            ])
        },
        example: || json!({"cmd": "hole", "face": "top", "points": [[-30, -15], [30, -15]], "type": "counterbore", "size": "M6"}),
    }]
}
