//! Pre-flight checks for running the Rigel compositor.
//!
//! Before the compositor tries to become a DRM master it is worth knowing
//! whether the machine has a GPU node, input devices and a session that permits
//! access. The same code runs from the installer, from the live ISO and from a
//! recovery shell, so every path is injectable and tested against fixtures.

use std::path::{Path, PathBuf};

/// Where to look and what the environment says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeEnvironment {
    /// Directory containing device nodes, normally `/dev`.
    pub dev_root: PathBuf,
    /// Value of `WAYLAND_DISPLAY`, if any.
    pub wayland_display: Option<String>,
    /// Value of `XDG_SESSION_TYPE`, if any.
    pub session_type: Option<String>,
}

impl ProbeEnvironment {
    /// Captures the live environment.
    pub fn current() -> Self {
        ProbeEnvironment {
            dev_root: PathBuf::from("/dev"),
            wayland_display: std::env::var("WAYLAND_DISPLAY").ok(),
            session_type: std::env::var("XDG_SESSION_TYPE").ok(),
        }
    }
}

/// Whether the machine looks able to run the compositor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// A GPU node and at least one input device are present.
    Ready,
    /// No DRM render or card node: no KMS output can be driven.
    NoGpu,
    /// A GPU exists but no input event nodes were found.
    NoInput,
    /// Neither, which usually means a container or an unusual chroot.
    Headless,
}

/// The result of a probe, suitable for printing or logging.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeReport {
    pub drm_nodes: Vec<String>,
    pub input_nodes: usize,
    pub wayland_display: Option<String>,
    pub session_type: Option<String>,
    pub verdict: Verdict,
}

impl ProbeReport {
    pub fn is_ready(&self) -> bool {
        self.verdict == Verdict::Ready
    }

    /// Human-readable lines, one fact per line.
    pub fn to_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push(format!(
            "drm nodes: {}",
            if self.drm_nodes.is_empty() {
                "none".to_string()
            } else {
                self.drm_nodes.join(", ")
            }
        ));
        lines.push(format!("input devices: {}", self.input_nodes));
        lines.push(format!(
            "wayland display: {}",
            self.wayland_display.as_deref().unwrap_or("unset")
        ));
        lines.push(format!(
            "session type: {}",
            self.session_type.as_deref().unwrap_or("unknown")
        ));
        lines.push(format!(
            "verdict: {}",
            match self.verdict {
                Verdict::Ready => "ready",
                Verdict::NoGpu => "no GPU node found",
                Verdict::NoInput => "no input devices found",
                Verdict::Headless => "headless environment",
            }
        ));
        lines
    }
}

/// Probes the filesystem described by `env`.
pub fn probe(env: &ProbeEnvironment) -> ProbeReport {
    let drm_nodes = list_dir(&env.dev_root.join("dri"), |name| {
        name.starts_with("card") || name.starts_with("renderD")
    });
    let input_nodes = list_dir(&env.dev_root.join("input"), |name| {
        name.starts_with("event")
    })
    .len();

    let verdict = match (drm_nodes.is_empty(), input_nodes == 0) {
        (false, false) => Verdict::Ready,
        (false, true) => Verdict::NoInput,
        (true, false) => Verdict::NoGpu,
        (true, true) => Verdict::Headless,
    };

    ProbeReport {
        drm_nodes,
        input_nodes,
        wayland_display: env.wayland_display.clone(),
        session_type: env.session_type.clone(),
        verdict,
    }
}

fn list_dir(dir: &Path, accept: impl Fn(&str) -> bool) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| accept(name))
        .collect();
    names.sort();
    names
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
            let root = std::env::temp_dir().join(format!("rigel-probe-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            Fixture { root }
        }

        fn touch(&self, rel: &str) {
            let path = self.root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"").unwrap();
        }

        fn env(&self) -> ProbeEnvironment {
            ProbeEnvironment {
                dev_root: self.root.clone(),
                wayland_display: Some("wayland-0".into()),
                session_type: Some("wayland".into()),
            }
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn ready_with_gpu_and_input() {
        let fixture = Fixture::new();
        fixture.touch("dri/card0");
        fixture.touch("dri/renderD128");
        fixture.touch("input/event0");
        fixture.touch("input/event1");
        fixture.touch("input/mice");

        let report = probe(&fixture.env());
        assert_eq!(report.verdict, Verdict::Ready);
        assert!(report.is_ready());
        assert_eq!(report.drm_nodes, vec!["card0", "renderD128"]);
        assert_eq!(report.input_nodes, 2);
    }

    #[test]
    fn missing_gpu_is_reported() {
        let fixture = Fixture::new();
        fixture.touch("input/event0");
        let report = probe(&fixture.env());
        assert_eq!(report.verdict, Verdict::NoGpu);
        assert!(!report.is_ready());
    }

    #[test]
    fn missing_input_is_reported() {
        let fixture = Fixture::new();
        fixture.touch("dri/card0");
        let report = probe(&fixture.env());
        assert_eq!(report.verdict, Verdict::NoInput);
    }

    #[test]
    fn empty_environment_is_headless() {
        let fixture = Fixture::new();
        let report = probe(&fixture.env());
        assert_eq!(report.verdict, Verdict::Headless);
        assert!(report.drm_nodes.is_empty());
        assert_eq!(report.input_nodes, 0);
    }

    #[test]
    fn irrelevant_nodes_are_ignored() {
        let fixture = Fixture::new();
        fixture.touch("dri/card0");
        fixture.touch("dri/controlD64");
        fixture.touch("input/event0");
        fixture.touch("input/js0");
        let report = probe(&fixture.env());
        assert_eq!(report.drm_nodes, vec!["card0"]);
        assert_eq!(report.input_nodes, 1);
    }

    #[test]
    fn report_lines_are_stable() {
        let fixture = Fixture::new();
        fixture.touch("dri/card0");
        fixture.touch("input/event0");
        let lines = probe(&fixture.env()).to_lines();
        assert_eq!(lines.len(), 5);
        assert!(lines[0].contains("card0"));
        assert!(lines[4].contains("ready"));
    }
}
