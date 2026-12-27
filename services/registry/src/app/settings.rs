//! Configuración del nodo, por variables de entorno. Los errores no repiten valores.

use std::net::SocketAddr;
use std::path::PathBuf;

use social_core::Json;
use sqlx::postgres::PgConnectOptions;

use crate::Genesis;
use crate::node::KnownNode;

pub const ENV_DATABASE_URL: &str = "SOCIAL_REGISTRY_DATABASE_URL";
pub const ENV_DIR: &str = "SOCIAL_NODE_DIR";
pub const ENV_LISTEN: &str = "SOCIAL_NODE_LISTEN";
pub const ENV_KNOWN: &str = "SOCIAL_NODE_KNOWN";
pub const ENV_MAX_INCOMING: &str = "SOCIAL_NODE_MAX_INCOMING";
pub const ENV_DOOR: &str = "SOCIAL_NODE_DOOR";
/// Dirección de este equipo donde atiende a la app. Vacía, no atiende.
pub const ENV_ENTRANCE: &str = "SOCIAL_NODE_ENTRANCE";
pub const ENV_NETWORK: &str = "SOCIAL_NODE_NETWORK";

/// Llaves públicas de la red (ADR-030, ADR-029 y ADR-034), con la forma de
/// [`parse_network`]. Van aquí cuando el responsable cree las de la alfa.
const NETWORK: Option<&str> = None;

const DEFAULT_MAX_INCOMING: u16 = 32;
const MAX_MAX_INCOMING: u16 = 256;

/// Una variable que falta o no vale: su nombre y lo que se espera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Invalid(pub &'static str, pub &'static str);

/// Consulta de una variable, que las pruebas sustituyen.
pub type Lookup<'a> = &'a dyn Fn(&str) -> Option<String>;

fn get(lookup: Lookup<'_>, name: &str) -> Option<String> {
    lookup(name)
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

pub fn dir(lookup: Lookup<'_>) -> Result<PathBuf, Invalid> {
    get(lookup, ENV_DIR)
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .ok_or(Invalid(ENV_DIR, "la ruta completa de una carpeta privada"))
}

pub fn database(lookup: Lookup<'_>) -> Result<PgConnectOptions, Invalid> {
    get(lookup, ENV_DATABASE_URL)
        .and_then(|url| url.parse().ok())
        .ok_or(Invalid(
            ENV_DATABASE_URL,
            "la URL de PostgreSQL de la lista (postgres://usuario:contraseña@host:puerto/base)",
        ))
}

pub fn network(lookup: Lookup<'_>) -> Result<Genesis, Invalid> {
    let invalid = Invalid(ENV_NETWORK, "un archivo con las llaves públicas de la red");
    match get(lookup, ENV_NETWORK) {
        Some(file) => std::fs::read_to_string(file)
            .ok()
            .and_then(|text| parse_network(&text)),
        None => NETWORK.and_then(parse_network),
    }
    .ok_or(invalid)
}

/// `{"invite_root_key": "…", "emergency_key": "…", "witnesses": ["…"]}`, en hexadecimal.
fn parse_network(text: &str) -> Option<Genesis> {
    let json = Json::parse(text.as_bytes()).ok()?;
    let fields = json.as_object().filter(|o| o.len() == 3)?;
    let mut witnesses = fields
        .get("witnesses")?
        .as_array()?
        .iter()
        .map(|w| key32(w.as_str()?))
        .collect::<Option<Vec<_>>>()?;
    witnesses.sort_unstable();
    witnesses.dedup();
    let genesis = Genesis {
        invite_root_key: key32(fields.get("invite_root_key")?.as_str()?)?,
        emergency_key: key32(fields.get("emergency_key")?.as_str()?)?,
        witnesses,
    };
    (!genesis.witnesses.is_empty()).then_some(genesis)
}

/// Llave pública válida en hexadecimal.
pub fn key32(text: &str) -> Option<[u8; 32]> {
    let mut key = [0u8; 32];
    hex::decode_to_slice(text, &mut key).ok()?;
    social_crypto::VerifyingKey::from_bytes(&key).ok()?;
    Some(key)
}

/// Lo que necesita el portero.
pub struct Net {
    pub door: PathBuf,
    pub listen: Vec<SocketAddr>,
    pub known: Vec<KnownNode>,
    pub max_incoming: u16,
}

pub fn net(lookup: Lookup<'_>) -> Result<Net, Invalid> {
    // El portero usa el mismo puerto en TCP y en UDP, así que no puede ser uno cualquiera.
    let listen = list(lookup, ENV_LISTEN, |v| {
        v.parse().ok().filter(|a: &SocketAddr| a.port() != 0)
    })
    .ok_or(Invalid(
        ENV_LISTEN,
        "direcciones con puerto separadas por comas, por ejemplo 0.0.0.0:4001",
    ))?;
    let known = list(lookup, ENV_KNOWN, |v| {
        let (key, addr) = v.split_once('@')?;
        Some(KnownNode {
            key: key32(key)?,
            addr: addr.parse().ok()?,
        })
    })
    .ok_or(Invalid(
        ENV_KNOWN,
        "nodos separados por comas, cada uno como llave@dirección:puerto",
    ))?;
    let max_incoming = match get(lookup, ENV_MAX_INCOMING) {
        None => DEFAULT_MAX_INCOMING,
        Some(v) => v
            .parse()
            .ok()
            .filter(|n| *n <= MAX_MAX_INCOMING)
            .ok_or(Invalid(ENV_MAX_INCOMING, "un número entero entre 0 y 256"))?,
    };
    // Sin otra indicación, el portero está junto a este programa.
    let door = get(lookup, ENV_DOOR)
        .map(PathBuf::from)
        .or_else(|| {
            let name = format!("social-net{}", std::env::consts::EXE_SUFFIX);
            Some(std::env::current_exe().ok()?.with_file_name(name))
        })
        .filter(|door| door.is_absolute())
        .ok_or(Invalid(ENV_DOOR, "la ruta completa del portero"))?;
    Ok(Net {
        door,
        listen,
        known,
        max_incoming,
    })
}

pub fn entrance(lookup: Lookup<'_>) -> Result<Option<SocketAddr>, Invalid> {
    get(lookup, ENV_ENTRANCE)
        .map(|v| {
            v.parse()
                .ok()
                .filter(|a: &SocketAddr| a.ip().is_loopback() && a.port() != 0)
                .ok_or(Invalid(
                    ENV_ENTRANCE,
                    "una dirección de este mismo equipo con puerto, por ejemplo 127.0.0.1:8790",
                ))
        })
        .transpose()
}

fn list<T>(lookup: Lookup<'_>, name: &str, parse: impl Fn(&str) -> Option<T>) -> Option<Vec<T>> {
    get(lookup, name).map_or(Some(Vec::new()), |v| {
        v.split(',').map(|item| parse(item.trim())).collect()
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const KEY: &str = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";

    #[test]
    fn the_network_needs_its_three_valid_keys() {
        let good = format!(
            r#"{{"invite_root_key":"{KEY}","emergency_key":"{KEY}","witnesses":["{KEY}","{KEY}"]}}"#
        );
        assert_eq!(parse_network(&good).unwrap().witnesses.len(), 1);
        assert!(parse_network(&good.replace("emergency_key", "otra")).is_none());
        assert!(parse_network(&good.replace("d75a", "zz5a")).is_none());
        let empty = good.replace(&format!(r#"["{KEY}","{KEY}"]"#), "[]");
        assert!(parse_network(&empty).is_none());
        // Esta versión todavía no trae las de la alfa.
        assert_eq!(network(&|_| None).unwrap_err().0, ENV_NETWORK);
    }

    #[test]
    fn the_addresses_are_read_and_errors_do_not_repeat_them() {
        let known = format!("{KEY}@192.0.2.1:4001, {KEY}@[2001:db8::1]:4001");
        let read = |listen: &str, known: &str| {
            let (listen, known) = (listen.to_owned(), known.to_owned());
            net(&move |name| match name {
                ENV_LISTEN => Some(listen.clone()),
                ENV_KNOWN => Some(known.clone()),
                _ => None,
            })
        };
        let good = read("127.0.0.1:4001", &known).unwrap();
        assert_eq!((good.listen.len(), good.known.len()), (1, 2));
        assert_eq!(good.max_incoming, DEFAULT_MAX_INCOMING);
        assert_eq!(read("", "").unwrap().listen, vec![]);
        assert_eq!(read("192.0.2.1", "").err().unwrap().0, ENV_LISTEN);
        assert_eq!(read("127.0.0.1:0", "").err().unwrap().0, ENV_LISTEN);
        let error = read("", "192.0.2.1:4001").err().unwrap();
        assert_eq!(error.0, ENV_KNOWN);
        assert!(!error.1.contains("192.0.2.1"));

        // La entrada de la app no se abre a la red: lo de fuera llega por Tor.
        let entrance = |v: &'static str| entrance(&move |_| Some(v.to_owned()));
        assert!(entrance("127.0.0.1:8790").unwrap().is_some());
        assert_eq!(entrance("").unwrap(), None);
        for bad in ["0.0.0.0:8790", "192.0.2.1:8790", "127.0.0.1:0", "8790"] {
            assert_eq!(entrance(bad).unwrap_err().0, ENV_ENTRANCE);
        }
    }
}
