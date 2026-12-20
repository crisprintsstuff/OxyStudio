use serde::{Deserialize, Serialize};
use std::{
    env,
    ffi::OsStr,
    io,
    path::{Path, PathBuf},
    process::{Child, Command},
};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AppId {
    Brush,
    BrushBeta,
    Shape,
    Character,
    Convert,
    Inspect,
    Designer,
    Pixel,
    Layer,
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum LibraryTab {
    #[default]
    Apps,
    Tools,
    Recent,
}

#[derive(Clone, Copy)]
pub struct AppSpec {
    pub id: AppId,
    pub tab: LibraryTab,
    pub name: &'static str,
    pub description: &'static str,
    pub accent: [u8; 3],
    pub repository: &'static str,
}

pub const APPS: [AppSpec; 9] = [
    AppSpec {
        id: AppId::Brush,
        tab: LibraryTab::Apps,
        name: "OxyBrush",
        description: "Sculpting and painting",
        accent: [241, 154, 119],
        repository: "OxyBrush",
    },
    AppSpec {
        id: AppId::BrushBeta,
        tab: LibraryTab::Apps,
        name: "OxyBrush Beta",
        description: "Preview sculpting and painting tools",
        accent: [173, 159, 247],
        repository: "OxyBrush-Beta",
    },
    AppSpec {
        id: AppId::Shape,
        tab: LibraryTab::Apps,
        name: "OxyShape",
        description: "SDF modeling, Boolean operations, and mesh baking",
        accent: [108, 196, 243],
        repository: "OxyShape",
    },
    AppSpec {
        id: AppId::Character,
        tab: LibraryTab::Apps,
        name: "OxyCharacter",
        description: "Character creation, posing, and clothing",
        accent: [128, 205, 183],
        repository: "OxyCharacter",
    },
    AppSpec {
        id: AppId::Designer,
        tab: LibraryTab::Apps,
        name: "OxyDesigner",
        description: "Garment patterns, sewing, and cloth simulation",
        accent: [230, 171, 125],
        repository: "OxyDesigner",
    },
    AppSpec {
        id: AppId::Pixel,
        tab: LibraryTab::Apps,
        name: "OxyPixel",
        description: "Pixel art, animation, and sprite packing",
        accent: [190, 166, 235],
        repository: "oxypixel",
    },
    AppSpec {
        id: AppId::Layer,
        tab: LibraryTab::Apps,
        name: "OxyLayer",
        description: "Layered image editing, painting, and effects",
        accent: [240, 132, 156],
        repository: "oxylayer",
    },
    AppSpec {
        id: AppId::Convert,
        tab: LibraryTab::Tools,
        name: "OxyConvert",
        description: "Convert scripts and plugins into OxyBrush add-ons",
        accent: [129, 180, 229],
        repository: "OxyConvert",
    },
    AppSpec {
        id: AppId::Inspect,
        tab: LibraryTab::Tools,
        name: "OxyInspect",
        description: "Check models and sprite sheets before handoff",
        accent: [239, 151, 115],
        repository: "OxyInspect",
    },
];

pub fn usable_path(path: &Path) -> bool {
    if !path.is_absolute() {
        return false;
    }
    #[cfg(target_os = "linux")]
    if is_flatpak() {
        return host_shell(r#"test -f "$1" && test -x "$1""#)
            .arg(path)
            .status()
            .is_ok_and(|status| status.success());
    }
    #[cfg(target_os = "macos")]
    if is_bundle(path) {
        return bundle_executable(path).is_some_and(|executable| executable_file(&executable));
    }
    executable_file(path)
}

fn executable_file(path: &Path) -> bool {
    let Ok(metadata) = path.metadata() else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(windows)]
    {
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    }
    #[cfg(not(any(unix, windows)))]
    {
        true
    }
}

pub fn launch(path: &Path, arguments: &[&OsStr]) -> io::Result<Child> {
    if !usable_path(path) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Choose an installed app or executable.",
        ));
    }
    #[cfg(target_os = "linux")]
    if is_flatpak() {
        return host_shell(r#"cd "$1" || exit; app=$2; shift 2; exec "$app" "$@""#)
            .arg(path.parent().unwrap_or(Path::new("/")))
            .arg(path)
            .args(arguments)
            .spawn();
    }
    #[cfg(target_os = "macos")]
    if is_bundle(path) {
        let mut open = Command::new("/usr/bin/open");
        open.args(["-n", "-a"]).arg(path);
        if !arguments.is_empty() {
            open.arg("--args").args(arguments);
        }
        return open.spawn();
    }
    let mut command = Command::new(path);
    if let Some(folder) = path.parent() {
        command.current_dir(folder);
    }
    command.args(arguments).spawn()
}

pub fn is_flatpak() -> bool {
    cfg!(target_os = "linux") && Path::new("/.flatpak-info").is_file()
}

#[cfg(target_os = "linux")]
pub(crate) fn host_shell(script: &str) -> Command {
    let mut command = Command::new("flatpak-spawn");
    command.args(["--host", "--", "/bin/sh", "-c", script, "oxystudio"]);
    command
}

#[cfg(target_os = "macos")]
fn is_bundle(path: &Path) -> bool {
    path.is_dir()
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("app"))
}

#[cfg(target_os = "macos")]
fn bundle_info(path: &Path) -> Option<plist::Dictionary> {
    let plist = plist::Value::from_file(path.join("Contents/Info.plist")).ok()?;
    plist.into_dictionary()
}

#[cfg(target_os = "macos")]
fn bundle_executable(path: &Path) -> Option<PathBuf> {
    let info = bundle_info(path)?;
    let name = info.get("CFBundleExecutable")?.as_string()?;
    (Path::new(name).file_name()? == name).then(|| path.join("Contents/MacOS").join(name))
}

#[cfg(target_os = "macos")]
fn matches_channel(path: &Path, id: AppId) -> bool {
    if !matches!(id, AppId::Brush | AppId::BrushBeta) {
        return true;
    }
    bundle_info(path)
        .and_then(|info| {
            info.get("CFBundleGetInfoString")?
                .as_string()
                .map(str::to_owned)
        })
        .is_some_and(|info| {
            let beta = info.contains("-beta");
            beta == (id == AppId::BrushBeta)
        })
}

#[cfg(target_os = "linux")]
fn linux_command(id: AppId) -> &'static str {
    match id {
        AppId::Brush => "oxybrush-stable",
        AppId::BrushBeta => "oxybrush-beta",
        AppId::Character => "oxycharacter",
        AppId::Designer => "oxydesigner",
        AppId::Pixel => "oxypixel",
        AppId::Shape => "oxyshape",
        AppId::Layer => "oxylayer",
        AppId::Convert => "oxyconvert",
        AppId::Inspect => "oxyinspect",
    }
}

#[cfg(windows)]
pub(crate) fn windows_executable(id: AppId) -> &'static str {
    match id {
        AppId::Brush => "oxybrush.exe",
        AppId::BrushBeta => "oxybrush-beta.exe",
        AppId::Character => "oxycharacter.exe",
        AppId::Designer => "oxydesigner.exe",
        AppId::Pixel => "oxypixel.exe",
        AppId::Shape => "OxyShape.exe",
        AppId::Layer => "OxyLayer.exe",
        AppId::Convert => "oxyconvert.exe",
        AppId::Inspect => "oxyinspect.exe",
    }
}

#[cfg(windows)]
fn windows_registrations(id: AppId) -> impl Iterator<Item = (PathBuf, String)> {
    use winreg::{
        RegKey,
        enums::{
            HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
        },
    };

    let uninstall_key = match id {
        AppId::Brush => "{66DE57B5-04C1-4FDB-93CD-ED8EAEA50F14}_is1",
        AppId::BrushBeta => "{D90749BA-5889-4C51-BAB3-B61DBBDDEA90}_is1",
        AppId::Character => "{B3AF2E3F-0BC7-438B-994C-8F84C7FAE68E}_is1",
        AppId::Designer => "{10744E97-176A-4829-8CA2-420FAF4CFD17}_is1",
        AppId::Pixel => "OxyPixel",
        AppId::Shape => "{92471753-B892-4BDE-BF65-F636AA5BF0CF}_is1",
        AppId::Layer => "{FF9AE5D0-22BD-4E2A-824A-A675DF434CB8}_is1",
        AppId::Convert => "OxyConvert",
        AppId::Inspect => "{A12A179F-48BC-4F89-87A1-69041CCCDDB2}_is1",
    };
    let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{uninstall_key}");
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .into_iter()
        .flat_map(move |hive| {
            [KEY_WOW64_64KEY, KEY_WOW64_32KEY]
                .into_iter()
                .take(if matches!(id, AppId::Convert | AppId::Pixel) {
                    2
                } else {
                    1
                })
                .map(move |view| (hive, view))
        })
        .filter_map(move |(hive, view)| {
            RegKey::predef(hive)
                .open_subkey_with_flags(&key, KEY_READ | view)
                .ok()
        })
        .filter_map(move |key| {
            let folder: std::ffi::OsString = if id == AppId::Convert {
                // The NSIS installer records a quoted per-user location.
                let location: String = key.get_value("InstallLocation").ok()?;
                location.trim_matches('"').into()
            } else {
                key.get_value("InstallLocation").ok()?
            };
            let executable = PathBuf::from(folder).join(windows_executable(id));
            let display: String = key.get_value("DisplayVersion").unwrap_or_default();
            usable_path(&executable).then_some((executable, display))
        })
}

#[cfg(windows)]
pub(crate) fn windows_installation(
    id: AppId,
    version: Option<&semver::Version>,
) -> Option<PathBuf> {
    windows_registrations(id)
        .find(|(_, display)| {
            version.is_none_or(|version| matches_installed_version(id, display, version))
        })
        .map(|(path, _)| path)
}

pub(crate) fn native_version(id: AppId, path: &Path) -> Option<semver::Version> {
    #[cfg(windows)]
    {
        let (_, version) = windows_registrations(id).find(|(executable, _)| executable == path)?;
        let version = registered_version(id, &version);
        semver::Version::parse(version).ok()
    }
    #[cfg(target_os = "macos")]
    {
        let info = bundle_info(path)?;
        ["CFBundleGetInfoString", "CFBundleShortVersionString"]
            .into_iter()
            // OxyShape strips the alpha suffix from its numeric bundle version.
            // Only the full version can distinguish a prerelease from stable.
            .filter(|key| id != AppId::Shape || *key == "CFBundleGetInfoString")
            .filter_map(|key| info.get(key)?.as_string())
            .find_map(|version| semver::Version::parse(version).ok())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (id, path);
        None
    }
}

#[cfg(any(windows, test))]
fn registered_version(id: AppId, display: &str) -> &str {
    // The first OxyCharacter installer registered 0.0.1 without its alpha suffix.
    if id == AppId::Character && display == "0.0.1" {
        "0.0.1-alpha"
    } else {
        display
    }
}

#[cfg(any(windows, test))]
fn matches_installed_version(id: AppId, display: &str, version: &semver::Version) -> bool {
    semver::Version::parse(registered_version(id, display))
        .is_ok_and(|installed| installed == *version)
}

pub fn discover(id: AppId) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Some(path) = windows_installation(id, None) {
            return Some(path);
        }
        if id == AppId::Inspect
            && let Some(local) = env::var_os("LOCALAPPDATA")
        {
            let path = PathBuf::from(local).join("Programs/OxyInspect/oxyinspect.exe");
            if usable_path(&path) {
                return Some(path);
            }
        }
        let (folders, executable): (&[&str], &str) = match id {
            AppId::Brush => (&["ProgramW6432", "ProgramFiles"], "OxyBrush/oxybrush.exe"),
            AppId::BrushBeta => (
                &["ProgramW6432", "ProgramFiles"],
                "OxyBrush Beta/oxybrush-beta.exe",
            ),
            AppId::Character => (
                &["LOCALAPPDATA", "ProgramW6432", "ProgramFiles"],
                "OxyCharacter/oxycharacter.exe",
            ),
            AppId::Designer => (&["LOCALAPPDATA"], "OxyDesigner/oxydesigner.exe"),
            AppId::Pixel => (&["LOCALAPPDATA"], "OxyPixel/oxypixel.exe"),
            AppId::Shape => (&["LOCALAPPDATA"], "Programs/OxyShape/OxyShape.exe"),
            AppId::Layer => (&["LOCALAPPDATA"], "Programs/OxyLayer/OxyLayer.exe"),
            AppId::Convert => (&["LOCALAPPDATA"], "Programs/OxyConvert/oxyconvert.exe"),
            AppId::Inspect => (
                &["ProgramW6432", "ProgramFiles"],
                "OxyInspect/oxyinspect.exe",
            ),
        };
        folders
            .iter()
            .filter_map(env::var_os)
            .map(|root| PathBuf::from(root).join(executable))
            .find(|path| usable_path(path))
    }
    #[cfg(target_os = "macos")]
    {
        let applications = [
            env::var_os("HOME").map(|home| PathBuf::from(home).join("Applications")),
            Some("/Applications".into()),
        ];
        let bundles: &[&str] = match id {
            AppId::Brush => &["OxyBrush.app"],
            AppId::BrushBeta => &["OxyBrush Beta.app", "OxyBrush.app"],
            AppId::Character => &["OxyCharacter.app"],
            AppId::Designer => &["OxyDesigner.app"],
            AppId::Pixel => &["OxyPixel.app"],
            AppId::Shape => &["OxyShape.app"],
            AppId::Layer => &["OxyLayer.app"],
            AppId::Convert => &["OxyConvert.app"],
            AppId::Inspect => &["OxyInspect.app"],
        };
        applications
            .into_iter()
            .flatten()
            .flat_map(|root| bundles.iter().map(move |name| root.join(name)))
            .find(|path| usable_path(path) && matches_channel(path, id))
    }
    #[cfg(target_os = "linux")]
    {
        if is_flatpak() {
            use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
            let result = host_shell(r#"command -v "$1""#)
                .arg(linux_command(id))
                .output()
                .ok()?;
            if !result.status.success() {
                return None;
            }
            let path = PathBuf::from(OsStr::from_bytes(result.stdout.strip_suffix(b"\n")?));
            return usable_path(&path).then_some(path);
        }
        env::var_os("PATH").and_then(|path| {
            env::split_paths(&path)
                .map(|folder| folder.join(linux_command(id)))
                .find(|path| usable_path(path))
        })
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = id;
        None
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn matches_the_version_in_native_installer_registration() {
        let alpha = semver::Version::parse("0.0.1-alpha").unwrap();
        assert!(matches_installed_version(AppId::Character, "0.0.1", &alpha));
        assert!(!matches_installed_version(AppId::Brush, "0.0.1", &alpha));
        let beta = semver::Version::parse("5.0.0-beta.6").unwrap();
        assert!(matches_installed_version(
            AppId::BrushBeta,
            "5.0.0-beta.6",
            &beta
        ));
        assert!(!matches_installed_version(
            AppId::BrushBeta,
            "5.0.0-beta.5",
            &beta
        ));
    }

    use super::*;

    #[test]
    fn library_tabs_group_apps_and_tools() {
        let products = |tab| {
            APPS.iter()
                .filter(|app| app.tab == tab)
                .map(|app| app.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            products(LibraryTab::Apps),
            [
                AppId::Brush,
                AppId::BrushBeta,
                AppId::Shape,
                AppId::Character,
                AppId::Designer,
                AppId::Pixel,
                AppId::Layer,
            ]
        );
        assert_eq!(
            products(LibraryTab::Tools),
            [AppId::Convert, AppId::Inspect]
        );
    }

    #[test]
    fn paths_must_be_absolute_and_point_to_an_app() {
        assert!(!usable_path(Path::new("oxybrush")));
        assert!(!usable_path(&env::temp_dir()));
        assert!(usable_path(&env::current_exe().unwrap()));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_names_keep_stable_and_beta_separate() {
        assert_eq!(linux_command(AppId::Brush), "oxybrush-stable");
        assert_eq!(linux_command(AppId::BrushBeta), "oxybrush-beta");
        assert_eq!(linux_command(AppId::Shape), "oxyshape");
        assert_eq!(linux_command(AppId::Character), "oxycharacter");
        assert_eq!(linux_command(AppId::Designer), "oxydesigner");
        assert_eq!(linux_command(AppId::Layer), "oxylayer");
        assert_eq!(linux_command(AppId::Convert), "oxyconvert");
        assert_eq!(linux_command(AppId::Inspect), "oxyinspect");
    }
}
