//! El programa `starter-key`, usado como lo usa una persona.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use emergency_key::files::read_key;
use emergency_key::{EMERGENCY, Error, STARTER, from_text, to_text};
use social_core::list::INVITE_VALIDITY;
use social_core::{Invite, InviteCode, PARCEL_LEN, encode_key};
use social_crypto::{SecretKey32, SigningKey};

fn dir(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("starter-{test}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(args: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_starter-key"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn invitations_are_made_and_can_be_opened() {
    let dir = dir("flow");
    let (key, out) = (dir.join("arranque.txt"), dir.join("invitaciones"));
    assert!(run(&[Path::new("crear"), &key]).status.success());
    assert!(run(&[Path::new("comprobar"), &key]).status.success());
    let args = [Path::new("invitar"), &key, Path::new("3"), &out];
    let made = run(&args);
    assert!(made.status.success(), "{made:?}");

    let codes = fs::read_to_string(out.join("codigos.txt")).unwrap();
    let shown = String::from_utf8([made.stdout, made.stderr].concat()).unwrap();
    let mut expires = Vec::new();
    for text in codes.lines() {
        // Ni la pantalla ni el nombre del paquete enseñan el código.
        assert!(!shown.contains(text));
        let code = InviteCode::from_text(text).unwrap();
        let name = format!("{}.invite", encode_key(&code.box_id().unwrap()));
        let parcel = fs::read(out.join("paquetes").join(name)).unwrap();
        assert_eq!(parcel.len(), PARCEL_LEN);
        let invite = Invite::open(&code, &parcel).unwrap();
        assert_eq!(invite.from, None);
        expires.push(invite.expires_at - INVITE_VALIDITY);
    }
    assert_eq!(expires.len(), 3);
    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();
    assert!(
        expires
            .iter()
            .all(|at| now.abs_diff(at.unsigned_abs()) < 60)
    );

    // Repetir no pisa los códigos ya hechos.
    assert!(!run(&args).status.success());
    assert_eq!(fs::read_to_string(out.join("codigos.txt")).unwrap(), codes);
    for wrong in ["0", "101", "-1", "diez"] {
        let args = [
            Path::new("invitar"),
            &key,
            Path::new(wrong),
            &dir.join("no"),
        ];
        assert!(!run(&args).status.success());
    }
    assert!(!dir.join("no").exists());
}

#[test]
fn one_key_is_not_taken_for_the_other() {
    let key = SigningKey::from_seed(&SecretKey32::from_bytes([0x5a; 32]));
    let (starter, emergency) = (to_text(&STARTER, &key), to_text(&EMERGENCY, &key));
    assert!(from_text(&STARTER, &starter).is_ok());
    let read = |paper, text| from_text(paper, text).err();
    assert_eq!(read(&STARTER, &emergency), Some(Error::LineMissing('A', 1)));
    assert_eq!(read(&EMERGENCY, &starter), Some(Error::LineMissing('K', 1)));
    // Ni cambiando la letra de los renglones.
    let forged = String::from_utf8(starter.expose().to_vec())
        .unwrap()
        .replace("\nA", "\nK");
    let file = dir("forged").join("llave.txt");
    fs::write(&file, forged).unwrap();
    assert!(read_key(&EMERGENCY, &file).is_err());
}
