use super::Result;
use std::{io, path::Path};

#[cfg(target_os = "linux")]
pub(super) fn check_runtime(executable: &Path) -> Result<()> {
    // Ask glibc to list the linked libraries without starting the app.
    const LOADER: &str = "/lib64/ld-linux-x86-64.so.2";
    let result = if crate::catalog::is_flatpak() {
        crate::catalog::host_shell(
            r#"if test -x /lib64/ld-linux-x86-64.so.2; then exec /lib64/ld-linux-x86-64.so.2 --list "$1"; else exit 125; fi"#,
        )
        .arg(executable)
        .output()?
    } else {
        if !Path::new(LOADER).is_file() {
            return Err(io::Error::other(
                "This package requires a Linux system with the x86-64 glibc runtime.",
            )
            .into());
        }
        std::process::Command::new(LOADER)
            .arg("--list")
            .arg(executable)
            .output()?
    };
    let detail = String::from_utf8_lossy(&result.stderr);
    // The loader can still exit zero after printing a missing version in list mode.
    if result.status.success() && !detail.contains("not found") {
        return Ok(());
    }
    if result.status.code() == Some(125) {
        return Err(io::Error::other(
            "This package requires a Linux system with the x86-64 glibc runtime.",
        )
        .into());
    }
    let detail = detail
        .find("GLIBC_")
        .map(|at| &detail[at..])
        .and_then(|tail| {
            tail.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_' && ch != '.')
                .next()
        });
    let message = match detail {
        Some(version) => format!(
            "The published Linux package requires {version}, which is unavailable on this computer."
        ),
        None => "The published Linux package could not load its required system libraries.".into(),
    };
    Err(io::Error::other(message).into())
}

#[cfg(target_os = "linux")]
use std::{
    fs::{self, File},
    io::Read,
    path::Component,
};

#[cfg(target_os = "linux")]
pub(super) fn unpack(archive: &Path, folder: &Path, _entry: &str) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let root = archive_root(archive, ".tar.gz")?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(File::open(archive)?));
    let mut budget = MAX_UNPACKED;
    for entry in tar.entries()? {
        let mut entry = entry?;
        let relative = archive_path(&entry.path()?, root)?;
        let output = folder.join(relative);
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            fs::create_dir_all(output)?;
        } else if kind.is_file() {
            let size = entry.size();
            let mode = entry.header().mode()?;
            write_file(&output, &mut entry, size, &mut budget)?;
            fs::set_permissions(output, fs::Permissions::from_mode(mode & 0o777))?;
        } else {
            return Err(io::Error::other("Unexpected entry in the release archive.").into());
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
const MAX_UNPACKED: u64 = 2 * 1024 * 1024 * 1024;

#[cfg(target_os = "linux")]
fn invalid_path() -> io::Error {
    io::Error::other("Unexpected path in the release archive.")
}

#[cfg(target_os = "linux")]
fn archive_root<'a>(archive: &'a Path, suffix: &str) -> Result<&'a str> {
    Ok(archive
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_suffix(suffix))
        .ok_or_else(invalid_path)?)
}

#[cfg(target_os = "linux")]
fn archive_path(path: &Path, root: &str) -> Result<std::path::PathBuf> {
    let path = path.strip_prefix(root)?;
    for component in path.components() {
        if !matches!(component, Component::Normal(_)) {
            return Err(invalid_path().into());
        }
    }
    Ok(path.to_path_buf())
}

#[cfg(target_os = "linux")]
fn write_file(output: &Path, input: &mut impl Read, size: u64, budget: &mut u64) -> Result<()> {
    *budget = budget
        .checked_sub(size)
        .ok_or_else(|| io::Error::other("The package expanded beyond its size limit."))?;
    fs::create_dir_all(output.parent().ok_or_else(invalid_path)?)?;
    let mut file = File::create_new(output)?;
    if io::copy(&mut input.take(size + 1), &mut file)? != size {
        return Err(io::Error::other("Archive entry length did not match its header.").into());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub(super) fn unpack(archive: &Path, folder: &Path, entry: &str) -> Result<()> {
    use std::process::Command;
    let mount = tempfile::tempdir()?;
    let status = Command::new("/usr/bin/hdiutil")
        .args([
            "attach",
            "-readonly",
            "-nobrowse",
            "-noautoopen",
            "-mountpoint",
        ])
        .arg(mount.path())
        .arg(archive)
        .output()?;
    if !status.status.success() {
        return Err(io::Error::other("Could not mount the downloaded disk image.").into());
    }
    let copy = Command::new("/usr/bin/ditto")
        .arg(mount.path().join(entry))
        .arg(folder.join(entry))
        .output();
    let detach = Command::new("/usr/bin/hdiutil")
        .arg("detach")
        .arg(mount.path())
        .output()?;
    if !detach.status.success() {
        return Err(io::Error::other("Could not eject the downloaded disk image.").into());
    }
    if !copy?.status.success() {
        return Err(io::Error::other("Could not copy the application from its disk image.").into());
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
pub(super) fn unpack(_archive: &Path, _folder: &Path, _entry: &str) -> Result<()> {
    Err(io::Error::other("No package for this platform.").into())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn archive_entries_stay_inside_the_package() {
        let relative = archive_path(Path::new("release/python/example.py"), "release").unwrap();
        assert_eq!(relative, Path::new("python/example.py"));
        assert!(archive_path(Path::new("release/../elsewhere"), "release").is_err());
        assert!(archive_path(Path::new("other/app"), "release").is_err());
    }
}
