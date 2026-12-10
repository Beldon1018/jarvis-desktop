//! Select the profile without touching disk until the desktop owns its instance locks.
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    sync::OnceLock,
};

pub(crate) fn override_dir() -> Option<PathBuf> {
    ["QIYU_DATA_DIR", "JARVIS_DATA_DIR", "DAOZAI_DATA_DIR"]
        .into_iter()
        .filter_map(env::var_os)
        .find(|p| !p.is_empty())
        .map(PathBuf::from)
}

fn default_dirs() -> (PathBuf, PathBuf) {
    #[cfg(windows)]
    let (root, new, old) = (
        env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| ".".into()),
        "Qiyu",
        "Jarvis",
    );
    #[cfg(target_os = "macos")]
    let (root, new, old) = match env::var_os("HOME") {
        Some(home) => (
            PathBuf::from(home).join("Library/Application Support"),
            "Qiyu",
            "Jarvis",
        ),
        None => (".".into(), ".qiyu", ".jarvis"),
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let (root, new, old) = match env::var_os("HOME") {
        Some(home) => (PathBuf::from(home).join(".local/share"), "qiyu", "jarvis"),
        None => (
            env::var_os("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| ".".into()),
            "Qiyu",
            "Jarvis",
        ),
    };
    (root.join(new), root.join(old))
}

fn is_link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        meta.is_symlink()
    }
}

// A directory called Jarvis is not evidence that it belongs to this application.
fn is_our_profile(old: &Path) -> bool {
    if !fs::symlink_metadata(old).is_ok_and(|m| m.is_dir() && !is_link(&m)) {
        return false;
    }
    let file = old.join("settings.txt");
    if !fs::symlink_metadata(&file)
        .is_ok_and(|m| m.is_file() && !is_link(&m) && m.len() < 1024 * 1024)
    {
        return false;
    }
    let Ok(text) = fs::read_to_string(file) else {
        return false;
    };
    let keys: Vec<_> = text
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|s| s.split_once('=').map(|(k, _)| k))
        .collect();
    keys.contains(&"island_shape") && keys.contains(&"dock") && keys.contains(&"pet")
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    for e in fs::read_dir(from)? {
        let e = e?;
        // Locks and IPC descriptors describe a running process, not user data.
        if matches!(
            e.file_name().to_str(),
            Some("jarvis.lock" | "qiyu.lock" | "notification-bridge.json")
        ) {
            continue;
        }
        let meta = fs::symlink_metadata(e.path())?;
        let dest = to.join(e.file_name());
        if is_link(&meta) {
            return Err(io::Error::other("profile contains a link"));
        }
        if meta.is_dir() {
            fs::create_dir(&dest)?;
            copy_tree(&e.path(), &dest)?;
        } else if meta.is_file() {
            fs::copy(e.path(), dest)?;
        } else {
            return Err(io::Error::other("profile contains a special file"));
        }
    }
    Ok(())
}

fn select(current: &Path, old: &Path, migrate: bool) -> PathBuf {
    // Never merge or overwrite a pre-existing destination. Keep the old profile intact,
    // including absolute shelf paths, so rollback and interrupted copies remain safe.
    if fs::symlink_metadata(current).is_ok() || !is_our_profile(old) {
        return current.to_owned();
    }
    if !migrate {
        return old.to_owned();
    }
    let copy = || -> io::Result<()> {
        let stage = tempfile::Builder::new()
            .prefix(".qiyu-upgrade-")
            .tempdir_in(current.parent().unwrap_or(Path::new(".")))?;
        copy_tree(old, stage.path())?;
        if current.try_exists()? {
            return Ok(());
        }
        fs::rename(stage.path(), current)
    };
    if copy().is_ok() {
        current.to_owned()
    } else {
        old.to_owned()
    }
}

static ACTIVE: OnceLock<PathBuf> = OnceLock::new();
pub fn config_dir() -> PathBuf {
    override_dir()
        .or_else(|| ACTIVE.get().cloned())
        .unwrap_or_else(|| {
            let (new, old) = default_dirs();
            select(&new, &old, false)
        })
}
/// Run once, only after acquiring the instance locks. Explicit profiles are never moved.
pub fn prepare() {
    if override_dir().is_none() {
        ACTIVE.get_or_init(|| {
            let (new, old) = default_dirs();
            select(&new, &old, true)
        });
    }
}
/// An explicitly isolated, pre-existing profile can be used to test the new binary
/// while the old desktop is still open. Never exempt a default/legacy override.
#[cfg(windows)]
pub fn check_previous_instance() -> bool {
    if env::var_os("JARVIS_DATA_DIR").is_some() || env::var_os("DAOZAI_DATA_DIR").is_some() {
        return true;
    }
    let Some(dir) = override_dir().and_then(|d| d.canonicalize().ok()) else {
        return true;
    };
    let (new, old) = default_dirs();
    [new, old]
        .iter()
        .filter_map(|d| d.canonicalize().ok())
        .any(|d| d == dir || dir.starts_with(d))
}
#[cfg(target_os = "macos")]
pub fn previous_lock() -> Option<PathBuf> {
    if let Some(root) = override_dir() {
        return Some(root.join("jarvis.lock"));
    }
    let (_, old) = default_dirs();
    is_our_profile(&old).then(|| old.join("jarvis.lock"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(root: &Path) -> (PathBuf, PathBuf) {
        let old = root.join("Jarvis");
        let new = root.join("Qiyu");
        fs::create_dir(&old).unwrap();
        fs::write(
            old.join("settings.txt"),
            "island_shape=notch\ndock=top\npet=1\nmascot_avatar=pixel\n",
        )
        .unwrap();
        (new, old)
    }
    #[test]
    fn migration_is_atomic_and_keeps_source_and_destination_preferences() {
        let tmp = tempfile::tempdir().unwrap();
        let (new, old) = fixture(tmp.path());
        fs::create_dir(old.join("credentials")).unwrap();
        fs::write(old.join("credentials/sealed"), [0, 175, 9]).unwrap();
        fs::write(old.join("jarvis.lock"), []).unwrap();
        assert_eq!(select(&new, &old, false), old);
        assert!(!new.exists());
        assert_eq!(select(&new, &old, true), new);
        assert!(!new.join("jarvis.lock").exists());
        assert_eq!(
            fs::read(new.join("credentials/sealed")).unwrap(),
            [0, 175, 9]
        );
        assert!(old.join("credentials/sealed").exists());
        fs::write(new.join("settings.txt"), "new preference").unwrap();
        select(&new, &old, true);
        assert_eq!(
            fs::read_to_string(new.join("settings.txt")).unwrap(),
            "new preference"
        );
    }
    #[test]
    fn fresh_install_does_not_adopt_another_apps_settings() {
        let tmp = tempfile::tempdir().unwrap();
        let (new, old) = fixture(tmp.path());
        fs::write(old.join("settings.txt"), "language=en\n").unwrap();
        assert_eq!(select(&new, &old, true), new);
        assert!(!new.exists());
    }
}
