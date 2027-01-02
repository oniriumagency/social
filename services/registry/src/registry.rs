//! Operaciones de la lista. Cada escritura es una transacción con el candado puesto.

use std::sync::Arc;

use social_core::list::{
    Body, CUT_REFRESH, Entry, Group, ListContext, RotationRecord, WitnessSet, check_entry,
    check_reception, check_witness_set_replacement, confirmed_digest, deciding_entry, last_mark,
    witness_message,
};
use social_core::{ErrorCode, Json, without_proof};
use social_crypto::{SigningKey, sha256};
use sqlx::postgres::PgConnection;
use sqlx::{PgPool, Row};

use crate::error::core_error;
use crate::store::{self, Id, Sets};
use crate::{ProofSystem, RegistryError, RuleCode, proofs, rules};

/// Lo que viene fijado en el software: de aquí parte la lista de todo nodo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Genesis {
    /// Llave pública de arranque de las invitaciones (ADR-029).
    pub invite_root_key: [u8; 32],
    /// Llave pública de emergencia (ADR-034).
    pub emergency_key: [u8; 32],
    /// Conjunto 1 de testigos.
    pub witnesses: Vec<[u8; 32]>,
}

/// Resultado de firmar una entrada como testigo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Basta con esta firma, o ya estaba: la entrada confirmada, en sus bytes canónicos.
    Confirmed(Vec<u8>),
    /// Hacen falta más testigos: la firma de este.
    Signed {
        /// Conjunto con el que se firma.
        set: i64,
        /// Llave del testigo.
        witness: [u8; 32],
        /// Firma de `witness_message(set, id)`.
        signature: [u8; 64],
    },
}

/// La lista de un nodo.
pub struct Registry {
    pub(crate) pool: PgPool,
    pub(crate) genesis: Genesis,
    proofs: Arc<dyn ProofSystem>,
    witness: Option<SigningKey>,
}

impl Registry {
    /// Lista sobre una base de datos ya migrada. `witness` es la llave de este nodo si es
    /// testigo; no se guarda ni se registra (I-3).
    #[must_use]
    pub fn new(
        pool: PgPool,
        genesis: Genesis,
        proofs: Arc<dyn ProofSystem>,
        witness: Option<SigningKey>,
    ) -> Self {
        Self {
            pool,
            genesis,
            proofs,
            witness,
        }
    }

    /// Comprueba y firma una entrada nueva que pide alguien de fuera. Repetir la misma
    /// petición devuelve lo mismo.
    ///
    /// Los cortes y los cambios de testigos no llevan firma de nadie, así que no se admiten
    /// por aquí: los propone el propio nodo.
    ///
    /// # Errors
    /// El código de la primera regla que falle.
    pub async fn submit(&self, raw: &[u8], now: i64) -> Result<Outcome, RegistryError> {
        self.sign(raw, now, false).await
    }

    /// Propone y firma el corte de un grupo en la última hora fija. `None` si no cambió
    /// nada desde el anterior y este tiene menos de 12 horas: la app solo admite cortes
    /// recientes (ADR-043).
    ///
    /// # Errors
    /// El código de la primera regla que falle.
    pub async fn propose_cut(
        &self,
        group: Group,
        now: i64,
    ) -> Result<Option<Outcome>, RegistryError> {
        self.require_proofs()?;
        let as_of = last_mark(now);
        let body = {
            let mut conn = self.pool.acquire().await?;
            let mut tx = store::snapshot(&mut conn).await?;
            let sets = store::load_sets(&mut tx, &self.genesis).await?;
            let members = store::members(&mut tx, group, as_of).await?;
            let prev_id = store::cut_id(&mut tx, group, None).await?;
            let prev = match &prev_id {
                Some(id) => store::cut(&mut tx, &sets, id).await?,
                None => None,
            };
            let unchanged = prev.as_ref().map_or(members.is_empty(), |p| {
                p.as_of >= as_of || p.commitments == members && p.as_of > as_of - CUT_REFRESH
            });
            if unchanged {
                return Ok(None);
            }
            let root = proofs::root(&self.proofs, &members)
                .await
                .ok_or(RuleCode::ProofUnavailable)?;
            let mut body = vec![
                ("group", group.as_str().into()),
                ("number", Json::Int(prev.map_or(1, |p| p.number + 1))),
                ("as_of", Json::Int(as_of)),
                ("root", hex_json(&root)),
                (
                    "commitments",
                    Json::Array(members.iter().map(|c| hex_json(c)).collect()),
                ),
            ];
            if let Some(id) = prev_id {
                body.push(("prev", hex_json(&id)));
            }
            body
        };
        let raw = unsigned_entry("cut", body);
        self.sign(&raw, now, true).await.map(Some)
    }

    /// Propone y firma un conjunto nuevo de testigos, con todo lo confirmado hasta ahora.
    /// Desde ese momento este nodo no firma nada más con el conjunto vigente.
    ///
    /// # Errors
    /// El código de la primera regla que falle.
    pub async fn propose_witness_set(
        &self,
        witnesses: &[[u8; 32]],
        now: i64,
    ) -> Result<Outcome, RegistryError> {
        self.require_proofs()?;
        let mut tx = store::begin(&self.pool).await?;
        let sets = store::load_sets(&mut tx, &self.genesis).await?;
        let ids = store::confirmed_ids(&mut tx).await?;
        let raw = unsigned_entry("witness_set", set_body(sets.current() + 1, witnesses, &ids));
        let entry = check_entry(&raw, &sets)?;
        let outcome = self
            .sign_checked(&mut tx, &sets, &entry, &raw, now, None)
            .await?;
        if let Outcome::Confirmed(raw) = &outcome {
            self.apply_set(&mut tx, &sets, raw, &ids, now, &mut None)
                .await?;
        }
        tx.commit().await?;
        Ok(outcome)
    }

    /// Petición para la llave de emergencia (ADR-034): el conjunto `number`, con lo confirmado
    /// antes de él que tiene este nodo. Se firma fuera de línea y se aplica con
    /// [`Self::apply_witness_set`]. `number` es el siguiente si se perdió la llave del
    /// testigo, o el del cambio que haya que sustituir.
    ///
    /// # Errors
    /// `E_WITNESS_SET_UNKNOWN` si no se conoce el conjunto anterior a `number`.
    pub async fn emergency_request(
        &self,
        witnesses: &[[u8; 32]],
        number: i64,
    ) -> Result<Vec<u8>, RegistryError> {
        let mut conn = self.pool.acquire().await?;
        let mut tx = store::snapshot(&mut conn).await?;
        let sets = store::load_sets(&mut tx, &self.genesis).await?;
        if sets.witness_set(number.saturating_sub(1)).is_none() {
            return Err(core_error(
                ErrorCode::WitnessSetUnknown,
                "no se conoce el conjunto anterior",
            )
            .into());
        }
        let ids = store::ids_page(&mut tx, number, &[0; 32], i64::MAX).await?;
        Ok(unsigned_entry(
            "witness_set.emergency",
            set_body(number, witnesses, &ids),
        ))
    }

    async fn sign(&self, raw: &[u8], now: i64, own: bool) -> Result<Outcome, RegistryError> {
        self.require_proofs()?;
        let proven = self.prove(raw, own).await?;
        let mut tx = store::begin(&self.pool).await?;
        let sets = store::load_sets(&mut tx, &self.genesis).await?;
        let entry = check_entry(raw, &sets)?;
        let accepted = match entry.body() {
            Body::Cut(_) => own,
            Body::WitnessSet(_) | Body::EmergencyWitnessSet(_) => false,
            _ => true,
        };
        if !accepted {
            return Err(RuleCode::ClassNotAccepted.into());
        }
        if let Some(raw) = store::raw_entry(&mut tx, entry.id()).await? {
            return Ok(Outcome::Confirmed(raw));
        }
        let outcome = self
            .sign_checked(&mut tx, &sets, &entry, raw, now, proven)
            .await?;
        if let Outcome::Confirmed(raw) = &outcome {
            let confirmed = check_entry(raw, &sets)?;
            store::insert(&mut tx, &sets, &confirmed, raw).await?;
        }
        tx.commit().await?;
        Ok(outcome)
    }

    /// Aplica las reglas del testigo, anota lo que ocupa la entrada y la firma. Lo anotado y
    /// la firma salen juntos: quien llama confirma la transacción antes de entregarla.
    async fn sign_checked(
        &self,
        tx: &mut PgConnection,
        sets: &Sets,
        entry: &Entry,
        raw: &[u8],
        now: i64,
        proven: Option<Id>,
    ) -> Result<Outcome, RegistryError> {
        let set = sets.current();
        let members = sets.witness_set(set).unwrap_or_default();
        let key = self.witness.as_ref().ok_or(RuleCode::NotWitness)?;
        let witness = key.verifying_key().to_bytes();
        if !members.contains(&witness) {
            return Err(RuleCode::NotWitness.into());
        }
        // Una entrada que este testigo ya firmó se vuelve a firmar: las reglas que comparan con
        // «lo anterior» la rechazarían por ella misma. Pero el identificador no cubre la
        // prueba, y esta copia puede traer otra: se comprueba siempre.
        let signed = store::is_signed(tx, entry.id()).await?;
        let cut = if signed && entry.proof_statement().is_none() {
            None
        } else {
            rules::check_proof(tx, sets, &self.proofs, entry, now, true, proven).await?
        };
        if !signed {
            check_reception(entry, now)?;
            rules::check_before_signing(tx, sets, entry, cut, now).await?;
            store::put_claims(tx, entry, false).await?;
            store::mark_signed(tx, entry.id()).await?;
        }
        let signature = key.sign(&witness_message(set, entry.id())).to_bytes();
        // Más de dos tercios (`docs/06` §11.4).
        if 3 > members.len() * 2 {
            let raw = with_confirmation(raw, set, &[(witness, signature)])?;
            return Ok(Outcome::Confirmed(raw));
        }
        Ok(Outcome::Signed {
            set,
            witness,
            signature,
        })
    }

    /// Guarda una entrada ya confirmada que llega de otro nodo. Devuelve `false` si ya
    /// estaba. Con `E_LIST_INCOMPLETE` o `E_CUT_CONTINUITY` puede faltar algo que llegue
    /// después: vale volver a intentarlo.
    ///
    /// # Errors
    /// El código de la primera regla que falle.
    pub async fn import(&self, raw: &[u8], now: i64) -> Result<bool, RegistryError> {
        self.require_proofs()?;
        let proven = self.prove(raw, false).await?;
        let mut tx = store::begin(&self.pool).await?;
        let sets = store::load_sets(&mut tx, &self.genesis).await?;
        let entry = check_entry(raw, &sets)?;
        if matches!(
            entry.body(),
            Body::WitnessSet(_) | Body::EmergencyWitnessSet(_)
        ) {
            // Necesitan la lista de lo confirmado: `apply_witness_set`.
            return Err(RuleCode::ClassNotAccepted.into());
        }
        let Some(confirmation) = entry.confirmation() else {
            return Err(
                core_error(ErrorCode::WitnessQuorum, "la entrada no está confirmada").into(),
            );
        };
        if store::raw_entry(&mut tx, entry.id()).await?.is_some() {
            return Ok(false);
        }
        // Lo que confirmó un conjunto retirado solo vale si está en la huella de su sucesor,
        // y al aplicar el sucesor ya se exigió tenerlo todo.
        if confirmation.set != sets.current() {
            return Err(RuleCode::WitnessSetRetired.into());
        }
        rules::check_proof(&mut tx, &sets, &self.proofs, &entry, now, false, proven).await?;
        store::insert(&mut tx, &sets, &entry, raw).await?;
        tx.commit().await?;
        Ok(true)
    }

    /// Aplica un cambio de testigos confirmado, o uno de emergencia. `ids` son los
    /// identificadores que fija su huella; todos deben estar ya en este nodo, guardados o en
    /// espera ([`Self::stage`]). Descarta lo que no esté entre ellos. Devuelve `false` si ya
    /// estaba.
    ///
    /// # Errors
    /// El código de la primera regla que falle.
    pub async fn apply_witness_set(
        &self,
        raw: &[u8],
        ids: &[[u8; 32]],
        now: i64,
    ) -> Result<bool, RegistryError> {
        self.require_proofs()?;
        let mut tx = store::begin(&self.pool).await?;
        let sets = store::load_sets(&mut tx, &self.genesis).await?;
        let mut unproven = None;
        let applied = self
            .apply_set(&mut tx, &sets, raw, ids, now, &mut unproven)
            .await;
        if applied.is_ok() {
            tx.commit().await?;
        } else {
            tx.rollback().await?;
            // Era una copia con la prueba estropeada, no una entrada falsa: sin quitarla no se
            // volvería a descargar, y el cambio de testigos no se aplicaría nunca.
            if unproven.is_some() {
                let mut conn = self.pool.acquire().await?;
                store::unstage(&mut conn, unproven.as_ref()).await?;
            }
        }
        applied
    }

    /// Aplica un cambio de emergencia ya firmado, pedido con [`Self::emergency_request`].
    /// Devuelve `false` si ya estaba.
    ///
    /// # Errors
    /// `E_DIGEST_MISMATCH` si lo confirmado cambió desde la petición: hay que hacer otra.
    pub async fn apply_emergency(&self, raw: &[u8], now: i64) -> Result<bool, RegistryError> {
        self.require_proofs()?;
        let mut tx = store::begin(&self.pool).await?;
        let sets = store::load_sets(&mut tx, &self.genesis).await?;
        let entry = check_entry(raw, &sets)?;
        let Body::EmergencyWitnessSet(set) = entry.body() else {
            return Err(RuleCode::ClassNotAccepted.into());
        };
        let ids = store::ids_page(&mut tx, set.number, &[0; 32], i64::MAX).await?;
        let applied = self
            .apply_set(&mut tx, &sets, raw, &ids, now, &mut None)
            .await?;
        tx.commit().await?;
        Ok(applied)
    }

    async fn apply_set(
        &self,
        tx: &mut PgConnection,
        sets: &Sets,
        raw: &[u8],
        ids: &[[u8; 32]],
        now: i64,
        unproven: &mut Option<Id>,
    ) -> Result<bool, RegistryError> {
        let entry = check_entry(raw, sets)?;
        let Some(set) = successor(tx, sets, &entry).await? else {
            return Ok(false);
        };
        let mut ids = ids.to_vec();
        ids.sort_unstable();
        ids.dedup();
        if i64::try_from(ids.len()) != Ok(set.confirmed_count)
            || confirmed_digest(&ids) != set.confirmed_digest
        {
            return Err(RuleCode::DigestMismatch.into());
        }
        store::discard_from(tx, set.number, &ids).await?;
        // Lo que faltaba y ya se descargó, con los testigos de entonces.
        let sets = store::load_sets(tx, &self.genesis).await?;
        for id in store::staged_ids(tx).await? {
            if ids.binary_search(&id).is_ok()
                && store::raw_entry(tx, &id).await?.is_none()
                && let Some(raw) = store::raw_staged(tx, &id).await?
            {
                // Falla si la confirmó un conjunto que se acaba de descartar.
                let entry = check_entry(&raw, &sets)?;
                let checked =
                    rules::check_proof(tx, &sets, &self.proofs, &entry, now, false, None).await;
                if let Err(RegistryError::Rule(RuleCode::ProofInvalid | RuleCode::ProofMissing)) =
                    checked
                {
                    *unproven = Some(id);
                }
                checked?;
                store::insert(tx, &sets, &entry, &raw).await?;
            }
        }
        store::require_all(tx, set.number, &ids).await?;
        // También lo que no estaba en `ids`. Lo que aún sirva para el conjunto nuevo se vuelve
        // a descargar.
        store::unstage(tx, None).await?;
        store::insert_witness_set(tx, entry.id(), set, raw).await?;
        let sets = store::load_sets(tx, &self.genesis).await?;
        store::rebuild_claims(tx, &sets).await?;
        Ok(true)
    }

    /// Nivel de una cuenta en un instante (`docs/06` §11.6), solo con lo confirmado.
    ///
    /// # Errors
    /// Un fallo de la base de datos.
    pub async fn level(&self, account: &[u8; 32], at: i64) -> Result<Option<u8>, RegistryError> {
        let mut conn = self.pool.acquire().await?;
        let mut tx = store::snapshot(&mut conn).await?;
        let found = level_and_ids(&mut tx, account, at).await?;
        Ok(found.map(|(level, _)| level))
    }

    /// El nivel de una cuenta en un instante y las entradas confirmadas que lo demuestran a
    /// quien no tiene la lista: la que lo da y las rotaciones que ya surtieron efecto. Van sin
    /// su prueba, que no hace falta para comprobar las firmas de los testigos (ADR-065).
    ///
    /// # Errors
    /// Un fallo de la base de datos.
    pub async fn level_proof(
        &self,
        account: &[u8; 32],
        at: i64,
    ) -> Result<Option<(u8, Vec<Vec<u8>>)>, RegistryError> {
        let mut conn = self.pool.acquire().await?;
        let mut tx = store::snapshot(&mut conn).await?;
        let Some((level, ids)) = level_and_ids(&mut tx, account, at).await? else {
            return Ok(None);
        };
        let mut proof = Vec::with_capacity(ids.len());
        for id in &ids {
            let raw = store::raw_entry(&mut tx, id).await?;
            let raw = raw.ok_or(RegistryError::Corrupt("entrada"))?;
            proof.push(without_proof(&raw).map_err(|_| RegistryError::Corrupt("entrada"))?);
        }
        Ok(Some((level, proof)))
    }

    /// Identificadores de todo lo confirmado, en orden y sin los cambios de testigos. Dos
    /// nodos con la misma lista devuelven lo mismo.
    ///
    /// # Errors
    /// Un fallo de la base de datos.
    pub async fn ids(&self) -> Result<Vec<[u8; 32]>, RegistryError> {
        let mut conn = self.pool.acquire().await?;
        store::confirmed_ids(&mut conn).await
    }

    /// Bytes de una entrada confirmada.
    ///
    /// # Errors
    /// Un fallo de la base de datos.
    pub async fn entry(&self, id: &[u8; 32]) -> Result<Option<Vec<u8>>, RegistryError> {
        let mut conn = self.pool.acquire().await?;
        store::raw_entry(&mut conn, id).await
    }

    /// Identificador del último corte confirmado de un grupo.
    ///
    /// # Errors
    /// Un fallo de la base de datos.
    pub async fn last_cut(&self, group: Group) -> Result<Option<[u8; 32]>, RegistryError> {
        let mut conn = self.pool.acquire().await?;
        store::cut_id(&mut conn, group, None).await
    }

    /// Bytes de los cambios de testigos vigentes, en orden.
    ///
    /// # Errors
    /// Un fallo de la base de datos.
    pub async fn witness_sets(&self) -> Result<Vec<Vec<u8>>, RegistryError> {
        let mut conn = self.pool.acquire().await?;
        sqlx::query("SELECT raw FROM witness_sets ORDER BY number")
            .fetch_all(&mut *conn)
            .await?
            .iter()
            .map(|row| Ok(row.try_get("raw")?))
            .collect()
    }

    /// Número y llaves del conjunto de testigos vigente.
    ///
    /// # Errors
    /// Un fallo de la base de datos.
    pub async fn witnesses(&self) -> Result<(i64, Vec<[u8; 32]>), RegistryError> {
        let mut conn = self.pool.acquire().await?;
        let sets = store::load_sets(&mut conn, &self.genesis).await?;
        let set = sets.current();
        Ok((set, sets.witness_set(set).unwrap_or_default()))
    }

    /// Este nodo es el testigo único. Sin él la lista no avanza, así que nunca le falta nada.
    ///
    /// # Errors
    /// Un fallo de la base de datos.
    pub async fn is_only_witness(&self) -> Result<bool, RegistryError> {
        let Some(key) = &self.witness else {
            return Ok(false);
        };
        Ok(self.witnesses().await?.1 == [key.verifying_key().to_bytes()])
    }

    /// Comprueba la forma y las firmas de una entrada, sin la lista. Devuelve su
    /// identificador.
    ///
    /// # Errors
    /// El código de la primera regla que falle.
    pub async fn check(&self, raw: &[u8]) -> Result<[u8; 32], RegistryError> {
        let mut conn = self.pool.acquire().await?;
        let sets = store::load_sets(&mut conn, &self.genesis).await?;
        Ok(*check_entry(raw, &sets)?.id())
    }

    /// Une a una entrada las firmas de varios testigos. No la guarda ni comprueba las
    /// firmas: lo hace [`Self::import`].
    ///
    /// # Errors
    /// `E_SCHEMA` si `raw` no es una entrada.
    pub fn confirm(
        &self,
        raw: &[u8],
        set: i64,
        mut signatures: Vec<([u8; 32], [u8; 64])>,
    ) -> Result<Vec<u8>, RegistryError> {
        signatures.sort_unstable();
        with_confirmation(raw, set, &signatures)
    }

    /// Hace la parte lenta de [`rules::check_proof`] sin el candado de la lista, para que una
    /// prueba falsa no haga esperar a nadie. Devuelve la raíz contra la que se comprobó, o
    /// `None` si no había nada que comprobar o todavía no se puede. Un corte sin confirmar
    /// solo se calcula si es propio.
    async fn prove(&self, raw: &[u8], own: bool) -> Result<Option<Id>, RegistryError> {
        let (entry, cited) = {
            let mut conn = self.pool.acquire().await?;
            let mut tx = store::snapshot(&mut conn).await?;
            let sets = store::load_sets(&mut tx, &self.genesis).await?;
            let entry = check_entry(raw, &sets)?;
            if store::raw_entry(&mut tx, entry.id()).await?.is_some() {
                return Ok(None);
            }
            let cited = match entry.proof_statement() {
                Some(statement) => store::cut(&mut tx, &sets, &statement.cut)
                    .await?
                    .map(|cut| (statement, cut)),
                None => None,
            };
            (entry, cited)
        };
        let (root, valid) = match (entry.body(), cited, entry.proof()) {
            (Body::Cut(c), ..) if own || entry.confirmation().is_some() => {
                let root = proofs::root(&self.proofs, &c.commitments).await;
                (c.root, root == Some(c.root))
            }
            (_, Some((statement, cut)), Some(proof)) if statement.group == cut.group => {
                let valid = proofs::verify(&self.proofs, statement, cut.root, proof).await;
                (cut.root, valid)
            }
            _ => return Ok(None),
        };
        if valid {
            Ok(Some(root))
        } else {
            Err(RuleCode::ProofInvalid.into())
        }
    }

    fn require_proofs(&self) -> Result<(), RegistryError> {
        if self.proofs.available() {
            Ok(())
        } else {
            Err(RuleCode::ProofUnavailable.into())
        }
    }
}

/// El cambio de testigos que trae `entry`, si se puede aplicar. `None` si ya se aplicó.
pub(crate) async fn successor<'e>(
    conn: &mut PgConnection,
    sets: &Sets,
    entry: &'e Entry,
) -> Result<Option<&'e WitnessSet>, RegistryError> {
    let set = match entry.body() {
        Body::EmergencyWitnessSet(w) => w,
        Body::WitnessSet(w) if entry.confirmation().is_some() => w,
        Body::WitnessSet(_) => {
            return Err(core_error(
                ErrorCode::WitnessQuorum,
                "el cambio de testigos no está confirmado",
            )
            .into());
        }
        _ => return Err(RuleCode::ClassNotAccepted.into()),
    };
    if let Some(current) = store::raw_witness_set(conn, set.number).await? {
        let current = check_entry(&current, sets)?;
        if current.id() == entry.id() {
            return Ok(None);
        }
        check_witness_set_replacement(&current, entry)?;
    }
    Ok(Some(set))
}

fn hex_json(bytes: &[u8]) -> Json {
    hex::encode(bytes).into()
}

fn object(fields: Vec<(&str, Json)>) -> Json {
    Json::Object(
        fields
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    )
}

/// Cuerpo de un cambio de testigos que conserva `ids`.
fn set_body(number: i64, witnesses: &[Id], ids: &[Id]) -> Vec<(&'static str, Json)> {
    let mut keys = witnesses.to_vec();
    keys.sort_unstable();
    keys.dedup();
    vec![
        ("number", Json::Int(number)),
        (
            "witnesses",
            Json::Array(keys.iter().map(|k| hex_json(k)).collect()),
        ),
        (
            "confirmed_count",
            Json::Int(i64::try_from(ids.len()).unwrap_or(i64::MAX)),
        ),
        ("confirmed_digest", hex_json(&confirmed_digest(ids))),
    ]
}

/// Entrada de una clase sin firmas de partes, en sus bytes canónicos.
fn unsigned_entry(class: &str, body: Vec<(&str, Json)>) -> Vec<u8> {
    let body = object(body);
    let id = sha256(
        &Json::Array(vec!["social/list/v1".into(), class.into(), body.clone()]).to_canonical_vec(),
    );
    object(vec![
        ("v", Json::Int(social_core::list::LIST_VERSION)),
        ("id", hex_json(&id)),
        ("class", class.into()),
        ("body", body),
        ("sigs", Json::Array(vec![])),
    ])
    .to_canonical_vec()
}

/// La entrada con la confirmación puesta. Las firmas van en orden de testigo.
fn with_confirmation(
    raw: &[u8],
    set: i64,
    signatures: &[([u8; 32], [u8; 64])],
) -> Result<Vec<u8>, RegistryError> {
    let Json::Object(mut entry) = Json::parse(raw)? else {
        return Err(core_error(ErrorCode::Schema, "entrada: debe ser un objeto").into());
    };
    let signatures = signatures
        .iter()
        .map(|(w, s)| Json::Array(vec![hex_json(w), hex_json(s)]))
        .collect();
    entry.insert(
        "confirmation".to_owned(),
        object(vec![
            ("set", Json::Int(set)),
            ("signatures", Json::Array(signatures)),
        ]),
    );
    Ok(Json::Object(entry).to_canonical_vec())
}

/// El nivel de una cuenta y los identificadores de las entradas que lo demuestran.
async fn level_and_ids(
    conn: &mut PgConnection,
    account: &Id,
    at: i64,
) -> Result<Option<(u8, Vec<Id>)>, RegistryError> {
    let (mut ids, rotations): (Vec<Id>, Vec<RotationRecord>) = store::rotations_of(conn, account)
        .await?
        .into_iter()
        .filter(|(_, r)| r.effective_at <= at)
        .unzip();
    let mut keys: Vec<Id> = rotations.iter().map(|r| r.account).collect();
    keys.push(*account);
    let (entry_ids, entries): (Vec<Id>, Vec<_>) = store::account_records(conn, &keys)
        .await?
        .into_iter()
        .unzip();
    let Some((entry, level)) = deciding_entry(account, at, &entries, &rotations) else {
        return Ok(None);
    };
    ids.extend(entry_ids.get(entry));
    Ok(Some((level, ids)))
}
