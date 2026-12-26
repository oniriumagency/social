//! `emergency-key`: ver `docs/runbooks/llave-de-emergencia.md`.

use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::process::ExitCode;

use social_crypto::SecretBytes;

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
/// Una petición lleva 64 testigos como mucho.
const MAX_FILE: u64 = 1024 * 1024;

type Outcome = Result<(), Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["crear", file] => create(Path::new(file)),
        ["comprobar", file] => check(Path::new(file)),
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

fn create(file: &Path) -> Outcome {
    let key = emergency_key::create()?;
    write_new(file, emergency_key::to_text(&key).expose())?;
    // Se vuelve a leer: una llave que no se puede leer no sirve de nada.
    let public = read_key(file)?.verifying_key().to_bytes();
    if public != key.verifying_key().to_bytes() {
        return Err("el archivo no quedó bien escrito; no lo uses".into());
    }
    writeln!(
        io::stdout(),
        "Llave creada en {}\nGuarda dos copias en dos lugares seguros y comprueba cada una.\n\
         Llave pública, que sí se puede compartir:\n{}",
        file.display(),
        hex::encode(public)
    )?;
    Ok(())
}

fn check(file: &Path) -> Outcome {
    let public = read_key(file)?.verifying_key().to_bytes();
    writeln!(
        io::stdout(),
        "La copia está bien. Su llave pública es:\n{}",
        hex::encode(public)
    )?;
    Ok(())
}

fn sign(request: &Path, key: &Path, out: &Path) -> Outcome {
    let request = emergency_key::read_request(&read(request)?)?;
    let key = read_key(key)?;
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

fn read(file: &Path) -> io::Result<Vec<u8>> {
    if fs::metadata(file)?.len() > MAX_FILE {
        return Err(io::Error::other("el archivo es demasiado grande"));
    }
    fs::read(file)
}

fn read_key(file: &Path) -> Result<social_crypto::SigningKey, Box<dyn std::error::Error>> {
    let text = SecretBytes::new(read(file)?);
    Ok(emergency_key::from_text(&text)?)
}

/// Nunca escribe encima de otro archivo: podría ser la única copia de una llave.
fn write_new(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut out = options.open(file)?;
    out.write_all(bytes)?;
    out.sync_all()
}
