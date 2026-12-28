//! Rigel Plug and Play (RPNP).
//!
//! This crate is the policy surface of RigelOS hardware support: it turns
//! kernel-visible device identifiers into a hardware ID, matches that ID against
//! a signed hardware database, and produces a driver plan that is applied
//! transactionally with rollback.
//!
//! It deliberately does not touch the kernel itself. Enumeration reads sysfs
//! through an injectable root so the whole pipeline is testable on a fixture
//! tree; installation goes through the [`SystemAdapter`] trait so the same
//! transaction logic drives a real system and a test double.
//!
//! ```
//! use rigel_pnp::{HardwareDatabase, HardwareId, match_device};
//!
//! let db = HardwareDatabase::from_toml(r#"
//! version = 1
//!
//! [[drivers]]
//! id = "amdgpu"
//! name = "AMD GPU"
//! kind = "kernel-module"
//! tier = "core"
//! module = "amdgpu"
//! match = ["pci:1002:*"]
//! "#).unwrap();
//!
//! let id: HardwareId = "pci:v00001002d000073BF".parse().unwrap();
//! let result = match_device(&db, &id);
//! assert_eq!(result.best().unwrap().id, "amdgpu");
//! ```

pub mod diagnostics;
pub mod enumerate;
pub mod hwdb;
pub mod hwid;
pub mod install;
pub mod matcher;

pub use diagnostics::UnknownDeviceReport;
pub use enumerate::{Device, DeviceEnumerator, EnumerateError};
pub use hwdb::{DriverEntry, DriverKind, HardwareDatabase, SupportTier};
pub use hwid::{Bus, HardwareId, IdError};
pub use install::{
    apply_plan, AdapterError, Confirmation, InstallOutcome, InstallPlan, InstallReport,
    InstallStep, SystemAdapter,
};
pub use matcher::{match_device, Candidate, MatchResult};
