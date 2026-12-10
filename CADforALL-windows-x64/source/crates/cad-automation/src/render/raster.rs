//! Tiny CPU rasterizer: z-buffered flat triangles, depth-tested thick lines,
//! box-filter downsampling.

pub type Rgb = [u8; 3];

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub color: Vec<Rgb>,
    /// Larger = closer to the viewer.
    pub depth: Vec<f32>,
}

/// Screen-space vertex: x, y in pixels (y down), z = depth toward viewer.
#[derive(Clone, Copy, Debug)]
pub struct SPt {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Canvas {
    pub fn new(w: usize, h: usize, bg: Rgb) -> Self {
        Canvas { w, h, color: vec![bg; w * h], depth: vec![f32::NEG_INFINITY; w * h] }
    }

    /// Vertical background gradient.
    pub fn gradient(&mut self, top: Rgb, bottom: Rgb) {
        for y in 0..self.h {
            let t = y as f64 / (self.h.max(2) - 1) as f64;
            let c = [0, 1, 2].map(|i| (top[i] as f64 * (1.0 - t) + bottom[i] as f64 * t) as u8);
            self.color[y * self.w..(y + 1) * self.w].fill(c);
        }
    }

    pub fn triangle(&mut self, a: SPt, b: SPt, c: SPt, col: Rgb) {
        let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if area.abs() < 1e-12 {
            return;
        }
        let minx = a.x.min(b.x).min(c.x).floor().max(0.0) as usize;
        let maxx = (a.x.max(b.x).max(c.x).ceil() as isize).min(self.w as isize - 1);
        let miny = a.y.min(b.y).min(c.y).floor().max(0.0) as usize;
        let maxy = (a.y.max(b.y).max(c.y).ceil() as isize).min(self.h as isize - 1);
        if maxx < 0 || maxy < 0 {
            return;
        }
        for y in miny..=maxy as usize {
            let py = y as f64 + 0.5;
            for x in minx..=maxx as usize {
                let px = x as f64 + 0.5;
                let w0 = ((b.x - px) * (c.y - py) - (b.y - py) * (c.x - px)) / area;
                let w1 = ((c.x - px) * (a.y - py) - (c.y - py) * (a.x - px)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-9 || w1 < -1e-9 || w2 < -1e-9 {
                    continue;
                }
                let z = (w0 * a.z + w1 * b.z + w2 * c.z) as f32;
                let i = y * self.w + x;
                if z > self.depth[i] {
                    self.depth[i] = z;
                    self.color[i] = col;
                }
            }
        }
    }

    /// Line of `width` pixels; drawn where it is not behind the surface by more than `bias`.
    pub fn line(&mut self, a: SPt, b: SPt, width: f64, col: Rgb, bias: f64, on_top: bool) {
        let len = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
        let steps = (len * 2.0).ceil().max(1.0) as usize;
        let r = (width * 0.5).max(0.5);
        let ri = r.ceil() as isize;
        for s in 0..=steps {
            let t = s as f64 / steps as f64;
            let (x, y, z) = (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t);
            for dy in -ri..=ri {
                for dx in -ri..=ri {
                    if (dx * dx + dy * dy) as f64 > r * r + 0.25 {
                        continue;
                    }
                    let (px, py) = (x as isize + dx, y as isize + dy);
                    if px < 0 || py < 0 || px >= self.w as isize || py >= self.h as isize {
                        continue;
                    }
                    let i = py as usize * self.w + px as usize;
                    if on_top || z as f32 + bias as f32 >= self.depth[i] {
                        self.color[i] = col;
                    }
                }
            }
        }
    }

    /// Average `k`×`k` blocks (anti-aliasing after supersampling).
    pub fn downsample(&self, k: usize) -> (usize, usize, Vec<u8>) {
        let (w, h) = (self.w / k, self.h / k);
        let mut out = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                let mut acc = [0u32; 3];
                for dy in 0..k {
                    for dx in 0..k {
                        let c = self.color[(y * k + dy) * self.w + x * k + dx];
                        for i in 0..3 {
                            acc[i] += c[i] as u32;
                        }
                    }
                }
                let n = (k * k) as u32;
                out.extend(acc.iter().map(|v| (v / n) as u8));
            }
        }
        (w, h, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearer_triangle_wins() {
        let mut c = Canvas::new(10, 10, [0, 0, 0]);
        let p = |x, y, z| SPt { x, y, z };
        c.triangle(p(0.0, 0.0, 1.0), p(10.0, 0.0, 1.0), p(0.0, 10.0, 1.0), [255, 0, 0]);
        c.triangle(p(0.0, 0.0, 0.0), p(10.0, 0.0, 0.0), p(0.0, 10.0, 0.0), [0, 255, 0]);
        assert_eq!(c.color[2 * 10 + 2], [255, 0, 0]);
        let (w, h, px) = c.downsample(2);
        assert_eq!((w, h, px.len()), (5, 5, 75));
    }
}
