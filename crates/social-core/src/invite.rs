//! Invitaciones de la alfa: el código que recibe el invitado y el paquete cifrado que guarda
//! un nodo hasta que lo recoge (`docs/06` §11.11, ADR-029 y ADR-045).
//!
//! Del código salen tres cosas: la llave de un solo uso que firma la inscripción, la llave
//! que abre el paquete y el nombre del paquete en el nodo. El nodo ve el nombre y el paquete,
//! y con ellos no puede abrirlo ni saber después qué inscripción salió de él.

use std::collections::BTreeMap;

use social_crypto::{
    AeadKey, CryptoError, SecretBytes, SigningKey, fill_random, hkdf_sha256, open, seal, sha256,
};

use crate::account::{AccountError, to_key};
use crate::hexfmt::{decode_fixed, encode_key};
use crate::list::{INVITE_VALIDITY, invite_grant_digest};
use crate::{CoreError, ErrorCode, Json};

const KEY_INFO: &[u8] = b"social/v1/invite-key";
const PARCEL_INFO: &[u8] = b"social/v1/invite-parcel";
const BOX_INFO: &[u8] = b"social/v1/invite-box";
const CHECK_INFO: &[u8] = b"social/v1/invite-check";

/// Bytes al azar de un código: 128 bits.
const SECRET_LEN: usize = 16;
/// Bytes de comprobación, para notar un código mal copiado.
const CHECK_LEN: usize = 4;
const TEXT_LEN: usize = (SECRET_LEN + CHECK_LEN) * 8 / 5;
/// Alfabeto de Crockford: sin I, L, O ni U.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Tamaño de todo paquete antes de cifrar. Es el mismo para todos: así el nodo no distingue
/// una invitación de la llave de arranque de la de un miembro, que lleva una prueba.
const PLAIN_LEN: usize = 256 * 1024;
/// Tamaño de un paquete cifrado.
pub const PARCEL_LEN: usize =
    PLAIN_LEN + social_crypto::XCHACHA_NONCE_LEN + social_crypto::XCHACHA_TAG_LEN;

/// El código de una invitación. Quien lo tenga puede usarla, así que se trata como un
/// secreto: se borra al liberarse y no implementa `Debug` ni `Clone`.
pub struct InviteCode(SecretBytes);

impl InviteCode {
    /// Un código nuevo.
    ///
    /// # Errors
    /// Si el sistema no entrega aleatoriedad.
    pub fn generate() -> Result<Self, AccountError> {
        let mut secret = vec![0; SECRET_LEN];
        fill_random(&mut secret)?;
        Ok(Self(SecretBytes::new(secret)))
    }

    /// Solo para vectores: un secreto conocido.
    pub(crate) fn from_secret(secret: [u8; SECRET_LEN]) -> Self {
        Self(SecretBytes::new(secret.to_vec()))
    }

    /// Lee un código como lo escriba la persona: da igual si van en minúsculas, con espacios
    /// o guiones, y si puso O por 0 o I o L por 1.
    ///
    /// # Errors
    /// `E_INVITE_CODE` si le falta algo o está mal copiado.
    pub fn from_text(text: &str) -> Result<Self, AccountError> {
        let wrong = || CoreError::new(ErrorCode::InviteCode, "el código está mal escrito");
        let mut bytes = Vec::with_capacity(SECRET_LEN + CHECK_LEN);
        let (mut buffer, mut bits, mut digits) = (0u32, 0u32, 0usize);
        for c in text.chars().filter(|c| !c.is_whitespace() && *c != '-') {
            let c = match c.to_ascii_uppercase() {
                'O' => '0',
                'I' | 'L' => '1',
                c => c,
            };
            let digit = ALPHABET
                .iter()
                .position(|a| char::from(*a) == c)
                .and_then(|d| u32::try_from(d).ok())
                .ok_or_else(wrong)?;
            digits += 1;
            if digits > TEXT_LEN {
                return Err(wrong().into());
            }
            buffer = (buffer << 5) | digit;
            bits += 5;
            if bits >= 8 {
                bits -= 8;
                bytes.push(((buffer >> bits) & 0xff) as u8);
            }
        }
        let bytes = SecretBytes::new(bytes);
        let (secret, check) = bytes
            .expose()
            .split_at_checked(SECRET_LEN)
            .ok_or_else(wrong)?;
        if digits != TEXT_LEN || check != checksum(secret) {
            return Err(wrong().into());
        }
        Ok(Self(SecretBytes::new(secret.to_vec())))
    }

    /// El código como se da a la persona: ocho grupos de cuatro caracteres.
    #[must_use]
    pub fn to_text(&self) -> SecretBytes {
        let bytes = SecretBytes::new([self.0.expose(), &checksum(self.0.expose())].concat());
        let mut text = Vec::with_capacity(TEXT_LEN + TEXT_LEN / 4);
        for group in bytes.expose().chunks(5) {
            let value = group.iter().fold(0u64, |v, b| (v << 8) | u64::from(*b));
            for n in (0..8).rev() {
                if n % 4 == 3 && !text.is_empty() {
                    text.push(b'-');
                }
                text.push(ALPHABET[((value >> (n * 5)) & 31) as usize]);
            }
        }
        SecretBytes::new(text)
    }

    /// Nombre del paquete en el nodo. No permite calcular nada más del código.
    ///
    /// # Errors
    /// No puede fallar: la longitud pedida a la derivación es fija.
    pub fn box_id(&self) -> Result<[u8; 32], AccountError> {
        Ok(*to_key(&self.derive(BOX_INFO)?)?.expose())
    }

    pub(crate) fn key(&self) -> Result<SigningKey, AccountError> {
        Ok(SigningKey::from_seed(&to_key(&self.derive(KEY_INFO)?)?))
    }

    pub(crate) fn invite_key(&self) -> Result<[u8; 32], AccountError> {
        Ok(self.key()?.verifying_key().to_bytes())
    }

    pub(crate) fn derive_parcel_key(&self) -> Result<SecretBytes, AccountError> {
        self.derive(PARCEL_INFO)
    }

    fn lock(&self) -> Result<AeadKey, AccountError> {
        let key = to_key(&self.derive_parcel_key()?)?;
        Ok(AeadKey::from_bytes(*key.expose()))
    }

    fn derive(&self, info: &[u8]) -> Result<SecretBytes, AccountError> {
        Ok(hkdf_sha256(self.0.expose(), None, info, 32)?)
    }
}

fn checksum(secret: &[u8]) -> [u8; CHECK_LEN] {
    let hash = sha256(&[CHECK_INFO, secret].concat());
    let mut check = [0; CHECK_LEN];
    check.copy_from_slice(&hash[..CHECK_LEN]);
    check
}

/// Una invitación recién hecha.
pub struct Offer {
    /// Lo que se da al invitado.
    pub code: InviteCode,
    /// Lo que guarda el nodo con el nombre [`InviteCode::box_id`].
    pub parcel: Vec<u8>,
    /// Hasta cuándo se puede usar.
    pub expires_at: i64,
}

/// Quién responde por la invitación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Grant {
    /// La llave de arranque, con su firma sobre el permiso.
    Root([u8; 64]),
    /// Un miembro anónimo, con una prueba sobre el permiso.
    Member {
        period: i64,
        slot: i64,
        cut: [u8; 32],
        code: [u8; 32],
        proof: Vec<u8>,
    },
}

/// Una invitación abierta con su código.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invite {
    /// Hasta cuándo se puede usar.
    pub expires_at: i64,
    /// Cuenta que dice ser la de quien invita, si quiso decirlo. **No está comprobado:** solo
    /// sirve para preguntar si se quiere seguir. No se firma a propósito, para que el
    /// invitado no tenga con qué demostrar a otros quién lo invitó.
    pub from: Option<[u8; 32]>,
    pub(crate) grant: Grant,
}

impl Invite {
    /// Abre el paquete que guardaba el nodo.
    ///
    /// # Errors
    /// `E_CRYPTO_AEAD` si no es el de este código o está dañado; `E_SCHEMA` si lo que lleva
    /// no es una invitación.
    pub fn open(code: &InviteCode, parcel: &[u8]) -> Result<Self, AccountError> {
        let plain = open(&code.lock()?, PARCEL_INFO, parcel)?;
        let bad = || CoreError::new(ErrorCode::Schema, "el paquete no es una invitación");
        if plain.len() != PLAIN_LEN {
            return Err(bad().into());
        }
        let (header, rest) = take(plain.expose()).ok_or_else(bad)?;
        let (proof, _) = take(rest).ok_or_else(bad)?;
        let Ok(Json::Object(header)) = Json::parse(header) else {
            return Err(bad().into());
        };
        Ok(Self::from_header(&header, proof).ok_or_else(bad)?)
    }

    fn from_header(header: &BTreeMap<String, Json>, proof: &[u8]) -> Option<Self> {
        let int = |name: &str| header.get(name).and_then(Json::as_int);
        let text = |name: &str| header.get(name).and_then(Json::as_str);
        let bytes = |name: &str| decode_fixed::<32>(text(name)?, name).ok();
        if int("v") != Some(1) {
            return None;
        }
        let grant = match text("grant") {
            Some(signature) => Grant::Root(decode_fixed(signature, "grant").ok()?),
            None => Grant::Member {
                period: int("period")?,
                slot: int("slot")?,
                cut: bytes("cut")?,
                code: bytes("code")?,
                proof: proof.to_vec(),
            },
        };
        let from = match header.get("from") {
            Some(_) => Some(bytes("from")?),
            None => None,
        };
        Some(Self {
            expires_at: int("expires_at")?,
            from,
            grant,
        })
    }

    pub(crate) fn seal(&self, code: &InviteCode) -> Result<Vec<u8>, AccountError> {
        let mut header = vec![
            ("v", Json::Int(1)),
            ("expires_at", Json::Int(self.expires_at)),
        ];
        if let Some(from) = &self.from {
            header.push(("from", encode_key(from).into()));
        }
        let proof: &[u8] = match &self.grant {
            Grant::Root(signature) => {
                header.push(("grant", hex::encode(signature).into()));
                &[]
            }
            Grant::Member {
                period,
                slot,
                cut,
                code,
                proof,
            } => {
                header.push(("period", Json::Int(*period)));
                header.push(("slot", Json::Int(*slot)));
                header.push(("cut", encode_key(cut).into()));
                header.push(("code", encode_key(code).into()));
                proof
            }
        };
        let header: BTreeMap<_, _> = header.into_iter().map(|(k, v)| (k.to_owned(), v)).collect();
        let mut plain = Vec::with_capacity(PLAIN_LEN);
        for part in [&Json::Object(header).to_canonical_vec(), proof] {
            let len = u32::try_from(part.len()).map_err(|_| CryptoError::InvalidLength)?;
            plain.extend_from_slice(&len.to_be_bytes());
            plain.extend_from_slice(part);
        }
        if plain.len() > PLAIN_LEN {
            return Err(CryptoError::InvalidLength.into());
        }
        plain.resize(PLAIN_LEN, 0);
        let plain = SecretBytes::new(plain);
        Ok(seal(&code.lock()?, PARCEL_INFO, plain.expose())?)
    }
}

/// Un trozo precedido de su longitud, y lo que le sigue.
fn take(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let (len, rest) = bytes.split_first_chunk::<4>()?;
    rest.split_at_checked(usize::try_from(u32::from_be_bytes(*len)).ok()?)
}

/// Una invitación de la llave de arranque. Vence a los 7 días de `now`.
///
/// # Errors
/// Si el sistema no entrega aleatoriedad.
pub fn offer_from_root(
    root: &SigningKey,
    now: i64,
    from: Option<[u8; 32]>,
) -> Result<Offer, AccountError> {
    let code = InviteCode::generate()?;
    let expires_at = now.saturating_add(INVITE_VALIDITY);
    let digest = invite_grant_digest(&code.invite_key()?, expires_at);
    let invite = Invite {
        expires_at,
        from,
        grant: Grant::Root(root.sign(&digest).to_bytes()),
    };
    let parcel = invite.seal(&code)?;
    Ok(Offer {
        code,
        parcel,
        expires_at,
    })
}
