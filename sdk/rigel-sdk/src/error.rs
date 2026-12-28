use std::path::PathBuf;

/// Errors produced by the Rigel SDK.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("manifest is not valid TOML: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("invalid manifest: {0}")]
    InvalidManifest(String),

    #[error("invalid package id `{0}`: expected reverse-DNS, lowercase, e.g. os.rigel.files")]
    InvalidPackageId(String),

    #[error("invalid version `{0}`: expected semantic version")]
    InvalidVersion(String),

    #[error("unsafe package path `{0}`: paths must be relative, without `..`, and must not escape the package root")]
    UnsafePath(String),

    #[error("package is missing required entry `{0}`")]
    MissingEntry(String),

    #[error("package entry `{0}` is declared but not present")]
    MissingPayload(String),

    #[error("package digest mismatch for `{0}`")]
    DigestMismatch(String),

    #[error("duplicate package entry `{0}`")]
    DuplicateEntry(String),

    #[error("invalid signature encoding")]
    InvalidSignature,

    #[error("signature verification failed")]
    BadSignature,

    #[error("invalid key material")]
    InvalidKey,

    #[error("archive error: {0}")]
    Archive(String),

    #[error("io error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

impl Error {
    pub(crate) fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Error::Io {
            path: path.into(),
            source,
        }
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
