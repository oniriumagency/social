//! Las dos llaves de la lista pública que guarda el responsable fuera de línea: la de
//! emergencia (ADR-034), que firma una petición de testigos nuevos, y la de arranque
//! (ADR-045), que firma las primeras invitaciones. Cómo se escriben, se leen y se usan.
//!
//! No abre conexiones de red. Los errores nunca repiten nada de la llave (I-3).

use std::fmt;

pub mod files;

use social_core::list::{Body, ListContext, WitnessSet, check_entry};
use social_core::{CoreError, Json};
use social_crypto::{SecretBytes, SecretKey32, SigningKey, sha256};

/// Renglones con la llave, de 8 bytes cada uno.
const LINES: usize = 4;
const PER_LINE: usize = 8;
/// Caracteres de comprobación al final de cada renglón.
const CHECK: usize = 4;

/// Una de las llaves. Cada una se escribe distinto, para que no se use una por otra.
pub struct Paper {
    /// Letra con que empieza cada renglón.
    letter: char,
    title: &'static str,
    warning: &'static str,
    domain: &'static [u8],
}

/// La llave de emergencia, con renglones `K1` a `K4`.
pub const EMERGENCY: Paper = Paper {
    letter: 'K',
    title: "LLAVE DE EMERGENCIA DE SOCIAL",
    warning: "Quien tenga este texto puede nombrar a los testigos de la lista.",
    domain: b"social/emergency-key/v1",
};

/// La llave de arranque, con renglones `A1` a `A4`.
pub const STARTER: Paper = Paper {
    letter: 'A',
    title: "LLAVE DE ARRANQUE DE SOCIAL",
    warning: "Quien tenga este texto puede invitar a quien quiera, sin límite.",
    domain: b"social/starter-key/v1",
};

/// Por qué no se pudo leer la llave o firmar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// El sistema no dio números al azar.
    Random,
    /// Falta un renglón, o está dos veces.
    LineMissing(char, usize),
    /// Un renglón tiene un carácter equivocado.
    LineWrong(char, usize),
    /// La petición no es un cambio de testigos de emergencia sin firmar.
    NotARequest,
    /// La petición no cumple una regla de la lista.
    Invalid(CoreError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Random => write!(f, "el sistema no dio números al azar"),
            Self::LineMissing(c, n) => write!(f, "el renglón {c}{n} falta o está repetido"),
            Self::LineWrong(c, n) => {
                write!(f, "el renglón {c}{n} tiene algún carácter mal escrito")
            }
            Self::NotARequest => write!(f, "el archivo no es una petición de testigos nuevos"),
            Self::Invalid(e) => write!(f, "la petición no es válida: {e}"),
        }
    }
}

impl std::error::Error for Error {}

/// Llave nueva.
///
/// # Errors
/// [`Error::Random`].
pub fn create() -> Result<SigningKey, Error> {
    SigningKey::generate().map_err(|_| Error::Random)
}

/// El texto que se guarda en una USB o se imprime.
#[must_use]
pub fn to_text(paper: &Paper, key: &SigningKey) -> SecretBytes {
    let seed = key.to_seed();
    let mut text = String::with_capacity(1024);
    text.push_str(&format!(
        "{}\n\n{}\n\
         Guarda dos copias en dos lugares seguros y no lo envíes a nadie.\n\n",
        paper.title, paper.warning
    ));
    for (i, part) in seed.expose().chunks(PER_LINE).enumerate() {
        text.push_str(&format!("{}{}", paper.letter, i + 1));
        let digits = hex::encode(part) + &check(paper, i, part);
        for (n, c) in digits.chars().enumerate() {
            if n % 4 == 0 {
                text.push(' ');
            }
            text.push(c);
        }
        text.push('\n');
    }
    text.push_str("\nLlave pública (esta parte no es secreta):\n");
    text.push_str(&hex::encode(key.verifying_key().to_bytes()));
    text.push('\n');
    SecretBytes::new(text.into_bytes())
}

/// Comprobación de un renglón. Lleva su número, para notar dos renglones cambiados.
fn check(paper: &Paper, line: usize, part: &[u8]) -> String {
    let mut data = paper.domain.to_vec();
    data.push(u8::try_from(line).unwrap_or(u8::MAX));
    data.extend_from_slice(part);
    let mut digits = hex::encode(sha256(&data));
    digits.truncate(CHECK);
    digits
}

/// Lee la llave de un texto como el de [`to_text`]. Solo mira los cuatro renglones de esa
/// llave; da igual cómo estén separados y si van en mayúsculas.
///
/// # Errors
/// El renglón que falta o que está mal escrito.
pub fn from_text(paper: &Paper, text: &SecretBytes) -> Result<SigningKey, Error> {
    let text = String::from_utf8_lossy(text.expose());
    let mut seed = [0u8; LINES * PER_LINE];
    for (i, out) in seed.chunks_mut(PER_LINE).enumerate() {
        let name = format!("{}{}", paper.letter, i + 1).to_lowercase();
        let mut found = text.lines().filter_map(|line| {
            let line: String = line.split_whitespace().collect::<String>().to_lowercase();
            line.strip_prefix(&name).map(str::to_owned)
        });
        let (Some(digits), None) = (found.next(), found.next()) else {
            return Err(Error::LineMissing(paper.letter, i + 1));
        };
        let wrong = Error::LineWrong(paper.letter, i + 1);
        let (part, sum) = digits
            .split_at_checked(PER_LINE * 2)
            .ok_or_else(|| wrong.clone())?;
        hex::decode_to_slice(part, out).map_err(|_| wrong.clone())?;
        if check(paper, i, out) != sum {
            return Err(wrong);
        }
    }
    let secret = SecretKey32::from_bytes(seed);
    std::hint::black_box(&mut seed).fill(0);
    Ok(SigningKey::from_seed(&secret))
}

/// Una petición hecha por un nodo, leída y comprobada.
pub struct Request {
    fields: std::collections::BTreeMap<String, Json>,
    id: [u8; 32],
    /// Lo que se va a firmar.
    pub set: WitnessSet,
}

/// Lee una petición: una entrada `witness_set.emergency` sin su firma (`docs/06` §11.3).
///
/// # Errors
/// [`Error::NotARequest`] o [`Error::Invalid`].
pub fn read_request(raw: &[u8]) -> Result<Request, Error> {
    let Ok(Json::Object(fields)) = Json::parse(raw) else {
        return Err(Error::NotARequest);
    };
    let unsigned = fields.get("sigs").and_then(Json::as_array) == Some(&[]);
    let emergency = fields.get("class").and_then(Json::as_str) == Some("witness_set.emergency");
    if !unsigned || !emergency {
        return Err(Error::NotARequest);
    }
    // Se comprueba firmada con una llave de un solo uso: así vale la misma regla que en los
    // nodos y no hace falta la de verdad para enseñar qué se pide.
    let id = fields
        .get("id")
        .and_then(Json::as_str)
        .and_then(|id| <[u8; 32]>::try_from(hex::decode(id).ok()?).ok())
        .ok_or(Error::NotARequest)?;
    let (_, set) = signed(&fields, &id, &create()?)?;
    Ok(Request { fields, id, set })
}

/// La petición firmada, lista para llevarla al nodo.
///
/// # Errors
/// [`Error::Invalid`].
pub fn sign(request: &Request, key: &SigningKey) -> Result<Vec<u8>, Error> {
    Ok(signed(&request.fields, &request.id, key)?.0)
}

fn signed(
    fields: &std::collections::BTreeMap<String, Json>,
    id: &[u8; 32],
    key: &SigningKey,
) -> Result<(Vec<u8>, WitnessSet), Error> {
    let mut signed = fields.clone();
    let signature = hex::encode(key.sign(id).to_bytes());
    signed.insert("sigs".to_owned(), Json::Array(vec![signature.into()]));
    let raw = Json::Object(signed).to_canonical_vec();
    let number = fields
        .get("body")
        .and_then(Json::as_object)
        .and_then(|body| body.get("number"))
        .and_then(Json::as_int)
        .ok_or(Error::NotARequest)?;
    let context = Offline {
        key: key.verifying_key().to_bytes(),
        previous: number.saturating_sub(1),
    };
    match check_entry(&raw, &context).map_err(Error::Invalid)?.body() {
        Body::EmergencyWitnessSet(set) => Ok((raw, set.clone())),
        _ => Err(Error::NotARequest),
    }
}

/// Sin la lista solo se comprueban la forma, el identificador y la firma. Si el conjunto
/// anterior existe y la llave todavía sirve lo comprueba cada nodo.
struct Offline {
    key: [u8; 32],
    previous: i64,
}

impl ListContext for Offline {
    fn invite_root_key(&self) -> [u8; 32] {
        [0; 32]
    }
    fn emergency_key(&self) -> [u8; 32] {
        self.key
    }
    fn witness_set(&self, number: i64) -> Option<Vec<[u8; 32]>> {
        (number == self.previous).then(Vec::new)
    }
}
