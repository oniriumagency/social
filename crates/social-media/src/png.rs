//! PNG: una firma y trozos con nombre.

use crate::{Part, Reader, tiff};

pub const MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";

/// `gAMA` de una imagen sRGB normal.
const SRGB_GAMMA: [u8; 4] = 45_455_u32.to_be_bytes();
/// `cHRM` de una imagen sRGB normal: blanco, rojo, verde y azul.
const SRGB_COLORS: [u32; 8] = [
    31_270, 32_900, 64_000, 33_000, 30_000, 60_000, 15_000, 6_000,
];

pub fn clean(bytes: &[u8]) -> Option<Part> {
    let mut input = Reader(bytes);
    let mut out = input.take(MAGIC.len())?.to_vec();
    let mut size = None;
    let mut data = false;
    let mut faithful = true;
    loop {
        let rest = input.0;
        let len = usize::try_from(u32::from_be_bytes(input.array()?)).ok()?;
        let name: [u8; 4] = input.array()?;
        let body = input.take(len)?;
        input.take(4)?;
        let keep = match &name {
            b"IHDR" => {
                if size.is_some() || len != 13 {
                    return None;
                }
                size = Some((
                    u32::from_be_bytes(body[..4].try_into().ok()?),
                    u32::from_be_bytes(body[4..8].try_into().ok()?),
                ));
                true
            }
            b"PLTE" | b"tRNS" => true,
            b"IDAT" => {
                data = true;
                true
            }
            b"IEND" if len == 0 => true,
            // Dicen cómo son los colores o cómo girarla.
            b"iCCP" | b"cICP" => {
                faithful = false;
                false
            }
            b"gAMA" => {
                faithful &= body == SRGB_GAMMA;
                false
            }
            b"cHRM" => {
                faithful &= body == SRGB_COLORS.map(u32::to_be_bytes).as_flattened();
                false
            }
            // `sRGB` no se mira: sin él, los colores ya se toman por sRGB.
            b"eXIf" => {
                faithful &= tiff::upright(body);
                false
            }
            // Un trozo desconocido que hace falta para verla: no se sabe qué es.
            [first, ..] if first.is_ascii_uppercase() => return None,
            _ => false,
        };
        // IHDR va primero.
        size?;
        if keep {
            out.extend(rest.get(..len.checked_add(12)?)?);
        }
        if name == *b"IEND" {
            break;
        }
    }
    let (width, height) = size.filter(|_| data)?;
    Some(Part {
        bytes: out,
        width,
        height,
        faithful,
    })
}
