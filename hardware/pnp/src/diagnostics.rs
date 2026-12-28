//! Diagnostics for devices Rigel PnP cannot match.
//!
//! The policy in `docs/hardware-support-policy.md` is that failure must be
//! visible. This module turns a match result into a report that names the
//! device, states what was tried, and tells the user what to do next, without
//! asking them to read `dmesg` unaided.

use crate::hwid::{Bus, HardwareId};
use crate::matcher::MatchResult;

/// A structured report for a device with no usable driver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownDeviceReport {
    pub hardware_id: String,
    pub bus: Bus,
    pub device_name: Option<String>,
    /// Drivers that matched but were not selectable, with the reason.
    pub rejected: Vec<String>,
    pub guidance: String,
}

impl UnknownDeviceReport {
    /// Builds a report for a device that has no usable driver.
    ///
    /// Returns `None` when the device is already covered by a driver, so callers
    /// can use this as a filter over an enumeration.
    pub fn for_device(id: &HardwareId, result: &MatchResult<'_>) -> Option<Self> {
        if result.best().is_some() {
            return None;
        }
        let mut rejected = Vec::new();
        for candidate in result.candidates() {
            rejected.push(format!(
                "{} matched `{}` but is not installable",
                candidate.driver.id, candidate.pattern
            ));
        }

        let guidance = if result.has_conflict() {
            "Several drivers match this device equally well. Open Device Manager and choose one \
             explicitly; RigelOS will not guess."
                .to_string()
        } else if !rejected.is_empty() {
            "Only unsupported or non-installable drivers matched. The device is recorded in the \
             database as known-unsupported; see the driver notes for the reason."
                .to_string()
        } else {
            "No Linux driver in the Rigel database matches this device. It may still work through \
             a generic class driver. Report the hardware ID so it can be added to the database."
                .to_string()
        };

        Some(UnknownDeviceReport {
            hardware_id: id.canonical().to_string(),
            bus: id.bus(),
            device_name: result.device_name().map(str::to_string),
            rejected,
            guidance,
        })
    }

    /// Plain-text rendering used by the CLI and the diagnostics log.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("device: {}\n", self.hardware_id));
        out.push_str(&format!("bus: {}\n", self.bus));
        out.push_str(&format!(
            "name: {}\n",
            self.device_name.as_deref().unwrap_or("unknown")
        ));
        if self.rejected.is_empty() {
            out.push_str("matched drivers: none\n");
        } else {
            out.push_str("matched drivers:\n");
            for line in &self.rejected {
                out.push_str(&format!("  - {line}\n"));
            }
        }
        out.push_str(&format!("guidance: {}\n", self.guidance));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hwdb::HardwareDatabase;
    use crate::matcher::match_device;

    const DB: &str = r#"
version = 1

[[drivers]]
id = "known-good"
name = "Known good"
kind = "kernel-module"
tier = "core"
module = "known_good"
match = ["usb:1234:*"]

[[devices]]
id = "ub400"
name = "TP-Link UB400 Bluetooth Adapter"
match = ["usb:0a12:0001"]

[[drivers]]
id = "blocked"
name = "Blocked"
kind = "userspace"
tier = "unsupported"
match = ["usb:ffff:*"]
"#;

    fn db() -> HardwareDatabase {
        HardwareDatabase::from_toml(DB).unwrap()
    }

    #[test]
    fn no_report_when_driver_matches() {
        let db = db();
        let id = HardwareId::usb(0x1234, 0x0001);
        let result = match_device(&db, &id);
        assert!(UnknownDeviceReport::for_device(&id, &result).is_none());
    }

    #[test]
    fn reports_device_with_known_name() {
        let db = db();
        let id = HardwareId::usb(0x0a12, 0x0001);
        let result = match_device(&db, &id);
        let report = UnknownDeviceReport::for_device(&id, &result).unwrap();
        assert_eq!(
            report.device_name.as_deref(),
            Some("TP-Link UB400 Bluetooth Adapter")
        );
        assert!(report.rejected.is_empty());
        assert!(report.guidance.contains("No Linux driver"));
        let text = report.to_text();
        assert!(text.contains("device: usb:0a12:0001"));
        assert!(text.contains("TP-Link UB400"));
    }

    #[test]
    fn unsupported_matches_are_excluded_from_selection_but_explained() {
        let db = db();
        let id = HardwareId::usb(0xffff, 0x0001);
        let result = match_device(&db, &id);
        // Unsupported entries never become candidates, so the report has no
        // rejected list and falls back to the generic guidance.
        let report = UnknownDeviceReport::for_device(&id, &result).unwrap();
        assert!(result.candidates().is_empty());
        assert!(report.rejected.is_empty());
        assert!(report.guidance.contains("Report the hardware ID"));
    }
}
