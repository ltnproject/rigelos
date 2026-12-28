//! RigelOS application SDK.
//!
//! This crate implements the parts of the SDK that do not need a running
//! session: the application manifest, declared permissions, the `.rpk` package
//! format, and package signing. Runtime APIs (windows, notifications,
//! filesystem access) live in the Rigel language bindings and are specified in
//! `docs/packaging.md`.
//!
//! ```
//! use rigel_sdk::Manifest;
//!
//! let text = r#"
//! [package]
//! id = "os.rigel.notes"
//! name = "Rigel Notes"
//! version = "0.1.0"
//! kind = "application"
//! architecture = "any"
//! runtime = "qml"
//! entrypoint = "qml/Main.qml"
//! "#;
//! let manifest = Manifest::from_toml(text).unwrap();
//! assert_eq!(manifest.package.id, "os.rigel.notes");
//! ```

pub mod error;
pub mod manifest;
pub mod package;
mod path;
pub mod permissions;
pub mod signing;

pub use error::{Error, Result};
pub use manifest::{Architecture, Kind, Manifest, Package, Requirements, Runtime};
pub use package::{BuiltPackage, PackageArchive, PackageBuilder};
pub use permissions::{Access, FsGrant, FsScope, Permissions};
pub use signing::{PublicKey, SecretKey, Signature};
