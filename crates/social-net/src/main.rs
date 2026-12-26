//! El portero del nodo (ADR-031). Lo arranca el administrador, que le habla por la entrada y
//! la salida estándar con `social-link`. Se cierra cuando el administrador cierra el canal.

mod codec;
mod door;
mod origin;

use std::process::ExitCode;
use std::{io, thread};

use social_link::{Command, Event, LinkError};
use tokio::sync::mpsc;

/// Mensajes en espera en cada sentido. Si el administrador no lee, el portero se frena en
/// vez de acumular memoria.
const QUEUE: usize = 32;

fn main() -> ExitCode {
    // El mensaje de un pánico puede llevar datos de la red (I-4): solo se dice que ocurrió.
    std::panic::set_hook(Box::new(|_| eprintln!("portero: E_DOOR_PANIC")));
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // Solo el código: los detalles de red llevan direcciones IP (I-4).
            eprintln!("portero: {}", e.code());
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), door::DoorError> {
    let (command_tx, command_rx) = mpsc::channel::<Result<Command, LinkError>>(QUEUE);
    let (event_tx, mut event_rx) = mpsc::channel::<Event>(QUEUE);

    // Hilos propios y no los de tokio: una lectura bloqueada en la entrada estándar
    // impediría cerrar el programa.
    thread::spawn(move || {
        let mut input = io::stdin().lock();
        while let Some(command) = social_link::read(&mut input).transpose() {
            let failed = command.is_err();
            if command_tx.blocking_send(command).is_err() || failed {
                break;
            }
        }
    });
    thread::spawn(move || {
        let mut out = io::stdout().lock();
        while let Some(event) = event_rx.blocking_recv() {
            social_link::write(&mut out, &event)?;
        }
        Ok::<(), LinkError>(())
    });

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(door::serve(command_rx, event_tx))
}
