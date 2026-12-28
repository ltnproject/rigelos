use crate::hwdb::HardwareDatabase;
use crate::hwid::{pattern_matches, HardwareId};

/// One database entry that matched a device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate<'a> {
    pub driver: &'a crate::hwdb::DriverEntry,
    pub pattern: &'a str,
    /// Higher is better. Combines the entry's priority with pattern specificity.
    pub score: i32,
}

/// The outcome of matching one device against the hardware database.
#[derive(Debug, Clone)]
pub struct MatchResult<'a> {
    id: HardwareId,
    device_name: Option<&'a str>,
    candidates: Vec<Candidate<'a>>,
    conflict: bool,
}

impl<'a> MatchResult<'a> {
    pub fn id(&self) -> &HardwareId {
        &self.id
    }

    pub fn device_name(&self) -> Option<&'a str> {
        self.device_name
    }

    pub fn candidates(&self) -> &[Candidate<'a>] {
        &self.candidates
    }

    /// The highest-ranked usable driver.
    pub fn best(&self) -> Option<&'a crate::hwdb::DriverEntry> {
        self.candidates.first().map(|c| c.driver)
    }

    /// True when the two best candidates score identically but are different
    /// drivers: the database is ambiguous and the UI must ask rather than pick.
    pub fn has_conflict(&self) -> bool {
        self.conflict
    }

    pub fn is_known(&self) -> bool {
        !self.candidates.is_empty() || self.device_name.is_some()
    }
}

/// Matches a device against the database.
///
/// Entries with [`crate::hwdb::SupportTier::Unsupported`] are excluded: they are recorded so
/// diagnostics can explain why a device is not supported, not so it can be
/// installed. Rank is by `priority * 10 + specificity`, where specificity is the
/// number of literal characters in the pattern; a tie between different drivers
/// is reported as a conflict instead of resolved arbitrarily.
pub fn match_device<'a>(db: &'a HardwareDatabase, id: &HardwareId) -> MatchResult<'a> {
    let mut candidates: Vec<Candidate<'a>> = Vec::new();

    for driver in &db.drivers {
        if !driver.tier.is_offered() {
            continue;
        }
        let mut best_pattern: Option<(&str, i32)> = None;
        for pattern in &driver.matches {
            if pattern_matches(pattern, id.canonical()) {
                let specificity = pattern.chars().filter(|c| *c != '*' && *c != '?').count() as i32;
                let score = driver
                    .priority
                    .saturating_mul(10)
                    .saturating_add(specificity);
                if best_pattern.map_or(true, |(_, s)| score > s) {
                    best_pattern = Some((pattern.as_str(), score));
                }
            }
        }
        if let Some((pattern, score)) = best_pattern {
            candidates.push(Candidate {
                driver,
                pattern,
                score,
            });
        }
    }

    candidates.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.driver.id.cmp(&b.driver.id))
    });

    let conflict = match candidates.as_slice() {
        [first, second, ..] => first.score == second.score && first.driver.id != second.driver.id,
        _ => false,
    };

    MatchResult {
        id: id.clone(),
        device_name: db.device_name(id),
        candidates,
        conflict,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hwdb::HardwareDatabase;

    const DB: &str = r#"
version = 1

[[drivers]]
id = "amdgpu"
name = "AMD GPU"
kind = "kernel-module"
tier = "core"
module = "amdgpu"
match = ["pci:1002:*"]

[[drivers]]
id = "radeon-specific"
name = "Radeon specific quirk"
kind = "kernel-module"
tier = "experimental"
module = "radeon"
priority = 1
match = ["pci:1002:73bf"]

[[drivers]]
id = "generic-pci"
name = "Generic PCI fallback"
kind = "userspace"
tier = "extended"
package = "rigel-device-tools"
priority = -5
match = ["pci:*"]

[[drivers]]
id = "evil-generic"
name = "Equally ranked fallback"
kind = "userspace"
tier = "extended"
package = "rigel-device-tools"
priority = -5
match = ["pci:*"]

[[drivers]]
id = "unsupported-thing"
name = "Not supported"
kind = "userspace"
tier = "unsupported"
match = ["pci:1002:73bf"]

[[devices]]
id = "rx6800"
name = "AMD Radeon RX 6800"
match = ["pci:1002:73bf"]
"#;

    fn db() -> HardwareDatabase {
        HardwareDatabase::from_toml(DB).unwrap()
    }

    #[test]
    fn prefers_specific_match() {
        let db = db();
        let result = match_device(&db, &HardwareId::pci(0x1002, 0x73bf));
        // The specific entry outranks the generic wildcard despite lower priority.
        assert_eq!(result.best().unwrap().id, "radeon-specific");
        assert_eq!(result.device_name(), Some("AMD Radeon RX 6800"));
        assert!(result.is_known());
    }

    #[test]
    fn wildcard_matches_other_devices() {
        let db = db();
        let result = match_device(&db, &HardwareId::pci(0x1002, 0x1234));
        let ids: Vec<&str> = result
            .candidates()
            .iter()
            .map(|c| c.driver.id.as_str())
            .collect();
        // The vendor wildcard applies; the device-specific entry does not.
        assert_eq!(ids, vec!["amdgpu", "evil-generic", "generic-pci"]);
        assert!(!result.has_conflict());
    }

    #[test]
    fn tied_candidates_are_reported_as_conflict() {
        let db = db();
        // Matches only the two equally ranked generic entries.
        let result = match_device(&db, &HardwareId::pci(0x8086, 0x1234));
        let ids: Vec<&str> = result
            .candidates()
            .iter()
            .map(|c| c.driver.id.as_str())
            .collect();
        assert_eq!(ids, vec!["evil-generic", "generic-pci"]);
        assert!(result.has_conflict());
    }

    #[test]
    fn excludes_unsupported_entries() {
        let db = db();
        let result = match_device(&db, &HardwareId::pci(0x1002, 0x73bf));
        assert!(!result
            .candidates()
            .iter()
            .any(|c| c.driver.id == "unsupported-thing"));
    }

    #[test]
    fn unknown_device_is_reported_as_known_false() {
        let db = db();
        let result = match_device(&db, &HardwareId::usb(0xdead, 0xbeef));
        assert!(!result.is_known());
        assert!(result.best().is_none());
        assert!(!result.has_conflict());
    }

    #[test]
    fn specificity_beats_priority_only_when_pattern_is_longer() {
        // generic-pci: priority -5 => -50 + 4 specificity = -46
        // amdgpu: priority 0 => 0 + 8 = 8
        let db = db();
        let result = match_device(&db, &HardwareId::pci(0x1002, 0x73bf));
        let scores: Vec<i32> = result.candidates().iter().map(|c| c.score).collect();
        assert!(
            scores[0] > scores[1],
            "scores {scores:?} should be descending"
        );
    }
}
