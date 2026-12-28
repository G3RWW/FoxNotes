//! Clipboard pictures (raw RGBA pixels) as PNG files.

/// Encode RGBA pixels, 4 bytes each, as a PNG.
pub fn encode_png(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4));
    if rgba.is_empty() || expected != Some(rgba.len()) {
        return Err("the picture's size doesn't match its pixels".into());
    }
    // Older Windows programs leave the alpha byte at 0, which would save an invisible picture.
    let opaque: Vec<u8>;
    let pixels = if rgba.iter().skip(3).step_by(4).all(|a| *a == 0) {
        opaque = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect();
        &opaque
    } else {
        rgba
    };
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(pixels).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

/// Whether `stamp` looks like `2026-12-28 153045`. It comes from the front end and becomes part of
/// a file name.
pub fn is_stamp(stamp: &str) -> bool {
    const SHAPE: &[u8] = b"0000-00-00 000000";
    stamp.len() == SHAPE.len()
        && stamp.bytes().zip(SHAPE).all(|(c, shape)| match shape {
            b'0' => c.is_ascii_digit(),
            other => c == *other,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!(info.color_type, png::ColorType::Rgba);
        pixels.truncate(info.buffer_size());
        (info.width, info.height, pixels)
    }

    #[test]
    fn png_decodes_back_to_the_same_pixels() {
        let rgba: Vec<u8> = (1..=24).collect();
        let png = encode_png(&rgba, 3, 2).unwrap();
        assert_eq!(decode(&png), (3, 2, rgba));
    }

    #[test]
    fn a_picture_without_alpha_becomes_opaque() {
        let png = encode_png(&[1, 2, 3, 0, 4, 5, 6, 0], 2, 1).unwrap();
        assert_eq!(decode(&png).2, [1, 2, 3, 255, 4, 5, 6, 255]);
    }

    #[test]
    fn a_size_that_does_not_match_is_refused() {
        assert!(encode_png(&[0; 8], 1, 1).is_err());
        assert!(encode_png(&[0; 4], 2, 1).is_err());
        assert!(encode_png(&[], 0, 0).is_err());
        assert!(encode_png(&[0; 4], u32::MAX, u32::MAX).is_err());
    }

    #[test]
    fn stamps_are_checked() {
        assert!(is_stamp("2026-12-28 153045"));
        for bad in [
            "",
            "2026-12-28",
            "2026-12-28 15304",
            "2026-12-28_153045",
            "../6-12-28 153045",
            "2026-12-28 1530456",
        ] {
            assert!(!is_stamp(bad), "{bad}");
        }
    }
}
