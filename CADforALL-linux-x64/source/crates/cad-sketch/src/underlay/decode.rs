//! PNG / JPEG decoding to RGBA8 (pure Rust).

use std::io::Cursor;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ImageFormat {
    Png,
    Jpeg,
}

/// Decoded picture, rows top to bottom, 4 bytes per pixel.
#[derive(Clone, Debug, PartialEq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Format from the file signature.
pub fn sniff_format(b: &[u8]) -> Option<ImageFormat> {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some(ImageFormat::Png)
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(ImageFormat::Jpeg)
    } else {
        None
    }
}

fn decode_png(b: &[u8]) -> Result<RgbaImage, String> {
    let mut dec = png::Decoder::new(Cursor::new(b));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = dec.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; r.output_buffer_size().ok_or("PNG too large")?];
    let info = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (w, h) = (info.width, info.height);
    let expected = (w as usize).checked_mul(h as usize).and_then(|n| n.checked_mul(4)).ok_or("PNG dimensions overflow")?;
    let src = &buf[..info.buffer_size()];
    let pixels: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => src.to_vec(),
        png::ColorType::Rgb => src.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => src.as_chunks::<2>().0.iter().flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => src.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        png::ColorType::Indexed => return Err("indexed PNG was not expanded".into()),
    };
    if pixels.len() != expected {
        return Err("unexpected PNG buffer size".into());
    }
    Ok(RgbaImage { width: w, height: h, pixels })
}

fn decode_jpeg(b: &[u8]) -> Result<RgbaImage, String> {
    use zune_jpeg::zune_core::bytestream::ZCursor;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let opts = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut dec = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(b), opts);
    let pixels = dec.decode().map_err(|e| format!("{e:?}"))?;
    let (w, h) = dec.dimensions().ok_or("JPEG without size")?;
    let expected = w.checked_mul(h).and_then(|n| n.checked_mul(4)).ok_or("JPEG dimensions overflow")?;
    let (wu, hu) = (u32::try_from(w).map_err(|_| "JPEG too wide")?, u32::try_from(h).map_err(|_| "JPEG too tall")?);
    if pixels.len() != expected {
        return Err("unexpected JPEG buffer size".into());
    }
    Ok(RgbaImage { width: wu, height: hu, pixels })
}

/// Decode PNG or JPEG file bytes.
pub fn decode_rgba(b: &[u8]) -> Result<RgbaImage, String> {
    match sniff_format(b) {
        Some(ImageFormat::Png) => decode_png(b),
        Some(ImageFormat::Jpeg) => decode_jpeg(b),
        None => Err("not a PNG or JPEG file".into()),
    }
}

#[cfg(test)]
pub(crate) fn test_png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        let mut wr = e.write_header().unwrap();
        let data: Vec<u8> = (0..w * h).flat_map(|i| [(i % 256) as u8, 0, 255]).collect();
        wr.write_image_data(&data).unwrap();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_rgb_to_rgba() {
        let img = decode_rgba(&test_png(4, 3)).unwrap();
        assert_eq!((img.width, img.height), (4, 3));
        assert_eq!(&img.pixels[4..8], &[1, 0, 255, 255]);
    }

    #[test]
    fn rejects_garbage() {
        assert!(decode_rgba(b"hello").is_err());
    }
}
