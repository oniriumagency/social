use bip39::{Error, Language, Mnemonic};
use unicode_normalization::UnicodeNormalization as _;
use unicode_normalization::char::is_combining_mark;

use crate::{CryptoError, SecretBytes, SecretKey32};

/// Palabras de una frase de recuperación.
pub const PHRASE_WORDS: usize = 24;

/// Idioma de la lista de palabras de una frase de recuperación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhraseLanguage {
    /// Inglés.
    English,
    /// Español.
    Spanish,
}

impl PhraseLanguage {
    const ALL: [Self; 2] = [Self::Spanish, Self::English];

    const fn list(self) -> Language {
        match self {
            Self::English => Language::English,
            Self::Spanish => Language::Spanish,
        }
    }
}

/// Escribe un secreto de 32 bytes como 24 palabras (BIP-39), en UTF-8 y separadas por un
/// espacio. No usa la derivación de semilla de BIP-39: las palabras son el secreto.
///
/// # Errors
/// [`CryptoError::InvalidLength`], que no puede ocurrir con 32 bytes.
pub fn phrase_encode(
    secret: &SecretKey32,
    language: PhraseLanguage,
) -> Result<SecretBytes, CryptoError> {
    let mnemonic = Mnemonic::from_entropy_in(language.list(), secret.expose())
        .map_err(|_| CryptoError::InvalidLength)?;
    Ok(join(mnemonic.words().map(|word| word.nfc())))
}

/// Lee una frase de 24 palabras en cualquiera de los idiomas. Admite mayúsculas, espacios
/// de más y palabras sin tildes: la norma garantiza que ninguna se confunde con otra.
///
/// # Errors
/// [`CryptoError::PhraseLength`], [`CryptoError::PhraseWord`] o
/// [`CryptoError::PhraseChecksum`].
pub fn phrase_decode(text: &str) -> Result<SecretKey32, CryptoError> {
    if text.split_whitespace().count() != PHRASE_WORDS {
        return Err(CryptoError::PhraseLength);
    }
    let mut error = CryptoError::PhraseWord;
    for language in PhraseLanguage::ALL {
        match decode_in(text, language.list()) {
            Ok(secret) => return Ok(secret),
            // Las palabras son de este idioma, pero alguna está cambiada.
            Err(CryptoError::PhraseChecksum) => error = CryptoError::PhraseChecksum,
            Err(_) => {}
        }
    }
    Err(error)
}

fn decode_in(text: &str, language: Language) -> Result<SecretKey32, CryptoError> {
    let list = language.word_list();
    let mut words = Vec::with_capacity(PHRASE_WORDS);
    for typed in text.split_whitespace() {
        let word = list
            .iter()
            .find(|word| plain(word).eq(plain(typed)))
            .ok_or(CryptoError::PhraseWord)?;
        words.push(word.chars());
    }
    let canonical = join(words.into_iter());
    let canonical =
        core::str::from_utf8(canonical.expose()).map_err(|_| CryptoError::PhraseWord)?;
    let mnemonic = Mnemonic::parse_in_normalized(language, canonical).map_err(|e| match e {
        Error::InvalidChecksum => CryptoError::PhraseChecksum,
        _ => CryptoError::PhraseWord,
    })?;
    let entropy = SecretBytes::new(mnemonic.to_entropy());
    let bytes = entropy
        .expose()
        .try_into()
        .map_err(|_| CryptoError::InvalidLength)?;
    Ok(SecretKey32::from_bytes(bytes))
}

/// La palabra en minúsculas y sin tildes ni virgulillas.
fn plain(word: &str) -> impl Iterator<Item = char> + '_ {
    word.nfkd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
}

/// Une palabras con espacios en una memoria que se borra. Reserva de una vez, para que al
/// crecer no queden copias sin borrar.
fn join<W: Iterator<Item = char>>(words: impl Iterator<Item = W>) -> SecretBytes {
    // Ninguna palabra de las listas pasa de 15 bytes.
    let mut out = String::with_capacity(PHRASE_WORDS * 16);
    for (i, word) in words.enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.extend(word);
    }
    SecretBytes::new(out.into_bytes())
}
