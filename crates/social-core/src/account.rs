//! El secreto de una cuenta y lo que sale de él (`docs/05` §11, ADR-040).
//!
//! Todo parte de 32 bytes al azar, que son también las 24 palabras de recuperación. De
//! ellos se deriva la llave raíz, así que la frase basta para volver. El secreto no se
//! guarda nunca sin cifrar ni sale de estos tipos, salvo como frase para la persona.

use core::fmt;
use std::collections::BTreeMap;

use social_crypto::{
    AeadKey, CryptoError, SecretBytes, SecretKey32, SigningKey, hkdf_sha256, open, phrase_decode,
    phrase_encode, seal,
};

pub use social_crypto::PhraseLanguage;

use crate::kinds::KINDS;
use crate::{CoreError, Event, Json, UnsignedEvent};

/// Etiquetas de derivación. Cambiar una dejaría a todos sin su cuenta.
const ROOT_INFO: &[u8] = b"social/v1/account-root/0";
const SEAL_INFO: &[u8] = b"social/v1/account-seal";

/// Fallo al usar el secreto de una cuenta. Nunca lleva material secreto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountError {
    /// De la criptografía: frase mal escrita, copia que no se abre...
    Crypto(CryptoError),
    /// Del protocolo: el evento pedido no es válido.
    Core(CoreError),
}

impl fmt::Display for AccountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Crypto(e) => e.fmt(f),
            Self::Core(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for AccountError {}

impl From<CryptoError> for AccountError {
    fn from(e: CryptoError) -> Self {
        Self::Crypto(e)
    }
}

impl From<CoreError> for AccountError {
    fn from(e: CoreError) -> Self {
        Self::Core(e)
    }
}

/// Secreto de una cuenta. Se borra al liberarse. No implementa `Debug`, `Clone` ni
/// serialización (I-3).
pub struct AccountSecret(SecretKey32);

impl AccountSecret {
    /// Una cuenta nueva.
    ///
    /// # Errors
    /// Si el sistema no entrega aleatoriedad.
    pub fn generate() -> Result<Self, AccountError> {
        Ok(Self(SecretKey32::generate()?))
    }

    /// Solo para vectores: un secreto conocido.
    pub(crate) const fn from_secret(secret: SecretKey32) -> Self {
        Self(secret)
    }

    /// Recupera la cuenta de sus 24 palabras, en cualquiera de los idiomas.
    ///
    /// # Errors
    /// `E_CRYPTO_PHRASE_LENGTH`, `E_CRYPTO_PHRASE_WORD` o `E_CRYPTO_PHRASE_CHECKSUM`.
    pub fn from_phrase(text: &str) -> Result<Self, AccountError> {
        Ok(Self(phrase_decode(text)?))
    }

    /// Las 24 palabras, para enseñarlas una vez a su dueño.
    ///
    /// # Errors
    /// No puede fallar con un secreto de 32 bytes.
    pub fn phrase(&self, language: PhraseLanguage) -> Result<SecretBytes, AccountError> {
        Ok(phrase_encode(&self.0, language)?)
    }

    /// La persona copió bien su frase.
    #[must_use]
    pub fn matches_phrase(&self, text: &str) -> bool {
        phrase_decode(text).is_ok_and(|other| other == self.0)
    }

    /// Llave pública raíz, que es el identificador de la cuenta.
    ///
    /// # Errors
    /// No puede fallar: la longitud pedida a la derivación es fija.
    pub fn account(&self) -> Result<[u8; 32], AccountError> {
        Ok(self.root()?.verifying_key().to_bytes())
    }

    /// Autoriza a una llave de dispositivo a firmar por la cuenta todo lo que un
    /// dispositivo puede firmar, hasta `expires_at` (90 días como máximo).
    ///
    /// # Errors
    /// El código de la regla de `docs/06` §4 que el permiso no cumpla.
    pub fn grant_device(
        &self,
        device: &[u8; 32],
        created_at: i64,
        expires_at: i64,
        label: &str,
    ) -> Result<Event, AccountError> {
        let caps = KINDS
            .iter()
            .filter(|spec| spec.signer.delegable())
            .map(|spec| spec.kind.into())
            .collect();
        let content = BTreeMap::from([
            ("device".to_owned(), hex::encode(device).into()),
            ("caps".to_owned(), Json::Array(caps)),
            ("expires_at".to_owned(), Json::Int(expires_at)),
            ("label".to_owned(), label.into()),
        ]);
        self.sign_as_root("device.grant", created_at, content)
    }

    /// Retira el permiso de un dispositivo.
    ///
    /// # Errors
    /// Si `created_at` no es una hora válida.
    pub fn revoke_device(&self, device: &[u8; 32], created_at: i64) -> Result<Event, AccountError> {
        let content = BTreeMap::from([("device".to_owned(), hex::encode(device).into())]);
        self.sign_as_root("device.revoke", created_at, content)
    }

    /// Acción de moderación sobre un evento, una cuenta o una imagen. Solo vale si esta cuenta
    /// es una llave de operador (ADR-060).
    ///
    /// # Errors
    /// Si `action`, `reason_code` o `created_at` no son válidos.
    pub fn moderate(
        &self,
        target: &[u8; 32],
        action: &str,
        reason_code: &str,
        created_at: i64,
    ) -> Result<Event, AccountError> {
        let content = BTreeMap::from([
            ("target".to_owned(), hex::encode(target).into()),
            ("action".to_owned(), action.into()),
            ("reason_code".to_owned(), reason_code.into()),
        ]);
        self.sign_as_root("mod.action", created_at, content)
    }

    /// Permiso para descartar los reportes sobre `target`. Solo vale si esta cuenta es una
    /// llave de operador (ADR-062).
    ///
    /// # Errors
    /// Si `created_at` no es una hora válida.
    pub fn dismiss_reports(
        &self,
        target: &[u8; 32],
        created_at: i64,
    ) -> Result<Event, AccountError> {
        let content = BTreeMap::from([
            ("purpose".to_owned(), "dismiss_reports".into()),
            ("nonce".to_owned(), hex::encode(target).into()),
        ]);
        self.sign_as_root("auth.request", created_at, content)
    }

    /// Cifra el secreto para guardarlo en este dispositivo. `lock` es lo que lo abre, por
    /// ejemplo el secreto de una passkey.
    ///
    /// # Errors
    /// Si el sistema no entrega aleatoriedad.
    pub fn seal(&self, lock: &SecretKey32) -> Result<Vec<u8>, AccountError> {
        let aad = seal_aad(&self.account()?);
        Ok(seal(&seal_key(lock)?, &aad, self.0.expose())?)
    }

    /// Abre lo que cifró [`Self::seal`] para la cuenta `account`.
    ///
    /// # Errors
    /// `E_CRYPTO_AEAD` si `lock` no es el suyo, si la copia está dañada o si es de otra
    /// cuenta.
    pub fn open(
        lock: &SecretKey32,
        sealed: &[u8],
        account: &[u8; 32],
    ) -> Result<Self, AccountError> {
        let bytes = open(&seal_key(lock)?, &seal_aad(account), sealed)?;
        let secret = Self(to_key(&bytes)?);
        if secret.account()? != *account {
            return Err(CryptoError::AeadFailure.into());
        }
        Ok(secret)
    }

    /// Solo para derivar, dentro de este crate.
    #[cfg(feature = "membership")]
    pub(crate) const fn expose(&self) -> &[u8; 32] {
        self.0.expose()
    }

    /// Firma de la cuenta sobre el `id` de una entrada de la lista.
    #[cfg(feature = "membership")]
    pub(crate) fn sign_entry(&self, id: &[u8; 32]) -> Result<[u8; 64], AccountError> {
        Ok(self.root()?.sign(id).to_bytes())
    }

    fn root(&self) -> Result<SigningKey, AccountError> {
        let seed = to_key(&hkdf_sha256(self.0.expose(), None, ROOT_INFO, 32)?)?;
        Ok(SigningKey::from_seed(&seed))
    }

    fn sign_as_root(
        &self,
        kind: &str,
        created_at: i64,
        content: BTreeMap<String, Json>,
    ) -> Result<Event, AccountError> {
        let root = self.root()?;
        let account = root.verifying_key().to_bytes();
        let unsigned = UnsignedEvent {
            account,
            signer: account,
            created_at,
            kind: kind.to_owned(),
            tags: Vec::new(),
            content,
        };
        unsigned.check_content()?;
        Ok(unsigned.sign(&root)?)
    }
}

fn seal_key(lock: &SecretKey32) -> Result<AeadKey, CryptoError> {
    let key = to_key(&hkdf_sha256(lock.expose(), None, SEAL_INFO, 32)?)?;
    Ok(AeadKey::from_bytes(*key.expose()))
}

/// Ata la copia a su cuenta: la de otra no se abre en su lugar.
fn seal_aad(account: &[u8; 32]) -> Vec<u8> {
    [SEAL_INFO, account].concat()
}

pub(crate) fn to_key(bytes: &SecretBytes) -> Result<SecretKey32, CryptoError> {
    let bytes = bytes
        .expose()
        .try_into()
        .map_err(|_| CryptoError::InvalidLength)?;
    Ok(SecretKey32::from_bytes(bytes))
}
