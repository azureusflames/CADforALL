//! Dependency-graph algorithms: cycle detection and topological order.

use std::collections::HashMap;

/// Dependency map: variable -> variables it references (only known names).
pub(crate) type Deps = HashMap<String, Vec<String>>;

/// Find a cycle reachable from `start`; returns the path `a -> b -> ... -> a`.
pub(crate) fn find_cycle_from(deps: &Deps, start: &str) -> Option<Vec<String>> {
    let mut path: Vec<String> = Vec::new();
    let mut done: Vec<String> = Vec::new();
    dfs(deps, start, &mut path, &mut done)
}

fn dfs(deps: &Deps, node: &str, path: &mut Vec<String>, done: &mut Vec<String>) -> Option<Vec<String>> {
    if let Some(i) = path.iter().position(|p| p == node) {
        let mut cyc = path[i..].to_vec();
        cyc.push(node.to_string());
        return Some(cyc);
    }
    if done.iter().any(|d| d == node) {
        return None;
    }
    path.push(node.to_string());
    for d in deps.get(node).into_iter().flatten() {
        if let Some(c) = dfs(deps, d, path, done) {
            return Some(c);
        }
    }
    path.pop();
    done.push(node.to_string());
    None
}

/// Kahn's algorithm, stable with respect to `order`. Returns the evaluable
/// names in dependency order plus the names blocked by cycles.
pub(crate) fn topo_order(order: &[String], deps: &Deps) -> (Vec<String>, Vec<String>) {
    let mut remaining: HashMap<&str, usize> =
        order.iter().map(|n| (n.as_str(), deps.get(n).map_or(0, Vec::len))).collect();
    let mut sorted = Vec::with_capacity(order.len());
    loop {
        let ready: Vec<&String> = order.iter().filter(|n| remaining.get(n.as_str()) == Some(&0)).collect();
        if ready.is_empty() {
            break;
        }
        for n in ready {
            remaining.remove(n.as_str());
            sorted.push(n.clone());
            for (user, ds) in deps {
                if let Some(c) = remaining.get_mut(user.as_str()) {
                    *c -= ds.iter().filter(|d| *d == n).count();
                }
            }
        }
    }
    let blocked = order.iter().filter(|n| remaining.contains_key(n.as_str())).cloned().collect();
    (sorted, blocked)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deps(pairs: &[(&str, &[&str])]) -> Deps {
        pairs.iter().map(|(k, v)| (k.to_string(), v.iter().map(|s| s.to_string()).collect())).collect()
    }

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn topo() {
        let d = deps(&[("a", &["b"]), ("b", &["c"]), ("c", &[])]);
        let (s, b) = topo_order(&names(&["a", "b", "c"]), &d);
        assert_eq!(s, names(&["c", "b", "a"]));
        assert!(b.is_empty());
    }

    #[test]
    fn cycles() {
        let d = deps(&[("a", &["b"]), ("b", &["a"]), ("c", &["a"]), ("d", &[])]);
        let (s, b) = topo_order(&names(&["a", "b", "c", "d"]), &d);
        assert_eq!(s, names(&["d"]));
        assert_eq!(b, names(&["a", "b", "c"]));
        assert_eq!(find_cycle_from(&d, "a").unwrap(), names(&["a", "b", "a"]));
        assert_eq!(find_cycle_from(&d, "c").unwrap(), names(&["a", "b", "a"]));
        assert!(find_cycle_from(&d, "d").is_none());
        let selfref = deps(&[("x", &["x"])]);
        assert_eq!(find_cycle_from(&selfref, "x").unwrap(), names(&["x", "x"]));
    }
}
