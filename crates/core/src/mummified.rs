use crate::config::AppConfig;
use crate::error::{AetherError, AetherResult};
use crate::tracking::{current_unix_secs, format_unix_iso};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MummifiedChapter {
    pub id: String,
    pub series_name: String,
    pub original_folder_key: String,
    pub chapter_key: String,
    pub chapter_title: String,
    pub original_path: String,
    pub stored_path: String,
    pub format: String,
    pub size_bytes: u64,
    pub page_count: usize,
    pub mummified_at: u64,
    pub mummified_at_iso: String,
    pub thumb_file: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MummifiedStore {
    pub chapters: Vec<MummifiedChapter>,
}

fn dir_size_bytes(dir: &Path) -> u64 {
    let Ok(rd) = fs::read_dir(dir) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in rd.filter_map(Result::ok) {
        let p = entry.path();
        if p.is_dir() {
            total = total.saturating_add(dir_size_bytes(&p));
        } else if let Ok(m) = entry.metadata() {
            total = total.saturating_add(m.len());
        }
    }
    total
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> AetherResult<()> {
    fs::create_dir_all(dst).map_err(|source| AetherError::Io {
        path: dst.to_path_buf(),
        source,
    })?;
    let rd = fs::read_dir(src).map_err(|source| AetherError::Io {
        path: src.to_path_buf(),
        source,
    })?;
    for entry in rd.filter_map(Result::ok) {
        let p = entry.path();
        let name = entry.file_name();
        let target = dst.join(name);
        if p.is_dir() {
            copy_dir_recursive(&p, &target)?;
        } else if p.is_file() {
            fs::copy(&p, &target).map_err(|source| AetherError::Io {
                path: target,
                source,
            })?;
        }
    }
    Ok(())
}

impl MummifiedStore {
    pub fn storage_dir() -> PathBuf {
        AppConfig::project_dirs()
            .map(|d| d.data_local_dir().join("mummified"))
            .unwrap_or_else(|| PathBuf::from(".aetherview_mummified"))
    }

    pub fn index_path() -> PathBuf {
        Self::storage_dir().join("index.json")
    }

    pub fn thumbs_dir() -> PathBuf {
        Self::storage_dir().join("thumbs")
    }

    pub fn id_for_path(original_path: &Path) -> String {
        let canon = fs::canonicalize(original_path).unwrap_or_else(|_| original_path.to_path_buf());
        let mut hasher = Sha256::new();
        hasher.update(canon.to_string_lossy().as_bytes());
        let hex = format!("{:x}", hasher.finalize());
        hex[..16].to_string()
    }

    pub fn load() -> Self {
        Self::load_from(&Self::index_path())
    }

    pub fn load_from(index_path: &Path) -> Self {
        if let Ok(raw) = fs::read_to_string(index_path) {
            if let Ok(store) = serde_json::from_str::<MummifiedStore>(&raw) {
                return store;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> AetherResult<()> {
        self.save_to(&Self::index_path())
    }

    pub fn save_to(&self, index_path: &Path) -> AetherResult<()> {
        if let Some(parent) = index_path.parent() {
            fs::create_dir_all(parent).map_err(|source| AetherError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| AetherError::ConfigError(e.to_string()))?;
        let tmp = index_path.with_extension("json.tmp");
        fs::write(&tmp, &json).map_err(|source| AetherError::Io {
            path: tmp.clone(),
            source,
        })?;
        fs::rename(&tmp, index_path).map_err(|source| AetherError::Io {
            path: index_path.to_path_buf(),
            source,
        })?;
        Ok(())
    }

    pub fn is_path_mummified(&self, original_path: &Path) -> bool {
        let id = Self::id_for_path(original_path);
        let canon = fs::canonicalize(original_path)
            .unwrap_or_else(|_| original_path.to_path_buf())
            .to_string_lossy()
            .to_string();
        self.chapters
            .iter()
            .any(|c| c.id == id || c.original_path == canon || c.stored_path == canon)
    }

    pub fn find_by_id(&self, id: &str) -> Option<&MummifiedChapter> {
        self.chapters.iter().find(|c| c.id == id)
    }

    pub fn mummify_chapter(
        original_path: &Path,
        series_name: &str,
        chapter_title: &str,
        format: &str,
        page_count: usize,
        thumb_jpeg: Option<&[u8]>,
    ) -> AetherResult<MummifiedChapter> {
        Self::mummify_chapter_in(
            &Self::storage_dir(),
            original_path,
            series_name,
            chapter_title,
            format,
            page_count,
            thumb_jpeg,
        )
    }

    pub fn mummify_chapter_in(
        base_dir: &Path,
        original_path: &Path,
        series_name: &str,
        chapter_title: &str,
        format: &str,
        page_count: usize,
        thumb_jpeg: Option<&[u8]>,
    ) -> AetherResult<MummifiedChapter> {
        let canon = fs::canonicalize(original_path).unwrap_or_else(|_| original_path.to_path_buf());
        if !canon.exists() {
            return Err(AetherError::Io {
                path: canon,
                source: std::io::Error::new(std::io::ErrorKind::NotFound, "Chapter path not found"),
            });
        }

        let id = Self::id_for_path(&canon);
        let item_dir = base_dir.join(&id);
        let thumbs_dir = base_dir.join("thumbs");
        fs::create_dir_all(&item_dir).map_err(|source| AetherError::Io {
            path: item_dir.clone(),
            source,
        })?;

        let file_name = canon
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("{id}.{format}"));

        let (stored_path, size_bytes) = if canon.is_dir() {
            let dst_dir = item_dir.join(&file_name);
            let tmp_dir = item_dir.join(format!("{file_name}.tmp"));
            if tmp_dir.exists() {
                let _ = fs::remove_dir_all(&tmp_dir);
            }
            copy_dir_recursive(&canon, &tmp_dir)?;
            if dst_dir.exists() {
                let _ = fs::remove_dir_all(&dst_dir);
            }
            fs::rename(&tmp_dir, &dst_dir).map_err(|source| AetherError::Io {
                path: dst_dir.clone(),
                source,
            })?;
            let sz = dir_size_bytes(&dst_dir);
            (dst_dir, sz)
        } else {
            let dst_file = item_dir.join(&file_name);
            let tmp_file = item_dir.join(format!("{file_name}.tmp"));
            fs::copy(&canon, &tmp_file).map_err(|source| AetherError::Io {
                path: tmp_file.clone(),
                source,
            })?;
            fs::rename(&tmp_file, &dst_file).map_err(|source| AetherError::Io {
                path: dst_file.clone(),
                source,
            })?;
            let sz = fs::metadata(&dst_file).map(|m| m.len()).unwrap_or(0);
            (dst_file, sz)
        };

        let thumb_file = if let Some(bytes) = thumb_jpeg {
            fs::create_dir_all(&thumbs_dir).map_err(|source| AetherError::Io {
                path: thumbs_dir.clone(),
                source,
            })?;
            let fname = format!("{id}.jpg");
            let tp = thumbs_dir.join(&fname);
            let _ = fs::write(&tp, bytes);
            Some(fname)
        } else {
            None
        };

        let original_folder_key = canon
            .parent()
            .map(|p| {
                fs::canonicalize(p)
                    .unwrap_or_else(|_| p.to_path_buf())
                    .to_string_lossy()
                    .to_string()
            })
            .unwrap_or_default();
        let now = current_unix_secs();
        let chapter = MummifiedChapter {
            id: id.clone(),
            series_name: series_name.to_string(),
            original_folder_key,
            chapter_key: file_name,
            chapter_title: chapter_title.to_string(),
            original_path: canon.to_string_lossy().to_string(),
            stored_path: stored_path.to_string_lossy().to_string(),
            format: format.to_string(),
            size_bytes,
            page_count,
            mummified_at: now,
            mummified_at_iso: format_unix_iso(now),
            thumb_file,
        };

        let index_path = base_dir.join("index.json");
        let mut store = Self::load_from(&index_path);
        if let Some(existing) = store.chapters.iter_mut().find(|c| c.id == id) {
            let kept_thumb = chapter.thumb_file.clone().or_else(|| existing.thumb_file.clone());
            *existing = chapter.clone();
            existing.thumb_file = kept_thumb;
        } else {
            store.chapters.push(chapter.clone());
        }
        store.chapters.sort_by(|a, b| b.mummified_at.cmp(&a.mummified_at));
        store.save_to(&index_path)?;

        Ok(chapter)
    }

    pub fn remove_mummified(&mut self, id: &str) -> AetherResult<bool> {
        self.remove_mummified_in(&Self::storage_dir(), id)
    }

    pub fn remove_mummified_in(&mut self, base_dir: &Path, id: &str) -> AetherResult<bool> {
        if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
            return Ok(false);
        }
        let Some(pos) = self.chapters.iter().position(|c| c.id == id) else {
            return Ok(false);
        };
        let removed = self.chapters.remove(pos);
        let item_dir = base_dir.join(id);
        if item_dir.exists() {
            let _ = fs::remove_dir_all(&item_dir);
        }
        if let Some(tf) = removed.thumb_file {
            if !tf.contains('/') && !tf.contains('\\') && !tf.contains("..") {
                let _ = fs::remove_file(base_dir.join("thumbs").join(tf));
            }
        }
        self.save_to(&base_dir.join("index.json"))?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mummify_file_and_folder_survive_original_deletion() {
        let tmp = std::env::temp_dir().join(format!("aether_mum_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let src_series = tmp.join("SeriesA");
        let store_dir = tmp.join("mummified");
        fs::create_dir_all(&src_series).unwrap();

        let ch_file = src_series.join("Ch 01.cbz");
        fs::write(&ch_file, b"cbz-payload-12345").unwrap();
        let ch_folder = src_series.join("Ch 02");
        fs::create_dir_all(&ch_folder).unwrap();
        fs::write(ch_folder.join("001.png"), b"png-bytes").unwrap();

        let m1 = MummifiedStore::mummify_chapter_in(
            &store_dir,
            &ch_file,
            "SeriesA",
            "Ch 01",
            "cbz",
            20,
            Some(b"jpg"),
        )
        .unwrap();
        let m2 = MummifiedStore::mummify_chapter_in(
            &store_dir,
            &ch_folder,
            "SeriesA",
            "Ch 02",
            "images",
            1,
            None,
        )
        .unwrap();

        // Delete originals completely
        fs::remove_dir_all(&src_series).unwrap();
        assert!(!ch_file.exists());
        assert!(!ch_folder.exists());

        // Mummified copies survive intact
        let mut loaded = MummifiedStore::load_from(&store_dir.join("index.json"));
        assert_eq!(loaded.chapters.len(), 2);
        assert_eq!(fs::read(&m1.stored_path).unwrap(), b"cbz-payload-12345");
        assert_eq!(
            fs::read(Path::new(&m2.stored_path).join("001.png")).unwrap(),
            b"png-bytes"
        );
        assert!(store_dir.join("thumbs").join(format!("{}.jpg", m1.id)).is_file());

        // Cleanup removes files and index entry
        assert!(loaded.remove_mummified_in(&store_dir, &m1.id).unwrap());
        assert!(!Path::new(&m1.stored_path).exists());
        assert_eq!(loaded.chapters.len(), 1);

        let _ = fs::remove_dir_all(&tmp);
    }
}
