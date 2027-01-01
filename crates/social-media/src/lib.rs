//! # social-media
//!
//! Imágenes de Social (`docs/06` §7, ADR-053). El mismo código limpia la imagen en el
//! dispositivo y comprueba en la pasarela que está limpia (I-7).
//!
//! No descodifica los píxeles: recorre el archivo y copia solo las partes que hacen falta para
//! verlo. Todo lo demás se queda fuera, también lo que nadie conoce todavía: EXIF, XMP, IPTC,
//! comentarios, perfiles, miniaturas y lo que haya después del final. Una imagen está limpia
//! si limpiarla no cambia ni un byte.

mod jpeg;
mod png;
mod tiff;
mod webp;

use std::fmt;

/// Tamaño máximo de una imagen publicada, en bytes.
pub const MAX_BYTES: usize = 5 * 1024 * 1024;
/// Lado máximo de una imagen publicada, en píxeles.
pub const MAX_SIDE: u32 = 4096;

/// Formatos admitidos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// JPEG base o progresivo.
    Jpeg,
    /// PNG.
    Png,
    /// WebP sin animación.
    WebP,
}

impl Format {
    /// El formato que dicen los primeros bytes. El nombre y el tipo declarado no cuentan.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(&jpeg::MAGIC) {
            Some(Self::Jpeg)
        } else if bytes.starts_with(png::MAGIC) {
            Some(Self::Png)
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            Some(Self::WebP)
        } else {
            None
        }
    }

    /// Tipo MIME.
    #[must_use]
    pub const fn mime(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::WebP => "image/webp",
        }
    }
}

/// Por qué no vale una imagen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaError {
    /// No es JPEG, PNG ni WebP.
    Format,
    /// Está cortada o mal formada, o usa una variante que no se admite.
    Corrupt,
    /// Pesa más de [`MAX_BYTES`].
    TooLarge,
    /// Algún lado pasa de [`MAX_SIDE`].
    Dimensions,
    /// Lleva algo que no hace falta para verla.
    Metadata,
}

impl MediaError {
    /// Código estable.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Format => "E_MEDIA_FORMAT",
            Self::Corrupt => "E_MEDIA_CORRUPT",
            Self::TooLarge => "E_MEDIA_TOO_LARGE",
            Self::Dimensions => "E_MEDIA_DIMENSIONS",
            Self::Metadata => "E_MEDIA_METADATA",
        }
    }
}

impl fmt::Display for MediaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for MediaError {}

/// Lo que se sabe de una imagen sin descodificarla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Info {
    /// Formato real.
    pub format: Format,
    /// Ancho en píxeles.
    pub width: u32,
    /// Alto en píxeles.
    pub height: u32,
}

/// Una imagen limpia.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cleaned {
    /// Los bytes, sin metadatos.
    pub bytes: Vec<u8>,
    /// Formato y tamaño.
    pub info: Info,
    /// Se ve igual que la original. Es falso si lo quitado decía cómo girarla o qué colores
    /// usar: entonces hay que dibujarla de nuevo antes de limpiarla.
    pub faithful: bool,
}

/// Quita de una imagen todo lo que no hace falta para verla.
///
/// No aplica los límites de publicación: una foto grande se puede reducir después.
///
/// # Errors
/// [`MediaError::Format`] o [`MediaError::Corrupt`].
pub fn clean(bytes: &[u8]) -> Result<Cleaned, MediaError> {
    let format = Format::of(bytes).ok_or(MediaError::Format)?;
    let part = match format {
        Format::Jpeg => jpeg::clean(bytes),
        Format::Png => png::clean(bytes),
        Format::WebP => webp::clean(bytes),
    }
    .ok_or(MediaError::Corrupt)?;
    if part.width == 0 || part.height == 0 {
        return Err(MediaError::Corrupt);
    }
    Ok(Cleaned {
        bytes: part.bytes,
        info: Info {
            format,
            width: part.width,
            height: part.height,
        },
        faithful: part.faithful,
    })
}

/// Comprueba que una imagen se puede publicar: formato, peso, lados y ningún metadato.
/// Que se pueda descodificar entera se comprueba aparte.
///
/// # Errors
/// El primer motivo por el que no vale.
pub fn check(bytes: &[u8]) -> Result<Info, MediaError> {
    if bytes.len() > MAX_BYTES {
        return Err(MediaError::TooLarge);
    }
    let cleaned = clean(bytes)?;
    if cleaned.info.width > MAX_SIDE || cleaned.info.height > MAX_SIDE {
        return Err(MediaError::Dimensions);
    }
    if cleaned.bytes != bytes {
        return Err(MediaError::Metadata);
    }
    Ok(cleaned.info)
}

const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";

/// Tiene la forma de un `cid`.
#[must_use]
pub fn is_cid(text: &str) -> bool {
    text.strip_prefix("b3_")
        .is_some_and(|rest| rest.len() == 52 && rest.bytes().all(|b| ALPHABET.contains(&b)))
}

/// Huella de un archivo: de ella sale su `cid`, y es lo que firma quien lo sube.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Digest([u8; 32]);

impl Digest {
    /// Huella BLAKE3 de estos bytes.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        Self(social_crypto::blake3(bytes))
    }

    /// Una huella ya calculada.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Los 32 bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// La huella que dice un `cid`. Nada si no está escrito como lo escribe [`Self::cid`].
    #[must_use]
    pub fn from_cid(cid: &str) -> Option<Self> {
        let (mut out, mut at) = ([0; 32], 0);
        let (mut acc, mut bits) = (0u32, 0u32);
        for c in cid.strip_prefix("b3_")?.bytes() {
            let value = ALPHABET.iter().position(|&a| a == c)?;
            acc = (acc << 5) | u32::try_from(value).ok()?;
            bits += 5;
            if bits >= 8 {
                bits -= 8;
                *out.get_mut(at)? = u8::try_from(acc >> bits).ok()?;
                at += 1;
                acc &= (1 << bits) - 1;
            }
        }
        // Una sola escritura: ni corto, ni con bits de sobra.
        Some(Self(out)).filter(|digest| digest.cid() == cid)
    }

    /// `cid` del protocolo: `b3_` y base32 (RFC 4648) en minúsculas y sin relleno.
    #[must_use]
    pub fn cid(&self) -> String {
        let mut out = String::from("b3_");
        let (mut acc, mut bits) = (0u32, 0u32);
        for &byte in &self.0 {
            acc = (acc << 8) | u32::from(byte);
            bits += 8;
            while bits >= 5 {
                bits -= 5;
                out.push(char::from(ALPHABET[(acc >> bits & 31) as usize]));
            }
            acc &= (1 << bits) - 1;
        }
        // 256 bits dejan uno suelto, que va en el último carácter con cuatro ceros.
        out.push(char::from(ALPHABET[(acc << (5 - bits) & 31) as usize]));
        out
    }
}

/// Lo que devuelve cada formato.
struct Part {
    bytes: Vec<u8>,
    width: u32,
    height: u32,
    faithful: bool,
}

/// Lee un archivo de principio a fin sin salirse nunca.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(len)?;
        self.0 = rest;
        Some(head)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }
}
