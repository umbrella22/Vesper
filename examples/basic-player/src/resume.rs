use anyhow::Result;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

/// One atomic file per local video, so independent windows never rewrite each other's history.
pub(super) struct ResumeStore(pub Option<PathBuf>);

#[derive(Serialize, Deserialize)]
pub(super) struct Bookmark {
    pub path: PathBuf,
    position: Duration,
    size: u64,
    modified: Option<SystemTime>,
}

impl Bookmark {
    fn current(&self) -> bool {
        fs::metadata(&self.path).is_ok_and(|m| {
            m.is_file() && m.len() == self.size && m.modified().ok() == self.modified
        })
    }
}

impl Default for ResumeStore {
    fn default() -> Self {
        Self(dirs::data_local_dir().map(|p| p.join("Vesper").join("basic-player").join("resume")))
    }
}

impl ResumeStore {
    pub fn local_path(source: &str) -> Option<PathBuf> {
        let path = Path::new(source);
        let path = if path.is_absolute() {
            path.to_owned()
        } else {
            url::Url::parse(source).ok()?.to_file_path().ok()?
        };
        path.canonicalize().ok()
    }

    fn file(&self, path: &Path) -> Option<PathBuf> {
        let hash = Sha256::digest(path.as_os_str().as_encoded_bytes());
        Some(self.0.as_ref()?.join(format!("{}.json", hex::encode(hash))))
    }

    pub fn position(&self, path: &Path) -> Option<Duration> {
        let saved: Bookmark = serde_json::from_slice(&fs::read(self.file(path)?).ok()?).ok()?;
        (saved.path == path && saved.current()).then_some(saved.position)
    }

    pub fn latest(&self) -> Option<PathBuf> {
        fs::read_dir(self.0.as_ref()?)
            .ok()?
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|ext| ext == "json"))
            .filter_map(|e| {
                let bookmark: Bookmark = serde_json::from_slice(&fs::read(e.path()).ok()?).ok()?;
                bookmark
                    .current()
                    .then_some((e.metadata().ok()?.modified().ok()?, bookmark.path))
            })
            .max()
            .map(|(_, path)| path)
    }

    pub fn save(&self, path: &Path, position: Duration) -> Result<()> {
        let Some(target) = self.file(path) else {
            return Ok(());
        };
        let dir = target.parent().expect("bookmark has a directory");
        let metadata = fs::metadata(path)?;
        let bookmark = Bookmark {
            path: path.to_owned(),
            position,
            size: metadata.len(),
            modified: metadata.modified().ok(),
        };
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(&mut file, &bookmark)?;
        file.as_file().sync_all()?;
        file.persist(target)?;
        Ok(())
    }

    pub fn clear(&self, path: &Path) -> Result<()> {
        if let Some(file) = self.file(path)
            && let Err(error) = fs::remove_file(file)
            && error.kind() != ErrorKind::NotFound
        {
            return Err(error.into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resumes_only_the_same_local_file_and_retains_other_bookmarks() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = ResumeStore(Some(dir.path().join("bookmarks")));
        let first = dir.path().join("第一集.mp4");
        let second = dir.path().join("Episode 2.mp4");
        fs::write(&first, b"one")?;
        fs::write(&second, b"two")?;
        let pos = Duration::from_millis(23980);
        store.save(&first, pos)?;
        store.save(&second, pos)?;
        assert_eq!(store.position(&first), Some(pos));
        store.clear(&second)?;
        assert_eq!(store.latest(), Some(first.clone()));
        assert_eq!(store.position(&second), None);
        fs::write(&first, b"new material")?;
        assert_eq!(store.position(&first), None);
        assert_eq!(store.latest(), None);
        assert_eq!(ResumeStore::local_path("http://127.0.0.1/video"), None);
        assert_eq!(
            ResumeStore::local_path(url::Url::from_file_path(&second).unwrap().as_str()),
            Some(second.canonicalize()?)
        );
        Ok(())
    }
}
