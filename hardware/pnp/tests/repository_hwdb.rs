use std::fs;
use std::path::{Path, PathBuf};

use rigel_pnp::HardwareDatabase;

fn database_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../hardware/compatibility/rigel-hwdb.toml")
        .canonicalize()
        .expect("shipped hardware database should exist")
}

#[test]
fn shipped_database_parses_and_validates() {
    let text = fs::read_to_string(database_path()).expect("database should be readable");
    let db = HardwareDatabase::from_toml(&text).expect("shipped database should be valid");
    assert!(
        !db.drivers.is_empty(),
        "database should ship driver records"
    );
    assert!(
        !db.devices.is_empty(),
        "database should ship device name records"
    );
}

#[test]
fn shipped_database_never_offers_unsupported_hardware() {
    let text = fs::read_to_string(database_path()).expect("database should be readable");
    let db = HardwareDatabase::from_toml(&text).expect("shipped database should be valid");
    for driver in &db.drivers {
        if !driver.tier.is_offered() {
            assert!(
                driver.package.is_none() && driver.module.is_none(),
                "unsupported driver `{}` must not carry an installable payload",
                driver.id
            );
        }
    }
}
