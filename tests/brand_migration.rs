//! Exercise the first-start and environment override paths in independent processes.
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn dirs(base: &Path) -> (PathBuf, PathBuf) {
    if cfg!(windows) {
        (base.join("Jarvis"), base.join("Qiyu"))
    } else if cfg!(target_os = "macos") {
        (
            base.join("Library/Application Support/Jarvis"),
            base.join("Library/Application Support/Qiyu"),
        )
    } else {
        (
            base.join(".local/share/jarvis"),
            base.join(".local/share/qiyu"),
        )
    }
}

#[test]
fn first_start_and_legacy_overrides() {
    if let Some(base) = env::var_os("QIYU_FIXTURE_ROOT") {
        let base = PathBuf::from(base);
        let (old, new) = dirs(&base);
        let selected = env::var_os("QIYU_DATA_DIR")
            .or_else(|| env::var_os("JARVIS_DATA_DIR"))
            .or_else(|| env::var_os("DAOZAI_DATA_DIR"))
            .map(PathBuf::from);
        assert_eq!(
            qiyu::model::config_dir(),
            selected.clone().unwrap_or(old.clone())
        );
        qiyu::profile::prepare();
        assert_eq!(
            qiyu::model::config_dir(),
            selected.clone().unwrap_or(new.clone())
        );
        if selected.is_none() {
            assert_eq!(fs::read(new.join("todo.txt")).unwrap(), b"fixture");
            assert!(old.join("todo.txt").is_file());
        } else {
            assert!(!new.exists());
        }
        return;
    }
    for vars in [
        &["QIYU_DATA_DIR", "JARVIS_DATA_DIR", "DAOZAI_DATA_DIR"][..],
        &["JARVIS_DATA_DIR", "DAOZAI_DATA_DIR"][..],
        &["DAOZAI_DATA_DIR"][..],
        &[][..],
    ] {
        let sandbox = tempfile::tempdir().unwrap();
        let base = sandbox.path();
        let (old, _) = dirs(base);
        fs::create_dir_all(&old).unwrap();
        fs::write(
            old.join("settings.txt"),
            "pet=1\nisland_shape=notch\ndock=top\n",
        )
        .unwrap();
        fs::write(old.join("todo.txt"), "fixture").unwrap();
        let mut cmd = Command::new(env::current_exe().unwrap());
        cmd.args(["--exact", "first_start_and_legacy_overrides"])
            .env("QIYU_FIXTURE_ROOT", base)
            .env("APPDATA", base)
            .env("HOME", base);
        for key in ["QIYU_DATA_DIR", "JARVIS_DATA_DIR", "DAOZAI_DATA_DIR"] {
            cmd.env_remove(key);
        }
        for key in vars {
            cmd.env(key, base.join(key));
        }
        assert!(cmd.status().unwrap().success());
    }
}
