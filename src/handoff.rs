//! File identity and ownership at the boundary between the tray and other apps.
use crate::job::{Input, Output};
use serde::{Deserialize, Serialize};
use std::os::unix::fs::PermissionsExt;
use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};
use tempfile::TempDir;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp(u64, u64, u64, i64, i64, i64, i64);
impl Stamp {
    pub fn read(path: &Path) -> Option<Self> {
        let m = path.metadata().ok()?;
        m.is_file().then_some(Self(
            m.dev(),
            m.ino(),
            m.len(),
            m.mtime(),
            m.mtime_nsec(),
            m.ctime(),
            m.ctime_nsec(),
        ))
    }
    pub fn check(self, path: &Path) -> Result<(), String> {
        if Self::read(path) == Some(self) {
            Ok(())
        } else {
            Err("File changed or missing. Add it again.".into())
        }
    }
}

pub struct Source {
    pub path: PathBuf,
    pub stamp: Option<Stamp>,
    pub from_drop: bool,
    pub file_ref: bool,
    pub tiff: bool,
    _private: Option<TempDir>,
}
impl Source {
    pub fn capture(input: Input, id: u64) -> Result<Self, &'static str> {
        let from_drop = matches!(input, Input::Drop(_));
        let file_ref = matches!(input, Input::Drop(_) | Input::ClipboardFile(_));
        let tiff = matches!(input, Input::Tiff(_));
        let name = input.name(id);
        let (path, dir) = match input {
            Input::Drop(path) | Input::ClipboardFile(path) => (path, None),
            Input::Image(bytes) | Input::Tiff(bytes) | Input::Data(_, bytes) => {
                let dir = tempfile::tempdir().map_err(|_| "Couldn't stage clipboard data")?;
                let mut path = dir.path().join(name);
                if tiff {
                    path.set_extension("tiff");
                }
                fs::write(&path, bytes).map_err(|_| "Couldn't save clipboard data")?;
                (path, Some(dir))
            }
        };
        let path = std::path::absolute(&path).map_err(|_| "Invalid path")?;
        Ok(Self {
            stamp: Stamp::read(&path),
            path,
            from_drop,
            file_ref,
            tiff,
            _private: dir,
        })
    }
    pub fn verify(&self) -> Result<(), String> {
        self.stamp
            .ok_or("File unavailable. Choose a local file.")?
            .check(&self.path)
    }
}

fn base() -> PathBuf {
    std::env::temp_dir().join("app.rustyclipper.handoffs")
}

pub fn cleanup() {
    cleanup_expired(base());
    // Older drags still point to their original paths until they expire.
    cleanup_expired(std::env::temp_dir().join("app.bloodyclipper.handoffs"));
    cleanup_expired(std::env::temp_dir().join("app.blooddrop.handoffs"));
}

fn cleanup_expired(root: PathBuf) {
    let Ok(dirs) = fs::read_dir(root) else {
        return;
    };
    for entry in dirs.flatten() {
        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let name = entry.file_name();
        let Some(deadline) = name
            .to_str()
            .and_then(|s| s.strip_prefix("share-"))
            .and_then(|s| s.split('-').next())
            .and_then(|s| s.parse::<u64>().ok())
        else {
            continue;
        };
        if deadline <= now() {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

// Independent copies keep an import alive even after Clear or Quit. On APFS
// the standard library can clone file data without reading it onto the UI heap.
pub fn snapshot(files: &[&Output], hours: u32) -> Result<Vec<PathBuf>, String> {
    if files.is_empty() {
        return Err("Select at least one item".into());
    }
    for file in files {
        file.verify()?;
    }
    let expires = now() + Duration::from_secs(hours.clamp(1, 168) as u64 * 3600).as_secs();
    let err = |_: std::io::Error| "Could not stage files. Check available space.".to_string();
    fs::create_dir_all(base()).map_err(err)?;
    fs::set_permissions(base(), fs::Permissions::from_mode(0o700)).map_err(err)?;
    let dir = tempfile::Builder::new()
        .prefix(&format!("share-{expires}-"))
        .tempdir_in(base())
        .map_err(err)?;
    let mut paths = Vec::new();
    for file in files {
        let mut dest = dir.path().join(file.path.file_name().ok_or("No filename")?);
        let mut n = 1;
        while dest.exists() {
            n += 1;
            let name = file.path.file_stem().unwrap_or_default().to_string_lossy();
            dest = dir
                .path()
                .join(format!("{name}-{n}.{}", crate::job::extension(&file.path)));
        }
        let copied = fs::copy(&file.path, &dest).map_err(err)?;
        file.verify()?;
        if copied != file.after as u64 {
            return Err("File changed during copy".into());
        }
        let mut perms = dest.metadata().map_err(err)?.permissions();
        perms.set_readonly(true);
        fs::set_permissions(&dest, perms).map_err(err)?;
        paths.push(dest);
    }
    let _ = dir.keep();
    Ok(paths)
}

#[test]
fn same_length_replacement_is_not_the_same_file() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("a.txt");
    fs::write(&file, b"one").unwrap();
    let stamp = Stamp::read(&file).unwrap();
    fs::write(tmp.path().join("other"), b"two").unwrap();
    fs::rename(tmp.path().join("other"), &file).unwrap();
    assert!(stamp.check(&file).is_err());
}
