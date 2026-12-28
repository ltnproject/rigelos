use std::fs;
use std::path::{Path, PathBuf};

use rigel_sdk::Manifest;

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository root should resolve")
}

fn manifests() -> Vec<PathBuf> {
    let applications = repository_root().join("applications");
    let mut found: Vec<PathBuf> = fs::read_dir(&applications)
        .expect("applications directory should exist")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path().join("rigel.toml"))
        .filter(|path| path.is_file())
        .collect();
    found.sort();
    found
}

#[test]
fn every_application_manifest_parses_and_validates() {
    let files = manifests();
    assert!(
        files.len() >= 7,
        "expected at least the seven first-party manifests, found {}",
        files.len()
    );

    for path in files {
        let text = fs::read_to_string(&path).expect("manifest should be readable");
        let manifest = Manifest::from_toml(&text)
            .unwrap_or_else(|error| panic!("{} is not a valid manifest: {error}", path.display()));
        assert_eq!(
            manifest.package.architecture.as_str(),
            "any",
            "{} should stay architecture independent",
            path.display()
        );
        assert!(
            manifest.package.id.starts_with("os.rigel."),
            "{} must use the os.rigel namespace",
            path.display()
        );
    }
}

#[test]
fn package_ids_are_unique() {
    let mut ids = Vec::new();
    for path in manifests() {
        let text = fs::read_to_string(&path).expect("manifest should be readable");
        let manifest = Manifest::from_toml(&text).expect("manifest should parse");
        ids.push(manifest.package.id);
    }
    let mut sorted = ids.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), ids.len(), "duplicate package ids: {ids:?}");
}
