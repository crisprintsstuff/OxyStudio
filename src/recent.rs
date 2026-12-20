//! Read local product histories without changing their preferences.

use crate::catalog::{self, AppId};
use eframe::egui;
use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    sync::mpsc,
};

const MAX_HISTORY_BYTES: u64 = 1024 * 1024;
const MAX_PER_APP: usize = 8;

pub struct Entry {
    pub path: PathBuf,
    pub available: bool,
}

type Histories = BTreeMap<AppId, Vec<Entry>>;

#[derive(Default)]
pub struct Library {
    pub entries: Histories,
    pending: Option<mpsc::Receiver<Histories>>,
}

impl Library {
    pub fn refresh(&mut self, character: Option<PathBuf>, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        let (send, receive) = mpsc::channel();
        let ctx = ctx.clone();
        self.pending = Some(receive);
        std::thread::spawn(move || {
            let _ = send.send(load(character.as_deref()));
            ctx.request_repaint();
        });
    }

    pub fn checking(&self) -> bool {
        self.pending.is_some()
    }

    pub fn poll(&mut self) {
        let Some(receive) = &self.pending else { return };
        match receive.try_recv() {
            Ok(entries) => self.entries = entries,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {}
        }
        self.pending = None;
    }
}

fn load(character: Option<&Path>) -> Histories {
    [
        AppId::Brush,
        AppId::BrushBeta,
        AppId::Character,
        AppId::Convert,
    ]
    .into_iter()
    .map(|app| {
        let mut entries: Vec<Entry> = Vec::new();
        for file in history_paths(app, character) {
            for path in read_history(&file).map_or_else(Vec::new, |bytes| parse(app, &bytes)) {
                if entries.iter().all(|entry| entry.path != path) {
                    entries.push(Entry {
                        available: is_file(&path),
                        path,
                    });
                    if entries.len() == MAX_PER_APP {
                        break;
                    }
                }
            }
            if entries.len() == MAX_PER_APP {
                break;
            }
        }
        (app, entries)
    })
    .collect()
}

fn history_paths(app: AppId, character: Option<&Path>) -> Vec<PathBuf> {
    let (root, relative) = match app {
        AppId::Brush | AppId::BrushBeta => {
            let folder = if cfg!(windows) {
                "OxyBrush"
            } else {
                "oxybrush"
            };
            let file = if app == AppId::Brush {
                "settings.txt"
            } else {
                "settings-beta.txt"
            };
            (dirs::config_dir(), Path::new(folder).join(file))
        }
        AppId::Character => {
            if let Some(root) = std::env::var_os("OXY_USER_DIR")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
            {
                return vec![root.join("recent.json")];
            }
            if let Some(parent) = character.and_then(Path::parent)
                && !cfg!(target_os = "macos")
                && is_file(&parent.join("portable"))
            {
                return vec![parent.join("user/recent.json")];
            }
            let root = if cfg!(windows) {
                dirs::config_dir()
            } else {
                dirs::data_local_dir()
            };
            let folder = if cfg!(target_os = "linux") {
                "oxycharacter"
            } else {
                "OxyCharacter"
            };
            (root, Path::new(folder).join("recent.json"))
        }
        AppId::Inspect | AppId::Designer | AppId::Pixel | AppId::Layer | AppId::Shape => {
            return Vec::new();
        }
        AppId::Convert => (
            dirs::data_local_dir(),
            PathBuf::from("OxyConvert/recent.json"),
        ),
    };
    let mut paths: Vec<_> = root.map(|root| root.join(&relative)).into_iter().collect();
    if cfg!(target_os = "linux")
        && let Some(home) = dirs::home_dir()
    {
        let (host, sandbox) = match app {
            AppId::Brush | AppId::BrushBeta => (
                ".config",
                Some(".var/app/io.github.crisprintsstuff.OxyBrush/config"),
            ),
            AppId::Character => (
                ".local/share",
                Some(".var/app/io.github.crisprintsstuff.OxyCharacter/data"),
            ),
            AppId::Convert
            | AppId::Inspect
            | AppId::Designer
            | AppId::Pixel
            | AppId::Layer
            | AppId::Shape => (".local/share", None),
        };
        if catalog::is_flatpak() {
            paths.push(home.join(host).join(&relative));
        }
        if let Some(sandbox) = sandbox {
            paths.push(home.join(sandbox).join(relative));
        }
    }
    paths.dedup();
    paths
}

fn read_history(path: &Path) -> Option<Vec<u8>> {
    #[cfg(target_os = "linux")]
    if catalog::is_flatpak() {
        let output = catalog::host_shell(r#"test -f "$1" && head -c "$2" -- "$1""#)
            .arg(path)
            .arg((MAX_HISTORY_BYTES + 1).to_string())
            .output()
            .ok()?;
        return (output.status.success() && output.stdout.len() as u64 <= MAX_HISTORY_BYTES)
            .then_some(output.stdout);
    }
    if !path.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(MAX_HISTORY_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= MAX_HISTORY_BYTES).then_some(bytes)
}

pub fn is_file(path: &Path) -> bool {
    #[cfg(target_os = "linux")]
    if catalog::is_flatpak() {
        return catalog::host_shell(r#"test -f "$1""#)
            .arg(path)
            .status()
            .is_ok_and(|status| status.success());
    }
    fs::metadata(path).is_ok_and(|info| info.is_file())
}

fn supported(app: AppId, path: &Path) -> bool {
    let extensions: &[&str] = match app {
        AppId::Brush | AppId::BrushBeta => &[
            "oxb", "obj", "stl", "ply", "gltf", "glb", "fbx", "ztl", "zbr", "goz",
        ],
        AppId::Character => &["oxyc", "ccavatar"],
        AppId::Inspect | AppId::Designer | AppId::Pixel | AppId::Layer | AppId::Shape => &[],
        AppId::Convert => &["txt", "zsc", "py", "js", "json", "oxyaddon", "zip"],
    };
    path.is_absolute()
        && path.extension().is_some_and(|ext| {
            extensions
                .iter()
                .any(|allowed| ext.eq_ignore_ascii_case(allowed))
        })
}

fn parse(app: AppId, bytes: &[u8]) -> Vec<PathBuf> {
    let paths = match app {
        AppId::Brush | AppId::BrushBeta => std::str::from_utf8(bytes)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.split_once('='))
            .filter(|(key, _)| key.trim() == "recent")
            .map(|(_, path)| PathBuf::from(path.trim()))
            .collect(),
        AppId::Inspect | AppId::Designer | AppId::Pixel | AppId::Layer | AppId::Shape => Vec::new(),
        AppId::Character | AppId::Convert => {
            serde_json::from_slice::<Vec<PathBuf>>(bytes).unwrap_or_default()
        }
    };
    paths
        .into_iter()
        .filter(|path| supported(app, path))
        .collect()
}

pub fn arguments(app: AppId, file: &Path) -> Vec<&OsStr> {
    let path = file.as_os_str();
    match app {
        AppId::Brush
        | AppId::BrushBeta
        | AppId::Inspect
        | AppId::Designer
        | AppId::Pixel
        | AppId::Layer
        | AppId::Shape => {
            vec![path]
        }
        AppId::Character => vec![OsStr::new("--open"), path],
        AppId::Convert => vec![OsStr::new("open"), path],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_supported_recent_paths_from_the_settings() {
        let root = std::env::current_dir().unwrap();
        let valid = root.join("Dragon = v2.oxb");
        let text = format!(
            "recent = {}\nrecent = relative.oxb\nrecent = {}\nsession_file = {}\n",
            valid.display(),
            root.join("addon.oxyaddon").display(),
            root.join("hidden.oxb").display()
        );
        assert_eq!(parse(AppId::BrushBeta, text.as_bytes()), [valid]);
    }

    #[test]
    fn preserves_each_apps_launch_arguments() {
        let path = Path::new("a name with spaces.oxyc");
        assert_eq!(
            arguments(AppId::Character, path),
            [OsStr::new("--open"), path.as_os_str()]
        );
        assert_eq!(arguments(AppId::BrushBeta, path), [path.as_os_str()]);
        assert_eq!(
            arguments(AppId::Convert, path),
            [OsStr::new("open"), path.as_os_str()]
        );
    }
}
