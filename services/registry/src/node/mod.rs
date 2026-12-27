//! El administrador del nodo (`docs/08` §3): une la lista con el portero. Comprueba quién
//! es cada nodo, reúne las firmas de los testigos y reparte lo confirmado.
//!
//! No escribe registros ni guarda direcciones IP (I-4).

mod catchup;
mod door;
mod wire;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use door::{Door, lock};
use social_core::ErrorCode;
use social_core::list::{Group, last_mark, witness_message};
use social_crypto::SigningKey;
use social_link::{Command, Event, LinkError, TransportKey};
use tokio::sync::{Semaphore, mpsc};
use tokio::task::{AbortHandle, JoinSet};
pub use wire::MAX_NEW_ENTRY;
use wire::{MAX_ENTRY_IN_MESSAGE, PASS_VALIDITY, Pass, Reply, Request, verify};

use crate::{Outcome, Registry, RegistryError};

/// Cada cuánto conviene revisar las conexiones y los cortes pendientes. Cada 20 revisiones,
/// el nodo compara su lista con la de los demás.
pub const DEFAULT_TICK: Duration = Duration::from_secs(30);
/// Revisiones entre dos comparaciones de la lista.
const TICKS_PER_CATCH_UP: u32 = 20;
/// Nodos con los que se pone al día a la vez.
const CATCHING_UP: usize = 2;
/// Lo que dura como mucho con un nodo. La próxima vez sigue donde quedó.
const CATCH_UP_LIMIT: Duration = Duration::from_secs(20 * 60);
/// Sin comparar su lista en este tiempo, un nodo no recibe altas ni firma (ADR-030, punto 8).
const FRESH: i64 = 24 * 3_600;
/// Una conexión que no dice quién es en este tiempo se corta.
const HELLO_DEADLINE: i64 = 60;
/// Entradas confirmadas en espera de salir hacia un nodo. Las que no caben se pierden, y ese
/// nodo las recibe al comparar las listas.
const OUTBOX: usize = 256;
/// Peticiones a la vez a un mismo nodo. El portero admite 4 (`docs/08` §3.1) y rechaza las
/// demás; la que queda libre es para `hello`. Las que no caben esperan turno.
const TURNS: usize = 3;
/// Grupos con cortes (`docs/06` §11.2).
const GROUPS: [Group; 4] = [Group::Level1, Group::Level2, Group::Level3, Group::Inviters];

/// Hora actual en segundos Unix. Se recibe de fuera para poder probar plazos largos.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// Un nodo conocido al que este llama.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownNode {
    /// Llave pública del nodo. Si contesta otra, se corta.
    pub key: [u8; 32],
    /// Dirección en la que escucha.
    pub addr: SocketAddr,
}

/// Cómo arranca un nodo.
pub struct NodeConfig {
    /// Programa del portero (`crates/social-net`).
    pub door: PathBuf,
    /// Llave del nodo. En un testigo es la misma con la que firma la lista.
    pub key: SigningKey,
    /// Direcciones en las que escucha. Vacía, si solo llama.
    pub listen: Vec<SocketAddr>,
    /// Conexiones de otros nodos a la vez, como máximo.
    pub max_incoming: u16,
    /// Nodos con los que mantiene conexión.
    pub known: Vec<KnownNode>,
    /// Cada cuánto revisa las conexiones y los cortes ([`DEFAULT_TICK`]).
    pub tick: Duration,
}

/// Por qué no se pudo confirmar una entrada, o por qué no arrancó el nodo.
#[derive(Debug)]
pub enum NodeError {
    /// El portero no arrancó.
    Door(LinkError),
    /// Este nodo rechazó la entrada.
    Registry(RegistryError),
    /// Un testigo la rechazó, con este código.
    Rejected(String),
    /// No contestaron testigos suficientes. Vale volver a intentarlo con la misma entrada.
    WitnessesUnavailable,
    /// Este nodo todavía se está poniendo al día.
    Behind,
}

impl NodeError {
    /// Código textual estable.
    #[must_use]
    pub fn code(&self) -> &str {
        match self {
            Self::Door(e) => e.code(),
            Self::Registry(e) => e.code(),
            Self::Rejected(code) => code,
            Self::WitnessesUnavailable => "E_WITNESSES_UNAVAILABLE",
            Self::Behind => BEHIND,
        }
    }
}

impl fmt::Display for NodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for NodeError {}

impl From<RegistryError> for NodeError {
    fn from(e: RegistryError) -> Self {
        Self::Registry(e)
    }
}

/// Código de un nodo que se está poniendo al día.
const BEHIND: &str = "E_NODE_BEHIND";

/// Lo que la interfaz necesita saber de las dos mitades del nodo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Status {
    /// El portero está vivo.
    pub door: bool,
    /// Escucha en alguna de las direcciones pedidas.
    pub listening: bool,
    /// Nodos conectados que ya dijeron quiénes son.
    pub nodes: usize,
    /// Comparó su lista en las últimas 24 horas con un nodo conocido o un testigo, o es el
    /// testigo único.
    pub synced: bool,
}

struct Peer {
    since: i64,
    pass: Option<Pass>,
    /// Ya sabe quién es este nodo, así que se le puede pedir algo sin que corte.
    open: bool,
    /// Lo que se le envía, de una en una y en orden: una entrada va después de las que cita.
    outbox: mpsc::Sender<Arc<Vec<u8>>>,
    turns: Arc<Semaphore>,
}

struct Inner {
    registry: Arc<Registry>,
    door: Door,
    transport: TransportKey,
    key: SigningKey,
    known: Vec<KnownNode>,
    clock: Clock,
    peers: Mutex<HashMap<TransportKey, Peer>>,
    alive: AtomicBool,
    listening: AtomicBool,
    /// Hora fija de los últimos cortes hechos.
    cuts_at: AtomicI64,
    /// Este nodo es el testigo único.
    alone: AtomicBool,
    /// Una sola pasada a la vez por lo que está en espera.
    settling: Semaphore,
    /// Última vez que tuvo todo lo que tenía un nodo de confianza para esto.
    synced_at: AtomicI64,
    catching_up: Semaphore,
    /// Cambios de testigos que se descargan a la vez de nodos que no son de referencia.
    changing: Semaphore,
}

/// Un nodo en marcha. Al soltar todas sus copias se cierra, y con él su portero.
pub struct Node {
    inner: Arc<Inner>,
    main: tokio::task::JoinHandle<()>,
}

impl Drop for Node {
    fn drop(&mut self) {
        self.main.abort();
    }
}

impl Node {
    /// Arranca el portero y abre la red.
    ///
    /// # Errors
    /// [`NodeError::Door`] si el portero no arranca.
    pub async fn start(
        registry: Arc<Registry>,
        config: NodeConfig,
        clock: Clock,
    ) -> Result<Self, NodeError> {
        let (door, transport, events) = Door::spawn(&config.door).await.map_err(NodeError::Door)?;
        door.send(Command::Start {
            listen: config.listen,
            max_incoming: config.max_incoming,
        })
        .await;
        let inner = Arc::new(Inner {
            registry,
            door,
            transport,
            key: config.key,
            known: config.known,
            clock,
            peers: Mutex::default(),
            alive: AtomicBool::new(true),
            listening: AtomicBool::new(false),
            cuts_at: AtomicI64::new(i64::MIN),
            alone: AtomicBool::new(false),
            settling: Semaphore::new(1),
            synced_at: AtomicI64::new(i64::MIN),
            catching_up: Semaphore::new(CATCHING_UP),
            changing: Semaphore::new(CATCHING_UP),
        });
        let main = tokio::spawn(run(Arc::clone(&inner), events, config.tick));
        Ok(Self { inner, main })
    }

    /// Consigue las firmas de los testigos para una entrada nueva, la guarda y la reparte.
    /// Devuelve la entrada confirmada.
    ///
    /// # Errors
    /// Por qué no se pudo confirmar.
    pub async fn publish(&self, raw: &[u8]) -> Result<Vec<u8>, NodeError> {
        self.inner.publish(raw).await
    }

    /// Comparó su lista en las últimas 24 horas con un nodo de referencia.
    #[must_use]
    pub fn is_fresh(&self) -> bool {
        self.inner.is_fresh()
    }

    /// Estado de las dos mitades del nodo.
    #[must_use]
    pub fn status(&self) -> Status {
        let inner = &self.inner;
        Status {
            door: inner.alive.load(Ordering::Relaxed),
            listening: inner.listening.load(Ordering::Relaxed),
            nodes: inner.identified().len(),
            synced: inner.is_fresh() || inner.alone.load(Ordering::Relaxed),
        }
    }
}

/// Atiende los avisos del portero. Nunca espera una respuesta de la red aquí: lo que
/// necesita esperar va en otra tarea, que termina con esta.
async fn run(inner: Arc<Inner>, mut events: mpsc::Receiver<Event>, every: Duration) {
    let mut tasks = JoinSet::new();
    let mut tick = tokio::time::interval(every);
    let mut review: Option<AbortHandle> = None;
    let mut compare = tokio::time::interval(every * TICKS_PER_CATCH_UP);
    let mut comparing: Option<AbortHandle> = None;
    loop {
        let event = tokio::select! {
            event = events.recv() => event,
            _ = tick.tick() => {
                // Una revisión lenta no se solapa con la siguiente.
                if review.as_ref().is_none_or(AbortHandle::is_finished) {
                    let inner = Arc::clone(&inner);
                    review = Some(tasks.spawn(async move { inner.tick().await }));
                }
                continue;
            }
            _ = compare.tick() => {
                if comparing.as_ref().is_none_or(AbortHandle::is_finished) {
                    let inner = Arc::clone(&inner);
                    comparing = Some(tasks.spawn(async move { inner.compare_lists().await }));
                }
                continue;
            }
            Some(_) = tasks.join_next() => continue,
        };
        let task_inner = Arc::clone(&inner);
        match event {
            None => break,
            Some(Event::Connected { peer, dialed }) => {
                let since = (inner.clock)();
                if !lock(&inner.peers).contains_key(&peer) {
                    let (outbox, entries) = mpsc::channel(OUTBOX);
                    let new = Peer {
                        since,
                        pass: None,
                        open: false,
                        outbox,
                        turns: Arc::new(Semaphore::new(TURNS)),
                    };
                    lock(&inner.peers).insert(peer, new);
                    let inner = Arc::clone(&inner);
                    tasks.spawn(async move { inner.deliver(peer, entries).await });
                }
                // Se presenta quien llama; el otro contesta.
                if let Some(addr) = dialed {
                    tasks.spawn(async move {
                        if task_inner.hello(peer, Some(addr)).await {
                            task_inner.catch_up(peer).await;
                        }
                    });
                }
            }
            Some(Event::Disconnected { peer }) => {
                lock(&inner.peers).remove(&peer);
            }
            Some(Event::Incoming { id, peer, body }) => {
                tasks.spawn(async move { task_inner.answer(id, peer, &body).await });
            }
            Some(Event::Listening { .. }) => inner.listening.store(true, Ordering::Relaxed),
            // Quien no contesta se vuelve a llamar en la revisión siguiente.
            Some(_) => {}
        }
    }
    inner.alive.store(false, Ordering::Relaxed);
    inner.listening.store(false, Ordering::Relaxed);
    lock(&inner.peers).clear();
}

impl Inner {
    fn now(&self) -> i64 {
        (self.clock)()
    }

    /// Nodos conectados con autorización vigente en los dos sentidos.
    fn identified(&self) -> Vec<(TransportKey, [u8; 32])> {
        let now = self.now();
        lock(&self.peers)
            .iter()
            .filter_map(|(peer, p)| {
                let pass = p.pass.as_ref().filter(|pass| pass.expires_at >= now)?;
                p.open.then_some((*peer, pass.node))
            })
            .collect()
    }

    /// Dijo quién es y su autorización sigue vigente.
    fn is_known(&self, peer: &TransportKey) -> bool {
        let now = self.now();
        lock(&self.peers)
            .get(peer)
            .and_then(|p| p.pass.as_ref())
            .is_some_and(|pass| pass.expires_at >= now)
    }

    /// Anota que `peer` ya sabe quién es este nodo. Verdadero si es la primera vez.
    fn open(&self, peer: &TransportKey) -> bool {
        lock(&self.peers)
            .get_mut(peer)
            .is_some_and(|p| !std::mem::replace(&mut p.open, true))
    }

    /// Anota quién es un nodo. Falso si la autorización no vale para esta conexión.
    fn identify(&self, peer: &TransportKey, pass: Pass) -> bool {
        if !pass.is_valid(peer, self.now()) {
            return false;
        }
        match lock(&self.peers).get_mut(peer) {
            // Una conexión no cambia de nodo.
            Some(p) if p.pass.as_ref().is_none_or(|old| old.node == pass.node) => {
                p.pass = Some(pass);
                true
            }
            _ => false,
        }
    }

    /// Pregunta a un nodo cuando le toca el turno. `None` si no contesta o ya no está.
    async fn ask(&self, peer: TransportKey, body: Vec<u8>) -> Option<Vec<u8>> {
        let turns = Arc::clone(&lock(&self.peers).get(&peer)?.turns);
        let _turn = turns.acquire().await.ok()?;
        self.door.request(peer, body).await
    }

    /// No espera turno: renovar la autorización no puede depender de lo que haya en cola.
    async fn hello(&self, peer: TransportKey, dialed: Option<SocketAddr>) -> bool {
        let mine = Pass::new(&self.key, &self.transport, self.now());
        let body = Request::Hello(mine).encode();
        let reply = self.door.request(peer, body).await;
        let ok = match reply.as_deref().and_then(Reply::decode) {
            Some(Reply::Hello(pass)) => {
                let expected = dialed.is_none_or(|addr| {
                    self.known
                        .iter()
                        .any(|k| k.addr == addr && k.key == pass.node)
                });
                expected && self.identify(&peer, pass)
            }
            _ => false,
        };
        if ok {
            self.open(&peer);
        } else {
            self.door.send(Command::Disconnect { peer }).await;
        }
        ok
    }

    /// Comparó su lista hace poco.
    fn is_fresh(&self) -> bool {
        self.now()
            .checked_sub(self.synced_at.load(Ordering::Relaxed))
            .is_some_and(|age| age <= FRESH)
    }

    /// Puede recibir altas y firmar. El testigo único siempre puede: sin él la lista no
    /// avanza, así que no hay nada nuevo que esperar.
    async fn is_ready(&self) -> Result<bool, RegistryError> {
        Ok(self.is_fresh() || self.registry.is_only_witness().await?)
    }

    fn me(&self) -> [u8; 32] {
        self.key.verifying_key().to_bytes()
    }

    async fn compare_lists(self: &Arc<Self>) {
        let mut nodes = JoinSet::new();
        for (peer, _) in self.identified() {
            let inner = Arc::clone(self);
            nodes.spawn(async move { inner.catch_up(peer).await });
        }
        while nodes.join_next().await.is_some() {}
    }

    async fn answer(&self, id: u64, peer: TransportKey, body: &[u8]) {
        let request = Request::decode(body);
        let known = self.is_known(&peer);
        // Quien pide algo ya recibió el `Hello` de este nodo.
        let is_new = known && !matches!(request, Some(Request::Hello(_))) && self.open(&peer);
        let reply = match request {
            Some(Request::Hello(pass)) if self.identify(&peer, pass.clone()) => {
                Reply::Hello(Pass::new(&self.key, &self.transport, self.now()))
            }
            Some(Request::Sign(raw)) if known => self.sign(&raw).await,
            Some(Request::Confirmed(raw)) if known => self.receive(&raw, &peer).await,
            Some(
                request @ (Request::Summary
                | Request::WitnessSet(_)
                | Request::Ids { .. }
                | Request::Entry { .. }),
            ) if known => self.serve(request).await,
            // Mensaje roto, autorización falsa o alguien que no se presentó.
            _ => {
                self.door.send(Command::Refuse { id }).await;
                self.door.send(Command::Disconnect { peer }).await;
                return;
            }
        };
        let body = reply.encode();
        self.door.send(Command::Respond { id, body }).await;
        if is_new {
            self.catch_up(peer).await;
        }
    }

    async fn sign(&self, raw: &[u8]) -> Reply {
        if raw.len() > MAX_NEW_ENTRY {
            return Reply::Error(ErrorCode::EntryTooLarge.as_str().to_owned());
        }
        match self.is_ready().await {
            Ok(true) => {}
            Ok(false) => return Reply::Error(BEHIND.to_owned()),
            Err(e) => return Reply::Error(e.code().to_owned()),
        }
        match self.registry.submit(raw, self.now()).await {
            Ok(Outcome::Confirmed(raw)) => {
                // Con un solo testigo, su firma ya la confirma: hay que repartirla.
                self.spread(&raw, None);
                Reply::Confirmed(raw)
            }
            Ok(Outcome::Signed { set, signature, .. }) => Reply::Signed { set, signature },
            Err(e) => Reply::Error(e.code().to_owned()),
        }
    }

    async fn receive(&self, raw: &[u8], from: &TransportKey) -> Reply {
        match self.registry.import(raw, self.now()).await {
            Ok(new) => {
                if new {
                    self.spread(raw, Some(from));
                    // Puede ser lo que esperaba otra que llegó antes.
                    // Si ya hay una pasada en marcha, lo recoge ella o la comparación.
                    if let Ok(_one) = self.settling.try_acquire()
                        && let Err(e) = self.registry.settle(self.now()).await
                    {
                        return Reply::Error(e.code().to_owned());
                    }
                }
                Reply::Done
            }
            Err(e) => {
                if e.may_resolve() {
                    self.keep(raw).await;
                }
                Reply::Error(e.code().to_owned())
            }
        }
    }

    /// Deja en espera una entrada que llegó antes que lo que cita.
    async fn keep(&self, raw: &[u8]) {
        if let Ok(id) = self.registry.check(raw).await {
            // Si falla, llega otra vez al comparar las listas.
            let _ = self.registry.stage(raw, &id).await;
        }
    }

    /// Entrega a un nodo lo que se reparte, hasta que se desconecta.
    async fn deliver(&self, peer: TransportKey, mut entries: mpsc::Receiver<Arc<Vec<u8>>>) {
        while let Some(body) = entries.recv().await {
            // Lo que conteste no cambia nada aquí.
            let _ = self.ask(peer, body.to_vec()).await;
        }
    }

    /// Reparte una entrada confirmada sin esperar a que la guarden.
    fn spread(&self, raw: &[u8], except: Option<&TransportKey>) {
        if raw.len() > MAX_ENTRY_IN_MESSAGE {
            return;
        }
        let body = Arc::new(Request::Confirmed(raw.to_vec()).encode());
        let nodes = self.identified();
        let peers = lock(&self.peers);
        for (peer, _) in nodes.iter().filter(|(p, _)| Some(p) != except) {
            if let Some(p) = peers.get(peer) {
                let _ = p.outbox.try_send(Arc::clone(&body));
            }
        }
    }

    async fn publish(self: &Arc<Self>, raw: &[u8]) -> Result<Vec<u8>, NodeError> {
        if raw.len() > MAX_NEW_ENTRY {
            return Err(NodeError::Rejected(
                ErrorCode::EntryTooLarge.as_str().to_owned(),
            ));
        }
        if !self.is_ready().await? {
            return Err(NodeError::Behind);
        }
        let (set, witnesses) = self.registry.witnesses().await?;
        let me = self.me();
        let mut signatures = Vec::new();
        if witnesses.contains(&me) {
            match self.registry.submit(raw, self.now()).await? {
                Outcome::Confirmed(raw) => {
                    self.spread(&raw, None);
                    return Ok(raw);
                }
                Outcome::Signed {
                    witness, signature, ..
                } => signatures.push((witness, signature)),
            }
        }
        let id = self.registry.check(raw).await?;
        let body = Request::Sign(raw.to_vec()).encode();
        let mut asked = HashSet::from([me]);
        let mut replies = JoinSet::new();
        for (peer, node) in self.identified() {
            if witnesses.contains(&node) && asked.insert(node) {
                let (inner, body) = (Arc::clone(self), body.clone());
                replies.spawn(async move { (node, inner.ask(peer, body).await) });
            }
        }
        let mut rejected = None;
        while signatures.len() * 3 <= witnesses.len() * 2 {
            let Some(Ok((node, reply))) = replies.join_next().await else {
                return Err(rejected.map_or(NodeError::WitnessesUnavailable, NodeError::Rejected));
            };
            match reply.as_deref().and_then(Reply::decode) {
                // Una firma falsa echaría a perder la entrada entera.
                Some(Reply::Signed { set: s, signature })
                    if s == set && verify(&node, &witness_message(set, &id), &signature) =>
                {
                    signatures.push((node, signature));
                }
                Some(Reply::Confirmed(raw)) => {
                    // Lo comprueba `import` como cualquier otra, y tiene que ser la misma.
                    if self.registry.check(&raw).await.ok() == Some(id)
                        && self.registry.import(&raw, self.now()).await.is_ok()
                    {
                        self.spread(&raw, None);
                        return Ok(raw);
                    }
                }
                Some(Reply::Error(code)) => rejected = Some(code),
                _ => {}
            }
        }
        let raw = self.registry.confirm(raw, set, signatures)?;
        self.registry.import(&raw, self.now()).await?;
        self.spread(&raw, None);
        Ok(raw)
    }

    async fn tick(&self) {
        let now = self.now();
        let mut silent = Vec::new();
        let mut renew = Vec::new();
        for (peer, p) in lock(&self.peers).iter() {
            match &p.pass {
                None if now - p.since > HELLO_DEADLINE => silent.push(*peer),
                Some(pass) if pass.expires_at < now => silent.push(*peer),
                Some(pass) if pass.expires_at - now < PASS_VALIDITY / 2 => renew.push(*peer),
                _ => {}
            }
        }
        for peer in silent {
            self.door.send(Command::Disconnect { peer }).await;
        }
        let connected: HashSet<_> = self.identified().into_iter().map(|(_, n)| n).collect();
        for known in self.known.iter().filter(|k| !connected.contains(&k.key)) {
            self.door.send(Command::Dial { addr: known.addr }).await;
        }
        for peer in renew {
            self.hello(peer, None).await;
        }
        self.cut(now).await;
    }

    /// Hace los cortes de la última hora fija, si este nodo es el único testigo. Con varios
    /// falta acordar el corte entre ellos: firmar cada uno el suyo dejaría ese número
    /// gastado sin confirmar ninguno.
    async fn cut(&self, now: i64) {
        let mark = last_mark(now);
        let alone = matches!(self.registry.witnesses().await, Ok((_, w)) if w == [self.me()]);
        self.alone.store(alone, Ordering::Relaxed);
        if !alone || self.cuts_at.load(Ordering::Relaxed) >= mark {
            return;
        }
        for group in GROUPS {
            match self.registry.propose_cut(group, now).await {
                Ok(Some(Outcome::Confirmed(raw))) => self.spread(&raw, None),
                Ok(_) => {}
                // Se reintenta en la revisión siguiente.
                Err(_) => return,
            }
        }
        self.cuts_at.store(mark, Ordering::Relaxed);
    }
}
