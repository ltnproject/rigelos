//! End-to-end tests for the `rigel` binary.
//!
//! These run the real executable so argument parsing, exit codes and output
//! formatting are covered, not just the library calls it wraps.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_rigel");
const SIGNING_SEED: &str = "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60";

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("rigel binary should run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rigel-cli-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch directory should be creatable");
    dir
}

fn write_fixture_package(root: &Path, with_entrypoint: bool) {
    fs::write(
        root.join("rigel.toml"),
        r#"
[package]
id = "os.rigel.notes"
name = "Rigel Notes"
version = "0.1.0"
kind = "application"
architecture = "any"
runtime = "qml"
entrypoint = "qml/Main.qml"

[integration]
categories = ["Utility"]
"#,
    )
    .expect("manifest should be writable");

    if with_entrypoint {
        fs::create_dir_all(root.join("qml")).expect("qml directory should be creatable");
        fs::write(root.join("qml/Main.qml"), "import QtQuick\nItem {}\n")
            .expect("entrypoint should be writable");
    }
}

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository root should resolve")
}

#[test]
fn builds_and_inspects_a_signed_package() {
    let dir = scratch("signed");
    let root = dir.join("pkg");
    fs::create_dir_all(&root).unwrap();
    write_fixture_package(&root, true);
    let image = dir.join("notes.rpk");

    let built = run(&[
        "pkg",
        "build",
        root.to_str().unwrap(),
        "--output",
        image.to_str().unwrap(),
        "--key",
        SIGNING_SEED,
        "--epoch",
        "0",
    ]);
    assert!(built.status.success(), "build failed: {}", stderr(&built));
    assert!(image.is_file(), "package should exist on disk");

    let inspected = run(&["pkg", "inspect", image.to_str().unwrap()]);
    assert!(
        inspected.status.success(),
        "inspect failed: {}",
        stderr(&inspected)
    );
    let text = stdout(&inspected);
    assert!(text.contains("os.rigel.notes 0.1.0"), "{text}");
    assert!(text.contains("integrity   ok"), "{text}");
    assert!(text.contains("signature   present, not verified"), "{text}");

    // The same public key is derived from the seed by using inspect --key with
    // the signing seed's public half, which the test computes through the SDK.
    let public = public_key_hex(SIGNING_SEED);
    let verified = run(&["pkg", "inspect", image.to_str().unwrap(), "--key", &public]);
    assert!(
        verified.status.success(),
        "signature verification failed: {}",
        stderr(&verified)
    );
    assert!(
        stdout(&verified).contains("signature   valid"),
        "{}",
        stdout(&verified)
    );

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn rejects_a_signature_from_another_key() {
    let dir = scratch("wrong-key");
    let root = dir.join("pkg");
    fs::create_dir_all(&root).unwrap();
    write_fixture_package(&root, true);
    let image = dir.join("notes.rpk");

    let built = run(&[
        "pkg",
        "build",
        root.to_str().unwrap(),
        "--output",
        image.to_str().unwrap(),
        "--key",
        SIGNING_SEED,
    ]);
    assert!(built.status.success(), "{}", stderr(&built));

    let other = public_key_hex("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f");
    let inspected = run(&["pkg", "inspect", image.to_str().unwrap(), "--key", &other]);
    assert!(!inspected.status.success(), "wrong key must fail");
    assert!(stderr(&inspected).contains("signature check failed"));

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn reports_a_missing_entrypoint() {
    let dir = scratch("no-entrypoint");
    let root = dir.join("pkg");
    fs::create_dir_all(&root).unwrap();
    write_fixture_package(&root, false);

    let built = run(&["pkg", "build", root.to_str().unwrap()]);
    assert!(!built.status.success(), "build should fail");
    assert!(
        stderr(&built).contains("declared but not present"),
        "{}",
        stderr(&built)
    );

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn validates_and_matches_against_the_shipped_database() {
    let db = repository_root().join("hardware/compatibility/rigel-hwdb.toml");

    let validated = run(&["hwdb", "validate", db.to_str().unwrap()]);
    assert!(validated.status.success(), "{}", stderr(&validated));
    assert!(stdout(&validated).contains("is valid"));

    let matched = run(&["hwdb", "match", db.to_str().unwrap(), "pci:1002:73bf"]);
    assert!(matched.status.success(), "{}", stderr(&matched));
    let text = stdout(&matched);
    assert!(text.contains("AMD Radeon RX 7000 series"), "{text}");
    assert!(text.contains("amdgpu"), "{text}");
}

#[test]
fn rejects_an_invalid_hardware_id() {
    let db = repository_root().join("hardware/compatibility/rigel-hwdb.toml");
    let matched = run(&["hwdb", "match", db.to_str().unwrap(), "nonsense"]);
    assert!(!matched.status.success());
    assert_eq!(matched.status.code(), Some(1));
    assert!(stderr(&matched).contains("not a hardware id"));
}

#[test]
fn unknown_command_is_a_usage_error() {
    let output = run(&["frobnicate"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("unknown command"));
    assert!(
        stderr(&output).contains("Usage:"),
        "usage should be printed"
    );
}

#[test]
fn version_prints_the_crate_version() {
    let output = run(&["version"]);
    assert!(output.status.success());
    assert!(stdout(&output).starts_with("rigel "));
}

/// Derives the Ed25519 public key for a signing seed using the SDK, so the test
/// does not hard-code a key that could drift from the signing implementation.
fn public_key_hex(seed_hex: &str) -> String {
    let bytes: [u8; 32] = hex::decode(seed_hex)
        .unwrap()
        .try_into()
        .expect("seed should be 32 bytes");
    hex::encode(
        rigel_sdk::SecretKey::from_bytes(&bytes)
            .public_key()
            .to_bytes(),
    )
}
