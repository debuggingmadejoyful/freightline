use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug)]
pub struct Sprite {
    pub width: u16,
    pub height: u16,
    pub x_offs: i16,
    pub y_offs: i16,
    pub pixels: Vec<u8>,
}

#[derive(Default)]
pub struct SpriteSet {
    pub sprites: Vec<Option<Sprite>>,
    pub recolours: BTreeMap<usize, [u8; 256]>,
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn u8(&mut self) -> Result<u8, String> {
        let b = *self.data.get(self.pos).ok_or("unexpected end of grf")?;
        self.pos += 1;
        Ok(b)
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(self.u8()? as u16 | (self.u8()? as u16) << 8)
    }
    fn i16(&mut self) -> Result<i16, String> {
        Ok(self.u16()? as i16)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(self.u16()? as u32 | (self.u16()? as u32) << 16)
    }
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.pos + n;
        let s = self.data.get(self.pos..end).ok_or("unexpected end of grf")?;
        self.pos = end;
        Ok(s)
    }
}

const MAGIC: [u8; 10] = [0x00, 0x00, b'G', b'R', b'F', 0x82, 0x0D, 0x0A, 0x1A, 0x0A];

impl SpriteSet {
    pub fn load(paths: &[&Path]) -> Result<SpriteSet, String> {
        let mut set = SpriteSet::default();
        for p in paths {
            let data = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
            set.append(&data).map_err(|e| format!("{}: {e}", p.display()))?;
        }
        Ok(set)
    }

    pub fn get(&self, id: usize) -> Option<&Sprite> {
        self.sprites.get(id).and_then(|s| s.as_ref())
    }

    fn append(&mut self, data: &[u8]) -> Result<(), String> {
        if data.len() < 14 || data[..10] != MAGIC {
            return Err("not a GRF container v2 file".into());
        }
        let mut r = Reader { data, pos: 10 };
        let sprite_section_offset = r.u32()? as usize;
        let sprite_section = r.pos + sprite_section_offset;
        let offsets = index_sprite_section(data, sprite_section)?;
        if r.u8()? != 0 {
            return Err("compressed GRF data section is not supported".into());
        }
        loop {
            let num = r.u32()? as usize;
            if num == 0 {
                break;
            }
            let kind = r.u8()?;
            let idx = self.sprites.len();
            match kind {
                0xFF => {
                    let body = r.bytes(num)?;
                    if num == 257 {
                        let mut map = [0u8; 256];
                        map.copy_from_slice(&body[..256]);
                        self.recolours.insert(idx, map);
                    }
                    self.sprites.push(None);
                }
                0xFD => {
                    let id = r.u32()?;
                    let sprite = offsets.get(&id).map(|&off| decode_real_sprite(data, off)).transpose()?;
                    self.sprites.push(sprite);
                }
                _ => {
                    r.bytes(num)?;
                    self.sprites.push(None);
                }
            }
        }
        Ok(())
    }
}

fn index_sprite_section(data: &[u8], start: usize) -> Result<BTreeMap<u32, usize>, String> {
    let mut r = Reader { data, pos: start };
    let mut offsets = BTreeMap::new();
    loop {
        let at = r.pos;
        let id = r.u32()?;
        if id == 0 {
            break;
        }
        let num = r.u32()? as usize;
        offsets.entry(id).or_insert(at);
        r.bytes(num)?;
    }
    Ok(offsets)
}

fn decode_real_sprite(data: &[u8], at: usize) -> Result<Sprite, String> {
    let mut r = Reader { data, pos: at };
    let id = r.u32()?;
    loop {
        let num = r.u32()? as usize;
        let start = r.pos;
        let kind = r.u8()?;
        let zoom = r.u8()?;
        let colour = kind & 0x07;
        let flags = kind & !0x07;
        if colour == 0x04 && zoom == 0 {
            let height = r.u16()?;
            let width = r.u16()?;
            let x_offs = r.i16()?;
            let y_offs = r.i16()?;
            let decomp_size = if flags & 0x08 != 0 { r.u32()? as usize } else { width as usize * height as usize };
            let raw = decompress(&mut r, decomp_size)?;
            let pixels = if flags & 0x08 != 0 { unchunk(&raw, width, height)? } else { raw };
            return Ok(Sprite { width, height, x_offs, y_offs, pixels });
        }
        r.pos = start + num;
        let next_id = r.u32()?;
        if next_id != id {
            return Err(format!("sprite {id} has no 8bpp zoom-0 image"));
        }
    }
}

fn decompress(r: &mut Reader, size: usize) -> Result<Vec<u8>, String> {
    let mut out: Vec<u8> = Vec::with_capacity(size);
    while out.len() < size {
        let code = r.u8()? as i8;
        if code >= 0 {
            let n = if code == 0 { 0x80 } else { code as usize };
            out.extend_from_slice(r.bytes(n)?);
        } else {
            let offset = (((code & 7) as usize) << 8) | r.u8()? as usize;
            let n = (-(code >> 3)) as usize;
            if offset > out.len() || offset == 0 {
                return Err("bad back reference in sprite data".into());
            }
            let from = out.len() - offset;
            for i in 0..n {
                out.push(out[from + i]);
            }
        }
    }
    if out.len() != size {
        return Err("sprite data overran its declared size".into());
    }
    Ok(out)
}

fn unchunk(raw: &[u8], width: u16, height: u16) -> Result<Vec<u8>, String> {
    let w = width as usize;
    let h = height as usize;
    let mut out = vec![0u8; w * h];
    let long_offsets = raw.len() > u16::MAX as usize;
    let wide = width > 256;
    for y in 0..h {
        let mut p = if long_offsets {
            u32::from_le_bytes(raw[y * 4..y * 4 + 4].try_into().unwrap()) as usize
        } else {
            u16::from_le_bytes(raw[y * 2..y * 2 + 2].try_into().unwrap()) as usize
        };
        loop {
            let (last, len, skip) = if wide {
                let b = raw.get(p..p + 4).ok_or("chunk header out of range")?;
                p += 4;
                ((b[1] & 0x80) != 0, (((b[1] & 0x7F) as usize) << 8) | b[0] as usize, (b[3] as usize) << 8 | b[2] as usize)
            } else {
                let b = raw.get(p..p + 2).ok_or("chunk header out of range")?;
                p += 2;
                ((b[0] & 0x80) != 0, (b[0] & 0x7F) as usize, b[1] as usize)
            };
            if skip + len > w {
                return Err("chunk wider than sprite".into());
            }
            let src = raw.get(p..p + len).ok_or("chunk data out of range")?;
            out[y * w + skip..y * w + skip + len].copy_from_slice(src);
            p += len;
            if last {
                break;
            }
        }
    }
    Ok(out)
}
