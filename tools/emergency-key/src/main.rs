//! `emergency-key`: ver `docs/runbooks/llave-de-emergencia.md`.

use std::io::{self, BufRead, Write};
use std::path::Path;
use std::process::ExitCode;

use emergency_key::EMERGENCY;
use emergency_key::files::{self, Outcome, read, read_key, write_new};

const USAGE: &str = "\
uso:
  emergency-key crear <archivo>
      crea la llave y la guarda en un archivo nuevo
  emergency-key comprobar <archivo>
      comprueba que una copia se lee bien
  emergency-key firmar <petición> <archivo de la llave> <salida>
      nombra testigos nuevos

Úsalo en un equipo sin internet. Nunca muestra la llave en pantalla.";
/// Lo que hay que escribir para firmar.
const YES: &str = "FIRMAR";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["crear", file] => files::create(&EMERGENCY, Path::new(file)),
        ["comprobar", file] => files::check(&EMERGENCY, Path::new(file)),
        ["firmar", request, key, out] => sign(Path::new(request), Path::new(key), Path::new(out)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn sign(request: &Path, key: &Path, out: &Path) -> Outcome {
    let request = emergency_key::read_request(&read(request)?)?;
    let key = read_key(&EMERGENCY, key)?;
    let mut screen = io::stdout();
    writeln!(
        screen,
        "Llave de emergencia: {}\nCambio de testigos número {}. Conserva {} entradas confirmadas.\n\
         Desde ahora, los únicos testigos serán:",
        hex::encode(key.verifying_key().to_bytes()),
        request.set.number,
        request.set.confirmed_count
    )?;
    for witness in &request.set.witnesses {
        writeln!(screen, "  {}", hex::encode(witness))?;
    }
    writeln!(screen, "Si es lo que quieres, escribe {YES}:")?;
    let mut answer = String::new();
    io::stdin().lock().read_line(&mut answer)?;
    if answer.trim() != YES {
        return Err("no se firmó nada".into());
    }
    write_new(out, &emergency_key::sign(&request, &key)?)?;
    writeln!(screen, "Firmado en {}. Llévalo al nodo.", out.display())?;
    Ok(())
}
