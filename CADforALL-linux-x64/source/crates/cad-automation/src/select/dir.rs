//! Direction arguments: `"+Z"`, `"-x"`, `"Y"`, `"up"`, or `[x, y, z]`.

use crate::protocol::{CmdError, CmdResult};
use cad_core::DVec3;
use serde_json::Value;

/// Parse a direction (unit vector). A bare axis name means the positive direction.
pub fn parse_dir(v: &Value) -> CmdResult<DVec3> {
    let bad = || CmdError::bad(format!("invalid direction {v}")).with_hint("use \"+X\", \"-Y\", \"Z\", \"up\", \"down\" or a vector [x, y, z]");
    let d = match v {
        Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "x" | "+x" => DVec3::X,
            "-x" => DVec3::NEG_X,
            "y" | "+y" => DVec3::Y,
            "-y" => DVec3::NEG_Y,
            "z" | "+z" | "up" => DVec3::Z,
            "-z" | "down" => DVec3::NEG_Z,
            _ => return Err(bad()),
        },
        Value::Array(a) if a.len() == 3 => {
            let c: Vec<f64> = a.iter().filter_map(|x| x.as_f64()).collect();
            if c.len() != 3 {
                return Err(bad());
            }
            DVec3::new(c[0], c[1], c[2])
        }
        _ => return Err(bad()),
    };
    if d.length() < 1e-12 {
        return Err(CmdError::invalid("direction vector is zero"));
    }
    Ok(d.normalize())
}

/// Parse a point `[x, y, z]`.
pub fn parse_point(v: &Value) -> CmdResult<[f64; 3]> {
    let a = v.as_array().filter(|a| a.len() == 3).ok_or_else(|| CmdError::bad(format!("expected a point [x, y, z], got {v}")))?;
    let c: Vec<f64> = a.iter().filter_map(|x| x.as_f64()).collect();
    if c.len() != 3 {
        return Err(CmdError::bad(format!("expected a point [x, y, z] of numbers, got {v}")));
    }
    Ok([c[0], c[1], c[2]])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_names_and_vectors() {
        assert_eq!(parse_dir(&json!("-z")).unwrap(), DVec3::NEG_Z);
        assert_eq!(parse_dir(&json!("Y")).unwrap(), DVec3::Y);
        assert!((parse_dir(&json!([1, 1, 0])).unwrap().length() - 1.0).abs() < 1e-12);
        assert!(parse_dir(&json!("sideways")).is_err());
        assert!(parse_dir(&json!([0, 0, 0])).is_err());
    }
}
