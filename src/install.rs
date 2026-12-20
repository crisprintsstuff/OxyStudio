//! Verified, per-user installs from official GitHub releases.

#[cfg(not(windows))]
mod package;

use crate::catalog::{self, AppId, AppSpec};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    error::Error,
    fs::{self, File, OpenOptions},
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
    #[cfg(not(windows))]
    Installing,
    #[cfg(windows)]
    Setup,
}

pub struct Installed {
    pub path: PathBuf,
    pub version: Version,
    pub already_installed: bool,
    pub cleanup_failed: bool,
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
        let version = match app {
            AppId::Character => format!("OxyCharacter-{tag}"),
            AppId::Designer => format!("OxyDesigner-{tag}"),
            AppId::Convert => format!("OxyConvert-{version}"),
            AppId::Inspect => format!("OxyInspect-{version}"),
            AppId::Shape => format!("OxyShape-{version}"),
            AppId::Layer => format!("OxyLayer-{version}"),
            AppId::Pixel => {
                return match self {
                    Self::Linux => format!("oxypixel-{version}-linux-x86_64.tar.gz"),
                    Self::Windows => format!("OxyPixel-{version}-Setup.exe"),
                    Self::Mac => format!("OxyPixel-{version}-macos-universal.dmg"),
                };
            }
            AppId::Brush | AppId::BrushBeta => format!("OxyBrush-{version}"),
        };
        let suffix = match self {
            Self::Linux => "linux-x86_64.tar.gz",
            Self::Windows => "windows-x86_64-setup.exe",
            Self::Mac => "macos-universal.dmg",
        };
        format!("{version}-{suffix}")
    }

    fn entry(self, app: AppId) -> &'static str {
        match (self, app) {
            (Self::Linux, AppId::Character) => "oxycharacter",
            (Self::Linux, AppId::Designer) => "oxydesigner",
            (Self::Linux, AppId::Pixel) => "oxypixel",
            (Self::Linux, AppId::Shape) => "oxyshape",
            (Self::Linux, AppId::Layer) => "oxylayer",
            (Self::Linux, AppId::Convert) => "oxyconvert",
            (Self::Linux, AppId::Inspect) => "oxyinspect",
            (Self::Linux, _) => "oxybrush",
            (Self::Windows, AppId::Character) => "oxycharacter.exe",
            (Self::Windows, AppId::Designer) => "oxydesigner.exe",
            (Self::Windows, AppId::Pixel) => "oxypixel.exe",
            (Self::Windows, AppId::Shape) => "OxyShape.exe",
            (Self::Windows, AppId::Layer) => "OxyLayer.exe",
            (Self::Windows, AppId::Convert) => "oxyconvert.exe",
            (Self::Windows, AppId::Inspect) => "oxyinspect.exe",
            (Self::Windows, _) => "oxybrush.exe",
            (Self::Mac, AppId::Character) => "OxyCharacter.app",
            (Self::Mac, AppId::Designer) => "OxyDesigner.app",
            (Self::Mac, AppId::Pixel) => "OxyPixel.app",
            (Self::Mac, AppId::Shape) => "OxyShape.app",
            (Self::Mac, AppId::Layer) => "OxyLayer.app",
            (Self::Mac, AppId::Convert) => "OxyConvert.app",
            (Self::Mac, AppId::Inspect) => "OxyInspect.app",
            (Self::Mac, _) => "OxyBrush.app",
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

fn channel_releases(releases: &[Release], app: AppId) -> impl Iterator<Item = (&Release, Version)> {
    releases
        .iter()
        .filter(|release| !release.draft)
        .filter(move |release| match app {
            AppId::Brush
            | AppId::Convert
            | AppId::Inspect
            | AppId::Designer
            | AppId::Pixel
            | AppId::Layer => !release.prerelease,
            AppId::BrushBeta => release.prerelease,
            AppId::Character | AppId::Shape => true,
        })
        .filter_map(|release| {
            let version = Version::parse(release.tag_name.strip_prefix('v')?).ok()?;
            Some((release, version))
        })
}

fn usable_asset(asset: &Asset) -> Option<&str> {
    if asset.size == 0 || asset.size > MAX_DOWNLOAD {
        return None;
    }
    asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .filter(|digest| digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

fn verified_releases(
    releases: &[Release],
    platform: Platform,
    app: AppId,
) -> impl Iterator<Item = (&Release, Version, &Asset, &str)> {
    channel_releases(releases, app).filter_map(move |(release, version)| {
        let name = platform.asset(app, &release.tag_name, &version);
        let asset = release.assets.iter().find(|asset| asset.name == name)?;
        let digest = usable_asset(asset)?;
        Some((release, version, asset, digest))
    })
}

fn release_choices(releases: &[Release], platform: Platform, app: AppId) -> Vec<Version> {
    let mut versions: Vec<_> = verified_releases(releases, platform, app)
        .map(|(_, version, _, _)| version)
        .collect();
    versions.sort_unstable_by(|a, b| b.cmp_precedence(a));
    versions
}

fn select_release<'a>(
    releases: &'a [Release],
    platform: Platform,
    app: AppId,
    selected: Option<&Version>,
) -> Option<(&'a Release, Version, &'a Asset, &'a str)> {
    verified_releases(releases, platform, app)
        .filter(|(_, version, _, _)| selected.is_none_or(|selected| selected == version))
        .max_by(|(_, a, _, _), (_, b, _, _)| a.cmp_precedence(b))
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

pub fn installed_version(app: AppSpec, path: &Path) -> Option<Version> {
    let platform = Platform::current()?;
    if let Some(dir) = path
        .parent()
        .filter(|dir| app_dir(app).is_some_and(|root| dir.parent() == Some(root.as_path())))
        .filter(|dir| path == dir.join(platform.entry(app.id)))
    {
        return Version::parse(dir.file_name()?.to_str()?).ok();
    }
    catalog::native_version(app.id, path)
}

fn client() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(600)))
        .user_agent("OxyStudio")
        .build()
        .into()
}

fn fetch_releases(client: &ureq::Agent, repo: &str) -> Result<Vec<Release>> {
    let url = format!("https://api.github.com/repos/{OWNER}/{repo}/releases?per_page=30");
    let mut response = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .call()?;
    Ok(serde_json::from_reader(
        response.body_mut().as_reader().take(MAX_RELEASE_LIST),
    )?)
}

pub fn versions(app: AppSpec) -> Result<Vec<Version>> {
    let platform =
        Platform::current().ok_or_else(|| io::Error::other("No package for this platform."))?;
    Ok(release_choices(
        &fetch_releases(&client(), app.repository)?,
        platform,
        app.id,
    ))
}

pub fn install(
    app: AppSpec,
    selected: Option<&Version>,
    mut progress: impl FnMut(Progress),
) -> Result<Option<Installed>> {
    let platform =
        Platform::current().ok_or_else(|| io::Error::other("No package for this platform."))?;
    let root =
        app_dir(app).ok_or_else(|| io::Error::other("Could not find the user data folder."))?;
    progress(Progress::Checking);
    let client = client();
    let releases = fetch_releases(&client, app.repository)?;
    let (release, version, asset, expected) = select_release(&releases, platform, app.id, selected)
        .ok_or_else(|| {
            io::Error::other(match selected {
                Some(version) => {
                    format!("No verified package for {version} is available on this platform.")
                }
                None => "No verified package is available for this platform.".into(),
            })
        })?;
    fs::create_dir_all(&root)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(root.join(".install-lock"))?;
    lock.try_lock()
        .map_err(|error| io::Error::other(format!("Could not start another install. {error}")))?;

    #[cfg(not(windows))]
    let (dest, entry, path) = {
        let dest = root.join(version.to_string());
        let entry = platform.entry(app.id);
        let path = dest.join(entry);
        if validate_entry(app.id, &dest, entry).is_ok() {
            let cleanup_failed = clean_old_versions(&root, &path, &version, entry);
            return Ok(Some(Installed {
                path,
                version,
                already_installed: true,
                cleanup_failed,
            }));
        }
        (dest, entry, path)
    };

    let work = tempfile::TempDir::new_in(&root)?;
    let archive = work.path().join(&asset.name);
    download(
        &client,
        app.repository,
        &release.tag_name,
        (&asset.name, asset.size, expected),
        &mut File::create_new(&archive)?,
        &mut progress,
    )?;

    #[cfg(windows)]
    let path = {
        progress(Progress::Setup);
        let mut setup = std::process::Command::new(&archive);
        if !matches!(app.id, AppId::Convert | AppId::Pixel) {
            setup.arg("/NORESTART");
        }
        let status = setup.status()?;
        match (app.id, status.code()) {
            (_, Some(0)) => {}
            (AppId::Convert | AppId::Pixel, Some(1)) => return Ok(None),
            (
                AppId::Brush
                | AppId::BrushBeta
                | AppId::Character
                | AppId::Designer
                | AppId::Inspect
                | AppId::Layer
                | AppId::Shape,
                Some(2 | 5),
            ) => {
                return Ok(None);
            }
            _ => {
                return Err(
                    io::Error::other(format!("Windows setup exited with {status}.")).into(),
                );
            }
        }
        catalog::windows_installation(app.id, Some(&version)).ok_or_else(|| {
            io::Error::other("Setup finished. Use Locate… to select the installed executable.")
        })?
    };

    #[cfg(not(windows))]
    {
        progress(Progress::Installing);
        let extracted = work.path().join("app");
        fs::create_dir(&extracted)?;
        package::unpack(&archive, &extracted, entry)?;
        validate_entry(app.id, &extracted, entry)?;
        fs::rename(&extracted, &dest)?;
    }

    let cleanup_failed = clean_old_versions(&root, &path, &version, platform.entry(app.id));
    Ok(Some(Installed {
        path,
        version,
        already_installed: false,
        cleanup_failed,
    }))
}

fn clean_old_versions(root: &Path, active: &Path, new: &Version, entry_name: &str) -> bool {
    let Ok(entries) = fs::read_dir(root) else {
        return true;
    };
    let mut failed = false;
    for entry in entries.flatten() {
        let Some(version) = entry
            .file_name()
            .to_str()
            .and_then(|name| Version::parse(name).ok())
        else {
            continue;
        };
        let folder = entry.path();
        if !version.cmp_precedence(new).is_lt()
            || active.starts_with(&folder)
            || !entry.file_type().is_ok_and(|kind| kind.is_dir())
            || !catalog::usable_path(&folder.join(entry_name))
        {
            continue;
        }
        failed |= fs::remove_dir_all(folder).is_err();
    }
    failed
}

#[cfg(not(windows))]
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

fn download(
    client: &ureq::Agent,
    repo: &str,
    tag: &str,
    (asset, size, digest): (&str, u64, &str),
    output: &mut File,
    progress: &mut impl FnMut(Progress),
) -> Result<()> {
    let url = format!("https://github.com/{OWNER}/{repo}/releases/download/{tag}/{asset}");
    let mut response = client.get(&url).call()?;
    let mut input = response.body_mut().as_reader().take(size + 1);
    verify_download(&mut input, output, size, digest, progress)
}

pub struct LauncherUpdate {
    pub version: Version,
    tag: String,
    name: String,
    digest: String,
    size: u64,
}

const STUDIO: &str = "OxyStudio";

pub fn launcher_update() -> Result<Option<LauncherUpdate>> {
    let platform =
        Platform::current().ok_or_else(|| io::Error::other("No package for this platform."))?;
    let releases = fetch_releases(&client(), STUDIO)?;
    Ok(select_launcher_update(
        &releases,
        platform,
        &Version::parse(env!("CARGO_PKG_VERSION"))?,
    ))
}

fn select_launcher_update(
    releases: &[Release],
    platform: Platform,
    current: &Version,
) -> Option<LauncherUpdate> {
    let suffix = match platform {
        Platform::Windows => "windows-x86_64-setup.exe",
        Platform::Mac => "macos-universal.dmg",
        Platform::Linux => "linux-x86_64.tar.gz",
    };
    channel_releases(releases, AppId::Brush)
        .filter(|(_, version)| version.cmp_precedence(current).is_gt())
        .filter_map(|(release, version)| {
            let name = format!("{STUDIO}-{version}-{suffix}");
            let asset = release.assets.iter().find(|asset| asset.name == name)?;
            let digest = usable_asset(asset)?.to_owned();
            Some(LauncherUpdate {
                version,
                tag: release.tag_name.clone(),
                name,
                digest,
                size: asset.size,
            })
        })
        .max_by(|a, b| a.version.cmp_precedence(&b.version))
}

impl LauncherUpdate {
    pub fn download(self, mut progress: impl FnMut(Progress)) -> Result<PathBuf> {
        let root = dirs::data_local_dir()
            .ok_or_else(|| io::Error::other("Could not find the user data folder."))?;
        let dir = root.join(STUDIO).join("Updates");
        fs::create_dir_all(&dir)?;
        let path = dir.join(&self.name);
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        download(
            &client(),
            STUDIO,
            &self.tag,
            (&self.name, self.size, &self.digest),
            file.as_file_mut(),
            &mut progress,
        )?;
        file.persist(&path)?;
        Ok(path)
    }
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
        let latest_tag = |releases: &[Release], app| {
            channel_releases(releases, app)
                .max_by(|(_, a), (_, b)| a.cmp_precedence(b))
                .map(|(release, _)| release.tag_name.clone())
        };
        assert_eq!(latest_tag(&releases, AppId::Brush), Some("v5.0.0".into()));
        assert_eq!(latest_tag(&releases, AppId::Convert), Some("v5.0.0".into()));
        assert_eq!(
            latest_tag(&releases, AppId::Designer),
            Some("v5.0.0".into())
        );
        assert_eq!(
            latest_tag(&releases, AppId::BrushBeta),
            Some("v6.0.0-beta.9".into())
        );
        assert_eq!(
            latest_tag(&releases[1..2], AppId::Character),
            Some("v6.0.0-beta.2".into())
        );
    }

    #[test]
    fn package_names_follow_the_publishers() {
        let version = Version::parse("0.0.1-alpha").unwrap();
        assert_eq!(
            Platform::Windows.asset(AppId::Character, "v0.0.1-alpha", &version),
            "OxyCharacter-v0.0.1-alpha-windows-x86_64-setup.exe"
        );
        assert_eq!(
            Platform::Mac.asset(AppId::BrushBeta, "v0.0.1-alpha", &version),
            "OxyBrush-0.0.1-alpha-macos-universal.dmg"
        );
    }

    #[test]
    fn shape_selects_verified_alpha_packages_and_upgrades_to_stable() {
        let alpha = Version::parse("0.1.0-alpha.1").unwrap();
        let packages = [
            (Platform::Linux, "linux-x86_64.tar.gz", "oxyshape"),
            (
                Platform::Windows,
                "windows-x86_64-setup.exe",
                "OxyShape.exe",
            ),
            (Platform::Mac, "macos-universal.dmg", "OxyShape.app"),
        ];
        let release = |version: &Version| Release {
            tag_name: format!("v{version}"),
            draft: false,
            prerelease: !version.pre.is_empty(),
            assets: packages
                .iter()
                .map(|(_, suffix, _)| Asset {
                    name: format!("OxyShape-{version}-{suffix}"),
                    size: 1024,
                    digest: Some(format!("sha256:{}", "a".repeat(64))),
                })
                .collect(),
        };
        let stable = Version::new(0, 1, 0);
        let mut releases = [release(&alpha), release(&stable)];
        releases[1].draft = true;
        for (platform, _, entry) in packages {
            assert_eq!(platform.entry(AppId::Shape), entry);
            assert_eq!(
                select_release(&releases, platform, AppId::Shape, None)
                    .unwrap()
                    .1,
                alpha
            );
        }
        releases[1].draft = false;
        releases[1].assets[0].digest = None;
        assert_eq!(
            release_choices(&releases, Platform::Linux, AppId::Shape),
            std::slice::from_ref(&alpha)
        );
        assert_eq!(
            release_choices(&releases, Platform::Windows, AppId::Shape),
            [stable, alpha]
        );
    }

    #[test]
    fn layer_packages_match_the_suite_release() {
        let version = Version::new(0, 1, 1);
        for (platform, suffix, entry) in [
            (Platform::Linux, "linux-x86_64.tar.gz", "oxylayer"),
            (
                Platform::Windows,
                "windows-x86_64-setup.exe",
                "OxyLayer.exe",
            ),
            (Platform::Mac, "macos-universal.dmg", "OxyLayer.app"),
        ] {
            assert_eq!(
                platform.asset(AppId::Layer, "v0.1.1", &version),
                format!("OxyLayer-0.1.1-{suffix}")
            );
            assert_eq!(platform.entry(AppId::Layer), entry);
        }
    }

    #[test]
    fn pixel_packages_match_the_published_release() {
        let version = Version::new(1, 0, 0);
        for (platform, asset, entry) in [
            (
                Platform::Windows,
                "OxyPixel-1.0.0-Setup.exe",
                "oxypixel.exe",
            ),
            (
                Platform::Mac,
                "OxyPixel-1.0.0-macos-universal.dmg",
                "OxyPixel.app",
            ),
            (
                Platform::Linux,
                "oxypixel-1.0.0-linux-x86_64.tar.gz",
                "oxypixel",
            ),
        ] {
            assert_eq!(platform.asset(AppId::Pixel, "v1.0.0", &version), asset);
            assert_eq!(platform.entry(AppId::Pixel), entry);
        }
    }

    #[test]
    fn designer_packages_match_the_published_release() {
        let version = Version::new(0, 0, 1);
        for (platform, suffix, entry) in [
            (
                Platform::Windows,
                "windows-x86_64-setup.exe",
                "oxydesigner.exe",
            ),
            (Platform::Mac, "macos-universal.dmg", "OxyDesigner.app"),
            (Platform::Linux, "linux-x86_64.tar.gz", "oxydesigner"),
        ] {
            assert_eq!(
                platform.asset(AppId::Designer, "v0.0.1", &version),
                format!("OxyDesigner-v0.0.1-{suffix}")
            );
            assert_eq!(platform.entry(AppId::Designer), entry);
        }
    }

    #[test]
    fn inspector_packages_match_the_release_workflow() {
        let version = Version::new(0, 0, 1);
        for (platform, suffix, entry) in [
            (
                Platform::Windows,
                "windows-x86_64-setup.exe",
                "oxyinspect.exe",
            ),
            (Platform::Mac, "macos-universal.dmg", "OxyInspect.app"),
            (Platform::Linux, "linux-x86_64.tar.gz", "oxyinspect"),
        ] {
            assert_eq!(
                platform.asset(AppId::Inspect, "v0.0.1", &version),
                format!("OxyInspect-0.0.1-{suffix}")
            );
            assert_eq!(platform.entry(AppId::Inspect), entry);
        }
    }

    #[test]
    fn converter_packages_match_the_official_platform_layouts() {
        let version = Version::new(0, 2, 0);
        for (platform, name, entry) in [
            (
                Platform::Windows,
                "OxyConvert-0.2.0-windows-x86_64-setup.exe",
                "oxyconvert.exe",
            ),
            (
                Platform::Linux,
                "OxyConvert-0.2.0-linux-x86_64.tar.gz",
                "oxyconvert",
            ),
            (
                Platform::Mac,
                "OxyConvert-0.2.0-macos-universal.dmg",
                "OxyConvert.app",
            ),
        ] {
            assert_eq!(platform.asset(AppId::Convert, "v0.2.0", &version), name);
            assert_eq!(platform.entry(AppId::Convert), entry);
        }
    }

    #[test]
    fn choices_only_include_verified_packages_for_the_channel() {
        let make = |tag: &str, prerelease: bool, suffix: &str, digest: Option<String>| Release {
            tag_name: format!("v{tag}"),
            draft: false,
            prerelease,
            assets: vec![Asset {
                name: format!("OxyBrush-{tag}-{suffix}"),
                size: 512,
                digest,
            }],
        };
        let digest = Some(format!("sha256:{}", "e".repeat(64)));
        let releases = [
            Release {
                tag_name: "v4.4.0".into(),
                draft: false,
                prerelease: false,
                assets: Vec::new(),
            },
            make("4.3.0", false, "windows-x86_64-setup.exe", digest.clone()),
            make("4.2.0", false, "linux-x86_64.tar.gz", digest.clone()),
            make("4.1.0", false, "linux-x86_64.tar.gz", digest.clone()),
            make("4.0.0", false, "linux-x86_64.tar.gz", None),
            make("5.0.0-beta.1", true, "linux-x86_64.tar.gz", digest),
        ];
        let versions = release_choices(&releases, Platform::Linux, AppId::Brush);
        assert_eq!(
            versions.iter().map(Version::to_string).collect::<Vec<_>>(),
            ["4.2.0", "4.1.0"]
        );
        let select = |selected: Option<&Version>| {
            select_release(&releases, Platform::Linux, AppId::Brush, selected)
        };
        let (release, version, _, _) = select(None).unwrap();
        assert_eq!(
            (release.tag_name.as_str(), version),
            ("v4.2.0", versions[0].clone())
        );
        assert_eq!(select(Some(&versions[1])).unwrap().0.tag_name, "v4.1.0");
        assert!(select(Some(&Version::new(4, 4, 0))).is_none());
        assert!(select(Some(&Version::new(4, 0, 0))).is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn removes_older_managed_versions_after_validation() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for version in ["4.1.0", "4.2.0", "4.3.0", "other"] {
            let folder = root.join(version);
            fs::create_dir(&folder).unwrap();
            let executable = folder.join("oxybrush");
            File::create(&executable).unwrap();
            fs::set_permissions(executable, fs::Permissions::from_mode(0o755)).unwrap();
        }
        fs::create_dir(root.join("4.0.0")).unwrap();
        assert!(!clean_old_versions(
            root,
            &root.join("4.2.0/oxybrush"),
            &Version::parse("4.2.0").unwrap(),
            "oxybrush",
        ));
        assert!(!root.join("4.1.0").exists());
        for kept in ["4.0.0", "4.2.0", "4.3.0", "other"] {
            assert!(root.join(kept).exists());
        }
    }

    #[test]
    fn launcher_update_requires_a_newer_stable_verified_package() {
        let release = Release {
            tag_name: "v0.0.2".into(),
            draft: false,
            prerelease: false,
            assets: vec![Asset {
                name: "OxyStudio-0.0.2-windows-x86_64-setup.exe".into(),
                size: 512,
                digest: Some(format!("sha256:{}", "b".repeat(64))),
            }],
        };
        let releases = [release];
        let current = Version::parse("0.0.1").unwrap();
        let offer = select_launcher_update(&releases, Platform::Windows, &current).unwrap();
        assert_eq!(offer.version, Version::parse("0.0.2").unwrap());
        assert!(select_launcher_update(&releases, Platform::Windows, &offer.version).is_none());
        assert!(select_launcher_update(&releases, Platform::Mac, &current).is_none());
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
