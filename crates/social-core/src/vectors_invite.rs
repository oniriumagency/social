//! Vectores dorados de los códigos de invitación (`spec/vectors/invite.json`, ADR-045): cómo
//! se escribe cada código y qué sale de él. Si cambian, los códigos ya repartidos no sirven.
//!
//! Los secretos son públicos y solo de prueba.

use std::collections::BTreeMap;

use crate::account::AccountError;
use crate::hexfmt::decode_fixed;
use crate::invite::InviteCode;
use crate::vectors::SuiteReport;
use crate::vectors_list::{hx, obj};
use crate::{CoreError, ErrorCode, Json};

fn secrets() -> [(&'static str, [u8; 16]); 4] {
    let mut counting = [0; 16];
    for (n, byte) in (0u8..).zip(counting.iter_mut()) {
        *byte = n;
    }
    [
        ("ceros", [0; 16]),
        ("0x7f", [0x7f; 16]),
        ("unos", [0xff; 16]),
        ("de 0 a 15", counting),
    ]
}

fn written(code: &InviteCode) -> String {
    String::from_utf8_lossy(code.to_text().expose()).into_owned()
}

/// Lo que sale de un código, en el orden del archivo.
fn derived(code: &InviteCode) -> Result<[(&'static str, Json); 3], AccountError> {
    Ok([
        ("box", hx(&code.box_id()?)),
        ("invite_key", hx(&code.invite_key()?)),
        ("parcel_key", hx(code.derive_parcel_key()?.expose())),
    ])
}

/// Genera `spec/vectors/invite.json` (`pnpm vectors:gen`).
///
/// # Errors
/// Solo si la derivación falla, que no puede ocurrir.
pub fn generate_invite_suite() -> Result<String, CoreError> {
    let internal = |e: AccountError| CoreError::new(ErrorCode::Schema, e.to_string());
    let mut valid = Vec::new();
    let mut add = |name: &str, secret: [u8; 16], text: String| {
        let code = InviteCode::from_secret(secret);
        let mut pairs = vec![
            ("name", name.into()),
            ("secret", hx(&secret)),
            ("text", text.into()),
            ("canonical", written(&code).into()),
        ];
        pairs.extend(derived(&code).map_err(internal)?);
        valid.push(obj(pairs));
        Ok::<_, CoreError>(())
    };
    let zero = written(&InviteCode::from_secret([0; 16]));
    for (name, secret) in secrets() {
        add(name, secret, written(&InviteCode::from_secret(secret)))?;
    }
    add("sin guiones", [0; 16], zero.replace('-', ""))?;
    let loose = format!(" {}\n", zero.to_lowercase().replace('-', " "));
    add("minúsculas y espacios", [0; 16], loose)?;
    // Los ceros de los primeros grupos, escritos como letra o.
    let letters = format!("OOOO-oooo-{}", &zero[10..]);
    add("la letra o en lugar del cero", [0; 16], letters)?;

    let mut changed = zero.clone();
    changed.replace_range(..1, "1");
    let invalid = [
        ("vacío", String::new()),
        ("le falta el último carácter", zero[..zero.len() - 1].into()),
        ("le sobra un carácter", format!("{zero}0")),
        ("un carácter cambiado", changed),
        ("un carácter que no existe", zero.replacen('0', "U", 1)),
    ]
    .into_iter()
    .map(|(name, text)| {
        obj(vec![
            ("name", name.into()),
            ("text", text.into()),
            ("error", ErrorCode::InviteCode.as_str().into()),
        ])
    })
    .collect();
    let suite = obj(vec![
        ("suite", "invite".into()),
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
    let secret = decode_fixed(text(vector, "secret")?, "secret").map_err(|e| e.to_string())?;
    let read = InviteCode::from_text(text(vector, "text")?).map_err(show)?;
    for code in [InviteCode::from_secret(secret), read] {
        if written(&code) != text(vector, "canonical")? {
            return Err("el código se escribe distinto".into());
        }
        for (field, value) in derived(&code).map_err(show)? {
            if value.as_str() != Some(text(vector, field)?) {
                return Err(format!("{field} distinto"));
            }
        }
    }
    Ok(())
}

fn check_invalid(vector: &Json) -> Result<(), String> {
    let expected = text(vector, "error")?;
    match InviteCode::from_text(text(vector, "text")?) {
        Err(AccountError::Core(e)) if e.code.as_str() == expected => Ok(()),
        Err(e) => Err(format!("se esperaba {expected} y dio {e}")),
        Ok(_) => Err("se aceptó".into()),
    }
}
