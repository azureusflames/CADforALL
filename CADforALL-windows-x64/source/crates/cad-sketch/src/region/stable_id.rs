//! Stable region ids from loop signatures.

use super::assemble::SigItem;
use super::SketchRegion;

fn fnv(h: &mut u64, v: u64) {
    for b in v.to_le_bytes() {
        *h ^= b as u64;
        *h = h.wrapping_mul(0x100000001b3);
    }
}

/// Lexicographically smallest rotation (loops have no canonical start).
fn canonical(sig: &[SigItem]) -> Vec<SigItem> {
    (0..sig.len().max(1))
        .map(|r| sig.iter().cycle().skip(r).take(sig.len()).copied().collect::<Vec<_>>())
        .min()
        .unwrap_or_default()
}

/// Hash of the outer and hole signatures (independent of traversal start and hole order).
pub(crate) fn region_id(outer: &[SigItem], holes: &[Vec<SigItem>]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let put = |h: &mut u64, sig: &[SigItem]| {
        for (s, f) in canonical(sig) {
            fnv(h, s);
            fnv(h, u64::from(f));
        }
        fnv(h, u64::MAX);
    };
    put(&mut h, outer);
    let mut hs: Vec<Vec<SigItem>> = holes.iter().map(|x| canonical(x)).collect();
    hs.sort();
    for x in &hs {
        put(&mut h, x);
    }
    h
}

/// Resolve (rare) id collisions deterministically by sample point order.
pub(crate) fn dedupe(regions: &mut [SketchRegion]) {
    regions.sort_by(|a, b| {
        a.id.cmp(&b.id)
            .then(a.sample_point.x.total_cmp(&b.sample_point.x))
            .then(a.sample_point.y.total_cmp(&b.sample_point.y))
    });
    // compare against the *original* id of the previous region: runs of three or
    // more equal ids (e.g. repeated letters of a text) must all be renamed
    let mut prev = None;
    for (i, r) in regions.iter_mut().enumerate() {
        let orig = r.id;
        if prev == Some(orig) {
            let mut h = orig;
            fnv(&mut h, i as u64);
            r.id = h;
        }
        prev = Some(orig);
    }
}
