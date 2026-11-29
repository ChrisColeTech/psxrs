use std::io::Cursor;

use crate::constants::window;

/// Decoded pixels used by both the HICON and centered client-area painting.
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

pub fn decode(bytes: &[u8]) -> Result<Image, String> {
    let decoder = png::Decoder::new(Cursor::new(bytes));
    let mut reader = decoder
        .read_info()
        .map_err(|error| format!("{}: {error}", window::INVALID_ICON))?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| window::INVALID_ICON.to_string())?;
    let mut data = vec![0; size];
    let info = reader
        .next_frame(&mut data)
        .map_err(|error| format!("{}: {error}", window::INVALID_ICON))?;
    let pixels = &data[..info.buffer_size()];
    let mut bgra = Vec::with_capacity(info.width as usize * info.height as usize * 4);
    match info.color_type {
        png::ColorType::Rgba => {
            for pixel in pixels.as_chunks::<4>().0 {
                bgra.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
            }
        }
        png::ColorType::Rgb => {
            for pixel in pixels.as_chunks::<3>().0 {
                bgra.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
            }
        }
        _ => return Err(window::INVALID_ICON.to_string()),
    }
    Ok(Image {
        width: info.width,
        height: info.height,
        bgra,
    })
}
