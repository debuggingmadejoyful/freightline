use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

pub fn write(path: &Path, width: u32, height: u32, pix: &[u32]) -> anyhow::Result<()> {
    let file = File::create(path)?;
    let mut enc = png::Encoder::new(BufWriter::new(file), width, height);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header()?;
    let mut data = Vec::with_capacity(pix.len() * 3);
    for p in pix {
        data.push((p >> 16) as u8);
        data.push((p >> 8) as u8);
        data.push(*p as u8);
    }
    w.write_image_data(&data)?;
    Ok(())
}
