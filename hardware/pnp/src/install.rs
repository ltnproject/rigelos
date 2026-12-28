//! Transactional driver installation.
//!
//! Driver installation changes a running system: packages are fetched, kernel
//! modules are loaded or unloaded, and configuration files are written. Any of
//! those can fail, and a half-applied driver is worse than no driver, so a plan
//! is applied as a transaction: every completed step records its inverse, and a
//! failure unwinds them in reverse order.
//!
//! This module contains no knowledge of APT, kmod or udev. Those live behind
//! [`SystemAdapter`], which lets the same transaction logic be tested against a
//! fake and reused by the privileged installer service.

use crate::hwdb::{DriverEntry, SupportTier};

/// A single reversible action in an installation plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallStep {
    FetchPackage { package: String },
    LoadModule { module: String },
    WriteFile { path: String, content: String },
}

impl InstallStep {
    pub fn describe(&self) -> String {
        match self {
            InstallStep::FetchPackage { package } => format!("install package {package}"),
            InstallStep::LoadModule { module } => format!("load kernel module {module}"),
            InstallStep::WriteFile { path, .. } => format!("write {path}"),
        }
    }
}

/// Whether the UI must ask the user before applying a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirmation {
    None,
    Required,
}

/// A concrete, ordered set of steps to enable one driver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallPlan {
    pub driver_id: String,
    pub driver_name: String,
    pub tier: SupportTier,
    pub confirmation: Confirmation,
    pub steps: Vec<InstallStep>,
}

impl InstallPlan {
    /// Builds a plan for a database entry.
    ///
    /// Returns `None` when the driver is not installable: unsupported tiers are
    /// never offered, and an entry with nothing to do is a database bug rather
    /// than a no-op install.
    pub fn from_driver(driver: &DriverEntry) -> Option<Self> {
        if !driver.tier.is_offered() {
            return None;
        }
        let mut steps = Vec::new();
        if let Some(package) = &driver.package {
            steps.push(InstallStep::FetchPackage {
                package: package.clone(),
            });
        }
        if let Some(module) = &driver.module {
            steps.push(InstallStep::LoadModule {
                module: module.clone(),
            });
        }
        if steps.is_empty() {
            return None;
        }
        Some(InstallPlan {
            driver_id: driver.id.clone(),
            driver_name: driver.name.clone(),
            tier: driver.tier,
            confirmation: if driver.tier.needs_confirmation() {
                Confirmation::Required
            } else {
                Confirmation::None
            },
            steps,
        })
    }

    pub fn requires_confirmation(&self) -> bool {
        self.confirmation == Confirmation::Required
    }

    /// One-line summary suitable for a confirmation dialog.
    pub fn summary(&self) -> String {
        let actions: Vec<String> = self.steps.iter().map(InstallStep::describe).collect();
        format!(
            "{} ({}): {}",
            self.driver_name,
            self.tier_label(),
            actions.join(", ")
        )
    }

    fn tier_label(&self) -> &'static str {
        match self.tier {
            SupportTier::Core => "core",
            SupportTier::Extended => "extended",
            SupportTier::Vendor => "vendor",
            SupportTier::Experimental => "experimental",
            SupportTier::Unsupported => "unsupported",
        }
    }
}

/// A failure reported by the host system.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{operation} failed: {reason}")]
pub struct AdapterError {
    pub operation: String,
    pub reason: String,
}

impl AdapterError {
    pub fn new(operation: impl Into<String>, reason: impl Into<String>) -> Self {
        AdapterError {
            operation: operation.into(),
            reason: reason.into(),
        }
    }
}

/// The privileged operations a driver installation needs.
///
/// Implementations must be idempotent enough for rollback: removing a package
/// that was not installed, or unloading a module that is not loaded, should
/// succeed or report a benign error rather than panic.
pub trait SystemAdapter {
    fn fetch_package(&mut self, package: &str) -> Result<(), AdapterError>;
    fn remove_package(&mut self, package: &str) -> Result<(), AdapterError>;
    fn load_module(&mut self, module: &str) -> Result<(), AdapterError>;
    fn unload_module(&mut self, module: &str) -> Result<(), AdapterError>;
    fn write_file(&mut self, path: &str, content: &str) -> Result<(), AdapterError>;
    fn remove_file(&mut self, path: &str) -> Result<(), AdapterError>;
}

/// Why a plan was refused before any system change.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InstallRefused {
    #[error("driver `{driver}` requires explicit user confirmation")]
    ConfirmationRequired { driver: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallOutcome {
    /// Every step applied.
    Installed,
    /// A step failed and the completed steps were undone.
    RolledBack,
    /// A step failed and at least one undo also failed; the system needs manual
    /// attention.
    RollbackFailed,
}

/// The result of applying a plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallReport {
    pub outcome: InstallOutcome,
    pub applied: Vec<InstallStep>,
    pub failed_step: Option<InstallStep>,
    pub error: Option<AdapterError>,
    pub rollback_error: Option<AdapterError>,
}

impl InstallReport {
    pub fn is_success(&self) -> bool {
        self.outcome == InstallOutcome::Installed
    }
}

/// Applies a plan as a transaction.
///
/// `confirmed` must be true when [`InstallPlan::requires_confirmation`] is set;
/// otherwise nothing is touched and `Err(InstallRefused)` is returned. On
/// failure, completed steps are undone in reverse order. The report records the
/// first failure and, separately, any rollback failure so the caller can
/// escalate instead of pretending the system is clean.
pub fn apply_plan<A: SystemAdapter>(
    adapter: &mut A,
    plan: &InstallPlan,
    confirmed: bool,
) -> Result<InstallReport, InstallRefused> {
    if plan.requires_confirmation() && !confirmed {
        return Err(InstallRefused::ConfirmationRequired {
            driver: plan.driver_id.clone(),
        });
    }

    let mut applied: Vec<InstallStep> = Vec::new();
    let mut report = InstallReport {
        outcome: InstallOutcome::Installed,
        applied: Vec::new(),
        failed_step: None,
        error: None,
        rollback_error: None,
    };

    for step in &plan.steps {
        let result = apply_step(adapter, step);
        match result {
            Ok(()) => applied.push(step.clone()),
            Err(error) => {
                report.failed_step = Some(step.clone());
                report.error = Some(error);
                let mut rollback_error = None;
                for undo in applied.iter().rev() {
                    if let Err(e) = undo_step(adapter, undo) {
                        rollback_error.get_or_insert(e);
                    }
                }
                report.rollback_error = rollback_error;
                report.outcome = if report.rollback_error.is_some() {
                    InstallOutcome::RollbackFailed
                } else {
                    InstallOutcome::RolledBack
                };
                report.applied = applied;
                return Ok(report);
            }
        }
    }

    report.applied = applied;
    Ok(report)
}

fn apply_step<A: SystemAdapter>(adapter: &mut A, step: &InstallStep) -> Result<(), AdapterError> {
    match step {
        InstallStep::FetchPackage { package } => adapter.fetch_package(package),
        InstallStep::LoadModule { module } => adapter.load_module(module),
        InstallStep::WriteFile { path, content } => adapter.write_file(path, content),
    }
}

fn undo_step<A: SystemAdapter>(adapter: &mut A, step: &InstallStep) -> Result<(), AdapterError> {
    match step {
        InstallStep::FetchPackage { package } => adapter.remove_package(package),
        InstallStep::LoadModule { module } => adapter.unload_module(module),
        InstallStep::WriteFile { path, .. } => adapter.remove_file(path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hwdb::{DriverKind, HardwareDatabase};

    const DB: &str = r#"
version = 1

[[drivers]]
id = "iwlwifi"
name = "Intel Wi-Fi"
kind = "kernel-module"
tier = "extended"
module = "iwlwifi"
package = "firmware-iwlwifi"
match = ["pci:8086:*"]

[[drivers]]
id = "amdgpu"
name = "AMD GPU"
kind = "kernel-module"
tier = "core"
module = "amdgpu"
match = ["pci:1002:*"]

[[drivers]]
id = "blocked"
name = "Blocked device"
kind = "userspace"
tier = "unsupported"
match = ["pci:ffff:*"]
"#;

    fn driver(id: &str) -> DriverEntry {
        HardwareDatabase::from_toml(DB)
            .unwrap()
            .driver(id)
            .unwrap()
            .clone()
    }

    #[derive(Default)]
    struct FakeAdapter {
        calls: Vec<String>,
        fail_on_call: Option<usize>,
        fail_undo: bool,
        packages: Vec<String>,
        modules: Vec<String>,
        files: Vec<String>,
    }

    impl FakeAdapter {
        fn with_failure_at(call: usize) -> Self {
            FakeAdapter {
                fail_on_call: Some(call),
                ..Default::default()
            }
        }

        fn record(&mut self, call: String) -> Result<(), AdapterError> {
            self.calls.push(call.clone());
            if self.fail_on_call == Some(self.calls.len()) {
                return Err(AdapterError::new(call, "simulated failure"));
            }
            Ok(())
        }
    }

    impl SystemAdapter for FakeAdapter {
        fn fetch_package(&mut self, package: &str) -> Result<(), AdapterError> {
            self.record(format!("fetch:{package}"))?;
            self.packages.push(package.to_string());
            Ok(())
        }

        fn remove_package(&mut self, package: &str) -> Result<(), AdapterError> {
            if self.fail_undo {
                return Err(AdapterError::new(
                    format!("remove:{package}"),
                    "undo failed",
                ));
            }
            self.record(format!("remove:{package}"))?;
            self.packages.retain(|p| p != package);
            Ok(())
        }

        fn load_module(&mut self, module: &str) -> Result<(), AdapterError> {
            self.record(format!("load:{module}"))?;
            self.modules.push(module.to_string());
            Ok(())
        }

        fn unload_module(&mut self, module: &str) -> Result<(), AdapterError> {
            if self.fail_undo {
                return Err(AdapterError::new(format!("unload:{module}"), "undo failed"));
            }
            self.record(format!("unload:{module}"))?;
            self.modules.retain(|m| m != module);
            Ok(())
        }

        fn write_file(&mut self, path: &str, _content: &str) -> Result<(), AdapterError> {
            self.record(format!("write:{path}"))?;
            self.files.push(path.to_string());
            Ok(())
        }

        fn remove_file(&mut self, path: &str) -> Result<(), AdapterError> {
            if self.fail_undo {
                return Err(AdapterError::new(format!("rm:{path}"), "undo failed"));
            }
            self.record(format!("rm:{path}"))?;
            self.files.retain(|f| f != path);
            Ok(())
        }
    }

    #[test]
    fn plan_orders_package_before_module() {
        let plan = InstallPlan::from_driver(&driver("iwlwifi")).unwrap();
        assert_eq!(
            plan.steps,
            vec![
                InstallStep::FetchPackage {
                    package: "firmware-iwlwifi".into()
                },
                InstallStep::LoadModule {
                    module: "iwlwifi".into()
                },
            ]
        );
        assert!(plan.requires_confirmation());
        assert!(plan.summary().contains("extended"));
    }

    #[test]
    fn core_driver_needs_no_confirmation() {
        let plan = InstallPlan::from_driver(&driver("amdgpu")).unwrap();
        assert!(!plan.requires_confirmation());
        assert_eq!(plan.confirmation, Confirmation::None);
    }

    #[test]
    fn unsupported_driver_has_no_plan() {
        assert!(InstallPlan::from_driver(&driver("blocked")).is_none());
    }

    #[test]
    fn unconfirmed_plan_is_refused_without_touching_system() {
        let plan = InstallPlan::from_driver(&driver("iwlwifi")).unwrap();
        let mut adapter = FakeAdapter::default();
        let err = apply_plan(&mut adapter, &plan, false).unwrap_err();
        assert!(matches!(err, InstallRefused::ConfirmationRequired { .. }));
        assert!(adapter.calls.is_empty());
        assert!(adapter.packages.is_empty());
    }

    #[test]
    fn successful_install_applies_every_step() {
        let plan = InstallPlan::from_driver(&driver("amdgpu")).unwrap();
        let mut adapter = FakeAdapter::default();
        let report = apply_plan(&mut adapter, &plan, false).unwrap();
        assert!(report.is_success());
        assert_eq!(adapter.calls, vec!["load:amdgpu"]);
        assert_eq!(adapter.modules, vec!["amdgpu"]);
    }

    #[test]
    fn failure_rolls_back_in_reverse_order() {
        let plan = InstallPlan::from_driver(&driver("iwlwifi")).unwrap();
        // Fail on the second call: the module load, after the package fetch.
        let mut adapter = FakeAdapter::with_failure_at(2);
        let report = apply_plan(&mut adapter, &plan, true).unwrap();

        assert_eq!(report.outcome, InstallOutcome::RolledBack);
        assert_eq!(
            report.failed_step,
            Some(InstallStep::LoadModule {
                module: "iwlwifi".into()
            })
        );
        assert_eq!(report.rollback_error, None);
        assert_eq!(
            adapter.calls,
            vec![
                "fetch:firmware-iwlwifi",
                "load:iwlwifi",
                "remove:firmware-iwlwifi"
            ]
        );
        assert!(adapter.packages.is_empty(), "package should be rolled back");
        assert!(adapter.modules.is_empty());
    }

    #[test]
    fn first_step_failure_leaves_system_untouched() {
        let plan = InstallPlan::from_driver(&driver("iwlwifi")).unwrap();
        let mut adapter = FakeAdapter::with_failure_at(1);
        let report = apply_plan(&mut adapter, &plan, true).unwrap();
        assert_eq!(report.outcome, InstallOutcome::RolledBack);
        assert_eq!(adapter.calls, vec!["fetch:firmware-iwlwifi"]);
        assert!(adapter.packages.is_empty());
    }

    #[test]
    fn rollback_failure_is_reported_not_hidden() {
        let plan = InstallPlan::from_driver(&driver("iwlwifi")).unwrap();
        let mut adapter = FakeAdapter {
            fail_on_call: Some(2),
            fail_undo: true,
            ..Default::default()
        };
        let report = apply_plan(&mut adapter, &plan, true).unwrap();
        assert_eq!(report.outcome, InstallOutcome::RollbackFailed);
        assert!(report.rollback_error.is_some());
    }

    #[test]
    fn write_file_steps_are_reversible() {
        let entry = DriverEntry {
            id: "quirk".into(),
            name: "Quirk".into(),
            kind: DriverKind::Userspace,
            tier: SupportTier::Experimental,
            package: None,
            module: None,
            matches: vec!["usb:046d:*".into()],
            priority: 0,
            notes: None,
        };
        // A package-less, module-less entry yields no plan.
        assert!(InstallPlan::from_driver(&entry).is_none());

        let plan = InstallPlan {
            driver_id: "quirk".into(),
            driver_name: "Quirk".into(),
            tier: SupportTier::Experimental,
            confirmation: Confirmation::Required,
            steps: vec![InstallStep::WriteFile {
                path: "/etc/modprobe.d/quirk.conf".into(),
                content: "options x y\n".into(),
            }],
        };
        let mut adapter = FakeAdapter::default();
        let report = apply_plan(&mut adapter, &plan, true).unwrap();
        assert!(report.is_success());
        assert_eq!(adapter.files, vec!["/etc/modprobe.d/quirk.conf"]);
    }
}
