use std::io;
use std::path::{Component, Path, PathBuf};

use async_trait::async_trait;

use crate::Storage;

#[derive(Debug, Clone)]
pub struct LocalDiskStorage {
    root: PathBuf,
}

impl LocalDiskStorage {
    pub fn new(root: impl Into<PathBuf>) -> io::Result<Self> {
        let root = root.into();
        std::fs::create_dir_all(&root)?;
        Ok(Self { root: root.canonicalize()? })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg.to_owned())
}

#[async_trait]
impl Storage for LocalDiskStorage {
    async fn save(&self, key: &str, bytes: &[u8]) -> io::Result<()> {
        let path = self.local_path(key)?;
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let tmp = path.with_extension("part");
        tokio::fs::write(&tmp, bytes).await?;
        tokio::fs::rename(&tmp, &path).await
    }

    async fn open(&self, key: &str) -> io::Result<tokio::fs::File> {
        tokio::fs::File::open(self.local_path(key)?).await
    }

    async fn delete(&self, key: &str) -> io::Result<()> {
        match tokio::fs::remove_file(self.local_path(key)?).await {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }

    async fn delete_prefix(&self, prefix: &str) -> io::Result<()> {
        match tokio::fs::remove_dir_all(self.local_path(prefix)?).await {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }

    fn local_path(&self, key: &str) -> io::Result<PathBuf> {
        if key.is_empty() || key.contains('\\') || key.contains('\0') {
            return Err(invalid("bad key"));
        }
        // A drive prefix like `C:` is a component on Windows but a plain name elsewhere, so reject
        // it by hand: keys stay portable and a dev database can move to the Linux VPS.
        if key.split('/').next().is_some_and(|first| first.contains(':')) {
            return Err(invalid("key escapes media root"));
        }
        let rel = Path::new(key);
        for part in rel.components() {
            if !matches!(part, Component::Normal(_)) {
                return Err(invalid("key escapes media root"));
            }
        }
        Ok(self.root.join(rel))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn saves_opens_and_rejects_traversal() {
        let dir = tempfile::tempdir().unwrap();
        let s = LocalDiskStorage::new(dir.path()).unwrap();
        s.save("audio/a/128.m4a", b"hi").await.unwrap();
        assert!(s.open("audio/a/128.m4a").await.is_ok());
        for bad in ["../etc/passwd", "/abs", "a/../../b", "C:/x", "a\\b", ""] {
            assert!(s.local_path(bad).is_err(), "{bad} must be rejected");
        }
        s.delete_prefix("audio/a").await.unwrap();
        assert!(s.open("audio/a/128.m4a").await.is_err());
    }
}
