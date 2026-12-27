//! Archivos de las llaves, y los pasos comunes a los dos programas.

use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use social_crypto::{SecretBytes, SigningKey};

use crate::Paper;

/// Una petición lleva 64 testigos como mucho.
const MAX_FILE: u64 = 1024 * 1024;

/// Resultado de una orden.
pub type Outcome = Result<(), Box<dyn Error>>;

/// Crea una llave en un archivo nuevo.
///
/// # Errors
/// Si no se pudo crear, escribir o volver a leer.
pub fn create(paper: &Paper, file: &Path) -> Outcome {
    let key = crate::create()?;
    write_new(file, crate::to_text(paper, &key).expose())?;
    // Se vuelve a leer: una llave que no se puede leer no sirve de nada.
    let public = read_key(paper, file)?.verifying_key().to_bytes();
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

/// Comprueba que una copia se lee bien.
///
/// # Errors
/// El renglón que está mal, o si no se pudo leer.
pub fn check(paper: &Paper, file: &Path) -> Outcome {
    let public = read_key(paper, file)?.verifying_key().to_bytes();
    writeln!(
        io::stdout(),
        "La copia está bien. Su llave pública es:\n{}",
        hex::encode(public)
    )?;
    Ok(())
}

/// Lee un archivo pequeño.
///
/// # Errors
/// Si no existe o es demasiado grande.
pub fn read(file: &Path) -> io::Result<Vec<u8>> {
    if fs::metadata(file)?.len() > MAX_FILE {
        return Err(io::Error::other("el archivo es demasiado grande"));
    }
    fs::read(file)
}

/// Lee una llave.
///
/// # Errors
/// Los de [`read`] y [`crate::from_text`].
pub fn read_key(paper: &Paper, file: &Path) -> Result<SigningKey, Box<dyn Error>> {
    let text = SecretBytes::new(read(file)?);
    Ok(crate::from_text(paper, &text)?)
}

/// Nunca escribe encima de otro archivo: podría ser la única copia de una llave. En Unix solo
/// lo puede leer su dueño.
///
/// # Errors
/// Si ya existe o no se pudo escribir.
pub fn write_new(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut out = options.open(file)?;
    out.write_all(bytes)?;
    out.sync_all()
}
