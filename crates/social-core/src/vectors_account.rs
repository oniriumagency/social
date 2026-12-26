//! Vectores dorados del secreto de cuenta (`spec/vectors/account.json`, ADR-040): qué frase
//! y qué llave raíz le tocan a cada secreto. Si cambian, la gente pierde su cuenta.
//!
//! Los secretos son públicos y solo de prueba.

use std::collections::BTreeMap;

use social_crypto::{CryptoError, SecretKey32};

use crate::account::{AccountError, AccountSecret, PhraseLanguage};
use crate::vectors::SuiteReport;
use crate::{CoreError, ErrorCode, Json};

fn secrets() -> [(&'static str, [u8; 32]); 4] {
    let mut counting = [0u8; 32];
    for (n, byte) in (0u8..).zip(counting.iter_mut()) {
        *byte = n;
    }
    [
        ("ceros", [0; 32]),
        ("0x7f", [0x7f; 32]),
        ("unos", [0xff; 32]),
        ("de 0 a 31", counting),
    ]
}

fn object(pairs: Vec<(&str, Json)>) -> Json {
    Json::Object(
        pairs
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect::<BTreeMap<_, _>>(),
    )
}

fn phrase(secret: &AccountSecret, language: PhraseLanguage) -> Result<String, AccountError> {
    let bytes = secret.phrase(language)?;
    Ok(String::from_utf8_lossy(bytes.expose()).into_owned())
}

/// Genera `spec/vectors/account.json` (`pnpm vectors:gen`).
///
/// # Errors
/// Solo si la derivación falla, que no puede ocurrir.
pub fn generate_account_suite() -> Result<String, CoreError> {
    let internal = |e: AccountError| CoreError::new(ErrorCode::Schema, e.to_string());
    let mut valid = Vec::new();
    for (name, bytes) in secrets() {
        let secret = AccountSecret::from_secret(SecretKey32::from_bytes(bytes));
        valid.push(object(vec![
            ("name", name.into()),
            ("secret", hex::encode(bytes).into()),
            (
                "phrase_en",
                phrase(&secret, PhraseLanguage::English)
                    .map_err(internal)?
                    .into(),
            ),
            (
                "phrase_es",
                phrase(&secret, PhraseLanguage::Spanish)
                    .map_err(internal)?
                    .into(),
            ),
            (
                "account",
                hex::encode(secret.account().map_err(internal)?).into(),
            ),
        ]));
    }
    let zoo = |n: usize, last: &str| {
        let mut words = vec!["zoo"; n];
        words.push(last);
        words.join(" ")
    };
    let invalid = [
        ("23 palabras", zoo(22, "vote"), CryptoError::PhraseLength),
        (
            "una palabra que no existe",
            zoo(23, "xilofonista"),
            CryptoError::PhraseWord,
        ),
        (
            "palabras de dos idiomas",
            zoo(23, "ábaco"),
            CryptoError::PhraseWord,
        ),
        (
            "una palabra cambiada",
            zoo(23, "zoo"),
            CryptoError::PhraseChecksum,
        ),
    ]
    .into_iter()
    .map(|(name, phrase, error)| {
        object(vec![
            ("name", name.into()),
            ("phrase", phrase.into()),
            ("error", error.code().into()),
        ])
    })
    .collect();
    let suite = object(vec![
        ("suite", "account".into()),
        ("valid", Json::Array(valid)),
        ("invalid", Json::Array(invalid)),
    ]);
    Ok(suite.to_canonical_string() + "\n")
}

pub(crate) fn run(suite: &BTreeMap<String, Json>, report: &mut SuiteReport) {
    for (list, check) in [
        ("valid", check_valid as fn(&Json) -> Result<(), String>),
        ("invalid", check_invalid),
    ] {
        for vector in suite.get(list).and_then(Json::as_array).unwrap_or_default() {
            match check(vector) {
                Ok(()) => report.passed += 1,
                Err(e) => {
                    let name = text(vector, "name").unwrap_or("sin nombre");
                    report.failures.push(format!("[{list}] {name}: {e}"));
                }
            }
        }
    }
}

fn text<'a>(vector: &'a Json, field: &str) -> Result<&'a str, String> {
    vector
        .as_object()
        .and_then(|o| o.get(field))
        .and_then(Json::as_str)
        .ok_or_else(|| format!("falta {field}"))
}

fn check_valid(vector: &Json) -> Result<(), String> {
    let show = |e: AccountError| e.to_string();
    let bytes = crate::decode_key(text(vector, "secret")?).map_err(|e| e.to_string())?;
    let secret = AccountSecret::from_secret(SecretKey32::from_bytes(bytes));
    for (field, language) in [
        ("phrase_en", PhraseLanguage::English),
        ("phrase_es", PhraseLanguage::Spanish),
    ] {
        let expected = text(vector, field)?;
        if phrase(&secret, language).map_err(show)? != expected {
            return Err(format!("{field} distinta"));
        }
        if !secret.matches_phrase(expected) {
            return Err(format!("{field} no recupera el secreto"));
        }
    }
    if hex::encode(secret.account().map_err(show)?) != text(vector, "account")? {
        return Err("cuenta distinta".into());
    }
    Ok(())
}

fn check_invalid(vector: &Json) -> Result<(), String> {
    let expected = text(vector, "error")?;
    match AccountSecret::from_phrase(text(vector, "phrase")?) {
        Err(e) if e.to_string() == expected => Ok(()),
        Err(e) => Err(format!("se esperaba {expected} y dio {e}")),
        Ok(_) => Err("se aceptó".into()),
    }
}
