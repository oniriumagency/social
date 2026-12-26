//! La carpeta privada del nodo.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use social_crypto::{SecretBytes, SecretKey32, SigningKey};

/// Crea la carpeta si falta. En Unix exige que solo la use su dueño: dentro están la llave
/// del nodo y las claves con las que la pasarela reconoce a la lista.
pub fn private_dir(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if fs::metadata(dir)?.permissions().mode() & 0o077 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "otros usuarios del equipo pueden entrar en la carpeta del nodo",
            ));
        }
    }
    Ok(())
}

fn create_private(file: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(file)
}

/// Sustituye un archivo que solo lee su dueño. Se escribe aparte y se cambia de nombre, para
/// que nadie lo lea a medias.
pub fn replace_private(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut name = file.as_os_str().to_owned();
    name.push(".new");
    let new = Path::new(&name);
    match fs::remove_file(new) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
        _ => {}
    }
    create_private(new)?.write_all(bytes)?;
    fs::rename(new, file)
}

/// La llave del nodo. Si no existe, la crea; nunca escribe encima de otra.
pub fn node_key(file: &Path) -> io::Result<SigningKey> {
    match fs::read(file) {
        Ok(text) => parse_key(&SecretBytes::new(text)).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "el archivo de la llave del nodo está dañado",
            )
        }),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            let key = SigningKey::generate().map_err(|_| io::Error::other("sin aleatoriedad"))?;
            let text = SecretBytes::new(hex::encode(key.to_seed().expose()).into_bytes());
            let mut out = create_private(file)?;
            out.write_all(text.expose())?;
            out.sync_all()?;
            Ok(key)
        }
        Err(err) => Err(err),
    }
}

fn parse_key(text: &SecretBytes) -> Option<SigningKey> {
    let mut seed = [0u8; 32];
    hex::decode_to_slice(text.expose().trim_ascii(), &mut seed).ok()?;
    let secret = SecretKey32::from_bytes(seed);
    std::hint::black_box(&mut seed).fill(0);
    Some(SigningKey::from_seed(&secret))
}

/// Impide dos nodos sobre la misma carpeta. Se suelta al cerrar el programa, también si
/// se cae.
pub fn lock(file: &Path) -> io::Result<File> {
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(file)?;
    lock.try_lock().map_err(|_| {
        io::Error::new(
            io::ErrorKind::ResourceBusy,
            "ya hay un nodo encendido con esta carpeta",
        )
    })?;
    Ok(lock)
}
