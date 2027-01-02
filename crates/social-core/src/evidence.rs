//! Comprobantes de quién firma un evento y con qué nivel (F1-T22, ADR-065).
//!
//! Quien solo lee no tiene la lista pública ni los permisos de cada cuenta. Quien le entrega
//! los eventos añade los `device.grant` y las entradas de la lista que hacen falta, y esto
//! aplica con ellos la misma validación que la pasarela (I-9).
//!
//! Los comprobantes demuestran lo que afirman, no que no falte algo: quien los entrega puede
//! callarse que un permiso se quitó o que una llave se cambió.

use std::collections::BTreeMap;

use crate::list::{AccountRecord, Body, ListContext, RotationRecord, check_entry, level_at};
use crate::{
    Attestation, CoreError, DeviceGrant, ErrorCode, Event, Json, ValidationContext, validate_event,
};

/// Comprobantes ya comprobados.
#[derive(Debug, Clone, Default)]
pub struct Evidence {
    grants: BTreeMap<([u8; 32], [u8; 32]), Vec<DeviceGrant>>,
    accounts: Vec<AccountRecord>,
    rotations: Vec<RotationRecord>,
}

/// Una entrada de la lista sin su prueba, que ocupa unos 400 KB. El `id` no la cubre, así que
/// las firmas siguen valiendo.
///
/// # Errors
/// `E_JSON_INVALID` o `E_SCHEMA` si no es una entrada.
pub fn without_proof(entry: &[u8]) -> Result<Vec<u8>, CoreError> {
    let Json::Object(mut fields) = Json::parse(entry)? else {
        return Err(CoreError::new(ErrorCode::Schema, "no es una entrada"));
    };
    fields.remove("proof");
    Ok(Json::Object(fields).to_canonical_vec())
}

impl Evidence {
    /// Añade un `device.grant`, firmado por la raíz de su cuenta.
    ///
    /// # Errors
    /// El del primer paso de la validación que no cumpla.
    pub fn add_grant(&mut self, bytes: &[u8]) -> Result<(), CoreError> {
        // Dar permisos no exige nivel en este momento: lo comprobó quien lo admitió, y lo que
        // se firme con él se comprueba en `check`.
        let event = Event::parse_and_verify(bytes)?;
        crate::kinds::check_content(event.kind(), event.created_at(), event.content())?;
        if event.kind() != "device.grant" || event.signer() != event.account() {
            return Err(CoreError::new(
                ErrorCode::SignerRole,
                "no es un permiso firmado por la cuenta",
            ));
        }
        let wrong = |field: &str| CoreError::new(ErrorCode::Schema, field.to_owned());
        let content = event.content();
        let device = content
            .get("device")
            .and_then(Json::as_str)
            .ok_or_else(|| wrong("device"))
            .and_then(|text| crate::hexfmt::decode_fixed::<32>(text, "device"))?;
        let caps = content
            .get("caps")
            .and_then(Json::as_array)
            .ok_or_else(|| wrong("caps"))?
            .iter()
            .filter_map(|cap| cap.as_str().map(str::to_owned))
            .collect();
        let expires_at = content
            .get("expires_at")
            .and_then(Json::as_int)
            .ok_or_else(|| wrong("expires_at"))?;
        self.grants
            .entry((*event.account(), device))
            .or_default()
            .push(DeviceGrant {
                caps,
                granted_at: event.created_at(),
                expires_at,
                revoked_at: None,
            });
        Ok(())
    }

    /// Añade una entrada `account` o `rotate` de la lista, confirmada por los testigos.
    ///
    /// # Errors
    /// Los de [`check_entry`]; `E_WITNESS_QUORUM` si no está confirmada; `E_SCHEMA` si es de
    /// otra clase.
    pub fn add_entry(&mut self, bytes: &[u8], ctx: &dyn ListContext) -> Result<(), CoreError> {
        let entry = check_entry(bytes, ctx)?;
        if entry.confirmation().is_none() {
            return Err(CoreError::new(
                ErrorCode::WitnessQuorum,
                "la entrada no está confirmada",
            ));
        }
        match entry.body() {
            Body::Account(account) => self.accounts.push(account.into()),
            Body::Rotate(rotate) => self.rotations.push(RotationRecord {
                account: rotate.account,
                new_account: rotate.new_account,
                effective_at: rotate.effective_at,
            }),
            _ => return Err(CoreError::new(ErrorCode::Schema, "no da ningún nivel")),
        }
        Ok(())
    }

    /// Nivel que demuestran para `account` en el instante `at` (`docs/06` §11.6).
    #[must_use]
    pub fn level(&self, account: &[u8; 32], at: i64) -> Option<u8> {
        level_at(account, at, &self.accounts, &self.rotations)
    }

    /// Valida un evento por completo con estos comprobantes y devuelve el nivel que tenía su
    /// cuenta. Lo que solo firman el registro o un operador se rechaza: la app no conoce sus
    /// llaves.
    ///
    /// # Errors
    /// El del primer paso que falle.
    pub fn check(&self, event: &[u8]) -> Result<Option<u8>, CoreError> {
        let event = validate_event(event, self)?;
        Ok(self.level(event.account(), event.created_at()))
    }
}

impl ValidationContext for Evidence {
    fn is_registry_key(&self, _: &[u8; 32]) -> bool {
        false
    }
    fn is_operator_key(&self, _: &[u8; 32]) -> bool {
        false
    }
    fn device_grant(&self, account: &[u8; 32], device: &[u8; 32], at: i64) -> Option<DeviceGrant> {
        let history = self.grants.get(&(*account, *device))?;
        history
            .iter()
            .filter(|g| g.granted_at <= at)
            .max_by_key(|g| g.granted_at)
            .or_else(|| history.iter().min_by_key(|g| g.granted_at))
            .cloned()
    }
    fn attestation(&self, account: &[u8; 32], at: i64) -> Option<Attestation> {
        // Vale para ese instante, no por un plazo.
        self.level(account, at).map(|level| Attestation {
            level,
            valid_from: at,
            expires_at: at.saturating_add(1),
        })
    }
}
