//! Configuración por entorno (F1-T01).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashMap;
use std::time::Duration;

use social_gateway::config::{
    ENV_BIND, ENV_LIMITS, ENV_LOG, ENV_LOG_FORMAT, ENV_SHUTDOWN_GRACE, ENV_TRUSTED_PROXIES,
};
use social_gateway::limits::Limits;
use social_gateway::{Config, LogFormat};

fn load(vars: &[(&str, &str)]) -> Result<Config, social_gateway::ConfigError> {
    let map: HashMap<String, String> = vars
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    Config::from_lookup(|k| map.get(k).cloned())
}

#[test]
fn defaults_listen_only_locally() {
    let c = load(&[]).expect("defaults");
    assert_eq!(c.bind.to_string(), "127.0.0.1:8080");
    assert_eq!(c.log_filter, "info");
    assert_eq!(c.log_format, LogFormat::Text);
    assert_eq!(c.shutdown_grace, Duration::from_secs(10));
}

#[test]
fn reads_every_variable() {
    let c = load(&[
        (ENV_BIND, "0.0.0.0:9000"),
        (ENV_LOG, "social_gateway=debug"),
        (ENV_LOG_FORMAT, "json"),
        (ENV_SHUTDOWN_GRACE, "3"),
    ])
    .expect("config");
    assert_eq!(c.bind.to_string(), "0.0.0.0:9000");
    assert_eq!(c.log_filter, "social_gateway=debug");
    assert_eq!(c.log_format, LogFormat::Json);
    assert_eq!(c.shutdown_grace, Duration::from_secs(3));
}

#[test]
fn empty_values_use_defaults() {
    let c = load(&[(ENV_BIND, " "), (ENV_LOG_FORMAT, "")]).expect("config");
    assert_eq!(c.bind.to_string(), "127.0.0.1:8080");
    assert_eq!(c.log_format, LogFormat::Text);
}

#[test]
fn invalid_values_fail_with_a_stable_code_and_never_echo_the_value() {
    let cases = [
        (ENV_BIND, "postgres://user:hunter2@db"),
        (ENV_LOG_FORMAT, "hunter2"),
        (ENV_SHUTDOWN_GRACE, "hunter2"),
        (ENV_SHUTDOWN_GRACE, "301"),
        (ENV_LOG, "[hunter2"),
    ];
    for (var, value) in cases {
        let err = load(&[(var, value)]).expect_err(var);
        assert_eq!(err.var, var);
        let shown = err.to_string();
        assert!(shown.starts_with("E_CONFIG: "), "{shown}");
        assert!(!shown.contains("hunter2"), "the value leaked: {shown}");
    }
}

#[test]
fn registry_and_operator_keys_are_lowercase_hex_lists() {
    use social_gateway::config::{ENV_OPERATOR_KEYS, ENV_REGISTRY_KEYS};
    let a = "ab".repeat(32);
    let b = "cd".repeat(32);
    let c = load(&[
        (ENV_REGISTRY_KEYS, &format!("{a}, {b}")),
        (ENV_OPERATOR_KEYS, &b),
    ])
    .expect("keys");
    assert_eq!(c.registry_keys, vec![[0xab; 32], [0xcd; 32]]);
    assert_eq!(c.operator_keys, vec![[0xcd; 32]]);
    assert!(load(&[]).unwrap().registry_keys.is_empty());

    let many = (0..17u8)
        .map(|i| format!("{i:02x}").repeat(32))
        .collect::<Vec<_>>()
        .join(",");
    for bad in [
        "AB".repeat(32),
        "ab".repeat(31),
        format!("{a},{a}"),
        format!("{a},"),
        format!("{a}hunter2"),
        many,
    ] {
        let err = load(&[(ENV_REGISTRY_KEYS, &bad)]).expect_err(&bad);
        assert_eq!(err.var, ENV_REGISTRY_KEYS);
        assert!(!err.to_string().contains("hunter2"));
    }
}

#[test]
fn the_file_of_the_public_list_needs_its_full_path() {
    use social_gateway::config::ENV_REGISTRY_LEVELS;
    assert_eq!(load(&[]).unwrap().registry_levels, None);
    let path = std::env::temp_dir().join("levels");
    let c = load(&[(ENV_REGISTRY_LEVELS, path.to_str().unwrap())]).unwrap();
    assert_eq!(c.registry_levels, Some(path));
    let err = load(&[(ENV_REGISTRY_LEVELS, "run/levels")]).unwrap_err();
    assert_eq!(err.var, ENV_REGISTRY_LEVELS);
    assert!(!err.to_string().contains("run/levels"));
}

#[test]
fn limits_and_trusted_proxies_are_lists() {
    let c = load(&[]).expect("defaults");
    assert_eq!(c.limits, Limits::default());
    assert!(c.trusted_proxies.is_empty());
    let c = load(&[
        (ENV_LIMITS, "posts_hour=7"),
        (ENV_TRUSTED_PROXIES, "127.0.0.1, ::1"),
    ])
    .expect("lists");
    assert_eq!(c.limits.posts_hour, 7);
    assert_eq!(c.trusted_proxies.len(), 2);
    for (var, value) in [
        (ENV_LIMITS, "hunter2=3"),
        (ENV_TRUSTED_PROXIES, "127.0.0.1,hunter2"),
    ] {
        let err = load(&[(var, value)]).expect_err(var);
        assert_eq!(err.var, var);
        assert!(!err.to_string().contains("hunter2"), "{err}");
    }
}

#[test]
fn the_image_folder_needs_its_full_path() {
    use social_gateway::config::ENV_MEDIA_DIR;
    assert_eq!(load(&[]).unwrap().media_dir, None);
    let path = std::env::temp_dir().join("media");
    let c = load(&[(ENV_MEDIA_DIR, path.to_str().unwrap())]).unwrap();
    assert_eq!(c.media_dir, Some(path));
    let err = load(&[(ENV_MEDIA_DIR, "run/media")]).unwrap_err();
    assert_eq!(err.var, ENV_MEDIA_DIR);
}
