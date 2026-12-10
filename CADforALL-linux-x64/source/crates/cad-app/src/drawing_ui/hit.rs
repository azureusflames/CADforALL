//! Hit testing of views (by their geometry bounds) and annotations (by
//! distance to their rendered primitives), in sheet millimetres.

use super::cache::GeometryCache;
use cad_core::DVec2;
use cad_drawing::annotation::render_annotation;
use cad_drawing::render::{Primitive, SheetGraphics};
use cad_drawing::{Drawing, View, ViewId};

/// Sheet rectangle (min, max) of a view; a small box around the origin while
/// its geometry is not computed yet.
pub fn view_rect(v: &View, cache: &GeometryCache) -> (DVec2, DVec2) {
    match cache.geometry(v.id).and_then(|g| g.bounds()) {
        Some((lo, hi)) => (v.to_sheet(lo), v.to_sheet(hi)),
        None => (v.position - DVec2::splat(10.0), v.position + DVec2::splat(10.0)),
    }
}

/// Topmost view whose rectangle (grown by `pad` mm) contains `p`; smaller views win.
pub fn view_at(d: &Drawing, cache: &GeometryCache, p: DVec2, pad: f64) -> Option<ViewId> {
    d.views
        .iter()
        .filter_map(|v| {
            let (lo, hi) = view_rect(v, cache);
            let inside = p.x >= lo.x - pad && p.x <= hi.x + pad && p.y >= lo.y - pad && p.y <= hi.y + pad;
            inside.then(|| (v.id, (hi - lo).x * (hi - lo).y))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

fn seg_dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let d = b - a;
    let t = if d.length_squared() > 0.0 { ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    (a + d * t - p).length()
}

fn poly_dist(points: &[DVec2], closed: bool, p: DVec2) -> f64 {
    let mut d = points.windows(2).map(|w| seg_dist(p, w[0], w[1])).fold(f64::INFINITY, f64::min);
    if closed && points.len() > 2 {
        d = d.min(seg_dist(p, points[points.len() - 1], points[0]));
    }
    if points.len() == 1 {
        d = (points[0] - p).length();
    }
    d
}

/// Distance from `p` to a rendered primitive (text counts as its box).
fn prim_dist(prim: &Primitive, p: DVec2) -> f64 {
    match prim {
        Primitive::Polyline { points, closed, .. } => poly_dist(points, *closed, p),
        Primitive::Fill { points, .. } => poly_dist(points, true, p),
        Primitive::Circle { center, radius, .. } => ((*center - p).length() - radius).abs(),
        Primitive::Text { pos, text, height, align, .. } => {
            let w = cad_drawing::render::text::text_width(text, *height);
            let x0 = match align {
                cad_drawing::render::TextAlign::Left => pos.x,
                cad_drawing::render::TextAlign::Center => pos.x - w / 2.0,
                cad_drawing::render::TextAlign::Right => pos.x - w,
            };
            let (lo, hi) = (DVec2::new(x0, pos.y), DVec2::new(x0 + w, pos.y + height));
            let c = p.clamp(lo, hi);
            (c - p).length()
        }
    }
}

/// Rendered primitives of one annotation.
pub fn annotation_graphics(d: &Drawing, idx: usize) -> SheetGraphics {
    let mut g = SheetGraphics::default();
    let a = &d.annotations[idx];
    let view = a.view.and_then(|id| d.view(id).ok());
    render_annotation(a, view, &d.dim_style, &mut g);
    g
}

/// Annotation id nearest to `p` within `tol` mm.
pub fn annotation_at(d: &Drawing, p: DVec2, tol: f64) -> Option<u64> {
    (0..d.annotations.len())
        .map(|i| (d.annotations[i].id, annotation_graphics(d, i).items.iter().map(|x| prim_dist(x, p)).fold(f64::INFINITY, f64::min)))
        .filter(|(_, dist)| *dist <= tol)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_drawing::annotation::{AnchorPoint, AnnotationKind};
    use cad_drawing::{Sheet, ViewOrientation};

    #[test]
    fn hits_views_and_annotations() {
        let mut d = Drawing::new(Sheet::default());
        let v = d.add_base_view(ViewOrientation::Front, DVec2::new(100.0, 100.0), 1.0);
        let mut cache = GeometryCache::default();
        cache.update_now(&d, &[crate::drawing_ui::test_util::box_body(40.0, 10.0, 20.0)]);
        assert_eq!(view_at(&d, &cache, DVec2::new(115.0, 105.0), 0.0), Some(v));
        assert_eq!(view_at(&d, &cache, DVec2::new(125.0, 105.0), 0.0), None);
        let id = d.add_annotation(None, AnnotationKind::Note { position: AnchorPoint::new(200.0, 50.0), text: "HELLO".into(), height: 5.0 });
        assert_eq!(annotation_at(&d, DVec2::new(203.0, 52.0), 1.0), Some(id));
        assert_eq!(annotation_at(&d, DVec2::new(203.0, 80.0), 1.0), None);
    }
}
