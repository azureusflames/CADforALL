//! Tangent-continuous edge chains.

use crate::solid::Solid;
use cad_core::{DVec3, EdgeTag};
use cad_geom::Curve3;

/// Unit tangent leaving the edge at end `at_end` (pointing away from that
/// end's vertex, into the edge).
pub(crate) fn leaving_tangent(s: &Solid, e: usize, at_end: bool) -> DVec3 {
    let ed = &s.edges[e];
    let exact = !matches!(ed.curve, Curve3::Polyline(_));
    let t = if exact {
        ed.curve.tangent_at(if at_end { 1.0 } else { 0.0 })
    } else {
        let p = &ed.points;
        let n = p.len();
        if at_end { p[n - 1] - p[n - 2] } else { p[1] - p[0] }.normalize_or_zero()
    };
    if at_end { -t } else { t }
}

fn is_exact(s: &Solid, e: usize) -> bool {
    !matches!(s.edges[e].curve, Curve3::Polyline(_))
}

/// Edges continuing `e` tangentially through its end vertex `at_end`.
pub(crate) fn tangent_neighbour(s: &Solid, e: usize, at_end: bool) -> Option<(usize, bool)> {
    let v = s.edges[e].vertices[at_end as usize]?;
    let t = leaving_tangent(s, e, at_end);
    let mut best: Option<(f64, usize, bool)> = None;
    for (o, oe) in s.edges.iter().enumerate() {
        if o == e {
            continue;
        }
        for end in [false, true] {
            if oe.vertices[end as usize] != Some(v) {
                continue;
            }
            let to = leaving_tangent(s, o, end);
            let cos = -t.dot(to);
            let lim = if is_exact(s, e) && is_exact(s, o) { 0.9994 } else { 0.985 };
            if cos > lim && best.is_none_or(|b| cos > b.0) {
                best = Some((cos, o, end));
            }
        }
    }
    best.map(|b| (b.1, b.2))
}

/// All edges tangent-connected to `edge` (including it), ordered along the
/// chain. Unknown edges yield just the input tag.
pub fn tangent_chain(s: &Solid, edge: EdgeTag) -> Vec<EdgeTag> {
    match s.edge_index(edge) {
        Some(e) => ordered_chain(s, e).0.into_iter().map(|(i, _)| s.edges[i].tag).collect(),
        None => vec![edge],
    }
}

/// Ordered chain through edge `e`: (edge, forward) list and whether it is
/// closed. `forward` = traversal follows `Edge::points`.
pub(crate) fn ordered_chain(s: &Solid, e: usize) -> (Vec<(usize, bool)>, bool) {
    if s.edges[e].is_closed() {
        return (vec![(e, true)], true);
    }
    let mut chain = vec![(e, true)];
    let mut seen = vec![e];
    // Walk forward from the end of e.
    let (mut cur, mut fwd) = (e, true);
    let mut closed = false;
    while let Some((n, n_end)) = tangent_neighbour(s, cur, fwd) {
        if n == e {
            closed = true;
            break;
        }
        if seen.contains(&n) {
            break;
        }
        seen.push(n);
        // Entering n at end `n_end`: traverse it backwards if entered at its end.
        let nf = !n_end;
        chain.push((n, nf));
        cur = n;
        fwd = nf;
    }
    if !closed {
        let (mut cur, mut fwd) = (e, false);
        while let Some((n, n_end)) = tangent_neighbour(s, cur, fwd) {
            if seen.contains(&n) {
                break;
            }
            seen.push(n);
            // Prepending: we leave n towards e at end `n_end`.
            let nf = n_end;
            chain.insert(0, (n, nf));
            cur = n;
            fwd = !nf;
        }
    }
    (chain, closed)
}
