//! `starter-key`: ver `docs/runbooks/invitaciones.md`.

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use emergency_key::STARTER;
use emergency_key::files::{self, Outcome, read_key, write_new};
use social_core::{encode_key, offer_from_root};
use social_crypto::SecretBytes;

const USAGE: &str = "\
uso:
  starter-key crear <archivo>
      crea la llave de arranque y la guarda en un archivo nuevo
  starter-key comprobar <archivo>
      comprueba que una copia se lee bien
  starter-key invitar <archivo de la llave> <cuántas> <carpeta nueva>
      crea invitaciones, que vencen a los 7 días

Nunca muestra la llave ni los códigos en pantalla.";
/// Invitaciones de una vez. Es un tope contra un número mal escrito, no un cupo.
const MAX: usize = 100;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["crear", file] => files::create(&STARTER, Path::new(file)),
        ["comprobar", file] => files::check(&STARTER, Path::new(file)),
        ["invitar", key, count, out] => invite(Path::new(key), count, Path::new(out)),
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

fn invite(key: &Path, count: &str, out: &Path) -> Outcome {
    let count = count
        .parse()
        .ok()
        .filter(|n| (1..=MAX).contains(n))
        .ok_or_else(|| format!("se pueden crear de 1 a {MAX} invitaciones"))?;
    let key = read_key(&STARTER, key)?;
    let now = i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())?;
    // Falla si ya existe: nunca mezcla invitaciones de dos veces.
    fs::create_dir(out)?;
    let parcels = out.join("paquetes");
    fs::create_dir(&parcels)?;
    let mut codes = Vec::with_capacity(count * 41);
    for _ in 0..count {
        let offer = offer_from_root(&key, now, None)?;
        let name = format!("{}.invite", encode_key(&offer.code.box_id()?));
        write_new(&parcels.join(name), &offer.parcel)?;
        codes.extend_from_slice(offer.code.to_text().expose());
        codes.extend_from_slice(b"\r\n");
    }
    let codes = SecretBytes::new(codes);
    write_new(&out.join("codigos.txt"), codes.expose())?;
    writeln!(
        io::stdout(),
        "Listo: {count} invitaciones en {}\n\
         codigos.txt: un código por persona. Envía cada uno a una sola, y borra el archivo.\n\
         paquetes: llévalos al nodo. No sirven sin su código.\n\
         Vencen en 7 días.",
        out.display()
    )?;
    Ok(())
}
