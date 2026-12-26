use core::fmt;

/// Error criptográfico con código estable. Nunca contiene material secreto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CryptoError {
    /// Una llave pública no es un punto válido de la curva o tiene orden pequeño.
    InvalidPublicKey,
    /// La firma no es válida para el mensaje y la llave, o no es canónica.
    InvalidSignature,
    /// Longitud de entrada incorrecta (llave, firma, nonce o salida).
    InvalidLength,
    /// El cifrado autenticado falló: texto cifrado, nonce, datos asociados o llave incorrectos.
    AeadFailure,
    /// La derivación de llaves pidió más bytes de los que HKDF puede producir.
    KdfOutputTooLong,
    /// El sistema operativo no pudo entregar aleatoriedad.
    RandomUnavailable,
    /// La frase de recuperación no tiene 24 palabras.
    PhraseLength,
    /// Una palabra de la frase no está en la lista de su idioma.
    PhraseWord,
    /// Las palabras existen, pero alguna está cambiada o fuera de sitio.
    PhraseChecksum,
    /// El navegador no sabe crear llaves Ed25519 que no se puedan copiar.
    WebKeyUnsupported,
    /// El navegador no pudo usar la llave de dispositivo, o lo guardado no es una.
    WebKeyFailure,
    /// El navegador o su gestor no dan un secreto por passkey (extensión PRF).
    PasskeyUnsupported,
    /// La persona no autorizó la passkey, tardó demasiado o ya no existe.
    PasskeyDenied,
    /// Un compromiso de la lista es cero o no es un elemento del campo.
    InvalidCommitment,
    /// Esta identidad no está en la lista que se dio.
    NotAMember,
    /// No se pudo crear la prueba de pertenencia.
    ProofFailure,
}

impl CryptoError {
    /// Código estable, apto para API y registros.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidPublicKey => "E_CRYPTO_PUBLIC_KEY",
            Self::InvalidSignature => "E_CRYPTO_SIGNATURE",
            Self::InvalidLength => "E_CRYPTO_LENGTH",
            Self::AeadFailure => "E_CRYPTO_AEAD",
            Self::KdfOutputTooLong => "E_CRYPTO_KDF_LENGTH",
            Self::RandomUnavailable => "E_CRYPTO_RANDOM",
            Self::PhraseLength => "E_CRYPTO_PHRASE_LENGTH",
            Self::PhraseWord => "E_CRYPTO_PHRASE_WORD",
            Self::PhraseChecksum => "E_CRYPTO_PHRASE_CHECKSUM",
            Self::WebKeyUnsupported => "E_CRYPTO_WEB_KEY_UNSUPPORTED",
            Self::WebKeyFailure => "E_CRYPTO_WEB_KEY",
            Self::PasskeyUnsupported => "E_CRYPTO_PASSKEY_UNSUPPORTED",
            Self::PasskeyDenied => "E_CRYPTO_PASSKEY_DENIED",
            Self::InvalidCommitment => "E_CRYPTO_COMMITMENT",
            Self::NotAMember => "E_CRYPTO_NOT_A_MEMBER",
            Self::ProofFailure => "E_CRYPTO_PROOF",
        }
    }
}

impl fmt::Display for CryptoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for CryptoError {}
