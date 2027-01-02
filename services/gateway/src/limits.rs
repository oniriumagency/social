//! Límites de frecuencia (`docs/06` §8, F1-T14, ADR-063).
//!
//! Todo vive en la memoria de este proceso: nada se guarda ni se registra, y al reiniciar se
//! empieza de cero. Las cuentas y las direcciones se cuentan en sitios separados, que no se
//! relacionan (I-4).

use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use axum::extract::{ConnectInfo, Request, State};
use axum::http::HeaderMap;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use social_crypto::{SecretKey32, sha256};

use crate::error::ApiError;
use crate::redact::ClientIp;
use crate::state::AppState;

const MINUTE: i64 = 60;
const HOUR: i64 = 3600;
const DAY: i64 = 86_400;

/// Cabecera donde un intermediario de confianza dice de quién es la petición.
const FORWARDED_FOR: &str = "x-forwarded-for";

/// Lo que una cuenta puede hacer solo un número de veces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    /// Publicar, responder o republicar.
    Post,
    /// Poner o quitar un «me gusta».
    Reaction,
    /// Seguir o dejar de seguir.
    Follow,
    /// Reportar.
    Report,
    /// Subir una imagen.
    Upload,
    /// Cambiar el perfil.
    Profile,
    /// Dar permiso a un dispositivo, o cambiar la llave de la cuenta.
    Grant,
    /// Quitárselo. Se cuenta aparte: dar permisos nunca impide quitar uno.
    Revoke,
    /// Cambiar la llave de la cuenta. También aparte, por lo mismo.
    Rotate,
}

impl Action {
    /// Lo que gasta un evento. Nada si su tipo no tiene límite: borrar no lo tiene, porque cada
    /// cosa se borra una vez, y moderar tampoco.
    #[must_use]
    pub fn of(kind: &str) -> Option<Self> {
        Some(match kind {
            "post.create" | "post.repost" => Self::Post,
            "reaction.set" => Self::Reaction,
            "follow.set" => Self::Follow,
            "report.create" => Self::Report,
            "account.profile" => Self::Profile,
            "device.grant" => Self::Grant,
            "account.rotate" => Self::Rotate,
            "device.revoke" => Self::Revoke,
            _ => return None,
        })
    }
}

macro_rules! limits {
    ($($(#[$doc:meta])* $name:ident = $value:literal,)*) => {
        /// Cuántas veces se puede hacer cada cosa.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Limits {
            $($(#[$doc])* pub $name: u32,)*
        }

        impl Default for Limits {
            fn default() -> Self {
                Self { $($name: $value,)* }
            }
        }

        impl Limits {
            /// Lee `nombre=número` separados por comas. Lo que no se nombra queda como está.
            /// Nada si hay un nombre desconocido, repetido, o un número que no vale.
            #[must_use]
            pub fn parse(text: &str) -> Option<Self> {
                let mut limits = Self::default();
                let mut seen = Vec::new();
                for part in text.split(',') {
                    let (name, value) = part.split_once('=')?;
                    let name = name.trim();
                    let value = value.trim().parse().ok().filter(|n| (1..=MAX).contains(n))?;
                    if seen.contains(&name) {
                        return None;
                    }
                    seen.push(name);
                    match name {
                        $(stringify!($name) => limits.$name = value,)*
                        _ => return None,
                    }
                }
                Some(limits)
            }
        }
    };
}

/// Lo más que se puede poner en un límite: por cada vez se guarda una hora.
const MAX: u32 = 100_000;

limits! {
    /// Publicaciones, respuestas y republicaciones por hora.
    posts_hour = 30,
    /// Lo mismo, por día.
    posts_day = 200,
    /// Publicaciones por hora con nivel 1.
    posts_hour_level1 = 5,
    /// Lo mismo, por día.
    posts_day_level1 = 20,
    /// «Me gusta» por hora.
    reactions_hour = 300,
    /// Cambios de seguidos por hora.
    follows_hour = 100,
    /// Reportes por día.
    reports_day = 20,
    /// Imágenes subidas por día.
    uploads_day = 40,
    /// Cambios de perfil por día.
    profiles_day = 20,
    /// Permisos de dispositivo por día: los que se dan y, aparte, los que se quitan.
    devices_day = 30,
    /// Peticiones por minuto desde una dirección.
    requests_minute = 3000,
    /// De esas, las que no son de lectura.
    writes_minute = 300,
}

impl Limits {
    /// Los topes de una acción: en cuántos segundos, y cuántas.
    fn of(&self, action: Action, level: Option<u8>) -> Vec<(i64, u32)> {
        match action {
            Action::Post if level.is_some_and(|level| level >= 2) => {
                vec![(HOUR, self.posts_hour), (DAY, self.posts_day)]
            }
            Action::Post => vec![(HOUR, self.posts_hour_level1), (DAY, self.posts_day_level1)],
            Action::Reaction => vec![(HOUR, self.reactions_hour)],
            Action::Follow => vec![(HOUR, self.follows_hour)],
            Action::Report => vec![(DAY, self.reports_day)],
            Action::Upload => vec![(DAY, self.uploads_day)],
            Action::Profile => vec![(DAY, self.profiles_day)],
            Action::Grant | Action::Revoke | Action::Rotate => vec![(DAY, self.devices_day)],
        }
    }
}

/// A qué horas hizo cada cuenta cada cosa, en las últimas 24 horas.
#[derive(Default)]
struct Accounts {
    times: HashMap<([u8; 32], Action), VecDeque<i64>>,
    /// Cuándo se quitó por última vez lo que ya no cuenta.
    cleaned: i64,
}

/// Peticiones de cada dirección en este minuto.
#[derive(Default)]
struct Addresses {
    minute: i64,
    /// Cambia cada minuto: la misma dirección da otra huella, y las de antes se olvidan.
    salt: Option<SecretKey32>,
    /// Todas, y las que no son de lectura.
    counts: HashMap<[u8; 32], (u32, u32)>,
}

/// Lleva la cuenta. Las copias comparten lo contado.
#[derive(Clone, Default)]
pub struct Limiter {
    limits: Arc<Limits>,
    /// Intermediarios que dicen la verdad en `X-Forwarded-For`.
    proxies: Arc<Vec<IpAddr>>,
    accounts: Arc<Mutex<Accounts>>,
    addresses: Arc<Mutex<Addresses>>,
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Cuánto falta para que quepa una más, o nada si cabe. `times` va en orden de llegada.
fn wait(times: &VecDeque<i64>, rules: &[(i64, u32)], now: i64) -> Option<i64> {
    rules
        .iter()
        .filter_map(|&(window, max)| {
            let mut recent: Vec<i64> = times
                .iter()
                .copied()
                .filter(|at| now - at < window)
                .collect();
            recent.sort_unstable();
            // Tienen que caducar todas menos `max - 1`.
            let extra = recent.len().checked_sub(max as usize)?;
            recent.get(extra).map(|at| (at + window - now).max(1))
        })
        .max()
}

impl Limiter {
    /// Con esos límites y esos intermediarios de confianza.
    #[must_use]
    pub fn new(limits: Limits, proxies: Vec<IpAddr>) -> Self {
        Self {
            limits: Arc::new(limits),
            proxies: Arc::new(proxies),
            ..Self::default()
        }
    }

    /// Falla si la cuenta ya llegó al tope. No cuenta nada.
    pub(crate) fn check(
        &self,
        account: &[u8; 32],
        action: Action,
        level: Option<u8>,
        now: i64,
    ) -> Result<(), ApiError> {
        let accounts = lock(&self.accounts);
        let rules = self.limits.of(action, level);
        accounts
            .times
            .get(&(*account, action))
            .and_then(|times| wait(times, &rules, now))
            .map_or(Ok(()), |secs| Err(ApiError::rate_limited(secs)))
    }

    /// Cuenta una más, o falla si la cuenta ya llegó al tope. Lo que se rechaza no cuenta.
    pub(crate) fn take(
        &self,
        account: &[u8; 32],
        action: Action,
        level: Option<u8>,
        now: i64,
    ) -> Result<(), ApiError> {
        let mut accounts = lock(&self.accounts);
        if now - accounts.cleaned >= HOUR {
            accounts.cleaned = now;
            accounts.times.retain(|_, times| {
                times.retain(|at| now - at < DAY);
                !times.is_empty()
            });
        }
        let rules = self.limits.of(action, level);
        let times = accounts.times.entry((*account, action)).or_default();
        if let Some(secs) = wait(times, &rules, now) {
            return Err(ApiError::rate_limited(secs));
        }
        let longest = rules.iter().map(|&(window, _)| window).max();
        times.retain(|at| now - at < longest.unwrap_or(DAY));
        times.push_back(now);
        Ok(())
    }

    /// Descuenta lo que al final no se guardó.
    pub(crate) fn give_back(&self, account: &[u8; 32], action: Action, now: i64) {
        let mut accounts = lock(&self.accounts);
        if let Some(times) = accounts.times.get_mut(&(*account, action))
            && let Some(last) = times.iter().rposition(|&at| at == now)
        {
            times.remove(last);
        }
    }

    /// Cuenta una petición de esa dirección, o falla si ya hizo demasiadas este minuto.
    fn visit(&self, ip: ClientIp, writes: bool, now: i64) -> Result<(), ApiError> {
        let mut addresses = lock(&self.addresses);
        let minute = now.div_euclid(MINUTE);
        if addresses.minute != minute || addresses.salt.is_none() {
            let salt = SecretKey32::generate().map_err(|err| {
                tracing::error!(code = err.code(), "no randomness to count requests");
                ApiError::internal()
            })?;
            *addresses = Addresses {
                minute,
                salt: Some(salt),
                counts: HashMap::new(),
            };
        }
        let Addresses { salt, counts, .. } = &mut *addresses;
        let salt = salt.as_ref().ok_or_else(ApiError::internal)?;
        let count = counts
            .entry(sha256(&[&salt.expose()[..], &network(ip)].concat()))
            .or_default();
        count.0 = count.0.saturating_add(1);
        count.1 = count.1.saturating_add(writes.into());
        if count.0 > self.limits.requests_minute || count.1 > self.limits.writes_minute {
            return Err(ApiError::rate_limited(MINUTE - now.rem_euclid(MINUTE)));
        }
        Ok(())
    }

    /// De quién es la petición. Nada si no se puede distinguir: desde este mismo equipo llegan
    /// también las de Tor, que son de muchas personas.
    fn client(&self, peer: ClientIp, headers: &HeaderMap) -> Option<ClientIp> {
        let peer = peer.expose().to_canonical();
        if !self.proxies.contains(&peer) {
            return Some(peer).filter(|ip| !ip.is_loopback()).map(Into::into);
        }
        // Cada intermediario añade por la derecha a quién vio: lo de más a la izquierda lo pudo
        // inventar cualquiera.
        let hops: Vec<&str> = headers
            .get_all(FORWARDED_FOR)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(','))
            .collect();
        for hop in hops.into_iter().rev() {
            let ip = hop.trim().parse::<IpAddr>().ok()?.to_canonical();
            if !self.proxies.contains(&ip) {
                return Some(ip.into());
            }
        }
        None
    }
}

/// Lo que identifica una conexión: la dirección IPv4, o los 64 primeros bits de la IPv6, que es
/// lo que recibe una casa.
fn network(ip: ClientIp) -> Vec<u8> {
    match ip.expose() {
        IpAddr::V4(ip) => ip.octets().to_vec(),
        IpAddr::V6(ip) => ip.octets()[..8].to_vec(),
    }
}

/// Para las direcciones que piden demasiado, antes de trabajar por ellas.
pub(crate) async fn by_address(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let peer = req.extensions().get::<ConnectInfo<ClientIp>>();
    let client = peer.and_then(|ConnectInfo(peer)| state.limiter.client(*peer, req.headers()));
    if let Some(ip) = client {
        let writes = !req.method().is_safe();
        if let Err(err) = state.limiter.visit(ip, writes, (state.clock)()) {
            return err.into_response();
        }
    }
    next.run(req).await
}
