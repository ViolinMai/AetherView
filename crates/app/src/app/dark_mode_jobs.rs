use aether_core::tracking::current_unix_secs;
use aether_core::{natural_cmp, AppConfig};
use aether_image::{apply_novel_dark_mode_rgba, DarkModeConfig};
use aether_pdf::PdfDocumentHandle;
use image::codecs::jpeg::JpegEncoder;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

pub const BACKUP_TTL_SECS: u64 = 3 * 86_400;

#[derive(Debug, Clone)]
pub struct DarkModeJobProgress {
    pub file_path: PathBuf,
    pub title: String,
    pub done_pages: Arc<AtomicUsize>,
    pub total_pages: Arc<AtomicUsize>,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Debug, Clone)]
pub struct DarkModeBackupEntry {
    pub original_path: String,
    pub backup_file: String,
    pub created_at: u64,
}

#[derive(Debug, Clone, Default)]
struct BackupManifest {
    entries: Vec<DarkModeBackupEntry>,
}

pub fn backups_dir() -> PathBuf {
    AppConfig::project_dirs()
        .map(|d| d.data_local_dir().join("dark_mode_backups"))
        .unwrap_or_else(|| PathBuf::from("aetherview_dark_mode_backups"))
}

fn manifest_path(dir: &Path) -> PathBuf {
    dir.join("manifest.json")
}

fn load_manifest(dir: &Path) -> BackupManifest {
    let Ok(raw) = fs::read_to_string(manifest_path(dir)) else {
        return BackupManifest::default();
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return BackupManifest::default();
    };
    let mut entries = Vec::new();
    if let Some(arr) = val.get("entries").and_then(Value::as_array) {
        for item in arr {
            let Some(orig) = item.get("original_path").and_then(Value::as_str) else {
                continue;
            };
            let Some(bak) = item.get("backup_file").and_then(Value::as_str) else {
                continue;
            };
            let created_at = item.get("created_at").and_then(Value::as_u64).unwrap_or(0);
            entries.push(DarkModeBackupEntry {
                original_path: orig.to_string(),
                backup_file: bak.to_string(),
                created_at,
            });
        }
    }
    BackupManifest { entries }
}

fn save_manifest(dir: &Path, manifest: &BackupManifest) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let arr: Vec<Value> = manifest
        .entries
        .iter()
        .map(|e| {
            json!({
                "original_path": e.original_path,
                "backup_file": e.backup_file,
                "created_at": e.created_at,
            })
        })
        .collect();
    let json = serde_json::to_string_pretty(&json!({ "entries": arr }))
        .map_err(|e| e.to_string())?;
    let tmp = dir.join("manifest.json.tmp");
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    fs::rename(&tmp, manifest_path(dir)).map_err(|e| e.to_string())?;
    Ok(())
}

fn canon_key(path: &Path) -> String {
    fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .to_string()
}

fn prune_expired_backups_in(dir: &Path, now_secs: u64) {
    if !dir.is_dir() {
        return;
    }
    let mut manifest = load_manifest(dir);
    let before = manifest.entries.len();
    manifest.entries.retain(|entry| {
        let bak_path = dir.join(&entry.backup_file);
        let expired = now_secs.saturating_sub(entry.created_at) > BACKUP_TTL_SECS;
        if expired || !bak_path.is_file() {
            let _ = fs::remove_file(&bak_path);
            false
        } else {
            true
        }
    });
    if manifest.entries.len() != before {
        let _ = save_manifest(dir, &manifest);
    }
}

/// Deletes any Dark Mode backup older than 3 days.
pub fn prune_expired_backups() {
    prune_expired_backups_in(&backups_dir(), current_unix_secs());
}

fn has_valid_dark_mode_backup_in(dir: &Path, path: &Path, now_secs: u64) -> bool {
    let key = canon_key(path);
    let manifest = load_manifest(dir);
    manifest.entries.iter().any(|entry| {
        entry.original_path == key
            && now_secs.saturating_sub(entry.created_at) <= BACKUP_TTL_SECS
            && dir.join(&entry.backup_file).is_file()
    })
}

/// Returns `true` if `path` has a valid light-mode backup created within the last 3 days.
pub fn has_valid_dark_mode_backup(path: &Path) -> bool {
    let dir = backups_dir();
    let now = current_unix_secs();
    prune_expired_backups_in(&dir, now);
    has_valid_dark_mode_backup_in(&dir, path, now)
}

fn restore_light_mode_backup_in(dir: &Path, path: &Path) -> Result<(), String> {
    let key = canon_key(path);
    let mut manifest = load_manifest(dir);
    let Some(pos) = manifest.entries.iter().position(|e| e.original_path == key) else {
        return Err("No light-mode backup found (may have expired after 3 days).".into());
    };
    let entry = manifest.entries[pos].clone();
    let bak_path = dir.join(&entry.backup_file);
    if !bak_path.is_file() {
        manifest.entries.remove(pos);
        let _ = save_manifest(dir, &manifest);
        return Err("Backup file is missing.".into());
    }

    let tmp_restore = path.with_extension("restore.tmp");
    fs::copy(&bak_path, &tmp_restore).map_err(|e| e.to_string())?;
    fs::rename(&tmp_restore, path).map_err(|e| {
        let _ = fs::remove_file(&tmp_restore);
        e.to_string()
    })?;
    let _ = fs::remove_file(&bak_path);
    manifest.entries.remove(pos);
    let _ = save_manifest(dir, &manifest);
    Ok(())
}

/// Restores the original light-mode file atomically from its 3-day backup.
pub fn restore_light_mode_backup(path: &Path) -> Result<(), String> {
    restore_light_mode_backup_in(&backups_dir(), path)
}

fn backup_filename_for(path: &Path, ts: u64) -> String {
    let mut hasher = Sha256::new();
    hasher.update(canon_key(path).as_bytes());
    let hex = format!("{:x}", hasher.finalize());
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "pdf".into());
    format!("{}_{}.{}", &hex[..16], ts, ext)
}

/// Minimal O(1)-RAM streaming PDF 1.4 writer embedding JPEG-compressed dark-mode pages.
struct StreamingJpegPdfWriter {
    writer: BufWriter<File>,
    pos: u64,
    offsets: Vec<u64>,
    page_obj_ids: Vec<u32>,
    next_id: u32,
}

impl StreamingJpegPdfWriter {
    fn create(path: &Path) -> Result<Self, String> {
        let file = File::create(path).map_err(|e| e.to_string())?;
        let mut writer = BufWriter::with_capacity(256 * 1024, file);
        let header: &[u8] = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n";
        writer.write_all(header).map_err(|e| e.to_string())?;
        Ok(Self {
            writer,
            pos: header.len() as u64,
            offsets: vec![0, 0, 0], // slots 0 (free), 1 (Catalog), 2 (Pages)
            page_obj_ids: Vec::new(),
            next_id: 3,
        })
    }

    fn write_bytes(&mut self, data: &[u8]) -> Result<(), String> {
        self.writer.write_all(data).map_err(|e| e.to_string())?;
        self.pos += data.len() as u64;
        Ok(())
    }

    fn alloc_obj(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.offsets.push(0);
        id
    }

    fn begin_obj(&mut self, id: u32) -> Result<(), String> {
        self.offsets[id as usize] = self.pos;
        let head = format!("{} 0 obj\n", id);
        self.write_bytes(head.as_bytes())
    }

    fn add_jpeg_page(
        &mut self,
        jpeg: &[u8],
        px_w: u32,
        px_h: u32,
        w_pt: f32,
        h_pt: f32,
    ) -> Result<(), String> {
        let img_id = self.alloc_obj();
        self.begin_obj(img_id)?;
        let img_dict = format!(
            "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            px_w,
            px_h,
            jpeg.len()
        );
        self.write_bytes(img_dict.as_bytes())?;
        self.write_bytes(jpeg)?;
        self.write_bytes(b"\nendstream\nendobj\n")?;

        let content = format!("q {:.2} 0 0 {:.2} 0 0 cm /Im0 Do Q\n", w_pt.max(10.0), h_pt.max(10.0));
        let content_id = self.alloc_obj();
        self.begin_obj(content_id)?;
        let c_head = format!("<< /Length {} >>\nstream\n", content.len());
        self.write_bytes(c_head.as_bytes())?;
        self.write_bytes(content.as_bytes())?;
        self.write_bytes(b"endstream\nendobj\n")?;

        let page_id = self.alloc_obj();
        self.begin_obj(page_id)?;
        let page_dict = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << /XObject << /Im0 {} 0 R >> >> /Contents {} 0 R >>\nendobj\n",
            w_pt.max(10.0),
            h_pt.max(10.0),
            img_id,
            content_id
        );
        self.write_bytes(page_dict.as_bytes())?;
        self.page_obj_ids.push(page_id);
        Ok(())
    }

    fn finish(mut self) -> Result<(), String> {
        let kids: String = self
            .page_obj_ids
            .iter()
            .map(|id| format!("{} 0 R", id))
            .collect::<Vec<_>>()
            .join(" ");
        self.begin_obj(2)?;
        let pages_dict = format!(
            "<< /Type /Pages /Count {} /Kids [{}] >>\nendobj\n",
            self.page_obj_ids.len(),
            kids
        );
        self.write_bytes(pages_dict.as_bytes())?;

        self.begin_obj(1)?;
        self.write_bytes(b"<< /Type /Catalog /Pages 2 0 R >>\nendobj\n")?;

        let xref_pos = self.pos;
        let obj_count = self.offsets.len();
        self.write_bytes(format!("xref\n0 {}\n0000000000 65535 f \n", obj_count).as_bytes())?;
        let offs = self.offsets[1..].to_vec();
        for off in offs {
            self.write_bytes(format!("{:010} 00000 n \n", off).as_bytes())?;
        }
        let trailer = format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            obj_count, xref_pos
        );
        self.write_bytes(trailer.as_bytes())?;
        self.writer.flush().map_err(|e| e.to_string())?;
        Ok(())
    }
}

fn encode_rgba_as_jpeg(rgba: &[u8], w: u32, h: u32, quality: u8) -> Result<Vec<u8>, String> {
    let mut rgb = Vec::with_capacity((w as usize) * (h as usize) * 3);
    for px in rgba.chunks_exact(4) {
        rgb.push(px[0]);
        rgb.push(px[1]);
        rgb.push(px[2]);
    }
    let mut out = Vec::new();
    let mut enc = JpegEncoder::new_with_quality(&mut out, quality);
    enc.encode(&rgb, w, h, image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

/// Converts a Novel `.pdf` or `.cbz` file to permanent Dark Mode with illustration preservation,
/// saving an automatic 3-day light-mode backup first. Safe and atomic: on cancel or error, the
/// original file is never modified.
pub fn convert_file_to_dark_mode(
    path: &Path,
    done_pages: Arc<AtomicUsize>,
    total_pages: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
) -> Result<(), String> {
    convert_file_to_dark_mode_in(&backups_dir(), path, done_pages, total_pages, cancel)
}

pub fn convert_file_to_dark_mode_in(
    bak_dir: &Path,
    path: &Path,
    done_pages: Arc<AtomicUsize>,
    total_pages: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
) -> Result<(), String> {
    if !path.is_file() {
        return Err("File does not exist.".into());
    }
    let now = current_unix_secs();
    prune_expired_backups_in(bak_dir, now);
    if has_valid_dark_mode_backup_in(bak_dir, path, now) {
        return Err("Already converted (backup exists). Restore Light Mode first.".into());
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "pdf" && ext != "cbz" {
        return Err("Only PDF and CBZ novels are supported.".into());
    }

    fs::create_dir_all(bak_dir).map_err(|e| e.to_string())?;
    let bak_name = backup_filename_for(path, now);
    let bak_path = bak_dir.join(&bak_name);
    fs::copy(path, &bak_path).map_err(|e| format!("Failed to create backup: {}", e))?;

    let dm_cfg = DarkModeConfig::default();
    let res = if ext == "pdf" {
        let tmp_pdf = path.with_extension("darktmp.pdf");
        let r = convert_pdf_streaming(path, &tmp_pdf, &dm_cfg, &done_pages, &total_pages, &cancel);
        if r.is_ok() {
            fs::rename(&tmp_pdf, path).map_err(|e| {
                let _ = fs::remove_file(&tmp_pdf);
                e.to_string()
            })
        } else {
            let _ = fs::remove_file(&tmp_pdf);
            r
        }
    } else {
        let tmp_cbz = path.with_extension("darktmp.cbz");
        let r = convert_cbz_streaming(path, &tmp_cbz, &dm_cfg, &done_pages, &total_pages, &cancel);
        if r.is_ok() {
            fs::rename(&tmp_cbz, path).map_err(|e| {
                let _ = fs::remove_file(&tmp_cbz);
                e.to_string()
            })
        } else {
            let _ = fs::remove_file(&tmp_cbz);
            r
        }
    };

    if let Err(err) = res {
        let _ = fs::remove_file(&bak_path);
        return Err(err);
    }

    let mut manifest = load_manifest(bak_dir);
    let key = canon_key(path);
    manifest.entries.retain(|e| e.original_path != key);
    manifest.entries.push(DarkModeBackupEntry {
        original_path: key,
        backup_file: bak_name,
        created_at: now,
    });
    save_manifest(bak_dir, &manifest)?;
    Ok(())
}

fn convert_pdf_streaming(
    src_path: &Path,
    tmp_out: &Path,
    dm_cfg: &DarkModeConfig,
    done_pages: &Arc<AtomicUsize>,
    total_pages: &Arc<AtomicUsize>,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    let doc = PdfDocumentHandle::open(src_path).map_err(|e| e.to_string())?;
    let count = doc.page_count();
    if count == 0 {
        return Err("PDF contains zero pages.".into());
    }
    total_pages.store(count, Ordering::Relaxed);
    done_pages.store(0, Ordering::Relaxed);

    let mut writer = StreamingJpegPdfWriter::create(tmp_out)?;
    for i in 0..count {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled by user.".into());
        }
        let (w_pt, h_pt) = doc.page_size_pt(i);
        let (w, h, mut rgba) = doc
            .render_page_rgba_sync(i, 200.0, 0)
            .map_err(|e| e.to_string())?;
        apply_novel_dark_mode_rgba(&mut rgba, w, h, dm_cfg);
        let jpeg = encode_rgba_as_jpeg(&rgba, w, h, 80)?;
        writer.add_jpeg_page(&jpeg, w, h, w_pt, h_pt)?;
        done_pages.store(i + 1, Ordering::Relaxed);
    }
    writer.finish()
}

fn convert_cbz_streaming(
    src_path: &Path,
    tmp_out: &Path,
    dm_cfg: &DarkModeConfig,
    done_pages: &Arc<AtomicUsize>,
    total_pages: &Arc<AtomicUsize>,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    let in_file = File::open(src_path).map_err(|e| e.to_string())?;
    let mut zip_in = zip::ZipArchive::new(in_file).map_err(|e| e.to_string())?;
    let mut names: Vec<String> = (0..zip_in.len())
        .filter_map(|i| {
            let entry = zip_in.by_index(i).ok()?;
            if entry.is_dir() {
                return None;
            }
            let n = entry.name().to_string();
            let lc = n.to_ascii_lowercase();
            if lc.ends_with(".jpg")
                || lc.ends_with(".jpeg")
                || lc.ends_with(".png")
                || lc.ends_with(".webp")
            {
                Some(n)
            } else {
                None
            }
        })
        .collect();
    names.sort_by(|a, b| natural_cmp(a, b));
    if names.is_empty() {
        return Err("CBZ archive contains no supported images.".into());
    }

    total_pages.store(names.len(), Ordering::Relaxed);
    done_pages.store(0, Ordering::Relaxed);

    let out_file = File::create(tmp_out).map_err(|e| e.to_string())?;
    let mut zip_out = zip::ZipWriter::new(BufWriter::with_capacity(256 * 1024, out_file));
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored);

    for (i, name) in names.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled by user.".into());
        }
        let mut raw = Vec::new();
        zip_in
            .by_name(name)
            .map_err(|e| e.to_string())?
            .read_to_end(&mut raw)
            .map_err(|e| e.to_string())?;
        let img = image::load_from_memory(&raw)
            .map_err(|e| e.to_string())?
            .to_rgba8();
        let (w, h) = img.dimensions();
        let mut buf = img.into_raw();
        apply_novel_dark_mode_rgba(&mut buf, w, h, dm_cfg);
        let jpeg = encode_rgba_as_jpeg(&buf, w, h, 82)?;
        let out_name = Path::new(name)
            .with_extension("jpg")
            .to_string_lossy()
            .to_string();
        zip_out.start_file(out_name, opts).map_err(|e| e.to_string())?;
        zip_out.write_all(&jpeg).map_err(|e| e.to_string())?;
        done_pages.store(i + 1, Ordering::Relaxed);
    }
    zip_out.finish().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaming_pdf_writer_and_backup_restore_and_expiry() {
        let tmp = std::env::temp_dir().join(format!("aether_dm_job_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let bak_dir = tmp.join("backups");
        fs::create_dir_all(&bak_dir).unwrap();

        let pdf_path = tmp.join("novel.pdf");
        let white_rgba = vec![255u8; 64 * 80 * 4];
        let white_jpeg = encode_rgba_as_jpeg(&white_rgba, 64, 80, 90).unwrap();
        let mut w = StreamingJpegPdfWriter::create(&pdf_path).unwrap();
        w.add_jpeg_page(&white_jpeg, 64, 80, 400.0, 500.0).unwrap();
        w.add_jpeg_page(&white_jpeg, 64, 80, 400.0, 500.0).unwrap();
        w.finish().unwrap();

        let orig_bytes = fs::read(&pdf_path).unwrap();
        let opened = PdfDocumentHandle::open(&pdf_path).unwrap();
        assert_eq!(opened.page_count(), 2);
        drop(opened);

        let done = Arc::new(AtomicUsize::new(0));
        let total = Arc::new(AtomicUsize::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        convert_file_to_dark_mode_in(&bak_dir, &pdf_path, done.clone(), total.clone(), cancel)
            .unwrap();
        assert_eq!(done.load(Ordering::Relaxed), 2);
        assert_eq!(total.load(Ordering::Relaxed), 2);
        assert!(has_valid_dark_mode_backup_in(
            &bak_dir,
            &pdf_path,
            current_unix_secs()
        ));

        let dark_doc = PdfDocumentHandle::open(&pdf_path).unwrap();
        assert_eq!(dark_doc.page_count(), 2);
        let (_, _, px) = dark_doc.render_page_rgba_sync(0, 72.0, 0).unwrap();
        // Converted white page should now be dark (~18,18,18)!
        assert!(px[0] < 45 && px[1] < 45 && px[2] < 45);
        drop(dark_doc);

        // Restore light mode roundtrip
        restore_light_mode_backup_in(&bak_dir, &pdf_path).unwrap();
        assert_eq!(fs::read(&pdf_path).unwrap(), orig_bytes);
        assert!(!has_valid_dark_mode_backup_in(
            &bak_dir,
            &pdf_path,
            current_unix_secs()
        ));

        // Expiry check: backups older than 3 days are pruned
        let expired_bak = bak_dir.join("expired_1.pdf");
        fs::write(&expired_bak, b"old").unwrap();
        let mut m = BackupManifest::default();
        m.entries.push(DarkModeBackupEntry {
            original_path: canon_key(&pdf_path),
            backup_file: "expired_1.pdf".into(),
            created_at: 100,
        });
        save_manifest(&bak_dir, &m).unwrap();
        prune_expired_backups_in(&bak_dir, 100 + BACKUP_TTL_SECS + 10);
        assert!(!expired_bak.exists());

        let _ = fs::remove_dir_all(&tmp);
    }
}
