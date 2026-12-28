use serde::{Deserialize, Serialize};

use crate::hwid::{pattern_matches, HardwareId};

/// How much support RigelOS claims for a device.
///
/// Ordered from most to least supported; `Unsupported` entries exist so the
/// database can record a known-bad device and explain why, never to offer an
/// install.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SupportTier {
    Core,
    Extended,
    Vendor,
    Experimental,
    Unsupported,
}

impl SupportTier {
    /// Whether installing this driver requires an explicit user confirmation.
    pub fn needs_confirmation(self) -> bool {
        !matches!(self, SupportTier::Core)
    }

    pub fn is_offered(self) -> bool {
        self != SupportTier::Unsupported
    }
}

/// What a driver entry actually installs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DriverKind {
    /// An in-tree or out-of-tree kernel module.
    KernelModule,
    /// Firmware files consumed by another driver.
    Firmware,
    /// A userspace component such as a SANE backend or CUPS filter.
    Userspace,
    /// A vendor-supplied Linux driver package.
    Vendor,
}

/// One driver record in the hardware database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DriverEntry {
    pub id: String,
    pub name: String,
    pub kind: DriverKind,
    pub tier: SupportTier,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    /// Canonical hardware ID patterns, e.g. `pci:1002:*`.
    #[serde(rename = "match", default)]
    pub matches: Vec<String>,
    #[serde(default)]
    pub priority: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// A device record, used to name hardware in the UI and diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceEntry {
    pub id: String,
    pub name: String,
    #[serde(rename = "match", default)]
    pub matches: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DbError {
    #[error("hardware database is not valid TOML: {0}")]
    Toml(String),
    #[error("unsupported hardware database version {0}; this build understands version 1")]
    UnsupportedVersion(u32),
    #[error("duplicate {kind} id `{id}`")]
    Duplicate { kind: &'static str, id: String },
    #[error("driver `{id}` has an invalid match pattern `{pattern}`: {reason}")]
    InvalidPattern {
        id: String,
        pattern: String,
        reason: &'static str,
    },
    #[error("driver `{id}` is inconsistent: {reason}")]
    Inconsistent { id: String, reason: String },
}

/// A parsed and validated hardware database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HardwareDatabase {
    pub version: u32,
    #[serde(default)]
    pub drivers: Vec<DriverEntry>,
    #[serde(default)]
    pub devices: Vec<DeviceEntry>,
}

impl HardwareDatabase {
    pub fn from_toml(text: &str) -> Result<Self, DbError> {
        let db: HardwareDatabase =
            toml::from_str(text).map_err(|e| DbError::Toml(e.to_string()))?;
        db.validate()?;
        Ok(db)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).unwrap_or_default()
    }

    pub fn validate(&self) -> Result<(), DbError> {
        if self.version != 1 {
            return Err(DbError::UnsupportedVersion(self.version));
        }

        let mut seen_drivers = std::collections::BTreeSet::new();
        for driver in &self.drivers {
            if !seen_drivers.insert(driver.id.clone()) {
                return Err(DbError::Duplicate {
                    kind: "driver",
                    id: driver.id.clone(),
                });
            }
            if driver.id.is_empty()
                || !driver.id.chars().all(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_' || c == '.'
                })
            {
                return Err(DbError::Inconsistent {
                    id: driver.id.clone(),
                    reason: "id must use lowercase letters, digits, `.`, `-` or `_`".into(),
                });
            }
            for pattern in &driver.matches {
                validate_pattern(&driver.id, pattern)?;
            }
            if driver.tier == SupportTier::Unsupported {
                // Unsupported records document why a device cannot be driven.
                // They must not carry anything that could be installed.
                if driver.package.is_some() || driver.module.is_some() {
                    return Err(DbError::Inconsistent {
                        id: driver.id.clone(),
                        reason:
                            "unsupported devices must not declare an installable package or module"
                                .into(),
                    });
                }
            } else {
                match driver.kind {
                    DriverKind::KernelModule => {
                        let module = driver.module.as_deref().unwrap_or("");
                        if module.is_empty()
                            || !module
                                .chars()
                                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                        {
                            return Err(DbError::Inconsistent {
                                id: driver.id.clone(),
                                reason: "kernel modules require a `module` name using lowercase letters, digits or `_`"
                                    .into(),
                            });
                        }
                    }
                    DriverKind::Firmware | DriverKind::Userspace | DriverKind::Vendor => {
                        if driver.package.is_none() {
                            return Err(DbError::Inconsistent {
                                id: driver.id.clone(),
                                reason: "this driver kind requires a `package`".into(),
                            });
                        }
                    }
                }
            }
            if driver.matches.is_empty() {
                return Err(DbError::Inconsistent {
                    id: driver.id.clone(),
                    reason: "at least one match pattern is required".into(),
                });
            }
        }

        let mut seen_devices = std::collections::BTreeSet::new();
        for device in &self.devices {
            if !seen_devices.insert(device.id.clone()) {
                return Err(DbError::Duplicate {
                    kind: "device",
                    id: device.id.clone(),
                });
            }
            if device.name.trim().is_empty() {
                return Err(DbError::Inconsistent {
                    id: device.id.clone(),
                    reason: "device name must not be empty".into(),
                });
            }
            for pattern in &device.matches {
                validate_pattern(&device.id, pattern)?;
            }
        }
        Ok(())
    }

    /// Finds the human-readable name for a device, if the database knows it.
    pub fn device_name(&self, id: &HardwareId) -> Option<&str> {
        self.devices
            .iter()
            .find(|device| {
                device
                    .matches
                    .iter()
                    .any(|p| pattern_matches(p, id.canonical()))
            })
            .map(|device| device.name.as_str())
    }

    pub fn driver(&self, id: &str) -> Option<&DriverEntry> {
        self.drivers.iter().find(|d| d.id == id)
    }
}

fn validate_pattern(driver_id: &str, pattern: &str) -> Result<(), DbError> {
    let invalid = |reason: &'static str| DbError::InvalidPattern {
        id: driver_id.to_string(),
        pattern: pattern.to_string(),
        reason,
    };
    if pattern.is_empty() {
        return Err(invalid("pattern is empty"));
    }
    if pattern != pattern.to_ascii_lowercase() {
        return Err(invalid("pattern must be lowercase"));
    }
    if pattern.contains(' ') {
        return Err(invalid("pattern must not contain spaces"));
    }
    let bus_ok = ["pci:", "usb:", "acpi:", "platform:"]
        .iter()
        .any(|p| pattern.starts_with(p));
    if !bus_ok {
        return Err(invalid(
            "pattern must start with pci:, usb:, acpi: or platform:",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
version = 1

[[drivers]]
id = "amdgpu"
name = "AMD GPU"
kind = "kernel-module"
tier = "core"
module = "amdgpu"
match = ["pci:1002:*"]

[[drivers]]
id = "iwlwifi"
name = "Intel Wi-Fi"
kind = "kernel-module"
tier = "extended"
module = "iwlwifi"
package = "firmware-iwlwifi"
priority = 10
match = ["pci:8086:*"]

[[devices]]
id = "amd-rdna"
name = "AMD Radeon RX 6000 series"
match = ["pci:1002:73bf"]
"#;

    #[test]
    fn parses_and_validates() {
        let db = HardwareDatabase::from_toml(SAMPLE).unwrap();
        assert_eq!(db.version, 1);
        assert_eq!(db.drivers.len(), 2);
        assert_eq!(db.driver("amdgpu").unwrap().tier, SupportTier::Core);
        assert_eq!(db.driver("iwlwifi").unwrap().priority, 10);
    }

    #[test]
    fn names_known_devices() {
        let db = HardwareDatabase::from_toml(SAMPLE).unwrap();
        let id = HardwareId::pci(0x1002, 0x73bf);
        assert_eq!(db.device_name(&id), Some("AMD Radeon RX 6000 series"));
        assert_eq!(db.device_name(&HardwareId::pci(0x1002, 0x1234)), None);
    }

    #[test]
    fn rejects_unknown_version() {
        let text = SAMPLE.replace("version = 1", "version = 2");
        assert!(matches!(
            HardwareDatabase::from_toml(&text),
            Err(DbError::UnsupportedVersion(2))
        ));
    }

    #[test]
    fn rejects_duplicate_driver_ids() {
        let text = format!("{SAMPLE}\n[[drivers]]\nid = \"amdgpu\"\nname = \"Dupe\"\nkind = \"kernel-module\"\ntier = \"core\"\nmodule = \"amdgpu\"\nmatch = [\"pci:1002:*\"]\n");
        assert!(matches!(
            HardwareDatabase::from_toml(&text),
            Err(DbError::Duplicate { .. })
        ));
    }

    #[test]
    fn rejects_module_without_name() {
        let text = SAMPLE.replace("module = \"amdgpu\"", "module = \"AMD GPU!\"");
        assert!(matches!(
            HardwareDatabase::from_toml(&text),
            Err(DbError::Inconsistent { .. })
        ));
    }

    #[test]
    fn rejects_package_driver_without_package() {
        let text = r#"
version = 1

[[drivers]]
id = "sane-backend"
name = "SANE backend"
kind = "userspace"
tier = "extended"
match = ["usb:04a9:*"]
"#;
        assert!(matches!(
            HardwareDatabase::from_toml(text),
            Err(DbError::Inconsistent { .. })
        ));
    }

    #[test]
    fn rejects_unsupported_with_install_target() {
        let text = SAMPLE.replace("tier = \"core\"", "tier = \"unsupported\"");
        assert!(HardwareDatabase::from_toml(&text).is_err());
    }

    #[test]
    fn rejects_bad_patterns() {
        for bad in ["1002:*", "PCI:1002:*", "pci:1002:* ", ""] {
            let text = SAMPLE.replace("pci:1002:*", bad);
            assert!(
                HardwareDatabase::from_toml(&text).is_err(),
                "pattern {bad:?} should be rejected"
            );
        }
    }

    #[test]
    fn tier_confirmation_policy() {
        assert!(!SupportTier::Core.needs_confirmation());
        assert!(SupportTier::Extended.needs_confirmation());
        assert!(SupportTier::Experimental.needs_confirmation());
        assert!(SupportTier::Vendor.needs_confirmation());
        assert!(!SupportTier::Unsupported.is_offered());
    }

    #[test]
    fn round_trips_to_toml() {
        let db = HardwareDatabase::from_toml(SAMPLE).unwrap();
        let text = db.to_toml();
        assert_eq!(HardwareDatabase::from_toml(&text).unwrap(), db);
    }
}
