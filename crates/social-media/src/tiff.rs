//! Lo único que se lee del EXIF: si la foto hay que girarla para verla bien.

const ORIENTATION: u16 = 0x0112;

/// La imagen se ve derecha sin este EXIF (`tiff` empieza en su cabecera TIFF). Si no se
/// entiende, se supone que no.
pub fn upright(tiff: &[u8]) -> bool {
    orientation(tiff).is_some_and(|value| value == 1)
}

/// 1 si no dice nada.
fn orientation(tiff: &[u8]) -> Option<u16> {
    let little = match tiff.get(..4)? {
        b"II*\0" => true,
        b"MM\0*" => false,
        _ => return None,
    };
    let short = |at: usize| {
        let bytes = tiff.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if little {
            u16::from_le_bytes(bytes)
        } else {
            u16::from_be_bytes(bytes)
        })
    };
    let start = tiff.get(4..8)?.try_into().ok()?;
    let start = usize::try_from(if little {
        u32::from_le_bytes(start)
    } else {
        u32::from_be_bytes(start)
    })
    .ok()?;
    let entries = start.checked_add(2)?;
    for n in 0..usize::from(short(start)?) {
        let entry = entries.checked_add(n * 12)?;
        if short(entry)? == ORIENTATION {
            return short(entry.checked_add(8)?);
        }
    }
    Some(1)
}
