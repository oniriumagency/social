//! Limpieza y comprobación de imágenes (`docs/06` §7, ADR-053), con imágenes inventadas.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::Cursor;

use image::{DynamicImage, ImageFormat, RgbaImage};
use proptest::prelude::*;
use social_media::{Digest, Format, Info, MAX_BYTES, MAX_SIDE, MediaError, check, clean, is_cid};

/// Está dentro de cada metadato de estas pruebas: no puede quedar en ninguna salida.
const PLACE: &[u8] = b"lat 1.2345678 lon -2.3456789";

fn picture(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
    let pixels = RgbaImage::from_fn(width, height, |x, y| {
        image::Rgba([
            (x * 7) as u8,
            (y * 5) as u8,
            (x ^ y) as u8,
            255 - (x % 9) as u8,
        ])
    });
    let mut picture = DynamicImage::ImageRgba8(pixels);
    if format == ImageFormat::Jpeg {
        picture = picture.to_rgb8().into();
    }
    let mut out = Cursor::new(Vec::new());
    picture.write_to(&mut out, format).unwrap();
    out.into_inner()
}

fn pixels(bytes: &[u8]) -> Vec<u8> {
    image::load_from_memory(bytes)
        .unwrap()
        .into_rgba8()
        .into_raw()
}

/// Un EXIF con el giro dado y, detrás, el lugar.
fn exif(orientation: u16) -> Vec<u8> {
    let mut out = b"MM\0*\0\0\0\x08\0\x02".to_vec();
    out.extend(b"\x01\x0f\0\x02\0\0\0\x04cam\0");
    out.extend(b"\x01\x12\0\x03\0\0\0\x01");
    out.extend(orientation.to_be_bytes());
    out.extend([0; 6]);
    out.extend(PLACE);
    out
}

fn segment(marker: u8, body: &[&[u8]]) -> Vec<u8> {
    let body = body.concat();
    let len = u16::try_from(body.len() + 2).unwrap();
    [&[0xff, marker][..], &len.to_be_bytes(), &body].concat()
}

/// Mete `extra` justo después del inicio del JPEG.
fn jpeg_with(extra: &[u8]) -> Vec<u8> {
    let plain = picture(40, 24, ImageFormat::Jpeg);
    [&plain[..2], extra, &plain[2..]].concat()
}

fn png_chunk(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let named = [name, body].concat();
    let mut crc = u32::MAX;
    for &byte in &named {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
    }
    let len = u32::try_from(body.len()).unwrap();
    [&len.to_be_bytes()[..], &named, &(!crc).to_be_bytes()].concat()
}

/// Mete `extra` después del IHDR.
fn png_with(extra: &[u8]) -> Vec<u8> {
    let plain = picture(40, 24, ImageFormat::Png);
    [&plain[..33], extra, &plain[33..]].concat()
}

fn webp(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let mut body = b"WEBP".to_vec();
    for (name, data) in chunks {
        body.extend(*name);
        body.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
        body.extend(*data);
        if data.len() % 2 == 1 {
            body.push(0);
        }
    }
    let len = u32::try_from(body.len()).unwrap();
    [b"RIFF", &len.to_le_bytes()[..], &body].concat()
}

/// El trozo con la imagen de un WebP sin pérdida.
fn lossless() -> Vec<u8> {
    let plain = picture(40, 24, ImageFormat::WebP);
    let at = plain.windows(4).position(|w| w == b"VP8L").unwrap();
    let len = u32::from_le_bytes(plain[at + 4..at + 8].try_into().unwrap()) as usize;
    plain[at + 8..at + 8 + len].to_vec()
}

fn has_place(bytes: &[u8]) -> bool {
    bytes.windows(PLACE.len()).any(|w| w == PLACE)
}

/// Limpia una imagen con el lugar dentro y comprueba que queda publicable e igual a la vista.
fn assert_cleans(dirty: &[u8], faithful: bool) {
    assert!(has_place(dirty));
    assert_eq!(check(dirty), Err(MediaError::Metadata));
    let cleaned = clean(dirty).unwrap();
    assert!(!has_place(&cleaned.bytes));
    assert_eq!(check(&cleaned.bytes), Ok(cleaned.info));
    assert_eq!((cleaned.info.width, cleaned.info.height), (40, 24));
    assert_eq!(cleaned.faithful, faithful);
    assert!(pixels(&cleaned.bytes) == pixels(dirty));
}

#[test]
fn a_jpeg_loses_every_metadata_and_keeps_its_pixels() {
    for orientation in [1, 6] {
        let body = exif(orientation);
        assert_cleans(
            &jpeg_with(&segment(0xe1, &[b"Exif\0\0", &body])),
            orientation == 1,
        );
    }
    let xmp = b"http://ns.adobe.com/xap/1.0/\0";
    assert_cleans(&jpeg_with(&segment(0xe1, &[xmp, PLACE])), true);
    assert_cleans(
        &jpeg_with(&segment(0xed, &[b"Photoshop 3.0\0", PLACE])),
        true,
    );
    assert_cleans(&jpeg_with(&segment(0xfe, &[PLACE])), true);
    assert_cleans(&jpeg_with(&segment(0xe0, &[b"JFXX\0", PLACE])), true);
    // El vídeo o la miniatura que algunos teléfonos pegan detrás.
    let tail = [&picture(40, 24, ImageFormat::Jpeg)[..], PLACE].concat();
    assert_cleans(&tail, true);
}

#[test]
fn a_color_profile_asks_to_draw_the_picture_again() {
    let icc = segment(0xe2, &[b"ICC_PROFILE\0\x01\x01", PLACE]);
    let cleaned = clean(&jpeg_with(&icc)).unwrap();
    assert!(!cleaned.faithful && !has_place(&cleaned.bytes));
    let icc = png_chunk(b"iCCP", PLACE);
    let cleaned = clean(&png_with(&icc)).unwrap();
    assert!(!cleaned.faithful && !has_place(&cleaned.bytes));
}

#[test]
fn unusual_colors_ask_to_draw_the_picture_again() {
    let srgb = [
        31_270_u32, 32_900, 64_000, 33_000, 30_000, 60_000, 15_000, 6_000,
    ]
    .map(u32::to_be_bytes)
    .concat();
    let png = |body: &[u8]| clean(&png_with(&png_chunk(b"cHRM", body))).unwrap();
    assert!(png(&srgb).faithful);
    assert!(!png(&[9; 32]).faithful);
    let long = segment(0xee, &[b"Adobe", &[0; 9]]);
    assert!(!clean(&jpeg_with(&long)).unwrap().faithful);
}

#[test]
fn an_unreadable_exif_asks_to_draw_the_picture_again() {
    for bad in [
        &b"??"[..],
        b"II*\0\xff\xff\xff\xff",
        b"MM\0*\0\0\0\x08\xff\xff",
    ] {
        let cleaned = clean(&jpeg_with(&segment(0xe1, &[b"Exif\0\0", bad]))).unwrap();
        assert!(!cleaned.faithful);
    }
}

#[test]
fn the_adobe_mark_keeps_only_the_color_transform() {
    let marked = |hidden: &[u8]| jpeg_with(&segment(0xee, &[b"Adobe", hidden, &[1]]));
    let clean_mark = marked(&[0, 100, 0, 0, 0, 0]);
    let cleaned = clean(&marked(b"secret")).unwrap();
    assert!(cleaned.bytes.windows(5).any(|w| w == b"Adobe"));
    assert_eq!(cleaned.bytes, clean(&clean_mark).unwrap().bytes);
    assert!(check(&cleaned.bytes).is_ok());
}

#[test]
fn a_png_loses_every_metadata_and_keeps_its_pixels() {
    assert_cleans(&png_with(&png_chunk(b"eXIf", &exif(1))), true);
    assert_cleans(&png_with(&png_chunk(b"eXIf", &exif(8))), false);
    let text = [b"Comment\0", PLACE].concat();
    assert_cleans(&png_with(&png_chunk(b"tEXt", &text)), true);
    // Un trozo inventado, que ningún programa conoce.
    assert_cleans(&png_with(&png_chunk(b"suIt", PLACE)), true);
    let tail = [&picture(40, 24, ImageFormat::Png)[..], PLACE].concat();
    assert_cleans(&tail, true);
    let needed = png_with(&png_chunk(b"SUIT", PLACE));
    assert_eq!(clean(&needed), Err(MediaError::Corrupt));
}

#[test]
fn a_webp_loses_every_metadata_and_keeps_its_pixels() {
    let image = lossless();
    let header = [0x1c, 0, 0, 0, 39, 0, 0, 23, 0, 0];
    for (orientation, faithful) in [(1, true), (3, false)] {
        let dirty = webp(&[
            (b"VP8X", &header),
            (b"VP8L", &image),
            (b"EXIF", &exif(orientation)),
            (b"XMP ", PLACE),
        ]);
        assert_cleans(&dirty, faithful);
    }
    assert_cleans(&[&webp(&[(b"VP8L", &image)])[..], PLACE].concat(), true);
}

#[test]
fn a_lossy_webp_keeps_its_transparency() {
    // Solo las cabeceras: aquí no se descodifica.
    let lossy = [&[0x10, 0, 0, 0x9d, 1, 0x2a, 40, 0, 24, 0][..], &[5; 9]].concat();
    let plain = webp(&[(b"VP8 ", &lossy)]);
    let size = Info {
        format: Format::WebP,
        width: 40,
        height: 24,
    };
    assert_eq!(check(&plain), Ok(size));
    let header = [0x10, 0, 0, 0, 39, 0, 0, 23, 0, 0];
    let clear = webp(&[(b"VP8X", &header), (b"ALPH", &[1, 2, 3]), (b"VP8 ", &lossy)]);
    assert_eq!(check(&clear), Ok(size));
    let dirty = webp(&[
        (b"VP8X", &[0x18, 9, 9, 9, 1, 0, 0, 1, 0, 0]),
        (b"ALPH", &[1, 2, 3]),
        (b"VP8 ", &lossy),
        (b"EXIF", PLACE),
    ]);
    assert_eq!(clean(&dirty).unwrap().bytes, clear);
    let animated = webp(&[(b"VP8X", &header), (b"ANIM", &[0; 6]), (b"ANMF", &lossy)]);
    assert_eq!(clean(&animated), Err(MediaError::Corrupt));
}

#[test]
fn the_real_type_counts_and_the_limits_apply() {
    for (format, expected) in [
        (ImageFormat::Jpeg, Format::Jpeg),
        (ImageFormat::Png, Format::Png),
        (ImageFormat::WebP, Format::WebP),
    ] {
        let cleaned = clean(&picture(9, 5, format)).unwrap();
        assert!(cleaned.faithful);
        assert_eq!(check(&cleaned.bytes).unwrap().format, expected);
        let cut = &cleaned.bytes[..cleaned.bytes.len() - 3];
        assert_eq!(clean(cut), Err(MediaError::Corrupt));
        for (width, height, fits) in [(MAX_SIDE, 1, true), (1, MAX_SIDE + 1, false)] {
            let cleaned = clean(&picture(width, height, format)).unwrap();
            let expected = if fits {
                Ok(cleaned.info)
            } else {
                Err(MediaError::Dimensions)
            };
            assert_eq!(check(&cleaned.bytes), expected);
        }
    }
    for other in [
        &b""[..],
        b"GIF89a",
        b"<svg>",
        b"RIFF\0\0\0\0WAVE",
        b"%PDF-1.7",
    ] {
        assert_eq!(check(other), Err(MediaError::Format));
    }
    assert_eq!(check(&vec![0xff; MAX_BYTES + 1]), Err(MediaError::TooLarge));
}

#[test]
fn the_cid_is_the_one_of_the_protocol() {
    let digest = Digest::of(b"x");
    let cid = digest.cid();
    assert!(is_cid(&cid));
    assert_eq!(Digest::from_cid(&cid), Some(digest));
    // Otro último carácter, uno de más, uno de menos, sin prefijo o con mayúsculas.
    for bad in [
        format!("{}b", &cid[..54]),
        format!("{cid}a"),
        cid[..54].to_owned(),
        cid[3..].to_owned(),
        cid.to_uppercase(),
        String::new(),
    ] {
        assert_eq!(Digest::from_cid(&bad), None, "{bad}");
    }
    for bad in ["", "b3_", "b3_../x", &"b3_".repeat(20)] {
        assert!(!is_cid(bad));
    }
    // BLAKE3 de una entrada vacía, en base32.
    assert_eq!(
        Digest::of(b"").cid(),
        "b3_v4jutopv7gq2nicajxvdnxgjjgn4wjojvxarfn6mtkj4vza7gjra"
    );
}

proptest! {
    /// Con bytes cambiados o cortados no se cae, y lo que da por limpio sigue limpio.
    #[test]
    fn damaged_files_never_panic(
        which in 0usize..3,
        changes in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 0..6),
        cut in any::<prop::sample::Index>(),
    ) {
        let format = [ImageFormat::Jpeg, ImageFormat::Png, ImageFormat::WebP][which];
        let mut bytes = picture(16, 9, format);
        for (at, value) in changes {
            let at = at.index(bytes.len());
            bytes[at] = value;
        }
        for bytes in [&bytes[..], &bytes[..cut.index(bytes.len())]] {
            if let Ok(cleaned) = clean(bytes) {
                let again = clean(&cleaned.bytes).unwrap();
                prop_assert_eq!(again.bytes, cleaned.bytes);
                prop_assert!(again.faithful);
            }
        }
    }
}
