//! JPEG (ITU-T T.81): marcadores y segmentos.

use crate::{Part, Reader, tiff};

pub const MAGIC: [u8; 3] = [0xff, 0xd8, 0xff];

const EXIF: &[u8] = b"Exif\0\0";
const ICC: &[u8] = b"ICC_PROFILE\0";
const ADOBE: &[u8] = b"Adobe";

pub fn clean(bytes: &[u8]) -> Option<Part> {
    let mut input = Reader(bytes);
    let mut out = input.take(2)?.to_vec();
    let mut size = None;
    let mut scans = 0u32;
    let mut faithful = true;
    loop {
        let marker = marker(&mut input)?;
        if marker == 0xd9 {
            // EOI. Lo que siga (miniaturas, vídeo de una foto en movimiento) no es la imagen.
            out.extend([0xff, marker]);
            break;
        }
        let len = u16::from_be_bytes(input.array()?);
        let body = input.take(usize::from(len).checked_sub(2)?)?;
        match marker {
            // SOF: base, extendido o progresivo.
            0xc0..=0xc2 => {
                let count = usize::from(*body.get(5)?);
                if size.is_some() || body.len() != 6 + 3 * count {
                    return None;
                }
                let side =
                    |at: usize| Some(u32::from(u16::from_be_bytes([body[at], body[at + 1]])));
                size = Some((side(3)?, side(1)?));
            }
            0xc4 if tables(body, |t| {
                Some(17 + t.get(1..17)?.iter().map(|&n| usize::from(n)).sum::<usize>())
            }) => {}
            0xdb if tables(body, |t| Some(if t.first()? >> 4 == 0 { 65 } else { 129 })) => {}
            0xdd if body.len() == 2 => {}
            0xda => {
                if size.is_none() || body.len() != 4 + 2 * usize::from(*body.first()?) {
                    return None;
                }
                scans += 1;
            }
            // Dice cómo están guardados los colores. El resto de sus bytes no se usa.
            0xee if body.len() == 12 && body.starts_with(ADOBE) => {
                out.extend([0xff, marker]);
                out.extend(len.to_be_bytes());
                out.extend(ADOBE);
                out.extend([0, 100, 0, 0, 0, 0, body[11]]);
                continue;
            }
            // Una marca de colores que no se entiende: al quitarla podrían cambiar.
            0xee => {
                faithful &= !body.starts_with(ADOBE);
                continue;
            }
            0xe1 => {
                if let Some(exif) = body.strip_prefix(EXIF) {
                    faithful &= tiff::upright(exif);
                }
                continue;
            }
            0xe2 => {
                faithful &= !body.starts_with(ICC);
                continue;
            }
            // Los demás APPn y los comentarios.
            0xe0..=0xef | 0xfe => continue,
            _ => return None,
        }
        out.extend([0xff, marker]);
        out.extend(len.to_be_bytes());
        out.extend(body);
        if marker == 0xda {
            out.extend(input.take(scan_len(input.0)?)?);
        }
    }
    let (width, height) = size.filter(|_| scans > 0)?;
    Some(Part {
        bytes: out,
        width,
        height,
        faithful,
    })
}

/// El marcador siguiente. Puede llevar delante bytes de relleno, que no se copian.
fn marker(input: &mut Reader<'_>) -> Option<u8> {
    let [0xff] = input.array()? else {
        return None;
    };
    loop {
        let [byte] = input.array()?;
        if byte != 0xff {
            return Some(byte);
        }
    }
}

/// Las tablas llenan el segmento justo, sin nada detrás.
fn tables(mut body: &[u8], len: impl Fn(&[u8]) -> Option<usize>) -> bool {
    while !body.is_empty() {
        match len(body).and_then(|len| body.get(len..)) {
            Some(rest) => body = rest,
            None => return false,
        }
    }
    true
}

/// Lo que ocupan los datos comprimidos: hasta el primer marcador que no sea suyo (un 0xff de
/// los datos, que va seguido de cero, o un punto de reinicio).
fn scan_len(data: &[u8]) -> Option<usize> {
    let mut at = 0;
    loop {
        at += data.get(at..)?.iter().position(|&b| b == 0xff)?;
        match data.get(at + 1)? {
            0 | 0xd0..=0xd7 => at += 2,
            _ => return Some(at),
        }
    }
}
