use std::fmt;
use std::str::FromStr;

/// A hardware bus that Rigel PnP can enumerate and match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Bus {
    Pci,
    Usb,
    Acpi,
    Platform,
}

impl Bus {
    pub fn as_str(self) -> &'static str {
        match self {
            Bus::Pci => "pci",
            Bus::Usb => "usb",
            Bus::Acpi => "acpi",
            Bus::Platform => "platform",
        }
    }
}

impl fmt::Display for Bus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid hardware id `{input}`: {reason}")]
pub struct IdError {
    pub input: String,
    pub reason: &'static str,
}

impl IdError {
    fn new(input: &str, reason: &'static str) -> Self {
        IdError {
            input: input.to_string(),
            reason,
        }
    }
}

/// A normalised hardware identifier.
///
/// Linux exposes the same device through several textual forms: sysfs
/// `modalias` files use the kernel's concatenated form
/// (`pci:v00008086d000015B8sv...`), while the hardware database uses a compact
/// canonical form (`pci:8086:15b8`). Both parse into this type, and matching
/// always runs against the canonical form so database entries are readable.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HardwareId {
    bus: Bus,
    vendor: Option<u16>,
    device: Option<u16>,
    /// PCI base class or USB interface class, when known.
    class: Option<u16>,
    canonical: String,
}

impl HardwareId {
    pub fn bus(&self) -> Bus {
        self.bus
    }

    pub fn vendor(&self) -> Option<u16> {
        self.vendor
    }

    pub fn device(&self) -> Option<u16> {
        self.device
    }

    pub fn class(&self) -> Option<u16> {
        self.class
    }

    /// The canonical, lowercase, zero-padded identifier used for matching.
    pub fn canonical(&self) -> &str {
        &self.canonical
    }

    /// Makes a PCI ID from numeric parts.
    pub fn pci(vendor: u16, device: u16) -> Self {
        let canonical = format!("pci:{vendor:04x}:{device:04x}");
        HardwareId {
            bus: Bus::Pci,
            vendor: Some(vendor),
            device: Some(device),
            class: None,
            canonical,
        }
    }

    /// Makes a USB ID from numeric parts.
    pub fn usb(vendor: u16, device: u16) -> Self {
        let canonical = format!("usb:{vendor:04x}:{device:04x}");
        HardwareId {
            bus: Bus::Usb,
            vendor: Some(vendor),
            device: Some(device),
            class: None,
            canonical,
        }
    }

    pub fn acpi(hid: &str) -> Self {
        let normalised = hid.trim().trim_end_matches(':').to_ascii_lowercase();
        HardwareId {
            bus: Bus::Acpi,
            vendor: None,
            device: None,
            class: None,
            canonical: format!("acpi:{normalised}"),
        }
    }

    /// Attaches a class code, used by class-wide database entries.
    pub fn with_class(mut self, class: u16) -> Self {
        self.class = Some(class);
        self
    }
}

impl fmt::Display for HardwareId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.canonical)
    }
}

impl FromStr for HardwareId {
    type Err = IdError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        let input = raw.trim();
        if input.is_empty() {
            return Err(IdError::new(raw, "identifier is empty"));
        }
        let lower = input.to_ascii_lowercase();

        if let Some(rest) = lower.strip_prefix("pci:") {
            return parse_pci(input, rest);
        }
        if let Some(rest) = lower.strip_prefix("usb:") {
            return parse_usb(input, rest);
        }
        if let Some(rest) = lower.strip_prefix("acpi:") {
            let hid = rest.trim_end_matches(':');
            if hid.is_empty() {
                return Err(IdError::new(raw, "ACPI identifier has no hardware ID"));
            }
            return Ok(HardwareId::acpi(hid));
        }
        if let Some(rest) = lower.strip_prefix("platform:") {
            if rest.is_empty() {
                return Err(IdError::new(raw, "platform identifier has no name"));
            }
            return Ok(HardwareId {
                bus: Bus::Platform,
                vendor: None,
                device: None,
                class: None,
                canonical: format!("platform:{rest}"),
            });
        }
        Err(IdError::new(
            raw,
            "unknown bus prefix; expected pci:, usb:, acpi: or platform:",
        ))
    }
}

fn parse_pci(input: &str, rest: &str) -> Result<HardwareId, IdError> {
    // Canonical form: "8086:15b8".
    if !rest.starts_with('v') {
        let mut parts = rest.split(':');
        let vendor = hex_part(input, parts.next(), "vendor")?;
        let device = hex_part(input, parts.next(), "device")?;
        return Ok(HardwareId::pci(vendor, device));
    }
    // Modalias form, as written by the kernel:
    // vVVVVVVVVdDDDDDDDD[svVVVVVVVV][sdDDDDDDDD][bcCC][scCC][iCC]
    let vendor =
        field_at(rest, 1, 8).ok_or_else(|| IdError::new(input, "truncated vendor field"))?;
    let device =
        field_at(rest, 10, 8).ok_or_else(|| IdError::new(input, "truncated device field"))?;

    let mut cursor = 18;
    let mut class = None;
    if rest.get(cursor..).is_some_and(|s| s.starts_with("sv")) {
        cursor += 10;
    }
    if rest.get(cursor..).is_some_and(|s| s.starts_with("sd")) {
        cursor += 10;
    }
    if rest.get(cursor..).is_some_and(|s| s.starts_with("bc")) {
        class = field_at(rest, cursor + 2, 2);
    }

    let mut id = HardwareId::pci(vendor, device);
    id.class = class;
    Ok(id)
}

fn parse_usb(input: &str, rest: &str) -> Result<HardwareId, IdError> {
    if !rest.starts_with('v') {
        let mut parts = rest.split(':');
        let vendor = hex_part(input, parts.next(), "vendor")?;
        let device = hex_part(input, parts.next(), "product")?;
        return Ok(HardwareId::usb(vendor, device));
    }
    // Modalias form: vVVVVpPPPPdDDDDdcCCdscCCdpCCicCC...
    let vendor =
        field_at(rest, 1, 4).ok_or_else(|| IdError::new(input, "truncated vendor field"))?;
    let device =
        field_at(rest, 6, 4).ok_or_else(|| IdError::new(input, "truncated product field"))?;

    let mut cursor = 15;
    let mut class = None;
    for marker in ["dc", "dsc", "dp"] {
        if rest.get(cursor..).is_some_and(|s| s.starts_with(marker)) {
            cursor += marker.len() + 2;
        }
    }
    if rest.get(cursor..).is_some_and(|s| s.starts_with("ic")) {
        class = field_at(rest, cursor + 2, 2);
    }

    let mut id = HardwareId::usb(vendor, device);
    id.class = class;
    Ok(id)
}

fn hex_part(input: &str, part: Option<&str>, label: &'static str) -> Result<u16, IdError> {
    let part = part.ok_or_else(|| {
        IdError::new(
            input,
            match label {
                "vendor" => "missing vendor id",
                _ => "missing device id",
            },
        )
    })?;
    if part.is_empty() || part.len() > 4 || !part.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(IdError::new(
            input,
            "field is not 1 to 4 hexadecimal digits",
        ));
    }
    u16::from_str_radix(part, 16).map_err(|_| IdError::new(input, "field is not valid hexadecimal"))
}

fn field_at(rest: &str, at: usize, len: usize) -> Option<u16> {
    let candidate = rest.get(at..at + len)?;
    if !candidate.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u16::from_str_radix(candidate, 16).ok()
}

/// Matches a database pattern against a canonical hardware ID.
///
/// Patterns are canonical-form strings where `*` matches any run of characters
/// and `?` matches exactly one, e.g. `pci:1002:*` for any AMD PCI function.
pub fn pattern_matches(pattern: &str, id: &str) -> bool {
    glob(pattern.as_bytes(), id.as_bytes())
}

fn glob(pattern: &[u8], text: &[u8]) -> bool {
    let (mut p, mut t) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut mark = 0usize;

    while t < text.len() {
        if p < pattern.len() && (pattern[p] == b'?' || pattern[p] == text[t]) {
            p += 1;
            t += 1;
        } else if p < pattern.len() && pattern[p] == b'*' {
            star = Some(p);
            p += 1;
            mark = t;
        } else if let Some(s) = star {
            p = s + 1;
            mark += 1;
            t = mark;
        } else {
            return false;
        }
    }
    while p < pattern.len() && pattern[p] == b'*' {
        p += 1;
    }
    p == pattern.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_canonical_pci() {
        let id: HardwareId = "pci:8086:15b8".parse().unwrap();
        assert_eq!(id.bus(), Bus::Pci);
        assert_eq!(id.vendor(), Some(0x8086));
        assert_eq!(id.device(), Some(0x15b8));
        assert_eq!(id.canonical(), "pci:8086:15b8");
    }

    #[test]
    fn normalises_short_and_uppercase_fields() {
        let a: HardwareId = "PCI:86:15B8".parse().unwrap();
        assert_eq!(a.canonical(), "pci:0086:15b8");
        assert_eq!(a, "pci:0086:15b8".parse().unwrap());
    }

    #[test]
    fn parses_pci_modalias() {
        let id: HardwareId = "pci:v000010DEd00001C03sv00001043sd00008660bc03sc00i00"
            .parse()
            .unwrap();
        assert_eq!(id.canonical(), "pci:10de:1c03");
        assert_eq!(id.class(), Some(0x03));
    }

    #[test]
    fn parses_usb_modalias() {
        let id: HardwareId = "usb:v046DpC52Bd0121dc00dsc00dp00ic03isc01ip02in00"
            .parse()
            .unwrap();
        assert_eq!(id.canonical(), "usb:046d:c52b");
        assert_eq!(id.class(), Some(0x03));
    }

    #[test]
    fn parses_canonical_usb() {
        let id: HardwareId = "usb:0a12:0001".parse().unwrap();
        assert_eq!(id.bus(), Bus::Usb);
        assert_eq!(id.vendor(), Some(0x0a12));
        assert_eq!(id.device(), Some(0x0001));
    }

    #[test]
    fn parses_acpi_with_trailing_colon() {
        let id: HardwareId = "acpi:PNP0C0A:".parse().unwrap();
        assert_eq!(id.canonical(), "acpi:pnp0c0a");
    }

    #[test]
    fn rejects_garbage() {
        for raw in [
            "",
            "8086:15b8",
            "pci:",
            "pci:zzzz:1234",
            "usb:12345:1",
            "acpi:",
            "foo:bar",
        ] {
            assert!(raw.parse::<HardwareId>().is_err(), "{raw} should fail");
        }
    }

    #[test]
    fn rejects_truncated_modalias() {
        assert!("pci:v00008086d".parse::<HardwareId>().is_err());
        assert!("usb:v046D".parse::<HardwareId>().is_err());
    }

    #[test]
    fn class_is_optional() {
        let id: HardwareId = "pci:8086:15b8".parse().unwrap();
        assert_eq!(id.class(), None);
        assert_eq!(id.with_class(0x03).class(), Some(0x03));
    }

    #[test]
    fn glob_patterns() {
        assert!(pattern_matches("pci:1002:*", "pci:1002:73bf"));
        assert!(pattern_matches("pci:*", "pci:8086:15b8"));
        assert!(!pattern_matches("pci:1002:*", "pci:8086:15b8"));
        assert!(pattern_matches("usb:046d:*", "usb:046d:c52b"));
        assert!(pattern_matches("pci:8086:15b?", "pci:8086:15b8"));
        assert!(!pattern_matches("pci:8086:15b?", "pci:8086:15b8a"));
        assert!(pattern_matches("*", "acpi:pnp0c0a"));
        assert!(!pattern_matches("pci:1002:*:x", "pci:1002:73bf"));
    }
}
