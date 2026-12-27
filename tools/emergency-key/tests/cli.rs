//! El programa, usado como lo usa una persona.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use emergency_key::{EMERGENCY, Error, from_text, read_request, to_text};
use social_core::Json;
use social_crypto::{SecretBytes, SecretKey32, SigningKey, sha256};

fn dir(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("emergency-{test}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(args: &[&Path], answer: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_emergency-key"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Si termina antes de preguntar, la tubería ya está cerrada.
    let _ = child.stdin.take().unwrap().write_all(answer.as_bytes());
    child.wait_with_output().unwrap()
}

fn new_witness() -> String {
    let key = SigningKey::from_seed(&SecretKey32::from_bytes([0x11; 32]));
    hex::encode(key.verifying_key().to_bytes())
}

fn request(number: i64) -> Vec<u8> {
    let body = Json::parse(
        format!(
            r#"{{"number":{number},"witnesses":["{}"],"confirmed_count":0,"confirmed_digest":"{}"}}"#,
            new_witness(),
            "cd".repeat(32)
        )
        .as_bytes(),
    )
    .unwrap();
    let class = "witness_set.emergency";
    let id = sha256(
        &Json::Array(vec!["social/list/v1".into(), class.into(), body.clone()]).to_canonical_vec(),
    );
    Json::Object(
        [
            ("v".to_owned(), Json::Int(1)),
            ("id".to_owned(), hex::encode(id).into()),
            ("class".to_owned(), class.into()),
            ("body".to_owned(), body),
            ("sigs".to_owned(), Json::Array(vec![])),
        ]
        .into(),
    )
    .to_canonical_vec()
}

#[test]
fn a_key_is_created_checked_and_used() {
    let dir = dir("flow");
    let (key, asked, signed) = (dir.join("llave.txt"), dir.join("pide"), dir.join("firmado"));
    let created = run(&[Path::new("crear"), &key], "");
    assert!(created.status.success());
    let text = fs::read_to_string(&key).unwrap();
    // Ni la pantalla ni los errores enseñan la llave.
    let shown = String::from_utf8([created.stdout, created.stderr].concat()).unwrap();
    for line in text.lines().filter(|l| l.starts_with('K')) {
        for group in line.split(' ').skip(1) {
            assert!(!shown.contains(&format!(" {group}")), "{shown}");
        }
        assert!(!shown.contains(&line[3..].replace(' ', "")));
    }
    let public = text.lines().last().unwrap();
    assert!(shown.contains(public));
    assert!(run(&[Path::new("comprobar"), &key], "").status.success());
    // No escribe encima de una llave.
    assert!(!run(&[Path::new("crear"), &key], "").status.success());
    assert_eq!(fs::read_to_string(&key).unwrap(), text);

    fs::write(&asked, request(2)).unwrap();
    let args = [Path::new("firmar"), &asked, &key, &signed];
    let refused = run(&args, "no\n");
    assert!(!refused.status.success() && !signed.exists());
    assert!(
        String::from_utf8(refused.stdout)
            .unwrap()
            .contains(&new_witness())
    );
    assert!(run(&args, "FIRMAR\n").status.success());
    let entry = String::from_utf8(fs::read(&signed).unwrap()).unwrap();
    assert!(entry.contains("witness_set.emergency") && !entry.contains("\"sigs\":[]"));
}

#[cfg(unix)]
#[test]
fn only_its_owner_can_read_the_key() {
    use std::os::unix::fs::PermissionsExt;
    let key = dir("mode").join("llave.txt");
    assert!(run(&[Path::new("crear"), &key], "").status.success());
    assert_eq!(
        fs::metadata(&key).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn a_copy_written_by_hand_says_which_line_is_wrong() {
    let key = SigningKey::from_seed(&SecretKey32::from_bytes([0x5a; 32]));
    let good = String::from_utf8(to_text(&EMERGENCY, &key).expose().to_vec()).unwrap();
    let read = |text: &str| {
        from_text(&EMERGENCY, &SecretBytes::new(text.as_bytes().to_vec()))
            .map(|k| k.verifying_key().to_bytes())
    };
    let public = key.verifying_key().to_bytes();
    assert_eq!(read(&good), Ok(public));
    // Mayúsculas, sin espacios y con saltos de línea de Windows.
    let loose = good.to_uppercase().replace(' ', "").replace('\n', "\r\n");
    assert_eq!(read(&loose), Ok(public));

    let lines: Vec<&str> = good.lines().filter(|l| l.starts_with('K')).collect();
    assert_eq!(lines.len(), 4);
    let typo = good.replace(lines[2], &lines[2].replacen("5a", "5b", 1));
    assert_eq!(read(&typo), Err(Error::LineWrong('K', 3)));
    let short = good.replace(lines[1], "K2 5a5a");
    assert_eq!(read(&short), Err(Error::LineWrong('K', 2)));
    let not_ascii = good.replace(lines[1], "K2 5a5a 5a5a 5a5a 5añ ñ");
    assert_eq!(read(&not_ascii), Err(Error::LineWrong('K', 2)));
    // Dos renglones cambiados: sus 8 bytes son iguales, pero la comprobación no.
    let swapped = good.replace(lines[0], &lines[3].replace("K4", "K1"));
    assert_eq!(read(&swapped), Err(Error::LineWrong('K', 1)));
    assert_eq!(
        read(&good.replace(lines[3], "")),
        Err(Error::LineMissing('K', 4))
    );
    let twice = format!("{good}{}", lines[0]);
    assert_eq!(read(&twice), Err(Error::LineMissing('K', 1)));
}

#[test]
fn only_a_correct_request_is_signed() {
    let good = request(2);
    assert_eq!(read_request(&good).unwrap().set.number, 2);
    let change = |from: &str, to: &str| {
        String::from_utf8(good.clone())
            .unwrap()
            .replace(from, to)
            .into_bytes()
    };
    // El cuerpo no es el del identificador.
    let altered = change(&"cd".repeat(32), &"dc".repeat(32));
    assert!(matches!(read_request(&altered), Err(Error::Invalid(_))));
    // Un cambio normal lo confirman los testigos, no esta llave.
    let normal = change("witness_set.emergency", "witness_set");
    assert!(matches!(read_request(&normal), Err(Error::NotARequest)));
    // El conjunto 1 va en el software.
    assert!(matches!(read_request(&request(1)), Err(Error::Invalid(_))));
    assert!(matches!(read_request(b"hola"), Err(Error::NotARequest)));
}
