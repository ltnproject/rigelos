//! Device enumeration through sysfs.
//!
//! Rigel PnP does not talk to the kernel directly: it reads the same `modalias`
//! files that udev uses, under an injectable root. That keeps the production
//! path identical to the tested path — the tests build a fixture tree and the
//! daemon points at `/sys`.

use std::path::{Path, PathBuf};

use crate::hwid::{Bus, HardwareId};

/// A device discovered in sysfs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// Filesystem path of the device directory, e.g.
    /// `/sys/bus/pci/devices/0000:00:02.0`.
    pub syspath: String,
    pub bus: Bus,
    /// Raw contents of `modalias`, trimmed.
    pub modalias: String,
    /// Parsed identifier, or `None` when the modalias is not one we understand.
    /// Unparseable IDs are still reported so diagnostics can surface them.
    pub hardware_id: Option<HardwareId>,
}

impl Device {
    pub fn canonical_id(&self) -> Option<&str> {
        self.hardware_id.as_ref().map(|id| id.canonical())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum EnumerateError {
    #[error("sysfs root {root} is not a directory")]
    MissingRoot { root: String },
    #[error("cannot read {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

/// Enumerates PCI, USB and ACPI devices from a sysfs tree.
#[derive(Debug, Clone)]
pub struct DeviceEnumerator {
    root: PathBuf,
}

/// Bus directories scanned, in the order results are collected before sorting.
const BUS_DIRS: &[(Bus, &str)] = &[
    (Bus::Pci, "bus/pci/devices"),
    (Bus::Usb, "bus/usb/devices"),
    (Bus::Acpi, "bus/acpi/devices"),
];

impl Default for DeviceEnumerator {
    fn default() -> Self {
        Self::new()
    }
}

impl DeviceEnumerator {
    /// Enumerates the live system.
    pub fn new() -> Self {
        DeviceEnumerator {
            root: PathBuf::from("/sys"),
        }
    }

    /// Enumerates a sysfs tree rooted elsewhere, for tests and recovery images.
    pub fn rooted(root: impl Into<PathBuf>) -> Self {
        DeviceEnumerator { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Reads every device that exposes a `modalias`.
    ///
    /// A device directory without a readable `modalias` is skipped: those are
    /// usually bus plumbing rather than hardware. An unparseable modalias is
    /// kept with `hardware_id: None` because an unknown format is exactly the
    /// case diagnostics needs to see.
    pub fn enumerate(&self) -> Result<Vec<Device>, EnumerateError> {
        if !self.root.is_dir() {
            return Err(EnumerateError::MissingRoot {
                root: self.root.display().to_string(),
            });
        }

        let mut devices = Vec::new();
        for (bus, rel) in BUS_DIRS {
            let dir = self.root.join(rel);
            let entries = match std::fs::read_dir(&dir) {
                Ok(entries) => entries,
                // A missing bus (no ACPI on some systems, no USB controller) is
                // normal and must not fail the whole enumeration.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(source) => {
                    return Err(EnumerateError::Io {
                        path: dir.display().to_string(),
                        source,
                    })
                }
            };

            for entry in entries {
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(_) => continue,
                };
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let modalias_path = path.join("modalias");
                let modalias = match std::fs::read_to_string(&modalias_path) {
                    Ok(text) => text.trim().to_string(),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => continue,
                    Err(source) => {
                        return Err(EnumerateError::Io {
                            path: modalias_path.display().to_string(),
                            source,
                        })
                    }
                };
                if modalias.is_empty() {
                    continue;
                }
                let hardware_id = modalias.parse::<HardwareId>().ok();
                devices.push(Device {
                    syspath: path.display().to_string(),
                    bus: *bus,
                    modalias,
                    hardware_id,
                });
            }
        }

        devices.sort_by(|a, b| a.syspath.cmp(&b.syspath).then_with(|| a.bus.cmp(&b.bus)));
        Ok(devices)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    struct Fixture {
        root: PathBuf,
    }

    impl Fixture {
        fn new() -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let root =
                std::env::temp_dir().join(format!("rigel-pnp-sysfs-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            Fixture { root }
        }

        fn device(&self, rel: &str, modalias: &str) {
            let dir = self.root.join(rel);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("modalias"), modalias).unwrap();
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn enumerates_pci_usb_and_acpi() {
        let fixture = Fixture::new();
        fixture.device(
            "bus/pci/devices/0000:00:02.0",
            "pci:v00008086d000046A6sv00001028sd00000A1Fbc03sc00i00\n",
        );
        fixture.device(
            "bus/pci/devices/0000:01:00.0",
            "pci:v00001002d000073BFsv00001DA2sd00002318bc03sc00i00\n",
        );
        fixture.device(
            "bus/usb/devices/3-1",
            "usb:v0A12p0001d0100dc00dsc00dp00ic01isc01ip00in00\n",
        );
        fixture.device("bus/acpi/devices/PNP0C0A:00", "acpi:PNP0C0A:\n");

        let devices = DeviceEnumerator::rooted(&fixture.root).enumerate().unwrap();
        assert_eq!(devices.len(), 4);

        // Sorted by syspath, so ACPI comes first alphabetically under bus/.
        let ids: Vec<&str> = devices.iter().filter_map(|d| d.canonical_id()).collect();
        assert!(ids.contains(&"pci:8086:46a6"));
        assert!(ids.contains(&"pci:1002:73bf"));
        assert!(ids.contains(&"usb:0a12:0001"));
        assert!(ids.contains(&"acpi:pnp0c0a"));
    }

    #[test]
    fn skips_devices_without_modalias() {
        let fixture = Fixture::new();
        fixture.device("bus/pci/devices/0000:00:00.0", "pci:v00008086d00000000\n");
        std::fs::create_dir_all(fixture.root.join("bus/pci/devices/0000:00:1f.0")).unwrap();
        let devices = DeviceEnumerator::rooted(&fixture.root).enumerate().unwrap();
        assert_eq!(devices.len(), 1);
    }

    #[test]
    fn keeps_unparseable_modalias_for_diagnostics() {
        let fixture = Fixture::new();
        fixture.device("bus/usb/devices/1-2", "usb:not-a-real-id\n");
        let devices = DeviceEnumerator::rooted(&fixture.root).enumerate().unwrap();
        assert_eq!(devices.len(), 1);
        assert!(devices[0].hardware_id.is_none());
        assert_eq!(devices[0].modalias, "usb:not-a-real-id");
    }

    #[test]
    fn missing_bus_directory_is_tolerated() {
        let fixture = Fixture::new();
        fixture.device("bus/pci/devices/0000:00:02.0", "pci:v00008086d000046A6\n");
        // No bus/usb or bus/acpi at all.
        let devices = DeviceEnumerator::rooted(&fixture.root).enumerate().unwrap();
        assert_eq!(devices.len(), 1);
    }

    #[test]
    fn missing_root_is_an_error() {
        let err = DeviceEnumerator::rooted("/nonexistent-rigel-sysfs")
            .enumerate()
            .unwrap_err();
        assert!(matches!(err, EnumerateError::MissingRoot { .. }));
    }
}
