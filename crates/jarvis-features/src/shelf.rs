//! 置物架：只记录文件位置，不复制文件本体。

use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct Shelf {
    pub items: Vec<PathBuf>,
}

impl Shelf {
    pub fn load(data_dir: &Path) -> Self {
        let mut s = Self::default();
        if let Ok(text) = fs::read_to_string(data_dir.join("shelf.txt")) {
            for line in text.lines() {
                let p = PathBuf::from(line.trim());
                if !line.trim().is_empty() && !s.items.contains(&p) {
                    s.items.push(p);
                }
            }
        }
        s
    }

    pub fn save(&self, data_dir: &Path) {
        let body: String = self
            .items
            .iter()
            .map(|p| format!("{}\n", p.display()))
            .collect();
        let path = data_dir.join("shelf.txt");
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = atomic_write(&path, body.as_bytes());
    }

    /// 原工具的做法：记录文件所在位置，不复制文件本体（官网说明
    /// "the shelf remembers where your files live"）。
    pub fn add(&mut self, src: &Path, data_dir: &Path) -> std::io::Result<()> {
        if !src.exists() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "文件不存在",
            ));
        }
        if !self.items.iter().any(|p| p == src) {
            self.items.push(src.to_path_buf());
            self.save(data_dir);
        }
        Ok(())
    }

    pub fn remove(&mut self, p: &Path, data_dir: &Path) {
        self.items.retain(|item| item != p);
        self.save(data_dir);
    }

    pub fn clear(&mut self, data_dir: &Path) {
        self.items.clear();
        self.save(data_dir);
    }
}

fn atomic_write(path: &Path, body: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let mut name = path
        .file_name()
        .ok_or_else(|| std::io::Error::other("missing file name"))?
        .to_os_string();
    name.push(format!(".{}-{}.tmp", std::process::id(), SERIAL.fetch_add(1, Ordering::Relaxed)));
    let tmp = path.with_file_name(name);
    let result = (|| {
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(body)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if result.is_err() { let _ = fs::remove_file(&tmp); }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shelf_deduplicates_removes_and_preserves_original_file() {
        let dir = std::env::temp_dir().join(format!("jarvis-shelf-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("demo.txt");
        fs::write(&file, b"x").unwrap();
        let data = dir.join("data");
        let mut shelf = Shelf::default();
        shelf.add(&file, &data).unwrap();
        shelf.add(&file, &data).unwrap();
        assert_eq!(shelf.items, vec![file.clone()]);
        assert_eq!(Shelf::load(&data).items, shelf.items);
        shelf.remove(&file, &data);
        assert!(shelf.items.is_empty());
        assert!(file.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
