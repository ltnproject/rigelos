//! `rigel` — command-line tools for RigelOS.
//!
//! Two jobs: build and inspect `.rpk` packages, and query the shipped hardware
//! database. Both are thin front ends over `rigel-sdk` and `rigel-pnp` so the
//! behaviour matches the libraries exactly, including their validation.
//!
//! Exit codes: 0 success, 1 the operation ran but the input was invalid or a
//! verification failed, 2 the command line was wrong.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rigel_pnp::{match_device, HardwareDatabase, HardwareId};
use rigel_sdk::{PackageArchive, PackageBuilder, PublicKey, SecretKey};

const USAGE: &str = "\
rigel 0.1 — RigelOS command-line tools

Usage:
  rigel pkg build <dir> [--output <file>] [--key <64-hex>] [--level <1-19>] [--epoch <seconds>]
  rigel pkg inspect <file.rpk> [--key <64-hex>] [--list]
  rigel hwdb validate <file.toml>
  rigel hwdb match <file.toml> <hardware-id>
  rigel hwdb show <file.toml>
  rigel version

Options:
  --key     signing seed (build) or public key (inspect), as 64 hex characters
  --level   zstd compression level, clamped by the SDK to 1..=19
  --epoch   SOURCE_DATE_EPOCH for reproducible archives
  --list    list every file entry when inspecting
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rigel: {error}");
            if error.code == 2 {
                eprintln!("\n{USAGE}");
            }
            ExitCode::from(error.code)
        }
    }
}

#[derive(Debug)]
struct Failure {
    message: String,
    code: u8,
}

impl Failure {
    fn failed(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: 1,
        }
    }

    fn usage(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: 2,
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

fn run(args: &[String]) -> Result<(), Failure> {
    let Some(command) = args.first().map(String::as_str) else {
        return Err(Failure::usage("no command given"));
    };
    let rest = &args[1..];
    match command {
        "pkg" => pkg(rest),
        "hwdb" => hwdb(rest),
        "version" | "--version" | "-V" => {
            println!("rigel {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "help" | "--help" | "-h" => {
            print!("{USAGE}");
            Ok(())
        }
        other => Err(Failure::usage(format!("unknown command `{other}`"))),
    }
}

// --- package commands -----------------------------------------------------

fn pkg(args: &[String]) -> Result<(), Failure> {
    let Some(sub) = args.first().map(String::as_str) else {
        return Err(Failure::usage("`pkg` needs a subcommand: build or inspect"));
    };
    let rest = &args[1..];
    match sub {
        "build" => pkg_build(rest),
        "inspect" => pkg_inspect(rest),
        other => Err(Failure::usage(format!(
            "unknown `pkg` subcommand `{other}`"
        ))),
    }
}

fn take_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, Failure> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| Failure::usage(format!("{flag} needs a value")))
}

fn pkg_build(args: &[String]) -> Result<(), Failure> {
    let mut root: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut key: Option<[u8; 32]> = None;
    let mut level: Option<i32> = None;
    let mut epoch: Option<u64> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--output" | "-o" => {
                output = Some(PathBuf::from(take_value(args, &mut i, "--output")?))
            }
            "--key" => key = Some(parse_secret_key(&take_value(args, &mut i, "--key")?)?),
            "--level" => {
                let value = take_value(args, &mut i, "--level")?;
                let parsed: i32 = value.parse().map_err(|_| {
                    Failure::usage(format!("--level must be a number, got `{value}`"))
                })?;
                level = Some(parsed);
            }
            "--epoch" => {
                let value = take_value(args, &mut i, "--epoch")?;
                let parsed: u64 = value.parse().map_err(|_| {
                    Failure::usage(format!("--epoch must be seconds, got `{value}`"))
                })?;
                epoch = Some(parsed);
            }
            other if other.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{other}`")))
            }
            path => {
                if root.is_some() {
                    return Err(Failure::usage("`pkg build` takes one directory"));
                }
                root = Some(PathBuf::from(path));
            }
        }
        i += 1;
    }

    let root = root.ok_or_else(|| Failure::usage("`pkg build` needs a directory"))?;
    let mut builder = PackageBuilder::new(&root);
    if let Some(level) = level {
        builder = builder.compression_level(level);
    }
    if let Some(epoch) = epoch {
        builder = builder.source_date_epoch(epoch);
    }
    if let Some(key) = key {
        builder = builder.signing_key(SecretKey::from_bytes(&key));
    }

    let built = builder
        .build()
        .map_err(|e| Failure::failed(e.to_string()))?;
    let manifest = built.manifest();
    let name = format!("{}-{}.rpk", manifest.package.id, manifest.package.version);
    let target = output.unwrap_or_else(|| root.join(name));
    built
        .write_to(&target)
        .map_err(|e| Failure::failed(e.to_string()))?;

    println!("built {}", target.display());
    println!(
        "  package    {} {}",
        manifest.package.id, manifest.package.version
    );
    println!("  bytes      {}", built.bytes().len());
    println!(
        "  signature  {}",
        if built.is_signed() {
            "present"
        } else {
            "absent"
        }
    );
    println!("  digest     {}", hex::encode(built.manifest_sha256()));
    Ok(())
}

fn pkg_inspect(args: &[String]) -> Result<(), Failure> {
    let mut file: Option<PathBuf> = None;
    let mut key: Option<PublicKey> = None;
    let mut list = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--key" => key = Some(parse_public_key(&take_value(args, &mut i, "--key")?)?),
            "--list" => list = true,
            other if other.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{other}`")))
            }
            path => {
                if file.is_some() {
                    return Err(Failure::usage("`pkg inspect` takes one file"));
                }
                file = Some(PathBuf::from(path));
            }
        }
        i += 1;
    }

    let file = file.ok_or_else(|| Failure::usage("`pkg inspect` needs a file"))?;
    let bytes = read_file(&file)?;
    let archive = PackageArchive::open(&bytes).map_err(|e| Failure::failed(e.to_string()))?;
    archive
        .verify_integrity()
        .map_err(|e| Failure::failed(format!("integrity check failed: {e}")))?;

    let manifest = archive.manifest();
    let runtime = manifest.package.runtime;
    println!(
        "package     {} {}",
        manifest.package.id, manifest.package.version
    );
    println!("name        {}", manifest.package.name);
    println!("kind        {}", manifest.package.kind.as_str());
    println!("runtime     {runtime:?}");
    println!("arch        {}", manifest.package.architecture.as_str());
    println!("entrypoint  {}", manifest.package.entrypoint);
    if let Some(description) = &manifest.package.description {
        println!("description {description}");
    }
    println!("files       {}", archive.files().len());
    println!("integrity   ok");

    match (archive.signature(), key) {
        (Some(_), Some(key)) => {
            archive
                .verify_signature(&key)
                .map_err(|e| Failure::failed(format!("signature check failed: {e}")))?;
            println!("signature   valid for the supplied key");
        }
        (Some(_), None) => {
            println!("signature   present, not verified (no --key given)");
        }
        (None, Some(_)) => {
            return Err(Failure::failed(
                "a public key was supplied but the package is unsigned",
            ));
        }
        (None, None) => println!("signature   absent"),
    }

    if list {
        println!("\nentries");
        for (path, entry) in archive.files() {
            println!(
                "  {:<9}  {:<40}  {}",
                format!("{:?}", entry.kind).to_lowercase(),
                entry.sha256,
                path
            );
        }
    }
    Ok(())
}

// --- hardware commands ----------------------------------------------------

fn hwdb(args: &[String]) -> Result<(), Failure> {
    let Some(sub) = args.first().map(String::as_str) else {
        return Err(Failure::usage(
            "`hwdb` needs a subcommand: validate, match or show",
        ));
    };
    let rest = &args[1..];
    match sub {
        "validate" => hwdb_validate(rest),
        "match" => hwdb_match(rest),
        "show" => hwdb_show(rest),
        other => Err(Failure::usage(format!(
            "unknown `hwdb` subcommand `{other}`"
        ))),
    }
}

fn load_db(path: &Path) -> Result<HardwareDatabase, Failure> {
    let text = fs::read_to_string(path)
        .map_err(|e| Failure::failed(format!("could not read {}: {e}", path.display())))?;
    HardwareDatabase::from_toml(&text)
        .map_err(|e| Failure::failed(format!("{} is not a valid database: {e}", path.display())))
}

fn hwdb_validate(args: &[String]) -> Result<(), Failure> {
    let path = single_path(args, "`hwdb validate` needs a file")?;
    let db = load_db(&path)?;
    println!("{} is valid", path.display());
    println!("  version  {}", db.version);
    println!("  drivers  {}", db.drivers.len());
    println!("  devices  {}", db.devices.len());
    Ok(())
}

fn hwdb_show(args: &[String]) -> Result<(), Failure> {
    let path = single_path(args, "`hwdb show` needs a file")?;
    let db = load_db(&path)?;
    println!("drivers");
    for driver in &db.drivers {
        println!(
            "  {:<24} {:<14} {:<9} {}",
            driver.id,
            format!("{:?}", driver.kind).to_lowercase(),
            format!("{:?}", driver.tier).to_lowercase(),
            driver.matches.join(" ")
        );
    }
    println!("devices");
    for device in &db.devices {
        println!("  {:<24} {}", device.id, device.name);
    }
    Ok(())
}

fn hwdb_match(args: &[String]) -> Result<(), Failure> {
    if args.len() != 2 {
        return Err(Failure::usage(
            "`hwdb match` needs a database file and a hardware id",
        ));
    }
    let db = load_db(Path::new(&args[0]))?;
    let id: HardwareId = args[1]
        .parse()
        .map_err(|e| Failure::failed(format!("`{}` is not a hardware id: {e}", args[1])))?;

    let result = match_device(&db, &id);
    println!("{}", result.id().canonical());
    match result.device_name() {
        Some(name) => println!("  device      {name}"),
        None => println!("  device      unrecognised device name"),
    }

    if result.candidates().is_empty() {
        println!("  drivers     none");
    } else {
        println!("  drivers");
        for candidate in result.candidates() {
            let driver = candidate.driver;
            let payload = driver
                .module
                .as_deref()
                .or(driver.package.as_deref())
                .unwrap_or("-");
            println!(
                "    {:<22} {:<12} score {:>4}  {}",
                driver.id,
                format!("{:?}", driver.tier).to_lowercase(),
                candidate.score,
                payload
            );
        }
    }

    if result.has_conflict() {
        println!("  conflict    yes — the database is ambiguous here and the UI must ask");
    }
    if !result.is_known() {
        println!("  known       no — this device would be reported as unknown");
    }
    Ok(())
}

// --- helpers --------------------------------------------------------------

fn single_path(args: &[String], missing: &str) -> Result<PathBuf, Failure> {
    match args {
        [path] if !path.starts_with('-') => Ok(PathBuf::from(path)),
        [] => Err(Failure::usage(missing)),
        _ => Err(Failure::usage("expected exactly one file path")),
    }
}

fn read_file(path: &Path) -> Result<Vec<u8>, Failure> {
    fs::read(path).map_err(|e| Failure::failed(format!("could not read {}: {e}", path.display())))
}

fn parse_secret_key(text: &str) -> Result<[u8; 32], Failure> {
    let bytes = hex::decode(text)
        .map_err(|_| Failure::usage("--key must be hexadecimal, 64 characters"))?;
    <[u8; 32]>::try_from(bytes.as_slice())
        .map_err(|_| Failure::usage("--key must be exactly 32 bytes (64 hex characters)"))
}

fn parse_public_key(text: &str) -> Result<PublicKey, Failure> {
    let bytes = hex::decode(text)
        .map_err(|_| Failure::usage("--key must be hexadecimal, 64 characters"))?;
    let array = <[u8; 32]>::try_from(bytes.as_slice())
        .map_err(|_| Failure::usage("--key must be a 32-byte public key (64 hex characters)"))?;
    PublicKey::from_bytes(&array).map_err(|_| Failure::usage("--key is not a valid public key"))
}
