//! WebP: un contenedor RIFF. Si está limpio, lleva solo la imagen, o la imagen y su
//! transparencia con la cabecera que las une.

use crate::{Part, Reader, tiff};

/// Marca de `VP8X`: hay un trozo `ALPH`.
const ALPHA: u8 = 0x10;

pub fn clean(bytes: &[u8]) -> Option<Part> {
    let mut input = Reader(bytes);
    input.take(4)?;
    let len = usize::try_from(u32::from_le_bytes(input.array()?)).ok()?;
    // Lo que haya después de lo que dice medir no es la imagen.
    let mut input = Reader(input.take(len)?);
    input.take(4)?;

    let mut alpha = None;
    let mut image = None;
    let mut faithful = true;
    while !input.0.is_empty() {
        let name: [u8; 4] = input.array()?;
        let len = usize::try_from(u32::from_le_bytes(input.array()?)).ok()?;
        let body = input.take(len)?;
        if len % 2 == 1 {
            input.take(1)?;
        }
        match &name {
            b"VP8 " | b"VP8L" if image.is_some() => return None,
            b"VP8 " => image = Some((name, body, lossy_size(body)?)),
            b"VP8L" => image = Some((name, body, lossless_size(body)?)),
            b"ALPH" if alpha.is_none() && image.is_none() => alpha = Some(body),
            // Animada: sin dibujarla no queda ninguna imagen fija.
            b"ANIM" | b"ANMF" | b"ALPH" => return None,
            b"ICCP" => faithful = false,
            b"EXIF" => {
                faithful &= tiff::upright(body.strip_prefix(b"Exif\0\0").unwrap_or(body));
            }
            _ => {}
        }
    }
    let (name, body, (width, height)) = image?;

    let mut out = b"RIFF\0\0\0\0WEBP".to_vec();
    if let Some(alpha) = alpha.filter(|_| name == *b"VP8 ") {
        let mut header = vec![ALPHA, 0, 0, 0];
        for side in [width, height] {
            header.extend(&side.checked_sub(1)?.to_le_bytes()[..3]);
        }
        chunk(&mut out, *b"VP8X", &header)?;
        chunk(&mut out, *b"ALPH", alpha)?;
    }
    chunk(&mut out, name, body)?;
    let len = u32::try_from(out.len() - 8).ok()?;
    out[4..8].copy_from_slice(&len.to_le_bytes());
    Some(Part {
        bytes: out,
        width,
        height,
        faithful,
    })
}

fn chunk(out: &mut Vec<u8>, name: [u8; 4], body: &[u8]) -> Option<()> {
    out.extend(name);
    out.extend(u32::try_from(body.len()).ok()?.to_le_bytes());
    out.extend(body);
    if body.len() % 2 == 1 {
        out.push(0);
    }
    Some(())
}

/// Ancho y alto de un fotograma clave de VP8 (RFC 6386 §9.1).
fn lossy_size(body: &[u8]) -> Option<(u32, u32)> {
    let &[tag, _, _, 0x9d, 0x01, 0x2a, a, b, c, d] = body.first_chunk::<10>()? else {
        return None;
    };
    let side = |low, high| u32::from(u16::from_le_bytes([low, high]) & 0x3fff);
    (tag & 1 == 0).then(|| (side(a, b), side(c, d)))
}

/// Ancho y alto de una imagen sin pérdida.
fn lossless_size(body: &[u8]) -> Option<(u32, u32)> {
    let &[0x2f, a, b, c, d] = body.first_chunk::<5>()? else {
        return None;
    };
    let bits = u32::from_le_bytes([a, b, c, d]);
    Some(((bits & 0x3fff) + 1, (bits >> 14 & 0x3fff) + 1))
}
