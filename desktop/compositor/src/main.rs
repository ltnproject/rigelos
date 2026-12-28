use std::process::ExitCode;

use rigel_compositor::{probe, ProbeEnvironment};

/// Exit codes are stable so the installer and session supervisor can branch on
/// them: 0 ready, 2 hardware not suitable, 3 backend not implemented.
const EXIT_NOT_READY: u8 = 2;
const EXIT_NOT_IMPLEMENTED: u8 = 3;

fn main() -> ExitCode {
    let arg = std::env::args().nth(1);
    match arg.as_deref() {
        Some("probe") | Some("--probe") => run_probe(),
        Some("--help" | "-h") => {
            print_help();
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("rigel-compositor: unknown argument `{other}`");
            print_help();
            ExitCode::from(EXIT_NOT_READY)
        }
        None => run(),
    }
}

fn run_probe() -> ExitCode {
    let report = probe(&ProbeEnvironment::current());
    for line in report.to_lines() {
        println!("{line}");
    }
    if report.is_ready() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(EXIT_NOT_READY)
    }
}

fn run() -> ExitCode {
    eprintln!(
        "rigel-compositor: the Wayland and DRM backend is not implemented yet.\n\
         \n\
         The window, workspace, snapping and animation model is complete and\n\
         tested in the rigel-wm-core crate; what remains is the Smithay backend\n\
         that turns input and client surfaces into calls on that model.\n\
         \n\
         Run `rigel-compositor probe` to check whether this machine could host\n\
         the compositor. See docs/roadmap.md phase 2."
    );
    ExitCode::from(EXIT_NOT_IMPLEMENTED)
}

fn print_help() {
    println!(
        "rigel-compositor {version}\n\
         \n\
         usage:\n\
           rigel-compositor probe    check GPU, input and session readiness\n\
           rigel-compositor          start the session (backend not implemented)\n\
         \n\
         See docs/architecture.md and docs/roadmap.md.",
        version = env!("CARGO_PKG_VERSION")
    );
}
