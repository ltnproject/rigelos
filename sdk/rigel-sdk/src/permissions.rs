use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Access level granted on a filesystem scope. `Write` implies read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    Read,
    Write,
}

impl Access {
    pub fn allows_write(self) -> bool {
        matches!(self, Access::Write)
    }

    pub fn allows_read(self) -> bool {
        true
    }
}

impl fmt::Display for Access {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Access::Read => f.write_str("read"),
            Access::Write => f.write_str("write"),
        }
    }
}

/// A filesystem area an application may request access to.
///
/// Scopes are intentionally coarse: the runtime resolves them to concrete
/// directories (including XDG remapping) and enforces them per process. There
/// is no scope for arbitrary absolute paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FsScope {
    /// The application's own data directory, always implicitly granted.
    AppData,
    Home,
    Documents,
    Downloads,
    Pictures,
    Music,
    Videos,
    Removable,
    /// Read-only system locations such as `/usr/share`.
    System,
    /// The user's configuration directory.
    Config,
}

impl FsScope {
    pub fn as_str(self) -> &'static str {
        match self {
            FsScope::AppData => "app-data",
            FsScope::Home => "home",
            FsScope::Documents => "documents",
            FsScope::Downloads => "downloads",
            FsScope::Pictures => "pictures",
            FsScope::Music => "music",
            FsScope::Videos => "videos",
            FsScope::Removable => "removable",
            FsScope::System => "system",
            FsScope::Config => "config",
        }
    }
}

impl FromStr for FsScope {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        Ok(match s {
            "app-data" => FsScope::AppData,
            "home" => FsScope::Home,
            "documents" => FsScope::Documents,
            "downloads" => FsScope::Downloads,
            "pictures" => FsScope::Pictures,
            "music" => FsScope::Music,
            "videos" => FsScope::Videos,
            "removable" => FsScope::Removable,
            "system" => FsScope::System,
            "config" => FsScope::Config,
            other => {
                return Err(Error::InvalidManifest(format!(
                    "unknown filesystem scope `{other}`; expected one of app-data, home, \
                     documents, downloads, pictures, music, videos, removable, system, config"
                )))
            }
        })
    }
}

/// A single parsed filesystem grant, e.g. `home:read`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FsGrant {
    pub scope: FsScope,
    pub access: Access,
}

impl FromStr for FsGrant {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        let (scope, access) = s.split_once(':').ok_or_else(|| {
            Error::InvalidManifest(format!(
                "filesystem permission `{s}` must be written as `<scope>:<read|write>`"
            ))
        })?;
        Ok(FsGrant {
            scope: scope.parse()?,
            access: match access {
                "read" => Access::Read,
                "write" => Access::Write,
                other => {
                    return Err(Error::InvalidManifest(format!(
                        "unknown access level `{other}` for scope `{scope}`; expected read or write"
                    )))
                }
            },
        })
    }
}

impl fmt::Display for FsGrant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.scope.as_str(), self.access)
    }
}

/// Declared permissions from a manifest's `[permissions]` table.
///
/// Values are stored as written so the store can show the original declaration,
/// and parsed on demand by [`Permissions::filesystem_grants`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Permissions {
    /// Entries of the form `<scope>:<access>`, e.g. `home:read`.
    pub filesystem: Vec<String>,
    pub network: bool,
    pub notifications: bool,
    /// Hardware device classes, e.g. `usb`, `bluetooth`, `audio`.
    pub hardware: Vec<String>,
}

impl Permissions {
    pub fn filesystem_grants(&self) -> Result<Vec<FsGrant>> {
        self.filesystem.iter().map(|g| g.parse()).collect()
    }

    /// Validates every declaration. Called by [`crate::Manifest::validate`].
    pub fn validate(&self) -> Result<()> {
        for grant in self.filesystem_grants()? {
            // Read-only scopes cannot be escalated by declaring write.
            if grant.access.allows_write()
                && matches!(grant.scope, FsScope::System | FsScope::AppData)
            {
                return Err(Error::InvalidManifest(format!(
                    "scope `{}` is read-only or implicitly writable and cannot be granted write",
                    grant.scope.as_str()
                )));
            }
        }
        for class in &self.hardware {
            let valid = !class.is_empty()
                && class.len() <= 32
                && class
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
            if !valid {
                return Err(Error::InvalidManifest(format!(
                    "invalid hardware class `{class}`: expected lowercase letters, digits or `-`"
                )));
            }
        }
        Ok(())
    }

    /// True when the application asks for nothing beyond its own data directory.
    pub fn is_minimal(&self) -> bool {
        self.filesystem.is_empty()
            && !self.network
            && !self.notifications
            && self.hardware.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_grant() {
        let grant: FsGrant = "home:read".parse().unwrap();
        assert_eq!(grant.scope, FsScope::Home);
        assert_eq!(grant.access, Access::Read);
        assert!(!grant.access.allows_write());
        assert_eq!(grant.to_string(), "home:read");
    }

    #[test]
    fn rejects_grant_without_access() {
        let err = "home".parse::<FsGrant>().unwrap_err();
        assert!(err.to_string().contains("<scope>:<read|write>"));
    }

    #[test]
    fn rejects_unknown_scope() {
        let err = "everything:read".parse::<FsGrant>().unwrap_err();
        assert!(err.to_string().contains("unknown filesystem scope"));
    }

    #[test]
    fn rejects_write_on_read_only_scope() {
        let perms = Permissions {
            filesystem: vec!["system:write".into()],
            ..Default::default()
        };
        assert!(perms.validate().is_err());
    }

    #[test]
    fn accepts_typical_permissions() {
        let perms = Permissions {
            filesystem: vec!["home:read".into(), "removable:read".into()],
            network: true,
            notifications: true,
            hardware: vec!["audio".into()],
        };
        assert!(perms.validate().is_ok());
        assert_eq!(perms.filesystem_grants().unwrap().len(), 2);
        assert!(!perms.is_minimal());
    }

    #[test]
    fn rejects_bad_hardware_class() {
        let perms = Permissions {
            hardware: vec!["USB Device".into()],
            ..Default::default()
        };
        assert!(perms.validate().is_err());
    }
}
