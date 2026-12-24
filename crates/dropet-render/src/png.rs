//! PNG snapshot encoding for `--shot`, media and the Kitty graphics protocol.

use std::io::Cursor;

use crate::canvas::{Canvas, H, W};

/// Encodes packed RGB rows (no filter bytes) as a PNG.
pub fn png_encode_rgb(w: u32, h: u32, rgb: &[u8], level: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgb.len() / 2 + 128);
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(if level <= 4 {
            png::Compression::Fast
        } else {
            png::Compression::Default
        });
        let mut writer = enc.write_header().expect("PNG header");
        writer.write_image_data(rgb).expect("PNG data");
    }
    out
}

/// Packs a canvas as RGB bytes, upscaling with nearest-neighbor by integer `scale`.
pub fn canvas_rgb(c: &Canvas, scale: u64) -> Vec<u8> {
    let s = if scale < 1 { 1 } else { scale } as usize;
    let w = W * s;
    let h = H * s;
    let mut rgb = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        let sy = y / s;
        for x in 0..w {
            let sx = x / s;
            let col = c.px[sy * W + sx];
            rgb.push(((col >> 16) & 255) as u8);
            rgb.push(((col >> 8) & 255) as u8);
            rgb.push((col & 255) as u8);
        }
    }
    rgb
}

/// Encodes the canvas as a PNG at integer nearest-neighbor scale with a chosen compression.
pub fn png_encode_canvas_level(c: &Canvas, scale: u64, level: u8) -> Vec<u8> {
    let s = if scale < 1 { 1 } else { scale };
    let rgb = canvas_rgb(c, s);
    png_encode_rgb((W as u64 * s) as u32, (H as u64 * s) as u32, &rgb, level)
}

/// Encodes the canvas as a PNG at integer nearest-neighbor scale.
pub fn png_encode_canvas(c: &Canvas, scale: u64) -> Vec<u8> {
    png_encode_canvas_level(c, scale, 6)
}

/// Decodes a PNG back into `(width, height, RGB bytes)` (used by tests and dev tools).
pub fn decode_png_rgb(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(info.buffer_size());
    let rgb = match info.color_type {
        png::ColorType::Rgb => buf,
        png::ColorType::Rgba => {
            let mut out = Vec::with_capacity((info.width * info.height * 3) as usize);
            for px in buf.as_chunks::<4>().0 {
                out.extend_from_slice(&px[..3]);
            }
            out
        }
        other => return Err(format!("unsupported PNG color type {other:?}")),
    };
    Ok((info.width, info.height, rgb))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::{can_clear, can_new, can_px};

    #[test]
    fn png_roundtrip_emits_valid_rgb() {
        let mut rgb = vec![0x40u8; 12];
        rgb[0] = 0x10;
        let png = png_encode_rgb(2, 2, &rgb, 6);
        assert_eq!(&png[..4], b"\x89PNG");
        assert_eq!(&png[12..16], b"IHDR");
        let (w, h, decoded) = decode_png_rgb(&png).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(decoded, rgb);
    }

    #[test]
    fn canvas_rgb_scaling_duplicates_pixels() {
        let mut c = can_new();
        can_clear(&mut c, 0x112233);
        can_px(&mut c, 0, 0, 0xaabbcc);
        let rgb = canvas_rgb(&c, 2);
        let row_bytes = W * 2 * 3;
        assert_eq!(rgb.len(), (W * 2) * (H * 2) * 3);
        assert_eq!(&rgb[0..3], &[0xaa, 0xbb, 0xcc]);
        assert_eq!(&rgb[3..5], &[0xaa, 0xbb]);
        assert_eq!(&rgb[row_bytes..row_bytes + 2], &[0xaa, 0xbb]);
        assert_eq!(&rgb[6..9], &[0x11, 0x22, 0x33]);
    }
}
