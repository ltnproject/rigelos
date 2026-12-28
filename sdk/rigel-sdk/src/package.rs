//! The `.rpk` package format: build, inspect, verify and extract.
//!
//! An `.rpk` is a zstd-compressed tar archive. `rigel.toml` must be the first
//! entry so a store can inspect a package without reading the payload, followed
//! by an optional detached signature, then the file index, build metadata and
//! payload.
//!
//! The builder is deterministic for a given tree, compression level and
//! `SOURCE_DATE_EPOCH`: entries are sorted, timestamps are fixed, and no
//! environment data leaks into the archive.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};
use crate::manifest::Manifest;
use crate::path::{validate_relative, validate_symlink_target};
use crate::signing::{PublicKey, SecretKey, Signature};

pub const MANIFEST_ENTRY: &str = "rigel.toml";
pub const SIGNATURE_ENTRY: &str = "signature.ed25519";
pub const FILE_INDEX_ENTRY: &str = "meta/files.json";
pub const BUILD_INFO_ENTRY: &str = "meta/build.json";

/// Directories never included in a package, matched by name at any depth.
const SKIPPED_DIRS: &[&str] = &[".git", ".hg", ".svn", "target", "node_modules"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    File,
    Symlink,
}

/// One entry in `meta/files.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    pub sha256: String,
    pub kind: FileKind,
    pub mode: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

/// Contents of `meta/files.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileIndex {
    pub manifest_sha256: String,
    pub files: BTreeMap<String, FileEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct BuildInfo {
    builder: String,
    builder_version: String,
    target: String,
    source_date_epoch: u64,
}

/// A package produced by [`PackageBuilder`].
pub struct BuiltPackage {
    bytes: Vec<u8>,
    manifest: Manifest,
    manifest_sha256: [u8; 32],
    signed: bool,
}

impl BuiltPackage {
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub fn manifest_sha256(&self) -> [u8; 32] {
        self.manifest_sha256
    }

    pub fn is_signed(&self) -> bool {
        self.signed
    }

    pub fn write_to(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        fs::write(path, &self.bytes).map_err(|e| Error::io(path, e))
    }
}

impl fmt::Debug for BuiltPackage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BuiltPackage")
            .field("id", &self.manifest.package.id)
            .field("version", &self.manifest.package.version)
            .field("len", &self.bytes.len())
            .field("signed", &self.signed)
            .finish()
    }
}

/// Builds a `.rpk` from a directory containing `rigel.toml`.
pub struct PackageBuilder {
    root: PathBuf,
    compression_level: i32,
    epoch: u64,
    signing_key: Option<SecretKey>,
}

impl PackageBuilder {
    /// Creates a builder for the application tree rooted at `root`.
    /// The manifest is read when [`PackageBuilder::build`] is called.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        PackageBuilder {
            root: root.into(),
            compression_level: 12,
            epoch: 0,
            signing_key: None,
        }
    }

    /// Signs the manifest digest with `key`.
    pub fn signing_key(mut self, key: SecretKey) -> Self {
        self.signing_key = Some(key);
        self
    }

    /// Sets the zstd compression level, clamped to 1..=19.
    pub fn compression_level(mut self, level: i32) -> Self {
        self.compression_level = level.clamp(1, 19);
        self
    }

    /// Sets the fixed modification time recorded for every entry.
    pub fn source_date_epoch(mut self, epoch: u64) -> Self {
        self.epoch = epoch;
        self
    }

    pub fn build(self) -> Result<BuiltPackage> {
        let PackageBuilder {
            root,
            compression_level,
            epoch,
            signing_key,
        } = self;
        if !root.is_dir() {
            return Err(Error::InvalidManifest(format!(
                "package root {} is not a directory",
                root.display()
            )));
        }

        let manifest_path = root.join(MANIFEST_ENTRY);
        let manifest_bytes = fs::read(&manifest_path).map_err(|e| Error::io(&manifest_path, e))?;
        let manifest_text = std::str::from_utf8(&manifest_bytes)
            .map_err(|_| Error::InvalidManifest("rigel.toml must be UTF-8".into()))?;
        let manifest = Manifest::from_toml(manifest_text)?;

        let mut discovered = Vec::new();
        discover(&root, &root, "", &mut discovered)?;
        discovered.sort_by(|a, b| a.rel.cmp(&b.rel));

        let manifest_sha256 = sha256_array(&manifest_bytes);

        let mut files: BTreeMap<String, FileEntry> = BTreeMap::new();
        for entry in &discovered {
            if entry.rel == MANIFEST_ENTRY {
                continue;
            }
            files.insert(entry.rel.clone(), entry.to_file_entry());
        }

        let entrypoint_present = discovered
            .iter()
            .any(|e| e.rel == manifest.package.entrypoint);
        if !entrypoint_present {
            return Err(Error::MissingPayload(manifest.package.entrypoint.clone()));
        }

        let index = FileIndex {
            manifest_sha256: hex::encode(manifest_sha256),
            files,
        };
        let index_json = serde_json::to_vec_pretty(&index)
            .map_err(|e| Error::Archive(format!("could not serialise file index: {e}")))?;
        let build_json = serde_json::to_vec_pretty(&BuildInfo {
            builder: "rigel-sdk".into(),
            builder_version: env!("CARGO_PKG_VERSION").into(),
            target: std::env::consts::ARCH.into(),
            source_date_epoch: epoch,
        })
        .map_err(|e| Error::Archive(format!("could not serialise build info: {e}")))?;

        let signature_bytes = signing_key
            .as_ref()
            .map(|key| key.sign(&manifest_sha256).to_bytes());

        let mut encoder = zstd::Encoder::new(Vec::new(), compression_level)
            .map_err(|e| Error::Archive(format!("zstd initialisation failed: {e}")))?;
        {
            let mut tar = tar::Builder::new(&mut encoder);
            append_file(&mut tar, MANIFEST_ENTRY, &manifest_bytes, 0o644, epoch)?;
            if let Some(sig) = &signature_bytes {
                append_file(&mut tar, SIGNATURE_ENTRY, sig, 0o644, epoch)?;
            }
            append_file(&mut tar, FILE_INDEX_ENTRY, &index_json, 0o644, epoch)?;
            append_file(&mut tar, BUILD_INFO_ENTRY, &build_json, 0o644, epoch)?;

            for entry in &discovered {
                if entry.rel == MANIFEST_ENTRY {
                    continue;
                }
                match &entry.data {
                    EntryData::File(data) => {
                        append_file(&mut tar, &entry.rel, data, entry.mode, epoch)?
                    }
                    EntryData::Symlink(target) => {
                        append_symlink(&mut tar, &entry.rel, target, epoch)?
                    }
                }
            }
            tar.finish()
                .map_err(|e| Error::Archive(format!("could not finish archive: {e}")))?;
        }
        let bytes = encoder
            .finish()
            .map_err(|e| Error::Archive(format!("could not compress package: {e}")))?;

        Ok(BuiltPackage {
            bytes,
            manifest,
            manifest_sha256,
            signed: signature_bytes.is_some(),
        })
    }
}

/// A read-only view of an `.rpk` package.
pub struct PackageArchive {
    manifest: Manifest,
    manifest_bytes: Vec<u8>,
    manifest_sha256: [u8; 32],
    index: FileIndex,
    payload: BTreeMap<String, EntryData>,
    signature: Option<Vec<u8>>,
}

impl PackageArchive {
    /// Parses and fully verifies an archive's internal consistency.
    pub fn open(bytes: &[u8]) -> Result<Self> {
        let decoder = zstd::Decoder::new(Cursor::new(bytes))
            .map_err(|e| Error::Archive(format!("not a zstd stream: {e}")))?;
        let mut archive = tar::Archive::new(decoder);

        let mut manifest_bytes: Option<Vec<u8>> = None;
        let mut index_bytes: Option<Vec<u8>> = None;
        let mut signature: Option<Vec<u8>> = None;
        let mut payload: BTreeMap<String, EntryData> = BTreeMap::new();
        let mut first = true;

        for entry in archive
            .entries()
            .map_err(|e| Error::Archive(format!("unreadable tar: {e}")))?
        {
            let mut entry = entry.map_err(|e| Error::Archive(format!("corrupt tar entry: {e}")))?;
            let path = entry
                .path()
                .map_err(|e| Error::Archive(format!("invalid entry name: {e}")))?
                .to_string_lossy()
                .into_owned();
            validate_relative(&path)?;

            if first {
                if path != MANIFEST_ENTRY {
                    return Err(Error::MissingEntry(MANIFEST_ENTRY.into()));
                }
                first = false;
            }

            let entry_type = entry.header().entry_type();
            match path.as_str() {
                MANIFEST_ENTRY => {
                    if manifest_bytes.is_some() {
                        return Err(Error::DuplicateEntry(path));
                    }
                    manifest_bytes = Some(read_all(&mut entry)?);
                }
                SIGNATURE_ENTRY => {
                    if signature.is_some() {
                        return Err(Error::DuplicateEntry(path));
                    }
                    signature = Some(read_all(&mut entry)?);
                }
                FILE_INDEX_ENTRY => {
                    if index_bytes.is_some() {
                        return Err(Error::DuplicateEntry(path));
                    }
                    index_bytes = Some(read_all(&mut entry)?);
                }
                BUILD_INFO_ENTRY => {
                    // Present for provenance; content is informational.
                    let _ = read_all(&mut entry)?;
                }
                _ => {
                    let data = match entry_type {
                        tar::EntryType::Symlink => {
                            let target = entry
                                .link_name()
                                .map_err(|e| Error::Archive(format!("bad symlink entry: {e}")))?
                                .ok_or_else(|| {
                                    Error::Archive("symlink entry without target".into())
                                })?
                                .to_string_lossy()
                                .into_owned();
                            validate_symlink_target(&path, &target)?;
                            EntryData::Symlink(target)
                        }
                        tar::EntryType::Regular | tar::EntryType::Continuous => {
                            EntryData::File(read_all(&mut entry)?)
                        }
                        other => {
                            return Err(Error::Archive(format!(
                                "unsupported entry type {other:?} for `{path}`"
                            )))
                        }
                    };
                    if payload.insert(path.clone(), data).is_some() {
                        return Err(Error::DuplicateEntry(path));
                    }
                }
            }
        }

        let manifest_bytes = manifest_bytes.ok_or(Error::MissingEntry(MANIFEST_ENTRY.into()))?;
        let index_bytes = index_bytes.ok_or(Error::MissingEntry(FILE_INDEX_ENTRY.into()))?;
        let manifest_text = std::str::from_utf8(&manifest_bytes)
            .map_err(|_| Error::InvalidManifest("rigel.toml must be UTF-8".into()))?;
        let manifest = Manifest::from_toml(manifest_text)?;
        let index: FileIndex = serde_json::from_slice(&index_bytes)
            .map_err(|e| Error::Archive(format!("invalid file index: {e}")))?;

        let manifest_sha256 = sha256_array(&manifest_bytes);
        if index.manifest_sha256 != hex::encode(manifest_sha256) {
            return Err(Error::DigestMismatch(MANIFEST_ENTRY.into()));
        }

        let archive = PackageArchive {
            manifest,
            manifest_bytes,
            manifest_sha256,
            index,
            payload,
            signature,
        };
        archive.verify_integrity()?;
        Ok(archive)
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub fn manifest_bytes(&self) -> &[u8] {
        &self.manifest_bytes
    }

    pub fn manifest_sha256(&self) -> [u8; 32] {
        self.manifest_sha256
    }

    pub fn files(&self) -> &BTreeMap<String, FileEntry> {
        &self.index.files
    }

    pub fn payload(&self, path: &str) -> Option<&[u8]> {
        match self.payload.get(path) {
            Some(EntryData::File(data)) => Some(data),
            _ => None,
        }
    }

    pub fn symlink_target(&self, path: &str) -> Option<&str> {
        match self.payload.get(path) {
            Some(EntryData::Symlink(target)) => Some(target),
            _ => None,
        }
    }

    pub fn signature(&self) -> Option<&[u8]> {
        self.signature.as_deref()
    }

    /// Verifies the detached signature over the manifest digest.
    pub fn verify_signature(&self, key: &PublicKey) -> Result<()> {
        let raw = self.signature.as_deref().ok_or(Error::BadSignature)?;
        let signature = Signature::from_slice(raw)?;
        key.verify(&self.manifest_sha256, &signature)
    }

    /// Recomputes every digest recorded in the index and compares it with the
    /// payload actually present in the archive.
    pub fn verify_integrity(&self) -> Result<()> {
        for (path, entry) in &self.index.files {
            let data = self
                .payload
                .get(path)
                .ok_or_else(|| Error::MissingPayload(path.clone()))?;
            match (data, entry.kind) {
                (EntryData::File(bytes), FileKind::File) => {
                    if sha256_hex(bytes) != entry.sha256 {
                        return Err(Error::DigestMismatch(path.clone()));
                    }
                }
                (EntryData::Symlink(target), FileKind::Symlink) => {
                    if entry.target.as_deref() != Some(target.as_str())
                        || sha256_hex(target.as_bytes()) != entry.sha256
                    {
                        return Err(Error::DigestMismatch(path.clone()));
                    }
                }
                _ => return Err(Error::DigestMismatch(path.clone())),
            }
        }
        for path in self.payload.keys() {
            if !self.index.files.contains_key(path) {
                return Err(Error::DuplicateEntry(path.clone()));
            }
        }
        Ok(())
    }

    /// Writes the package contents under `dest`, applying recorded modes.
    ///
    /// Paths are re-validated here: extraction is the last line of defence
    /// against an archive that was assembled by a different tool.
    pub fn extract_to(&self, dest: impl AsRef<Path>) -> Result<()> {
        let dest = dest.as_ref();
        for (path, entry) in &self.payload {
            validate_relative(path)?;
            let out = dest.join(path);
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
            }
            match entry {
                EntryData::File(bytes) => {
                    fs::write(&out, bytes).map_err(|e| Error::io(&out, e))?;
                    set_mode(&out, self.index.files[path].mode)?;
                }
                EntryData::Symlink(target) => {
                    validate_symlink_target(path, target)?;
                    create_symlink(target, &out)?;
                }
            }
        }
        fs::write(dest.join(MANIFEST_ENTRY), &self.manifest_bytes)
            .map_err(|e| Error::io(dest.join(MANIFEST_ENTRY), e))?;
        Ok(())
    }
}

impl fmt::Debug for PackageArchive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PackageArchive")
            .field("id", &self.manifest.package.id)
            .field("version", &self.manifest.package.version)
            .field("files", &self.index.files.len())
            .field("signed", &self.signature.is_some())
            .finish()
    }
}

#[derive(Debug, Clone)]
enum EntryData {
    File(Vec<u8>),
    Symlink(String),
}

struct Discovered {
    rel: String,
    mode: u32,
    data: EntryData,
}

impl Discovered {
    fn to_file_entry(&self) -> FileEntry {
        match &self.data {
            EntryData::File(bytes) => FileEntry {
                sha256: sha256_hex(bytes),
                kind: FileKind::File,
                mode: self.mode,
                target: None,
            },
            EntryData::Symlink(target) => FileEntry {
                sha256: sha256_hex(target.as_bytes()),
                kind: FileKind::Symlink,
                mode: self.mode,
                target: Some(target.clone()),
            },
        }
    }
}

fn discover(root: &Path, dir: &Path, prefix: &str, out: &mut Vec<Discovered>) -> Result<()> {
    let mut entries: Vec<fs::DirEntry> = fs::read_dir(dir)
        .map_err(|e| Error::io(dir, e))?
        .collect::<std::io::Result<Vec<_>>>()
        .map_err(|e| Error::io(dir, e))?;
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| Error::UnsafePath(format!("non-UTF-8 file name in {}", dir.display())))?;
        let rel = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        let path = entry.path();
        let file_type = entry.file_type().map_err(|e| Error::io(&path, e))?;

        if file_type.is_dir() {
            if SKIPPED_DIRS.contains(&name.as_str()) {
                continue;
            }
            discover(root, &path, &rel, out)?;
            continue;
        }

        let meta = fs::symlink_metadata(&path).map_err(|e| Error::io(&path, e))?;
        let mode = file_mode(&meta);

        if file_type.is_symlink() {
            let target = fs::read_link(&path).map_err(|e| Error::io(&path, e))?;
            let target = target
                .to_str()
                .ok_or_else(|| Error::UnsafePath(format!("non-UTF-8 symlink target at {rel}")))?
                .to_string();
            validate_symlink_target(&rel, &target)?;
            out.push(Discovered {
                rel,
                mode,
                data: EntryData::Symlink(target),
            });
        } else if file_type.is_file() {
            if name.ends_with(".rpk") {
                continue;
            }
            let bytes = fs::read(&path).map_err(|e| Error::io(&path, e))?;
            out.push(Discovered {
                rel,
                mode,
                data: EntryData::File(bytes),
            });
        } else {
            return Err(Error::Archive(format!(
                "unsupported file type at `{rel}` in {}",
                root.display()
            )));
        }
    }
    Ok(())
}

fn append_file<W: Write>(
    tar: &mut tar::Builder<W>,
    path: &str,
    data: &[u8],
    mode: u32,
    mtime: u64,
) -> Result<()> {
    let mut header = tar::Header::new_gnu();
    header
        .set_path(path)
        .map_err(|e| Error::Archive(format!("invalid archive path `{path}`: {e}")))?;
    header.set_size(data.len() as u64);
    header.set_mode(mode);
    header.set_mtime(mtime);
    header.set_entry_type(tar::EntryType::Regular);
    header.set_cksum();
    tar.append(&header, data)
        .map_err(|e| Error::Archive(format!("could not append `{path}`: {e}")))
}

fn append_symlink<W: Write>(
    tar: &mut tar::Builder<W>,
    path: &str,
    target: &str,
    mtime: u64,
) -> Result<()> {
    let mut header = tar::Header::new_gnu();
    header
        .set_path(path)
        .map_err(|e| Error::Archive(format!("invalid symlink path `{path}`: {e}")))?;
    header.set_entry_type(tar::EntryType::Symlink);
    header.set_size(0);
    header.set_mode(0o777);
    header.set_mtime(mtime);
    header
        .set_link_name(target)
        .map_err(|e| Error::Archive(format!("invalid symlink target `{target}`: {e}")))?;
    header.set_cksum();
    tar.append(&header, std::io::empty())
        .map_err(|e| Error::Archive(format!("could not append symlink `{path}`: {e}")))
}

fn read_all<R: Read>(reader: &mut R) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    reader
        .read_to_end(&mut buf)
        .map_err(|e| Error::Archive(format!("could not read entry: {e}")))?;
    Ok(buf)
}

fn sha256_hex(data: &[u8]) -> String {
    hex::encode(sha256_array(data))
}

fn sha256_array(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize().into()
}

#[cfg(unix)]
fn file_mode(meta: &fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o777
}

#[cfg(not(unix))]
fn file_mode(_meta: &fs::Metadata) -> u32 {
    0o644
}

#[cfg(unix)]
fn create_symlink(target: &str, out: &Path) -> Result<()> {
    std::os::unix::fs::symlink(target, out).map_err(|e| Error::io(out, e))
}

#[cfg(not(unix))]
fn create_symlink(_target: &str, _out: &Path) -> Result<()> {
    Err(Error::Archive(
        "symlink extraction is only supported on unix".into(),
    ))
}

fn set_mode(path: &Path, mode: u32) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(mode))
            .map_err(|e| Error::io(path, e))?;
    }
    #[cfg(not(unix))]
    {
        let _ = (path, mode);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    const MANIFEST: &str = r#"
[package]
id = "os.rigel.notes"
name = "Rigel Notes"
version = "0.1.0"
kind = "application"
architecture = "any"
runtime = "qml"
entrypoint = "qml/Main.qml"

[permissions]
filesystem = ["documents:write"]
"#;

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    struct TempTree {
        path: PathBuf,
    }

    impl TempTree {
        fn new(label: &str) -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let path =
                std::env::temp_dir().join(format!("rigel-sdk-{}-{label}-{n}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            TempTree { path }
        }

        fn write(&self, rel: &str, data: &[u8]) {
            let path = self.path.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, data).unwrap();
        }

        fn root(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempTree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn sample_tree() -> TempTree {
        let tree = TempTree::new("sample");
        tree.write("rigel.toml", MANIFEST.as_bytes());
        tree.write("qml/Main.qml", b"import QtQuick\nItem {}\n");
        tree.write("share/notes.txt", b"hello rigel\n");
        tree
    }

    /// Appends a file using a raw header name, bypassing the tar crate's own
    /// path validation, so tests can model a hostile archive.
    fn append_hostile<W: Write>(tar: &mut tar::Builder<W>, name: &[u8], data: &[u8]) {
        let mut header = tar::Header::new_gnu();
        let field = &mut header.as_gnu_mut().unwrap().name;
        field[..name.len()].copy_from_slice(name);
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append(&header, data).unwrap();
    }

    fn raw_hostile_package(entries: Vec<(&[u8], Vec<u8>)>) -> Vec<u8> {
        let mut encoder = zstd::Encoder::new(Vec::new(), 3).unwrap();
        {
            let mut tar = tar::Builder::new(&mut encoder);
            for (name, data) in entries {
                append_hostile(&mut tar, name, &data);
            }
            tar.finish().unwrap();
        }
        encoder.finish().unwrap()
    }

    fn raw_package(entries: Vec<(String, Vec<u8>)>) -> Vec<u8> {
        let mut encoder = zstd::Encoder::new(Vec::new(), 3).unwrap();
        {
            let mut tar = tar::Builder::new(&mut encoder);
            for (path, data) in entries {
                append_file(&mut tar, &path, &data, 0o644, 0).unwrap();
            }
            tar.finish().unwrap();
        }
        encoder.finish().unwrap()
    }

    fn index_json(files: &[(&str, &str)]) -> Vec<u8> {
        let mut map = BTreeMap::new();
        for (path, digest) in files {
            map.insert(
                path.to_string(),
                FileEntry {
                    sha256: (*digest).to_string(),
                    kind: FileKind::File,
                    mode: 0o644,
                    target: None,
                },
            );
        }
        let index = FileIndex {
            manifest_sha256: hex::encode(sha256_array(MANIFEST.as_bytes())),
            files: map,
        };
        serde_json::to_vec(&index).unwrap()
    }

    #[test]
    fn builds_and_reads_package() {
        let tree = sample_tree();
        let built = PackageBuilder::new(tree.root())
            .source_date_epoch(1_700_000_000)
            .build()
            .unwrap();
        assert_eq!(built.manifest().package.id, "os.rigel.notes");
        assert!(!built.is_signed());

        let archive = PackageArchive::open(built.bytes()).unwrap();
        assert_eq!(archive.manifest().package.name, "Rigel Notes");
        assert!(archive.files().contains_key("qml/Main.qml"));
        assert!(archive.files().contains_key("share/notes.txt"));
        assert!(!archive.files().contains_key(MANIFEST_ENTRY));
        assert_eq!(
            archive.payload("share/notes.txt").unwrap(),
            b"hello rigel\n"
        );
        archive.verify_integrity().unwrap();
    }

    #[test]
    fn build_is_deterministic() {
        let tree = sample_tree();
        let a = PackageBuilder::new(tree.root())
            .source_date_epoch(42)
            .build()
            .unwrap();
        let b = PackageBuilder::new(tree.root())
            .source_date_epoch(42)
            .build()
            .unwrap();
        assert_eq!(a.bytes(), b.bytes());
    }

    #[test]
    fn missing_entrypoint_is_rejected() {
        let tree = TempTree::new("no-entry");
        tree.write("rigel.toml", MANIFEST.as_bytes());
        tree.write("share/readme.txt", b"no entrypoint here");
        let err = PackageBuilder::new(tree.root()).build().unwrap_err();
        assert!(matches!(err, Error::MissingPayload(_)), "got {err:?}");
    }

    #[test]
    fn signing_round_trip() {
        let tree = sample_tree();
        let key = SecretKey::from_bytes(&[9u8; 32]);
        let public = key.public_key();
        let built = PackageBuilder::new(tree.root())
            .signing_key(key)
            .build()
            .unwrap();
        assert!(built.is_signed());

        let archive = PackageArchive::open(built.bytes()).unwrap();
        archive.verify_signature(&public).unwrap();

        let wrong = SecretKey::from_bytes(&[3u8; 32]).public_key();
        assert!(matches!(
            archive.verify_signature(&wrong),
            Err(Error::BadSignature)
        ));
    }

    #[test]
    fn unsigned_package_fails_signature_check() {
        let tree = sample_tree();
        let built = PackageBuilder::new(tree.root()).build().unwrap();
        let archive = PackageArchive::open(built.bytes()).unwrap();
        let key = SecretKey::from_bytes(&[1u8; 32]).public_key();
        assert!(matches!(
            archive.verify_signature(&key),
            Err(Error::BadSignature)
        ));
    }

    #[test]
    fn tampered_digest_is_rejected() {
        let bad_digest = "00".repeat(32);
        let entries = vec![
            (MANIFEST_ENTRY.to_string(), MANIFEST.as_bytes().to_vec()),
            (
                FILE_INDEX_ENTRY.to_string(),
                index_json(&[("qml/Main.qml", &bad_digest)]),
            ),
            ("qml/Main.qml".to_string(), b"Item {}".to_vec()),
        ];
        let err = PackageArchive::open(&raw_package(entries)).unwrap_err();
        assert!(matches!(err, Error::DigestMismatch(_)), "got {err:?}");
    }

    #[test]
    fn unindexed_payload_is_rejected() {
        let entries = vec![
            (MANIFEST_ENTRY.to_string(), MANIFEST.as_bytes().to_vec()),
            (FILE_INDEX_ENTRY.to_string(), index_json(&[])),
            ("qml/Extra.qml".to_string(), b"Item {}".to_vec()),
        ];
        assert!(PackageArchive::open(&raw_package(entries)).is_err());
    }

    #[test]
    fn manifest_must_come_first() {
        let entries = vec![
            (FILE_INDEX_ENTRY.to_string(), index_json(&[])),
            (MANIFEST_ENTRY.to_string(), MANIFEST.as_bytes().to_vec()),
        ];
        let err = PackageArchive::open(&raw_package(entries)).unwrap_err();
        assert!(matches!(err, Error::MissingEntry(_)), "got {err:?}");
    }

    #[test]
    fn unsafe_paths_are_rejected() {
        let entries = vec![
            (MANIFEST_ENTRY.as_bytes(), MANIFEST.as_bytes().to_vec()),
            (FILE_INDEX_ENTRY.as_bytes(), index_json(&[])),
            (b"../evil".as_slice(), b"pwned".to_vec()),
        ];
        let err = PackageArchive::open(&raw_hostile_package(entries)).unwrap_err();
        assert!(matches!(err, Error::UnsafePath(_)), "got {err:?}");
    }

    #[test]
    fn absolute_paths_are_rejected() {
        let entries = vec![
            (MANIFEST_ENTRY.as_bytes(), MANIFEST.as_bytes().to_vec()),
            (FILE_INDEX_ENTRY.as_bytes(), index_json(&[])),
            (b"/etc/passwd".as_slice(), b"root".to_vec()),
        ];
        let err = PackageArchive::open(&raw_hostile_package(entries)).unwrap_err();
        assert!(matches!(err, Error::UnsafePath(_)), "got {err:?}");
    }

    #[test]
    fn extraction_round_trip() {
        let tree = sample_tree();
        let built = PackageBuilder::new(tree.root()).build().unwrap();
        let archive = PackageArchive::open(built.bytes()).unwrap();

        let dest = TempTree::new("extract");
        archive.extract_to(dest.root()).unwrap();
        assert_eq!(
            fs::read(dest.root().join("qml/Main.qml")).unwrap(),
            fs::read(tree.root().join("qml/Main.qml")).unwrap()
        );
        assert!(dest.root().join(MANIFEST_ENTRY).exists());
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_recorded_and_preserved() {
        let tree = sample_tree();
        std::os::unix::fs::symlink("../share/notes.txt", tree.root().join("qml/link.txt")).unwrap();
        let built = PackageBuilder::new(tree.root()).build().unwrap();
        let archive = PackageArchive::open(built.bytes()).unwrap();
        assert_eq!(
            archive.symlink_target("qml/link.txt"),
            Some("../share/notes.txt")
        );

        let dest = TempTree::new("extract-links");
        archive.extract_to(dest.root()).unwrap();
        assert_eq!(
            fs::read_link(dest.root().join("qml/link.txt")).unwrap(),
            PathBuf::from("../share/notes.txt")
        );
    }
}
