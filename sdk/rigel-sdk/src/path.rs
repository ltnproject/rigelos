use std::path::{Component, Path};

use crate::error::{Error, Result};

/// Validates a package-relative path.
///
/// A valid path is relative, uses `/` separators, contains no `.` or `..`
/// components, no empty components, and no Windows-style prefixes. Absolute
/// paths and escapes are rejected because both the builder and the installer
/// write these paths to disk.
pub(crate) fn validate_relative(path: &str) -> Result<()> {
    if path.is_empty() {
        return Err(Error::UnsafePath(path.to_string()));
    }
    if path.starts_with('/')
        || path.ends_with('/')
        || path.contains('\\')
        || path.contains("//")
        || path.contains('\0')
    {
        return Err(Error::UnsafePath(path.to_string()));
    }
    if path.split('/').any(|component| component == ".") {
        return Err(Error::UnsafePath(path.to_string()));
    }
    if path.len() > 1024 {
        return Err(Error::UnsafePath(path.to_string()));
    }
    // Reject drive-letter and scheme-like prefixes early.
    if path.len() >= 2 && path.as_bytes()[1] == b':' {
        return Err(Error::UnsafePath(path.to_string()));
    }
    let candidate = Path::new(path);
    if candidate.is_absolute() {
        return Err(Error::UnsafePath(path.to_string()));
    }
    for component in candidate.components() {
        match component {
            Component::Normal(_) => {}
            _ => return Err(Error::UnsafePath(path.to_string())),
        }
    }
    Ok(())
}

/// Validates that a symlink target stays inside the package root.
///
/// `link_path` is the package-relative path of the link itself; `target` is the
/// raw link target as stored in the archive.
pub(crate) fn validate_symlink_target(link_path: &str, target: &str) -> Result<()> {
    if target.is_empty() || target.starts_with('/') || target.contains('\0') {
        return Err(Error::UnsafePath(format!("{link_path} -> {target}")));
    }
    let link_dir: Vec<&str> = {
        let mut parts: Vec<&str> = link_path.split('/').collect();
        parts.pop();
        parts
    };
    let mut depth = link_dir.iter().filter(|c| !c.is_empty()).count() as isize;
    for component in target.split('/') {
        match component {
            "" | "." => {}
            ".." => {
                depth -= 1;
                if depth < 0 {
                    return Err(Error::UnsafePath(format!("{link_path} -> {target}")));
                }
            }
            _ => depth += 1,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_normal_paths() {
        for path in [
            "rigel.toml",
            "bin/rigel-files",
            "share/icons/app.svg",
            "qml/Main.qml",
        ] {
            assert!(validate_relative(path).is_ok(), "{path} should be valid");
        }
    }

    #[test]
    fn rejects_escapes() {
        for path in [
            "",
            "/etc/passwd",
            "../evil",
            "bin/../../evil",
            "bin/./app",
            "bin//app",
            "C:/windows",
            "bin\\app.exe",
            "bin/app\0",
        ] {
            assert!(
                validate_relative(path).is_err(),
                "{path} should be rejected"
            );
        }
    }

    #[test]
    fn allows_internal_symlinks() {
        assert!(validate_symlink_target("bin/tool", "rigel-files").is_ok());
        assert!(validate_symlink_target("share/a/b/link", "../../icons/x.svg").is_ok());
    }

    #[test]
    fn rejects_escaping_symlinks() {
        assert!(validate_symlink_target("link", "../../etc/passwd").is_err());
        assert!(validate_symlink_target("bin/link", "/usr/bin/sh").is_err());
        assert!(validate_symlink_target("bin/link", "").is_err());
    }
}
