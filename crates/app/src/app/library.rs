use super::messages::{ActiveContentType, LibraryEntry, LibraryItemKind, Message};
use super::AetherApp;
use aether_archive::CbzDocument;
use aether_core::{natural_cmp, AppConfig, AppMode};
use aether_image::FormatRegistry;
use aether_pdf::PdfDocumentHandle;
use iced::Task;
use std::fs;
use std::path::{Path, PathBuf};

/// Scans a directory for `.cbz`, `.pdf`, and direct subdirectories containing images,
/// returning them naturally sorted (`ch 1`, `ch 2`, `ch 10`).
pub fn scan_library_entries(dir: &Path, config: &AppConfig) -> Vec<LibraryEntry> {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut entries = Vec::new();
    for item in read_dir.filter_map(Result::ok) {
        let path = item.path();
        let file_name = item.file_name().to_string_lossy().to_string();
        if file_name.starts_with('.') {
            continue;
        }

        if path.is_dir() {
            if folder_contains_supported_image(&path) {
                entries.push(LibraryEntry {
                    saved_page: config.get_bookmark(&path),
                    title: file_name,
                    kind: LibraryItemKind::ImageFolder,
                    path,
                });
            }
        } else if path.is_file() {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if ext == "cbz" {
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or(file_name);
                entries.push(LibraryEntry {
                    saved_page: config.get_bookmark(&path),
                    title: stem,
                    kind: LibraryItemKind::Cbz,
                    path,
                });
            } else if ext == "pdf" {
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or(file_name);
                entries.push(LibraryEntry {
                    saved_page: config.get_bookmark(&path),
                    title: stem,
                    kind: LibraryItemKind::Pdf,
                    path,
                });
            }
        }
    }

    entries.sort_by(|a, b| natural_cmp(&a.title, &b.title));
    entries
}

fn folder_contains_supported_image(dir: &Path) -> bool {
    let Ok(rd) = fs::read_dir(dir) else {
        return false;
    };
    rd.filter_map(Result::ok)
        .any(|e| {
            let p = e.path();
            p.is_file() && FormatRegistry::is_supported_image_extension(&p)
        })
}

fn first_image_in_folder(dir: &Path) -> Option<PathBuf> {
    let rd = fs::read_dir(dir).ok()?;
    let mut imgs: Vec<PathBuf> = rd
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && FormatRegistry::is_supported_image_extension(p))
        .collect();
    imgs.sort_by(|a, b| {
        natural_cmp(
            &a.file_name().unwrap_or_default().to_string_lossy(),
            &b.file_name().unwrap_or_default().to_string_lossy(),
        )
    });
    imgs.into_iter().next()
}

impl AetherApp {
    pub fn discover_sibling_chapters(&mut self, active_path: &Path) {
        let Some(parent) = active_path.parent() else {
            return;
        };
        let entries = scan_library_entries(parent, &self.config);
        if entries.is_empty() {
            self.library_root = None;
            self.library_items.clear();
            self.current_library_index = None;
            return;
        }
        self.current_library_index = entries.iter().position(|e| e.path == active_path);
        self.library_root = Some(parent.to_path_buf());
        self.library_items = entries;
    }

    pub fn open_library_folder(&mut self, dir: &Path) -> Task<Message> {
        let items = scan_library_entries(dir, &self.config);
        if items.is_empty() {
            return Task::none();
        }
        self.reset_document_view_state();
        self.pdf_doc = None;
        self.cbz_doc = None;
        self.ocr_result = None;
        self.selected_ocr_words.clear();
        self.directory_files.clear();
        self.active_surface = None;
        self.base_surface = None;
        self.library_root = Some(dir.to_path_buf());
        self.library_items = items;
        self.current_library_index = None;
        self.library_filter.clear();
        self.content_type = ActiveContentType::Library;
        self.mode = AppMode::ImageViewer;
        self.config.show_sidebar = false;
        self.config.show_info_panel = false;
        self.schedule_library_covers()
    }

    pub fn schedule_library_covers(&mut self) -> Task<Message> {
        let mut tasks = Vec::new();
        for entry in self.library_items.iter().take(48) {
            if self.library_covers.contains_key(&entry.path)
                || !self.library_inflight_covers.insert(entry.path.clone())
            {
                continue;
            }
            let path = entry.path.clone();
            let kind = entry.kind;
            let sem = self.doc_thumb_semaphore.clone();
            let img_eng = self.image_engine.clone();

            tasks.push(Task::perform(
                async move {
                    let Ok(_permit) = sem.acquire_owned().await else {
                        return (path, None);
                    };
                    let p_clone = path.clone();
                    let res = tokio::task::spawn_blocking(move || match kind {
                        LibraryItemKind::Cbz => CbzDocument::open(&p_clone)
                            .ok()
                            .and_then(|d| d.decode_thumbnail(0, 240, &img_eng).ok()),
                        LibraryItemKind::Pdf => PdfDocumentHandle::open(&p_clone)
                            .ok()
                            .and_then(|d| d.render_thumbnail(0, 240).ok()),
                        LibraryItemKind::ImageFolder => first_image_in_folder(&p_clone)
                            .and_then(|first| img_eng.generate_thumbnail(&first, 240).ok()),
                    })
                    .await
                    .ok()
                    .flatten();
                    (path, res)
                },
                |(path, opt)| match opt {
                    Some((width, height, rgba)) => Message::LibraryCoverReady {
                        path,
                        width,
                        height,
                        rgba,
                    },
                    None => Message::LibraryCoverFailed(path),
                },
            ));
        }
        if tasks.is_empty() {
            Task::none()
        } else {
            Task::batch(tasks)
        }
    }

    pub fn open_library_index(&mut self, idx: usize) -> Task<Message> {
        let Some(entry) = self.library_items.get(idx).cloned() else {
            return Task::none();
        };
        self.current_library_index = Some(idx);
        match entry.kind {
            LibraryItemKind::Cbz | LibraryItemKind::Pdf => self.load_path_command(entry.path),
            LibraryItemKind::ImageFolder => self.open_loose_images_in_folder(&entry.path),
        }
    }

    pub fn return_to_library(&mut self) -> Task<Message> {
        if let Some(root) = self.library_root.clone() {
            // Refresh bookmark progress from config when returning to library.
            for item in &mut self.library_items {
                item.saved_page = self.config.get_bookmark(&item.path);
            }
            self.reset_document_view_state();
            self.pdf_doc = None;
            self.cbz_doc = None;
            self.active_surface = None;
            self.base_surface = None;
            self.ocr_result = None;
            self.selected_ocr_words.clear();
            self.content_type = ActiveContentType::Library;
            self.mode = AppMode::ImageViewer;
            self.config.show_sidebar = false;
            self.config.show_info_panel = false;
            let _ = root;
            return self.schedule_library_covers();
        }
        Task::none()
    }

    pub fn prev_chapter_entry(&self) -> Option<&LibraryEntry> {
        let cur = self.current_library_index?;
        cur.checked_sub(1).and_then(|i| self.library_items.get(i))
    }

    pub fn next_chapter_entry(&self) -> Option<&LibraryEntry> {
        let cur = self.current_library_index?;
        self.library_items.get(cur + 1)
    }

    pub fn current_chapter_entry(&self) -> Option<&LibraryEntry> {
        let cur = self.current_library_index?;
        self.library_items.get(cur)
    }

    pub fn open_loose_images_in_folder(&mut self, dir: &Path) -> Task<Message> {
        let Ok(entries) = fs::read_dir(dir) else {
            return Task::none();
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|d| d.path()))
            .filter(|p| p.is_file() && FormatRegistry::is_supported_image_extension(p))
            .collect();

        files.sort_by(|a, b| {
            natural_cmp(
                &a.file_name().unwrap_or_default().to_string_lossy(),
                &b.file_name().unwrap_or_default().to_string_lossy(),
            )
        });

        if let Some(first) = files.first().cloned() {
            self.directory_files = files;
            self.current_index = 0;
            self.image_thumbs.clear();
            self.inflight_image_thumbs.clear();
            return self.load_path_command(first);
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_and_naturally_sorts_mixed_chapters() {
        let tmp = std::env::temp_dir().join(format!("aether_lib_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("Chapter 10")).unwrap();
        fs::write(tmp.join("Chapter 10/01.jpg"), b"").unwrap();
        fs::write(tmp.join("Chapter 2.cbz"), b"").unwrap();
        fs::write(tmp.join("Chapter 1.pdf"), b"").unwrap();

        let cfg = AppConfig::default();
        let items = scan_library_entries(&tmp, &cfg);
        let names: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(names, vec!["Chapter 1", "Chapter 2", "Chapter 10"]);
        assert_eq!(items[0].kind, LibraryItemKind::Pdf);
        assert_eq!(items[1].kind, LibraryItemKind::Cbz);
        assert_eq!(items[2].kind, LibraryItemKind::ImageFolder);

        let _ = fs::remove_dir_all(&tmp);
    }
}
