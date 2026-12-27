//! Hako's pictures: the clipboard's bitmap (DIB) and PNG to RGBA and back, and the cards' thumbnails.

use base64::Engine;
use std::io::Cursor;

/// Width, height and 8-bit RGBA pixels, top row first.
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Pictures larger than this (pixels) are not decoded.
const MAX_PIXELS: u64 = 64 << 20;

pub fn from_png(png: &[u8]) -> Result<Rgba, String> {
    let mut decoder = png::Decoder::new(Cursor::new(png));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16 | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let size = reader.output_buffer_size().ok_or("image too large")?;
    let mut buf = vec![0; size];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(info.buffer_size());
    let pixels = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::GrayscaleAlpha => buf.as_chunks::<2>().0.iter().flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Rgb => buf.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        other => return Err(format!("unexpected PNG colour type {other:?}")),
    };
    Ok(Rgba {
        width: info.width,
        height: info.height,
        pixels,
    })
}

pub fn to_png(image: &Rgba) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&image.pixels).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

/// A clipboard DIB (BITMAPINFOHEADER or a later header, 24 or 32 bits, uncompressed or bit fields) as RGBA.
pub fn from_dib(dib: &[u8]) -> Option<Rgba> {
    let u32_at = |i: usize| dib.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let header = u32_at(0)? as usize;
    let width = i32::from_le_bytes(dib.get(4..8)?.try_into().ok()?);
    let height = i32::from_le_bytes(dib.get(8..12)?.try_into().ok()?);
    let bits = u16::from_le_bytes(dib.get(14..16)?.try_into().ok()?);
    let compression = u32_at(16)?;
    let (w, h) = (width.unsigned_abs(), height.unsigned_abs());
    if header < 40 || w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_PIXELS || !matches!(bits, 24 | 32) {
        return None;
    }
    // BI_RGB (0) or BI_BITFIELDS (3); a plain 40-byte header has its three masks after it.
    let masks = match compression {
        0 => 0,
        3 if header == 40 => 12,
        3 => 0,
        _ => return None,
    };
    let start = header + masks;
    let stride = (w as usize * bits as usize / 8).div_ceil(4) * 4;
    let data = dib.get(start..start + stride * h as usize)?;
    let mut pixels = Vec::with_capacity(w as usize * h as usize * 4);
    for row in 0..h as usize {
        // Positive height: bottom row first.
        let src = if height > 0 { h as usize - 1 - row } else { row };
        let line = &data[src * stride..];
        for x in 0..w as usize {
            let p = &line[x * bits as usize / 8..];
            pixels.extend_from_slice(&[p[2], p[1], p[0], if bits == 32 { p[3] } else { 255 }]);
        }
    }
    // Most apps leave the alpha byte of a 32-bit bitmap at 0: then it is opaque.
    if bits == 32 && pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
        pixels.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
    }
    Some(Rgba { width: w, height: h, pixels })
}

/// RGBA as a 32-bit bottom-up DIB with a BITMAPINFOHEADER, for the clipboard's CF_DIB.
pub fn to_dib(image: &Rgba) -> Vec<u8> {
    let (w, h) = (image.width as usize, image.height as usize);
    let mut dib = Vec::with_capacity(40 + w * h * 4);
    for v in [40u32, image.width, image.height] {
        dib.extend_from_slice(&v.to_le_bytes());
    }
    dib.extend_from_slice(&1u16.to_le_bytes());
    dib.extend_from_slice(&32u16.to_le_bytes());
    for v in [0u32, (w * h * 4) as u32, 0, 0, 0, 0] {
        dib.extend_from_slice(&v.to_le_bytes());
    }
    for row in image.pixels.chunks_exact(w * 4).rev() {
        dib.extend(row.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], p[3]]));
    }
    dib
}

/// A card's thumbnail: fits in 360 × 240, averaged down, as a `data:image/png` URL.
pub fn thumbnail(image: &Rgba) -> Result<String, String> {
    let scale = (360.0 / image.width as f64).min(240.0 / image.height as f64).min(1.0);
    let (tw, th) = (
        ((image.width as f64 * scale).round() as u32).max(1),
        ((image.height as f64 * scale).round() as u32).max(1),
    );
    let mut pixels = Vec::with_capacity(tw as usize * th as usize * 4);
    for ty in 0..th {
        let (y0, y1) = (ty * image.height / th, ((ty + 1) * image.height / th).max(ty * image.height / th + 1));
        for tx in 0..tw {
            let (x0, x1) = (tx * image.width / tw, ((tx + 1) * image.width / tw).max(tx * image.width / tw + 1));
            let mut sum = [0u64; 4];
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y as usize * image.width as usize + x as usize) * 4;
                    for (c, s) in sum.iter_mut().enumerate() {
                        *s += u64::from(image.pixels[i + c]);
                    }
                }
            }
            let n = u64::from((y1 - y0) * (x1 - x0));
            pixels.extend(sum.map(|s| (s / n) as u8));
        }
    }
    let png = to_png(&Rgba { width: tw, height: th, pixels })?;
    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Rgba {
        // 3 × 2: red, green, blue / white, black, half-transparent grey.
        let pixels = vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255, 0, 0, 0, 255, 128, 128, 128, 128,
        ];
        Rgba { width: 3, height: 2, pixels }
    }

    #[test]
    fn png_and_dib_round_trip() {
        let image = sample();
        let back = from_png(&to_png(&image).unwrap()).unwrap();
        assert_eq!((back.width, back.height, &back.pixels), (3, 2, &image.pixels));
        let back = from_dib(&to_dib(&image)).unwrap();
        assert_eq!((back.width, back.height, &back.pixels), (3, 2, &image.pixels));
    }

    #[test]
    fn a_dib_without_alpha_is_opaque_and_a_truncated_one_is_refused() {
        let mut image = sample();
        image.pixels.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 0);
        let dib = to_dib(&image);
        assert!(from_dib(&dib).unwrap().pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
        assert!(from_dib(&dib[..dib.len() - 1]).is_none());
    }

    #[test]
    fn thumbnails_fit_the_card() {
        let big = Rgba {
            width: 1920,
            height: 1080,
            pixels: vec![200; 1920 * 1080 * 4],
        };
        let url = thumbnail(&big).unwrap();
        let png = base64::engine::general_purpose::STANDARD
            .decode(url.strip_prefix("data:image/png;base64,").unwrap())
            .unwrap();
        let thumb = from_png(&png).unwrap();
        assert_eq!((thumb.width, thumb.height), (360, 203));
    }
}
