//! AutoCAD Colour Index (ACI) conversion.

const BASE: [[u8; 3]; 10] = [
    [0, 0, 0], [255, 0, 0], [255, 255, 0], [0, 255, 0], [0, 255, 255],
    [0, 0, 255], [255, 0, 255], [255, 255, 255], [128, 128, 128], [192, 192, 192],
];

fn hsv(h: f64, s: f64, v: f64) -> [u8; 3] {
    let c = v * s;
    let hp = (h / 60.0) % 6.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [((r + m) * 255.0).round() as u8, ((g + m) * 255.0).round() as u8, ((b + m) * 255.0).round() as u8]
}

/// Approximate RGB of an ACI colour (exact for 1..=9 and the grey ramp).
pub fn aci_to_rgb(i: u8) -> [u8; 3] {
    match i {
        0..=9 => BASE[i as usize],
        250..=255 => {
            let g = [51, 91, 132, 173, 214, 255][(i - 250) as usize];
            [g, g, g]
        }
        _ => {
            let hue = ((i / 10) as f64 - 1.0) * 15.0;
            let k = i % 10;
            let v = [1.0, 1.0, 0.8, 0.8, 0.6, 0.6, 0.5, 0.5, 0.3, 0.3][k as usize];
            let s = if k.is_multiple_of(2) { 1.0 } else { 0.5 };
            hsv(hue, s, v)
        }
    }
}

/// Nearest ACI colour (1..=255) to an RGB value.
pub fn rgb_to_aci(c: [u8; 3]) -> u8 {
    let d = |a: [u8; 3]| (0..3).map(|k| (a[k] as i32 - c[k] as i32).pow(2)).sum::<i32>();
    (1..=255u8).min_by_key(|&i| d(aci_to_rgb(i))).unwrap_or(7)
}
