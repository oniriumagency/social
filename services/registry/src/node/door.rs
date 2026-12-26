//! El portero visto desde el administrador: un proceso hijo al que se habla por su entrada
//! y su salida estándar.
//!
//! Leer y escribir van en tareas distintas. Con una sola, el administrador podría esperar a
//! que el portero lea mientras el portero espera a que el administrador lea.

use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use social_link::{Command, Event, LinkError, Message, TransportKey, frame_len, to_frame};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::sync::{mpsc, oneshot};

const QUEUE: usize = 64;

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Vec<u8>>>>>;

pub struct Door {
    commands: mpsc::Sender<Command>,
    pending: Pending,
    next_id: AtomicU64,
    /// Se cierra con el administrador (`kill_on_drop`).
    _child: Child,
}

/// Nada dentro de estos candados puede fallar a medias.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Door {
    /// Arranca el portero. Devuelve también su llave de transporte y sus avisos, que
    /// terminan cuando el portero se cierra.
    pub async fn spawn(
        program: &Path,
    ) -> Result<(Self, TransportKey, mpsc::Receiver<Event>), LinkError> {
        let mut process = tokio::process::Command::new(program);
        // El portero no recibe el entorno del administrador, que lleva sus credenciales.
        process.env_clear();
        // Sin esta variable, Windows no deja abrir conexiones.
        if let Some(root) = std::env::var_os("SystemRoot") {
            process.env("SystemRoot", root);
        }
        let mut child = process
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        let input = child
            .stdin
            .take()
            .ok_or(LinkError::Malformed("sin canal"))?;
        let mut output = child
            .stdout
            .take()
            .ok_or(LinkError::Malformed("sin canal"))?;

        let Some(Event::Ready { key }) = read(&mut output).await? else {
            return Err(LinkError::Malformed("el primer aviso no es Ready"));
        };
        let (commands, command_rx) = mpsc::channel(QUEUE);
        let (event_tx, events) = mpsc::channel(QUEUE);
        let pending = Pending::default();
        tokio::spawn(write_all(input, command_rx));
        tokio::spawn(read_all(output, event_tx, Arc::clone(&pending)));
        let door = Self {
            commands,
            pending,
            next_id: AtomicU64::new(0),
            _child: child,
        };
        Ok((door, key, events))
    }

    /// Envía una orden. Si el portero ya se cerró se pierde: quien lee sus avisos lo sabe.
    pub async fn send(&self, command: Command) {
        let _ = self.commands.send(command).await;
    }

    /// Pregunta a un nodo. `None` si no contesta o se corta la conexión.
    pub async fn request(&self, peer: TransportKey, body: Vec<u8>) -> Option<Vec<u8>> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        lock(&self.pending).insert(id, tx);
        if self
            .commands
            .send(Command::Request { id, peer, body })
            .await
            .is_err()
        {
            lock(&self.pending).remove(&id);
        }
        rx.await.ok()
    }
}

async fn write_all(mut input: ChildStdin, mut commands: mpsc::Receiver<Command>) {
    while let Some(command) = commands.recv().await {
        let Ok(frame) = to_frame(&command) else {
            // Quien arma los mensajes respeta el tope; uno que no cabe no se envía.
            continue;
        };
        if input.write_all(&frame).await.is_err() || input.flush().await.is_err() {
            return;
        }
    }
}

async fn read_all(mut output: ChildStdout, events: mpsc::Sender<Event>, pending: Pending) {
    while let Ok(Some(event)) = read(&mut output).await {
        match event {
            Event::Response { id, body } => {
                if let Some(tx) = lock(&pending).remove(&id) {
                    // Si falla, quien preguntaba ya no espera.
                    let _ = tx.send(body);
                }
            }
            Event::Failed { id } => {
                lock(&pending).remove(&id);
            }
            other => {
                if events.send(other).await.is_err() {
                    break;
                }
            }
        }
    }
    // Nadie va a contestar ya.
    lock(&pending).clear();
}

async fn read(output: &mut ChildStdout) -> Result<Option<Event>, LinkError> {
    let mut header = [0u8; 4];
    match output.read_exact(&mut header).await {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e.into()),
    }
    let mut frame = vec![0u8; frame_len(header)?];
    output.read_exact(&mut frame).await?;
    Event::decode(&frame).map(Some)
}
