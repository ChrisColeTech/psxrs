use std::path::Path;

pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

pub fn write_png(path: &Path, frame: &Frame) -> Result<(), String> {
    let length = u64::from(frame.width) * u64::from(frame.height) * 4;
    if frame.width == 0 || frame.height == 0 || length != frame.bgra.len() as u64 {
        return Err(format!(
            "{}: {}",
            path.display(),
            crate::constants::actions::BAD_FRAME
        ));
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, frame.width, frame.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|error| format!("{}: PNG header: {error}", path.display()))?;
    let mut rgb = Vec::with_capacity(frame.width as usize * frame.height as usize * 3);
    for pixel in frame.bgra.as_chunks::<4>().0 {
        rgb.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
    }
    writer
        .write_image_data(&rgb)
        .map_err(|error| format!("{}: PNG pixels: {error}", path.display()))?;
    writer
        .finish()
        .map_err(|error| format!("{}: PNG finish: {error}", path.display()))?;
    super::output::publish(path, &bytes)
}
