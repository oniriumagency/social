//! Lista de prueba. Llaves, compromisos y pruebas sintéticos.
//!
//! Para que las pruebas de las reglas sean rápidas, [`TestProofs`] sustituye al sistema de
//! pruebas. Solo existe aquí. El de verdad se prueba en `accounts.rs`.

// Cada archivo de pruebas usa una parte.
#![allow(dead_code, clippy::unwrap_used, clippy::panic)]

use std::net::{SocketAddr, TcpListener, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::Command as Process;
use std::sync::{Arc, OnceLock};

use social_core::kinds::DAY;
use social_core::list::{
    ACCOUNT_VALIDITY, EPOCH, Group, LEVEL_VALIDITY, MARK, ProofStatement, confirmed_digest,
    invite_grant_digest, invite_root_code, last_mark, next_mark,
};
use social_core::vectors_list::MemoryListContext;
use social_core::{Evidence, Json, UnsignedEvent};
use social_crypto::{SecretKey32, SigningKey, sha256};
use social_registry::node::Clock;
use social_registry::{Genesis, Outcome, ProofSystem, Registry};
use sqlx::PgPool;
use sqlx::postgres::PgConnectOptions;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Hora fija de partida: 17 días después de empezar la época 115.
pub const T0: i64 = 82_871 * MARK;

pub const ROOT: u32 = 1;
pub const EMERGENCY: u32 = 2;
pub const WITNESS: u32 = 3;
pub const NEW_WITNESS: u32 = 4;
pub const THIEF: u32 = 5;
pub const ALICE: u32 = 1_000;
pub const ALICE_NEW: u32 = 1_001;
pub const BOB: u32 = 1_002;

pub struct TestProofs;

pub fn element(label: &str) -> [u8; 32] {
    let mut e = sha256(label.as_bytes());
    e[0] &= 0x0f;
    e
}

pub fn proof_for(signal: &[u8; 32]) -> Vec<u8> {
    sha256(&[b"prueba", &signal[..]].concat()).to_vec()
}

impl ProofSystem for TestProofs {
    fn root(&self, commitments: &[[u8; 32]]) -> Option<[u8; 32]> {
        Some(element(&hex::encode(commitments.concat())))
    }
    fn verify(&self, statement: &ProofStatement, _: &[u8; 32], proof: &[u8]) -> bool {
        proof == proof_for(&statement.signal)
    }
    fn available(&self) -> bool {
        true
    }
}

pub fn key(n: u32) -> SigningKey {
    let mut seed = [7u8; 32];
    seed[..4].copy_from_slice(&n.to_be_bytes());
    SigningKey::from_seed(&SecretKey32::from_bytes(seed))
}

pub fn pk(n: u32) -> [u8; 32] {
    key(n).verifying_key().to_bytes()
}

pub fn hx(bytes: &[u8]) -> Json {
    hex::encode(bytes).into()
}

pub fn obj(fields: Vec<(&str, Json)>) -> Json {
    Json::Object(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

/// Entrada con las firmas dadas, cada una como (llave, mensaje); `None` firma `id`.
pub fn entry(class: &str, body: Json, signers: &[(u32, Option<[u8; 32]>)], prove: bool) -> Vec<u8> {
    let proof = |id: &[u8; 32]| prove.then(|| proof_for(id));
    entry_with(class, body, signers, proof)
}

/// Como [`entry`], con la prueba que haga `prove` para el identificador.
pub fn entry_with(
    class: &str,
    body: Json,
    signers: &[(u32, Option<[u8; 32]>)],
    prove: impl FnOnce(&[u8; 32]) -> Option<Vec<u8>>,
) -> Vec<u8> {
    let id = sha256(
        &Json::Array(vec!["social/list/v1".into(), class.into(), body.clone()]).to_canonical_vec(),
    );
    let sigs = signers
        .iter()
        .map(|(n, message)| hx(&key(*n).sign(&message.unwrap_or(id)).to_bytes()))
        .collect();
    let mut fields = vec![
        ("v", Json::Int(1)),
        ("id", hx(&id)),
        ("class", class.into()),
        ("body", body),
        ("sigs", Json::Array(sigs)),
    ];
    if let Some(proof) = prove(&id) {
        fields.push(("proof", hx(&proof)));
    }
    obj(fields).to_canonical_vec()
}

/// La entrada sin uno de sus campos de envoltura.
pub fn without(raw: &[u8], field: &str) -> Vec<u8> {
    let Json::Object(mut o) = Json::parse(raw).unwrap() else {
        panic!("entrada");
    };
    assert!(o.remove(field).is_some());
    Json::Object(o).to_canonical_vec()
}

pub fn id_of(raw: &[u8]) -> [u8; 32] {
    let Json::Object(o) = Json::parse(raw).unwrap() else {
        panic!("entrada");
    };
    let id = hex::decode(o["id"].as_str().unwrap()).unwrap();
    id.try_into().unwrap()
}

pub fn invite(invite_key: u32, commitment: &str, now: i64) -> Vec<u8> {
    invite_commitment(invite_key, &element(commitment), now)
}

pub fn invite_commitment(invite_key: u32, commitment: &[u8; 32], now: i64) -> Vec<u8> {
    let expires_at = now + DAY;
    let k = pk(invite_key);
    let body = obj(vec![
        ("invite_key", hx(&k)),
        ("invite_expires_at", Json::Int(expires_at)),
        ("code", hx(&invite_root_code(&k))),
        ("commitment", hx(commitment)),
        ("valid_from", Json::Int(next_mark(now))),
    ]);
    let grant = invite_grant_digest(&k, expires_at);
    let signers = [(invite_key, None), (ROOT, Some(grant))];
    entry("enroll.invite_root", body, &signers, false)
}

pub fn node_with(pool: &PgPool, set: &[u32], proofs: Arc<dyn ProofSystem>, me: u32) -> Registry {
    let genesis = Genesis {
        invite_root_key: pk(ROOT),
        emergency_key: pk(EMERGENCY),
        witnesses: set.iter().map(|w| pk(*w)).collect(),
    };
    Registry::new(pool.clone(), genesis, proofs, Some(key(me)))
}

/// Nodo con la llave `me`. Solo firma si es testigo del conjunto vigente.
pub fn node(pool: &PgPool, me: u32) -> Registry {
    node_with(pool, &[WITNESS], Arc::new(TestProofs), me)
}

/// Lista vacía para otro nodo, en un esquema propio de la base de la prueba.
pub async fn peer(options: &PgConnectOptions, schema: &'static str, me: u32) -> Registry {
    peer_with(options, schema, &[WITNESS], me).await
}

pub async fn peer_with(
    options: &PgConnectOptions,
    schema: &'static str,
    set: &[u32],
    me: u32,
) -> Registry {
    let pool = peer_pool(options, schema).await;
    node_with(&pool, set, Arc::new(TestProofs), me)
}

/// Base de datos vacía de otro nodo.
pub async fn peer_pool(options: &PgConnectOptions, schema: &'static str) -> PgPool {
    let admin = PgPool::connect_with(options.clone()).await.unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
    let options = options.clone().options([("search_path", schema)]);
    let pool = PgPool::connect_with(options).await.unwrap();
    social_registry::MIGRATOR.run(&pool).await.unwrap();
    pool
}

pub struct Acct {
    pub account: u32,
    pub level: i64,
    pub epoch: i64,
    pub valid_from: i64,
    pub cut: [u8; 32],
    pub code: &'static str,
}

/// Cuenta de nivel 2 que vale desde la próxima hora fija.
pub fn alice(cut: [u8; 32], now: i64) -> Acct {
    Acct {
        account: ALICE,
        level: 2,
        epoch: 115,
        valid_from: next_mark(now),
        cut,
        code: "alicia 115",
    }
}

pub fn account(a: &Acct) -> Vec<u8> {
    account_with(a, &element(a.code), |id| Some(proof_for(id)))
}

pub fn account_with(
    a: &Acct,
    code: &[u8; 32],
    prove: impl FnOnce(&[u8; 32]) -> Option<Vec<u8>>,
) -> Vec<u8> {
    let valid_until = (a.valid_from + ACCOUNT_VALIDITY).min((a.epoch + 1) * EPOCH);
    let mut body = vec![
        ("proof_system", Json::Int(1)),
        ("account", hx(&pk(a.account))),
        ("level", Json::Int(a.level)),
        ("epoch", Json::Int(a.epoch)),
        ("valid_from", Json::Int(a.valid_from)),
        ("valid_until", Json::Int(valid_until)),
        ("cut", hx(&a.cut)),
        ("code", hx(code)),
    ];
    if a.level > 1 {
        let until = (a.valid_from + LEVEL_VALIDITY).min(valid_until);
        body.push(("level_until", Json::Int(until)));
    }
    entry_with("account", obj(body), &[(a.account, None)], prove)
}

pub fn rotate(from: u32, to: u32, created_at: i64, effective_at: i64) -> Vec<u8> {
    let event = UnsignedEvent {
        account: pk(from),
        signer: pk(from),
        created_at,
        kind: "account.rotate".into(),
        tags: vec![],
        content: [
            ("new_account".to_owned(), hx(&pk(to))),
            ("effective_at".to_owned(), Json::Int(effective_at)),
        ]
        .into(),
    }
    .sign(&key(from))
    .unwrap();
    let body = obj(vec![("event", event.to_json())]);
    entry("rotate", body, &[(to, None)], false)
}

pub fn cancel(account: u32, rotate: &[u8; 32], now: i64) -> Vec<u8> {
    let body = obj(vec![
        ("account", hx(&pk(account))),
        ("rotate", hx(rotate)),
        ("at", Json::Int(last_mark(now))),
    ]);
    entry("rotate.cancel", body, &[(account, None)], false)
}

pub fn set_body(number: i64, witness: u32, ids: &[[u8; 32]]) -> Json {
    let count = i64::try_from(ids.len()).unwrap();
    obj(vec![
        ("number", Json::Int(number)),
        ("witnesses", Json::Array(vec![hx(&pk(witness))])),
        ("confirmed_count", Json::Int(count)),
        ("confirmed_digest", hx(&confirmed_digest(ids))),
    ])
}

pub fn emergency(number: i64, witness: u32, ids: &[[u8; 32]]) -> Vec<u8> {
    let body = set_body(number, witness, ids);
    entry("witness_set.emergency", body, &[(EMERGENCY, None)], false)
}

pub fn confirmed(outcome: Outcome) -> Vec<u8> {
    match outcome {
        Outcome::Confirmed(raw) => raw,
        Outcome::Signed { .. } => panic!("faltan testigos"),
    }
}

pub async fn accept(node: &Registry, raw: &[u8], now: i64) -> Vec<u8> {
    confirmed(node.submit(raw, now).await.unwrap())
}

/// Inscribe a `n` personas y publica los cortes de los niveles 1 y 2. Devuelve lo
/// confirmado, los dos cortes y una hora posterior.
pub async fn populate(node: &Registry, n: u32, start: i64) -> (Vec<Vec<u8>>, [[u8; 32]; 2], i64) {
    let mut raws = Vec::new();
    for i in 0..n {
        let raw = invite(100 + i, &format!("persona {i}"), start);
        raws.push(accept(node, &raw, start).await);
    }
    let now = next_mark(start) + 60;
    let mut cuts = [[0; 32]; 2];
    for (slot, group) in cuts.iter_mut().zip([Group::Level1, Group::Level2]) {
        let cut = confirmed(node.propose_cut(group, now).await.unwrap().unwrap());
        *slot = id_of(&cut);
        raws.push(cut);
    }
    (raws, cuts, now)
}

/// Compila el portero, que vive en otro workspace, y devuelve el programa.
pub fn door() -> PathBuf {
    static DOOR: OnceLock<PathBuf> = OnceLock::new();
    DOOR.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target = root.join("target/net");
        let built = Process::new(env!("CARGO"))
            .args(["build", "--locked", "--manifest-path"])
            .arg(root.join("crates/social-net/Cargo.toml"))
            .arg("--target-dir")
            .arg(&target)
            .status()
            .unwrap();
        assert!(built.success(), "el portero no compila");
        let name = format!("social-net{}", std::env::consts::EXE_SUFFIX);
        target.join("debug").join(name)
    })
    .clone()
}

/// Dirección local con el mismo puerto libre en TCP y en UDP.
pub fn free_addr() -> SocketAddr {
    loop {
        let tcp = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = tcp.local_addr().unwrap();
        if UdpSocket::bind(addr).is_ok() {
            return addr;
        }
    }
}

/// Una petición HTTP/1.1. Devuelve el estado y el cuerpo.
pub async fn http(addr: SocketAddr, method: &str, path: &str, body: &[u8]) -> (u16, Vec<u8>) {
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: nodo\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await.unwrap();
    // El servidor puede contestar y cerrar sin leer todo un cuerpo demasiado grande.
    let _ = stream.write_all(body).await;
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer).await;
    let end = answer.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let status = std::str::from_utf8(&answer[9..12]).unwrap();
    (status.parse().unwrap(), answer[end + 4..].to_vec())
}

/// Estado y código de una respuesta de error.
pub fn code(answer: &(u16, Vec<u8>)) -> (u16, String) {
    let json = Json::parse(&answer.1).unwrap();
    let error = json.as_object().unwrap()["error"].as_object().unwrap();
    (answer.0, error["code"].as_str().unwrap().to_owned())
}

/// Un reloj parado en `at`.
pub fn fixed(at: i64) -> Clock {
    Arc::new(move || at)
}

/// Nivel que demuestran estas entradas a quien solo conoce al testigo.
pub fn proven(entries: &[Vec<u8>], account: u32, at: i64) -> Option<u8> {
    let ctx = MemoryListContext {
        witness_sets: [(1, vec![pk(WITNESS)])].into(),
        ..MemoryListContext::default()
    };
    let mut evidence = Evidence::default();
    for entry in entries {
        evidence.add_entry(entry, &ctx).unwrap();
    }
    evidence.level(&pk(account), at)
}
