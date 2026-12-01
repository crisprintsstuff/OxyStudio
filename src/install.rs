//! Verified, per-user installs from the three official GitHub repositories.

mod package;

use crate::catalog::{self, AppId, AppSpec};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    error::Error,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};
use ureq::tls::{RootCerts, TlsConfig};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const OWNER: &str = "crisprintsstuff";
const MAX_DOWNLOAD: u64 = 512 * 1024 * 1024;
const MAX_RELEASE_LIST: u64 = 4 * 1024 * 1024;

#[derive(Clone, Copy)]
pub enum Progress {
    Checking,
    Downloading(u64),
    Installing,
}

pub struct Installed {
    pub path: PathBuf,
    pub version: Version,
    pub already_installed: bool,
}

#[derive(Clone, Copy)]
enum Platform {
    Linux,
    Windows,
    Mac,
}

impl Platform {
    fn current() -> Option<Self> {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("linux", "x86_64") => Some(Self::Linux),
            ("windows", "x86_64") => Some(Self::Windows),
            ("macos", "x86_64" | "aarch64") => Some(Self::Mac),
            _ => None,
        }
    }

    fn asset(self, app: AppId, tag: &str, version: &Version) -> String {
        let character = app == AppId::Character;
        let version = if character {
            format!("OxyCharacter-{tag}")
        } else {
            format!("OxyBrush-{version}")
        };
        let suffix = match self {
            Self::Linux => "linux-x86_64.tar.gz",
            Self::Windows if character => "windows-x86_64.zip",
            Self::Windows => "windows-x86_64-portable.zip",
            Self::Mac => "macos-universal.dmg",
        };
        format!("{version}-{suffix}")
    }

    fn entry(self, app: AppId) -> &'static str {
        match (self, app == AppId::Character) {
            (Self::Linux, true) => "oxycharacter",
            (Self::Linux, false) => "oxybrush",
            (Self::Windows, true) => "oxycharacter.exe",
            (Self::Windows, false) => "oxybrush.exe",
            (Self::Mac, true) => "OxyCharacter.app",
            (Self::Mac, false) => "OxyBrush.app",
        }
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    digest: Option<String>,
    size: u64,
}

fn latest(releases: &[Release], app: AppId) -> Option<(&Release, Version)> {
    releases
        .iter()
        .filter(|release| !release.draft)
        .filter(|release| match app {
            AppId::Brush => !release.prerelease,
            AppId::BrushBeta => release.prerelease,
            AppId::Character => true,
        })
        .filter_map(|release| {
            let version = Version::parse(release.tag_name.strip_prefix('v')?).ok()?;
            Some((release, version))
        })
        .max_by(|(_, a), (_, b)| a.cmp_precedence(b))
}

fn app_dir(app: AppSpec) -> Option<PathBuf> {
    Some(
        dirs::data_local_dir()?
            .join("OxyStudio")
            .join("Apps")
            .join(app.repository),
    )
}

pub fn supported() -> bool {
    Platform::current().is_some()
}

pub fn managed(app: AppSpec) -> Option<PathBuf> {
    let platform = Platform::current()?;
    let root = app_dir(app)?;
    let mut versions = fs::read_dir(root)
        .ok()?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let version = Version::parse(entry.file_name().to_str()?).ok()?;
            Some((version, entry.path().join(platform.entry(app.id))))
        })
        .collect::<Vec<_>>();
    versions.sort_unstable_by(|(a, _), (b, _)| b.cmp_precedence(a));
    versions
        .into_iter()
        .map(|(_, path)| path)
        .find(|path| catalog::usable_path(path))
}

pub fn install(app: AppSpec, mut progress: impl FnMut(Progress)) -> Result<Installed> {
    let platform =
        Platform::current().ok_or_else(|| io::Error::other("No package for this platform."))?;
    let root =
        app_dir(app).ok_or_else(|| io::Error::other("Could not find the user data folder."))?;
    let client: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(600)))
        .user_agent("OxyStudio")
        .build()
        .into();
    progress(Progress::Checking);
    let url = format!(
        "https://api.github.com/repos/{OWNER}/{}/releases?per_page=30",
        app.repository
    );
    let mut response = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .call()?;
    let releases: Vec<Release> =
        serde_json::from_reader(response.body_mut().as_reader().take(MAX_RELEASE_LIST))?;
    let (release, version) =
        latest(&releases, app.id).ok_or_else(|| io::Error::other("No release is available."))?;
    let dest = root.join(version.to_string());
    let entry = platform.entry(app.id);
    let path = dest.join(entry);
    if catalog::usable_path(&path) {
        return Ok(Installed {
            path,
            version,
            already_installed: true,
        });
    }

    let name = platform.asset(app.id, &release.tag_name, &version);
    let asset = release
        .assets
        .iter()
        .find(|asset| asset.name == name)
        .ok_or_else(|| {
            io::Error::other(format!(
                "The {} package is still unavailable. Try again later.",
                release.tag_name
            ))
        })?;
    let expected = asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .filter(|digest| digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| io::Error::other("GitHub has no SHA-256 digest for this package."))?;
    if asset.size == 0 || asset.size > MAX_DOWNLOAD {
        return Err(io::Error::other("Unexpected release package size.").into());
    }

    fs::create_dir_all(&root)?;
    let work = tempfile::TempDir::new_in(&root)?;
    let archive = work.path().join(&name);
    let url = format!(
        "https://github.com/{OWNER}/{}/releases/download/{}/{name}",
        app.repository, release.tag_name
    );
    let mut response = client.get(&url).call()?;
    let mut input = response.body_mut().as_reader().take(asset.size + 1);
    let mut output = File::create_new(&archive)?;
    verify_download(&mut input, &mut output, asset.size, expected, &mut progress)?;
    drop(output);

    progress(Progress::Installing);
    let extracted = work.path().join("app");
    fs::create_dir(&extracted)?;
    package::unpack(&archive, &extracted, entry)?;
    validate_entry(app.id, &extracted, entry)?;

    if let Err(error) = fs::rename(&extracted, &dest) {
        // Two launcher instances can download the same version at once.
        if !catalog::usable_path(&path) {
            return Err(error.into());
        }
    }
    Ok(Installed {
        path,
        version,
        already_installed: false,
    })
}

fn validate_entry(app: AppId, folder: &Path, entry: &str) -> Result<()> {
    let executable = folder.join(entry);
    if !catalog::usable_path(&executable) {
        return Err(io::Error::other("The package is missing its launcher.").into());
    }
    #[cfg(target_os = "linux")]
    package::check_runtime(&executable)?;
    if app == AppId::Character && !cfg!(target_os = "macos") {
        if !folder.join("makehuman.oxyb").is_file() {
            return Err(io::Error::other("The package is missing the base character.").into());
        }
        // Managed upgrades use the usual per-user data directory.
        let marker = folder.join("portable");
        if marker.is_file() {
            fs::remove_file(marker)?;
        }
    }
    Ok(())
}

fn verify_download(
    input: &mut impl Read,
    output: &mut impl Write,
    size: u64,
    expected: &str,
    progress: &mut impl FnMut(Progress),
) -> Result<()> {
    let mut digest = Sha256::new();
    let mut bytes = 0;
    let mut last_percent = 0;
    let mut buffer = [0u8; 64 * 1024];
    progress(Progress::Downloading(0));
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        bytes += count as u64;
        if bytes > size {
            break;
        }
        let chunk = &buffer[..count];
        output.write_all(chunk)?;
        digest.update(chunk);
        let percent = bytes * 100 / size;
        if percent != last_percent {
            progress(Progress::Downloading(percent));
            last_percent = percent;
        }
    }
    if bytes != size || !format!("{:x}", digest.finalize()).eq_ignore_ascii_case(expected) {
        return Err(
            io::Error::other("The downloaded package did not match its SHA-256 digest.").into(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_latest_version_for_each_channel() {
        let releases = serde_json::from_str::<Vec<Release>>(
            r#"[
            {"tag_name":"v6.0.0-beta.10","draft":true,"prerelease":true,"assets":[]},
            {"tag_name":"v6.0.0-beta.2","draft":false,"prerelease":true,"assets":[]},
            {"tag_name":"v6.0.0-beta.9","draft":false,"prerelease":true,"assets":[]},
            {"tag_name":"v5.0.0","draft":false,"prerelease":false,"assets":[]}
        ]"#,
        )
        .unwrap();
        assert_eq!(
            latest(&releases, AppId::Brush).unwrap().0.tag_name,
            "v5.0.0"
        );
        assert_eq!(
            latest(&releases, AppId::BrushBeta).unwrap().0.tag_name,
            "v6.0.0-beta.9"
        );
        assert_eq!(
            latest(&releases[1..2], AppId::Character)
                .unwrap()
                .0
                .tag_name,
            "v6.0.0-beta.2"
        );
    }

    #[test]
    fn package_names_follow_the_publishers() {
        let version = Version::parse("0.0.1-alpha").unwrap();
        assert_eq!(
            Platform::Windows.asset(AppId::Character, "v0.0.1-alpha", &version),
            "OxyCharacter-v0.0.1-alpha-windows-x86_64.zip"
        );
        assert_eq!(
            Platform::Mac.asset(AppId::BrushBeta, "v0.0.1-alpha", &version),
            "OxyBrush-0.0.1-alpha-macos-universal.dmg"
        );
    }

    #[test]
    fn refuses_a_wrong_digest_or_truncated_download() {
        let expected = format!("{:x}", Sha256::digest(b"verified"));
        for (data, size) in [
            (b"modified".as_slice(), 8),
            (b"verif", 8),
            (b"verified extra", 8),
        ] {
            assert!(
                verify_download(
                    &mut &data[..],
                    &mut Vec::new(),
                    size,
                    &expected,
                    &mut |_| {}
                )
                .is_err()
            );
        }
        assert!(
            verify_download(
                &mut b"verified".as_slice(),
                &mut Vec::new(),
                8,
                &expected,
                &mut |_| {}
            )
            .is_ok()
        );
    }
}
