use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::path::validate_relative;
use crate::permissions::Permissions;

/// What a package provides to the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Application,
    Service,
    Runtime,
    Theme,
    Driver,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Application => "application",
            Kind::Service => "service",
            Kind::Runtime => "runtime",
            Kind::Theme => "theme",
            Kind::Driver => "driver",
        }
    }
}

/// How the package's entrypoint is executed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Runtime {
    /// Native code produced by the Rigel compiler.
    Rigel,
    /// QML loaded by the Rigel QML host.
    Qml,
    /// A plain native executable.
    Native,
}

/// Target architecture of the payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Architecture {
    #[serde(rename = "x86_64")]
    X86_64,
    #[serde(rename = "aarch64")]
    Aarch64,
    #[serde(rename = "any")]
    Any,
}

impl Architecture {
    pub fn as_str(self) -> &'static str {
        match self {
            Architecture::X86_64 => "x86_64",
            Architecture::Aarch64 => "aarch64",
            Architecture::Any => "any",
        }
    }

    /// True when a package built for `self` can run on `host`.
    pub fn is_compatible_with(self, host: Architecture) -> bool {
        matches!(self, Architecture::Any) || self == host
    }
}

/// The `[package]` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: Kind,
    pub architecture: Architecture,
    pub runtime: Runtime,
    pub entrypoint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
}

/// The `[requirements]` table.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Requirements {
    /// Semver requirement against the RigelOS version, e.g. `>=0.1`.
    pub rigel: Option<String>,
    pub memory_mb: Option<u32>,
    /// Whether the application needs a graphical session.
    pub display: bool,
}

/// The `[integration]` table: how the shell surfaces the application.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Integration {
    pub categories: Vec<String>,
    pub mime_types: Vec<String>,
    /// Absolute path inside the package to a 256×256 icon.
    pub icon: Option<String>,
}

/// A parsed `rigel.toml` application manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub package: Package,
    #[serde(default)]
    pub requirements: Requirements,
    #[serde(default)]
    pub permissions: Permissions,
    #[serde(default)]
    pub integration: Integration,
}

impl Manifest {
    /// Parses and validates a manifest.
    pub fn from_toml(text: &str) -> Result<Self> {
        let manifest: Manifest = toml::from_str(text)?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn to_toml(&self) -> Result<String> {
        toml::to_string_pretty(self)
            .map_err(|e| Error::InvalidManifest(format!("could not serialise manifest: {e}")))
    }

    /// Checks every invariant the store and installer rely on.
    pub fn validate(&self) -> Result<()> {
        validate_package_id(&self.package.id)?;

        semver::Version::parse(&self.package.version)
            .map_err(|_| Error::InvalidVersion(self.package.version.clone()))?;

        if self.package.name.trim().is_empty() || self.package.name.len() > 128 {
            return Err(Error::InvalidManifest(
                "package name must be 1 to 128 characters".into(),
            ));
        }

        validate_relative(&self.package.entrypoint)?;

        if let Some(icon) = &self.integration.icon {
            validate_relative(icon)?;
        }

        if let Some(req) = &self.requirements.rigel {
            semver::VersionReq::parse(req).map_err(|_| {
                Error::InvalidManifest(format!(
                    "`requirements.rigel` value `{req}` is not a valid version requirement"
                ))
            })?;
        }

        if let Some(mb) = self.requirements.memory_mb {
            if mb == 0 {
                return Err(Error::InvalidManifest(
                    "`requirements.memory_mb` must be greater than zero".into(),
                ));
            }
        }

        self.permissions.validate()?;

        // A driver is a system package, never a user application with a UI.
        if self.package.kind == Kind::Driver && self.permissions.network {
            return Err(Error::InvalidManifest(
                "driver packages may not request network access".into(),
            ));
        }

        Ok(())
    }

    /// Whether this package can be installed on the given system.
    pub fn is_compatible(&self, host: Architecture, rigel_version: &semver::Version) -> bool {
        if !self.package.architecture.is_compatible_with(host) {
            return false;
        }
        match &self.requirements.rigel {
            None => true,
            Some(req) => match semver::VersionReq::parse(req) {
                Ok(req) => req.matches(rigel_version),
                Err(_) => false,
            },
        }
    }
}

/// Validates a reverse-DNS package identifier.
///
/// Rules: at least two dot-separated segments, each 1–63 characters, starting
/// with a lowercase letter or digit, containing only lowercase letters, digits
/// and `-`. Total length at most 128.
fn validate_package_id(id: &str) -> Result<()> {
    let invalid = || Error::InvalidPackageId(id.to_string());
    if id.is_empty() || id.len() > 128 {
        return Err(invalid());
    }
    let segments: Vec<&str> = id.split('.').collect();
    if segments.len() < 2 {
        return Err(invalid());
    }
    for segment in segments {
        if segment.is_empty() || segment.len() > 63 {
            return Err(invalid());
        }
        let mut chars = segment.chars();
        let first = chars.next().ok_or_else(invalid)?;
        if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
            return Err(invalid());
        }
        if !segment
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(invalid());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL: &str = r#"
[package]
id = "os.rigel.notes"
name = "Rigel Notes"
version = "0.1.0"
kind = "application"
architecture = "any"
runtime = "qml"
entrypoint = "qml/Main.qml"
"#;

    #[test]
    fn parses_minimal_manifest() {
        let m = Manifest::from_toml(MINIMAL).unwrap();
        assert_eq!(m.package.id, "os.rigel.notes");
        assert_eq!(m.package.kind, Kind::Application);
        assert_eq!(m.package.architecture, Architecture::Any);
        assert_eq!(m.package.runtime, Runtime::Qml);
        assert!(m.permissions.is_minimal());
        assert!(!m.requirements.display);
    }

    #[test]
    fn round_trips_through_toml() {
        let m = Manifest::from_toml(MINIMAL).unwrap();
        let text = m.to_toml().unwrap();
        assert_eq!(Manifest::from_toml(&text).unwrap(), m);
    }

    #[test]
    fn rejects_non_reverse_dns_id() {
        for id in [
            "notes",
            "OS.Rigel.Notes",
            "os..notes",
            "os.rigel.",
            "-os.rigel",
            "os.rigel.notes!",
        ] {
            let text = MINIMAL.replace("os.rigel.notes", id);
            let err = Manifest::from_toml(&text).unwrap_err();
            assert!(
                matches!(err, Error::InvalidPackageId(_)),
                "{id} gave {err:?}"
            );
        }
    }

    #[test]
    fn rejects_bad_version() {
        let text = MINIMAL.replace("0.1.0", "1.0");
        let err = Manifest::from_toml(&text).unwrap_err();
        assert!(matches!(err, Error::InvalidVersion(_)));
    }

    #[test]
    fn rejects_unsafe_entrypoint() {
        let text = MINIMAL.replace("qml/Main.qml", "../../bin/sh");
        assert!(Manifest::from_toml(&text).is_err());
    }

    #[test]
    fn rejects_unknown_fields() {
        let text = format!("{MINIMAL}\n[package.extra]\nfoo = 1\n");
        assert!(Manifest::from_toml(&text).is_err());
    }

    #[test]
    fn driver_cannot_request_network() {
        let text = MINIMAL
            .replace("os.rigel.notes", "os.rigel.driver.wifi")
            .replace("application", "driver")
            + "\n[permissions]\nnetwork = true\n";
        let err = Manifest::from_toml(&text).unwrap_err();
        assert!(err.to_string().contains("network"));
    }

    #[test]
    fn compatibility_respects_architecture_and_version() {
        let mut m = Manifest::from_toml(MINIMAL).unwrap();
        assert!(m.is_compatible(Architecture::X86_64, &semver::Version::new(0, 1, 0)));

        m.package.architecture = Architecture::Aarch64;
        assert!(!m.is_compatible(Architecture::X86_64, &semver::Version::new(0, 1, 0)));

        m.package.architecture = Architecture::Any;
        m.requirements.rigel = Some(">=0.2".into());
        assert!(!m.is_compatible(Architecture::X86_64, &semver::Version::new(0, 1, 0)));
        assert!(m.is_compatible(Architecture::X86_64, &semver::Version::new(0, 3, 1)));
    }

    #[test]
    fn id_validation_accepts_realistic_ids() {
        for id in ["os.rigel.files", "com.example.app", "io.2f.dev-tool"] {
            let text = MINIMAL.replace("os.rigel.notes", id);
            assert!(Manifest::from_toml(&text).is_ok(), "{id} should be valid");
        }
    }
}
