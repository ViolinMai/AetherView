mod web_ui;

use crate::app::library::{
    decode_library_cover_cached, decode_manga_poster_cached, ensure_history_thumb_jpeg,
    library_item_kind_for_path, scan_library_entries,
};
use aether_archive::CbzDocument;
use aether_core::tracking::{current_unix_secs, format_relative_timestamp};
use aether_core::{
    extract_chapter_badge, load_find_favorites_and_hidden, load_find_manga_config,
    natural_cmp, set_find_hidden, sync_chapter_progress_to_find, toggle_find_favorite, AppConfig, LibraryTracker,
};
use aether_image::{ImageCacheSystem, ImageEngine};
use aether_pdf::PdfDocumentHandle;
use lru::LruCache;
use parking_lot::Mutex;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::UdpSocket;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

const MAX_IOS_PART_BYTES: u64 = 400 * 1024 * 1024;
pub const UNCOMMON_PORT_PRESETS: [u16; 4] = [47821, 39412, 51908, 43617];

#[derive(Clone)]
struct LibrarySnapshot {
    taken_at: Instant,
    cfg: AppConfig,
    roots: Vec<PathBuf>,
    works: Vec<PathBuf>,
    novel_roots: Vec<PathBuf>,
    novel_works: Vec<PathBuf>,
    favorites: HashSet<String>,
    hidden: HashSet<String>,
    tracker: LibraryTracker,
    series: Vec<(String, PathBuf, Option<PathBuf>)>,
    /// Maps every top-level series AND every nested `SubFolder` sid -> `(dir_path, parent_sid)`.
    all_folders: HashMap<String, (PathBuf, Option<String>)>,
}

struct ServerState {
    image_engine: Arc<ImageEngine>,
    pdf_page_cache: Mutex<LruCache<String, Vec<u8>>>,
    blurred_cover_cache: Mutex<LruCache<String, Vec<u8>>>,
    snapshot_cache: Mutex<Option<LibrarySnapshot>>,
    last_activity: Mutex<Instant>,
    write_lock: Mutex<()>,
}

impl ServerState {
    fn new() -> Self {
        let cfg = AppConfig::load();
        let cache = Arc::new(ImageCacheSystem::new(24, AppConfig::cache_dir_path()));
        let image_engine = Arc::new(ImageEngine::new(cache, cfg.max_image_dimension));
        let pdf_cap = NonZeroUsize::new(8).expect("non-zero pdf cache");
        let blur_cap = NonZeroUsize::new(256).expect("non-zero blur cache");
        Self {
            image_engine,
            pdf_page_cache: Mutex::new(LruCache::new(pdf_cap)),
            blurred_cover_cache: Mutex::new(LruCache::new(blur_cap)),
            snapshot_cache: Mutex::new(None),
            last_activity: Mutex::new(Instant::now()),
            write_lock: Mutex::new(()),
        }
    }

    fn touch_activity(&self) {
        *self.last_activity.lock() = Instant::now();
    }

    fn sweep_idle_memory(&self, idle_after: Duration) {
        if self.last_activity.lock().elapsed() >= idle_after {
            self.pdf_page_cache.lock().clear();
            self.blurred_cover_cache.lock().clear();
            *self.snapshot_cache.lock() = None;
            self.image_engine.cache.clear_ram_caches();
        }
    }

    fn invalidate_snapshot(&self) {
        *self.snapshot_cache.lock() = None;
    }

    fn snapshot(&self) -> LibrarySnapshot {
        if let Some(cached) = self.snapshot_cache.lock().as_ref() {
            if cached.taken_at.elapsed() < Duration::from_secs(2) {
                return cached.clone();
            }
        }
        let cfg = AppConfig::load();
        let find_cfg = load_find_manga_config();
        let (favorites, hidden) = load_find_favorites_and_hidden();
        let mut roots = find_cfg.manga_roots;
        for r in &cfg.manga_root_folders {
            let canon = fs::canonicalize(r).unwrap_or_else(|_| r.clone());
            if canon.is_dir() && !roots.contains(&canon) {
                roots.push(canon);
            }
        }
        let mut novel_roots = Vec::new();
        for r in find_cfg
            .novel_roots
            .iter()
            .chain(cfg.novel_root_folders.iter())
        {
            let canon = fs::canonicalize(r).unwrap_or_else(|_| r.clone());
            if canon.is_dir() {
                if !novel_roots.contains(&canon) {
                    novel_roots.push(canon.clone());
                }
                if !roots.contains(&canon) {
                    roots.push(canon);
                }
            }
        }
        let mut works = Vec::new();
        let mut novel_works = Vec::new();
        for w in &cfg.manga_work_folders {
            let canon = fs::canonicalize(w).unwrap_or_else(|_| w.clone());
            if canon.is_dir() && !works.contains(&canon) {
                works.push(canon);
            }
        }
        for w in &cfg.novel_work_folders {
            let canon = fs::canonicalize(w).unwrap_or_else(|_| w.clone());
            if canon.is_dir() {
                if !novel_works.contains(&canon) {
                    novel_works.push(canon.clone());
                }
                if !works.contains(&canon) {
                    works.push(canon);
                }
            }
        }
        let mut tracker = LibraryTracker::load();
        let mut dirty = aether_core::merge_find_progress_into_tracker_with_works(
            &mut tracker,
            &roots,
            &works,
        );
        if tracker.backfill_history_from_scope(&roots, &works) {
            dirty = true;
        }
        if dirty {
            let _ = tracker.save();
        }
        let series = discover_series(&roots, &works, &find_cfg.custom_posters, &hidden);
        let mut all_folders: HashMap<String, (PathBuf, Option<String>)> = HashMap::new();
        for (sid, dir, _) in &series {
            register_folder_tree(sid, dir, None, 4, &hidden, &mut all_folders);
        }
        let snap = LibrarySnapshot {
            taken_at: Instant::now(),
            cfg,
            roots,
            works,
            novel_roots,
            novel_works,
            favorites,
            hidden,
            tracker,
            series,
            all_folders,
        };
        *self.snapshot_cache.lock() = Some(snap.clone());
        snap
    }
}

pub fn detect_lan_ip() -> String {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                return addr.ip().to_string();
            }
        }
    }
    "127.0.0.1".to_string()
}

pub fn lan_url(port: u16) -> String {
    format!("http://{}:{}", detect_lan_ip(), port)
}

/// Moves a chapter file or folder to the system Trash safely, falling back to direct removal.
pub fn trash_or_delete_path(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    if std::process::Command::new("gio")
        .args(["trash", "--"])
        .arg(path)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return Ok(());
    }
    if std::process::Command::new("trash-put")
        .arg(path)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return Ok(());
    }
    if std::process::Command::new("kioclient")
        .args(["move"])
        .arg(path)
        .arg("trash:/")
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return Ok(());
    }
    if path.is_dir() {
        fs::remove_dir_all(path).map_err(|e| e.to_string())
    } else {
        fs::remove_file(path).map_err(|e| e.to_string())
    }
}

/// Stops the optional systemd user service for the headless manga LAN server (best-effort).
pub fn stop_systemd_server_service() {
    let _ = std::process::Command::new("systemctl")
        .args(["--user", "stop", "aetherview-manga-server.service"])
        .status();
}

/// Safely finds an unoccupied high uncommon port so it rarely collides with dev servers.
pub fn pick_free_uncommon_port() -> Option<u16> {
    for &p in &UNCOMMON_PORT_PRESETS {
        if std::net::TcpListener::bind(("0.0.0.0", p)).is_ok() {
            return Some(p);
        }
    }
    for p in (38123u16..58000u16).step_by(317) {
        if std::net::TcpListener::bind(("0.0.0.0", p)).is_ok() {
            return Some(p);
        }
    }
    std::net::TcpListener::bind("0.0.0.0:0")
        .ok()
        .and_then(|l| l.local_addr().ok().map(|a| a.port()))
}

/// Safely clears `port` by stopping ONLY AetherView's own systemd service or stale
/// `aetherview --serve` processes. Never terminates unrelated applications.
pub fn clear_port_safely(port: u16) -> Result<String, String> {
    stop_systemd_server_service();

    let my_pid = std::process::id();
    let port_str = port.to_string();
    let mut terminated = 0usize;
    if let Ok(entries) = fs::read_dir("/proc") {
        for entry in entries.filter_map(Result::ok) {
            let fname = entry.file_name();
            let Ok(pid) = fname.to_string_lossy().parse::<u32>() else {
                continue;
            };
            if pid == my_pid {
                continue;
            }
            let Ok(raw_cmd) = fs::read(entry.path().join("cmdline")) else {
                continue;
            };
            let args: Vec<String> = raw_cmd
                .split(|&b| b == 0)
                .filter(|s| !s.is_empty())
                .map(|s| String::from_utf8_lossy(s).to_string())
                .collect();
            let is_aether = args.iter().any(|a| a.to_ascii_lowercase().contains("aetherview"));
            let is_serve = args.iter().any(|a| a == "--serve");
            if !is_aether || !is_serve {
                continue;
            }
            let port_match = match args.iter().position(|a| a == "--port") {
                Some(i) => args.get(i + 1).map(|v| v == &port_str).unwrap_or(false),
                None => true,
            };
            if port_match {
                let _ = std::process::Command::new("kill")
                    .args(["-TERM", &pid.to_string()])
                    .status();
                terminated += 1;
            }
        }
    }

    if terminated > 0 {
        for _ in 0..5 {
            std::thread::sleep(Duration::from_millis(50));
            if std::net::TcpListener::bind(("0.0.0.0", port)).is_ok() {
                return Ok(format!(
                    "Cleared port :{port} (stopped {terminated} AetherView server)."
                ));
            }
        }
    }

    match std::net::TcpListener::bind(("0.0.0.0", port)) {
        Ok(listener) => {
            drop(listener);
            Ok(format!("Port :{port} is clear and ready."))
        }
        Err(_) => Err(format!(
            "Port :{port} is used by another app. Click 'Free Port' to switch safely."
        )),
    }
}

/// Enables or disables the systemd user service for automatic LAN server startup at boot/login.
pub fn apply_system_autostart(enable: bool, port: u16) -> Result<(), String> {
    let home = std::env::var("HOME").map_err(|_| "HOME not set".to_string())?;
    let unit_dir = PathBuf::from(&home).join(".config/systemd/user");
    let unit_path = unit_dir.join("aetherview-manga-server.service");

    if enable {
        fs::create_dir_all(&unit_dir).map_err(|e| e.to_string())?;
        let exe = std::env::current_exe()
            .ok()
            .filter(|p| p.is_file())
            .unwrap_or_else(|| PathBuf::from(format!("{home}/.local/bin/aetherview")));
        let unit = format!(
            "[Unit]\nDescription=AetherView Manga & Novels LAN Server\nAfter=network-online.target\n\n[Service]\nType=simple\nExecStart={} --serve --port {}\nNice=10\nIOSchedulingClass=idle\nMemoryHigh=160M\nMemoryMax=320M\nRestart=on-failure\nRestartSec=5\n\n[Install]\nWantedBy=default.target\n",
            exe.to_string_lossy(),
            port.max(1024)
        );
        fs::write(&unit_path, unit).map_err(|e| e.to_string())?;
        let _ = std::process::Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .status();
        let st = std::process::Command::new("systemctl")
            .args(["--user", "enable", "--now", "aetherview-manga-server.service"])
            .status()
            .map_err(|e| e.to_string())?;
        if !st.success() {
            return Err("Failed to enable systemd user service".into());
        }
    } else if unit_path.exists() {
        let _ = std::process::Command::new("systemctl")
            .args(["--user", "disable", "--now", "aetherview-manga-server.service"])
            .status();
        let _ = fs::remove_file(&unit_path);
        let _ = std::process::Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .status();
    }
    Ok(())
}

fn series_id_for(folder_path: &Path) -> String {
    let canon = fs::canonicalize(folder_path).unwrap_or_else(|_| folder_path.to_path_buf());
    let mut hasher = Sha256::new();
    hasher.update(canon.to_string_lossy().as_bytes());
    let hex = format!("{:x}", hasher.finalize());
    hex[..12].to_string()
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn parse_query_params(raw_query: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in raw_query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            map.insert(percent_decode(k), percent_decode(v));
        }
    }
    map
}

fn register_folder_tree(
    sid: &str,
    dir: &Path,
    parent_sid: Option<String>,
    max_depth: usize,
    hidden: &HashSet<String>,
    out: &mut HashMap<String, (PathBuf, Option<String>)>,
) {
    out.insert(sid.to_string(), (dir.to_path_buf(), parent_sid));
    if max_depth == 0 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for item in rd.filter_map(Result::ok) {
        let p = item.path();
        if !p.is_dir() {
            continue;
        }
        let name = item.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let key = LibraryTracker::canonical_folder_key(&p);
        if hidden.contains(&key) {
            continue;
        }
        // Only register subfolders that hold nested subdirs/PDF/CBZ (image-only folders are chapters!).
        let has_imgs = crate::app::library::folder_contains_supported_image(&p);
        let has_docs = fs::read_dir(&p)
            .ok()
            .map(|r| {
                r.filter_map(Result::ok).any(|e| {
                    let ep = e.path();
                    ep.is_file()
                        && matches!(
                            ep.extension()
                                .and_then(|x| x.to_str())
                                .map(|s| s.to_ascii_lowercase())
                                .as_deref(),
                            Some("cbz") | Some("pdf") | Some("epub")
                        )
                })
            })
            .unwrap_or(false);
        let has_sub = fs::read_dir(&p)
            .ok()
            .map(|r| {
                r.filter_map(Result::ok).any(|e| {
                    let ep = e.path();
                    ep.is_dir()
                        && !e.file_name().to_string_lossy().starts_with('.')
                        && crate::app::library::folder_has_readable_content(&ep, max_depth - 1)
                })
            })
            .unwrap_or(false);
        if has_docs || has_sub || (has_imgs && has_sub) {
            let child_sid = series_id_for(&p);
            register_folder_tree(&child_sid, &p, Some(sid.to_string()), max_depth - 1, hidden, out);
        }
    }
}

fn resolve_folder_by_sid(sid: &str, snap: &LibrarySnapshot) -> Option<(PathBuf, Option<String>)> {
    if let Some(hit) = snap.all_folders.get(sid) {
        return Some(hit.clone());
    }
    snap.series
        .iter()
        .find(|(id, _, _)| id == sid)
        .map(|(_, d, _)| (d.clone(), None))
}

fn safe_chapter_join(series_dir: &Path, ch_key: &str) -> Option<PathBuf> {
    if ch_key.is_empty() || ch_key.contains('/') || ch_key.contains('\\') || ch_key.contains("..") {
        return None;
    }
    let canon_dir = fs::canonicalize(series_dir).ok()?;
    let joined = canon_dir.join(ch_key);
    let canon_file = fs::canonicalize(&joined).ok()?;
    if !canon_file.starts_with(&canon_dir) {
        return None;
    }
    if canon_file.is_file() {
        return Some(canon_file);
    }
    if canon_file.is_dir() && crate::app::library::folder_contains_supported_image(&canon_file) {
        return Some(canon_file);
    }
    None
}

fn file_newest_ts(path: &Path) -> u64 {
    fs::metadata(path)
        .ok()
        .map(|m| {
            let mt = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let ct = m
                .created()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            mt.max(ct)
        })
        .unwrap_or(0)
}

fn discover_series(
    roots: &[PathBuf],
    works: &[PathBuf],
    custom_posters: &HashMap<String, PathBuf>,
    hidden: &HashSet<String>,
) -> Vec<(String, PathBuf, Option<PathBuf>)> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for root in roots {
        let Ok(rd) = fs::read_dir(root) else {
            continue;
        };
        for item in rd.filter_map(Result::ok) {
            let p = item.path();
            if !p.is_dir() {
                continue;
            }
            let name = item.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let has_manga = crate::app::library::folder_has_readable_content(&p, 5);
            if !has_manga {
                continue;
            }
            let key = LibraryTracker::canonical_folder_key(&p);
            if hidden.contains(&key) {
                continue;
            }
            if !seen.insert(key.clone()) {
                continue;
            }
            let sid = series_id_for(&p);
            let poster = custom_posters.get(&key).cloned();
            out.push((sid, p, poster));
        }
    }
    for w in works {
        if !w.is_dir() {
            continue;
        }
        let key = LibraryTracker::canonical_folder_key(w);
        if hidden.contains(&key) || !seen.insert(key.clone()) {
            continue;
        }
        let sid = series_id_for(w);
        let poster = custom_posters.get(&key).cloned();
        out.push((sid, w.clone(), poster));
    }
    out.sort_by(|a, b| {
        natural_cmp(
            &a.1.file_name().unwrap_or_default().to_string_lossy(),
            &b.1.file_name().unwrap_or_default().to_string_lossy(),
        )
    });
    out
}

fn encode_rgba_jpeg(w: u32, h: u32, rgba: &[u8], quality: u8) -> Option<Vec<u8>> {
    let img = image::RgbaImage::from_raw(w, h, rgba.to_vec())?;
    let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
    let mut buf = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality);
    enc.encode_image(&rgb).ok()?;
    Some(buf)
}

fn content_type_for_image(name: &str) -> &'static str {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".avif") {
        "image/avif"
    } else {
        "image/jpeg"
    }
}

async fn write_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
    extra_headers: &[(&str, String)],
) {
    let mut hdr = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    for (k, v) in extra_headers {
        hdr.push_str(k);
        hdr.push_str(": ");
        hdr.push_str(v);
        hdr.push_str("\r\n");
    }
    hdr.push_str("\r\n");
    let _ = stream.write_all(hdr.as_bytes()).await;
    let _ = stream.write_all(body).await;
}

async fn write_json(stream: &mut TcpStream, status: &str, value: &Value) {
    let bytes = serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec());
    write_response(
        stream,
        status,
        "application/json; charset=utf-8",
        &bytes,
        &[("Cache-Control", "no-store".into())],
    )
    .await;
}

fn parse_range_header(range: &str, file_len: u64) -> Option<(u64, u64)> {
    let spec = range.strip_prefix("bytes=")?;
    let (start_s, end_s) = spec.split_once('-')?;
    let start = if start_s.is_empty() {
        let suffix = end_s.parse::<u64>().ok()?;
        file_len.saturating_sub(suffix)
    } else {
        start_s.parse::<u64>().ok()?
    };
    let end = if end_s.is_empty() || start_s.is_empty() {
        file_len.saturating_sub(1)
    } else {
        end_s.parse::<u64>().ok()?.min(file_len.saturating_sub(1))
    };
    if start <= end && start < file_len {
        Some((start, end))
    } else {
        None
    }
}

async fn handle_client(mut stream: TcpStream, state: Arc<ServerState>) {
    state.touch_activity();
    let mut buf = Vec::with_capacity(8192);
    let mut tmp = [0u8; 4096];
    let header_end;
    loop {
        let n = match stream.read(&mut tmp).await {
            Ok(0) | Err(_) => return,
            Ok(n) => n,
        };
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            header_end = pos + 4;
            break;
        }
        if buf.len() > 64 * 1024 {
            return;
        }
    }

    let header_str = String::from_utf8_lossy(&buf[..header_end]);
    let mut lines = header_str.lines();
    let Some(req_line) = lines.next() else {
        return;
    };
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("/");
    let (path_only, query_str) = match raw_target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (raw_target, ""),
    };
    let query = parse_query_params(query_str);

    let mut content_len = 0usize;
    let mut range_hdr: Option<String> = None;
    let mut user_agent = String::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let kl = k.trim().to_ascii_lowercase();
            let vt = v.trim();
            if kl == "content-length" {
                content_len = vt.parse::<usize>().unwrap_or(0).min(16 * 1024 * 1024);
            } else if kl == "range" {
                range_hdr = Some(vt.to_string());
            } else if kl == "user-agent" {
                user_agent = vt.to_string();
            }
        }
    }

    let mut body = buf[header_end..].to_vec();
    while body.len() < content_len {
        let n = match stream.read(&mut tmp).await {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        body.extend_from_slice(&tmp[..n]);
    }
    body.truncate(content_len);

    if method == "GET" && (path_only == "/" || path_only == "/index.html") {
        write_response(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            web_ui::INDEX_HTML.as_bytes(),
            &[("Cache-Control", "no-store".into())],
        )
        .await;
        return;
    }

    if method == "GET" && path_only == "/api/home" {
        let st = state.clone();
        let payload = tokio::task::spawn_blocking(move || build_home_json(&st))
            .await
            .unwrap_or_else(|_| json!({}));
        write_json(&mut stream, "200 OK", &payload).await;
        return;
    }

    if method == "GET" && path_only == "/api/sync-version" {
        let v = compute_sync_version();
        write_json(&mut stream, "200 OK", &json!({ "v": v })).await;
        return;
    }

    if method == "GET" && path_only == "/api/history" {
        let st = state.clone();
        let q = query.clone();
        let payload = tokio::task::spawn_blocking(move || build_history_json(&q, &st))
            .await
            .unwrap_or_else(|_| json!({}));
        write_json(&mut stream, "200 OK", &payload).await;
        return;
    }

    if method == "GET" && path_only == "/api/history/export" {
        let res = tokio::task::spawn_blocking(|| {
            let tracker = LibraryTracker::load();
            tracker.export_history_json().ok()
        })
        .await
        .ok()
        .flatten();
        if let Some(json_str) = res {
            write_response(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                json_str.as_bytes(),
                &[
                    ("Cache-Control", "no-store".into()),
                    (
                        "Content-Disposition",
                        "attachment; filename=\"aetherview_history.json\"".into(),
                    ),
                ],
            )
            .await;
        } else {
            write_json(&mut stream, "500 Internal Server Error", &json!({"ok": false})).await;
        }
        return;
    }

    if method == "GET" && path_only == "/api/mummified" {
        let payload = tokio::task::spawn_blocking(build_mummified_list_json)
            .await
            .unwrap_or_else(|_| json!({ "chapters": [] }));
        write_json(&mut stream, "200 OK", &payload).await;
        return;
    }

    if method == "GET" && path_only == "/api/home-bg" {
        let st = state.clone();
        let bytes_opt = tokio::task::spawn_blocking(move || render_home_bg_jpeg(&st))
            .await
            .ok()
            .flatten();
        if let Some(data) = bytes_opt {
            write_response(
                &mut stream,
                "200 OK",
                "image/jpeg",
                &data,
                &[("Cache-Control", "public, max-age=300".into())],
            )
            .await;
        } else {
            write_response(&mut stream, "404 Not Found", "text/plain", b"not found", &[]).await;
        }
        return;
    }

    if method == "POST" {
        let st = state.clone();
        let ua_clone = user_agent.clone();
        let ok_json = match path_only {
            "/api/progress" => {
                let res = tokio::task::spawn_blocking(move || {
                    handle_progress_post(&body, &ua_clone, &st)
                })
                .await
                .ok()
                .flatten();
                Some(match res {
                    Some(v) => (true, v),
                    None => (false, json!({"ok": false})),
                })
            }
            "/api/mark-read" => {
                let ok = tokio::task::spawn_blocking(move || {
                    handle_mark_read_post(&body, &ua_clone, &st)
                })
                .await
                .unwrap_or(false);
                Some((ok, json!({"ok": ok})))
            }
            "/api/pin" => {
                let res = tokio::task::spawn_blocking(move || handle_pin_post(&body, &st))
                    .await
                    .ok()
                    .flatten();
                Some((res.is_some(), json!({"ok": res.is_some(), "pinned": res.unwrap_or(false)})))
            }
            "/api/archive" => {
                let res = tokio::task::spawn_blocking(move || handle_archive_post(&body, &st))
                    .await
                    .ok()
                    .flatten();
                Some((res.is_some(), json!({"ok": res.is_some(), "archived": res.unwrap_or(false)})))
            }
            "/api/blur-unread" => {
                let res = tokio::task::spawn_blocking(move || handle_blur_unread_post(&body, &st))
                    .await
                    .ok()
                    .flatten();
                Some((res.is_some(), json!({"ok": res.is_some(), "blur_unread": res.unwrap_or(false)})))
            }
            "/api/favorite" => {
                let res = tokio::task::spawn_blocking(move || handle_favorite_post(&body, &st))
                    .await
                    .ok()
                    .flatten();
                Some((res.is_some(), json!({"ok": res.is_some(), "favorite": res.unwrap_or(false)})))
            }
            "/api/hide" => {
                let ok = tokio::task::spawn_blocking(move || handle_hide_post(&body, &st))
                    .await
                    .unwrap_or(false);
                Some((ok, json!({"ok": ok})))
            }
            "/api/delete" => {
                let ok = tokio::task::spawn_blocking(move || handle_delete_post(&body, &st))
                    .await
                    .unwrap_or(false);
                Some((ok, json!({"ok": ok})))
            }
            "/api/history/import" => {
                let res = tokio::task::spawn_blocking(move || handle_history_import_post(&body, &st))
                    .await
                    .ok()
                    .flatten();
                Some(match res {
                    Some((parsed, changed)) => (true, json!({"ok": true, "parsed": parsed, "changed": changed})),
                    None => (false, json!({"ok": false})),
                })
            }
            "/api/history/delete" => {
                let removed = tokio::task::spawn_blocking(move || handle_history_delete_post(&body, &st))
                    .await
                    .unwrap_or(0);
                Some((true, json!({"ok": true, "removed": removed})))
            }
            "/api/settings" => {
                let ok = tokio::task::spawn_blocking(move || handle_settings_post(&body, &st))
                    .await
                    .unwrap_or(false);
                Some((ok, json!({"ok": ok})))
            }
            "/api/mummify" => {
                let res = tokio::task::spawn_blocking(move || handle_mummify_post(&body, &st))
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()));
                Some(match res {
                    Ok(ch) => (true, json!({"ok": true, "chapter": ch})),
                    Err(e) => (false, json!({"ok": false, "error": e})),
                })
            }
            "/api/mummified/delete" => {
                let ok = tokio::task::spawn_blocking(move || handle_mummified_delete_post(&body, &st))
                    .await
                    .unwrap_or(false);
                Some((ok, json!({"ok": ok})))
            }
            _ => None,
        };
        if let Some((ok, val)) = ok_json {
            write_json(
                &mut stream,
                if ok { "200 OK" } else { "400 Bad Request" },
                &val,
            )
            .await;
            return;
        }
    }

    if method == "GET" {
        if let Some(rest) = path_only.strip_prefix("/api/series/") {
            if let Some(sid) = rest.strip_suffix("/sync-status") {
                let sid = sid.to_string();
                let st = state.clone();
                let res = tokio::task::spawn_blocking(move || build_series_sync_status_json(&sid, &st))
                    .await
                    .ok()
                    .flatten();
                if let Some(val) = res {
                    write_json(&mut stream, "200 OK", &val).await;
                } else {
                    write_json(&mut stream, "404 Not Found", &json!({"error": "not found"})).await;
                }
                return;
            }
            if let Some(sid) = rest.strip_suffix("/download-plan") {
                let sid = sid.to_string();
                let st = state.clone();
                let res = tokio::task::spawn_blocking(move || build_download_plan_json(&sid, &st))
                    .await
                    .ok()
                    .flatten();
                if let Some(val) = res {
                    write_json(&mut stream, "200 OK", &val).await;
                } else {
                    write_json(&mut stream, "404 Not Found", &json!({"error": "not found"})).await;
                }
                return;
            }
            let sid = rest.to_string();
            let st = state.clone();
            let res = tokio::task::spawn_blocking(move || build_series_json(&sid, &st))
                .await
                .ok()
                .flatten();
            if let Some(val) = res {
                write_json(&mut stream, "200 OK", &val).await;
            } else {
                write_json(&mut stream, "404 Not Found", &json!({"error": "not found"})).await;
            }
            return;
        }

        if let Some(sid) = path_only.strip_prefix("/api/download-bundle/") {
            let sid = sid.to_string();
            let start = query.get("start").and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
            let end = query.get("end").and_then(|s| s.parse::<usize>().ok()).unwrap_or(usize::MAX);
            let st = state.clone();
            let built = tokio::task::spawn_blocking(move || build_series_zip_bundle(&sid, start, end, &st))
                .await
                .ok()
                .flatten();
            if let Some((zip_path, dl_name)) = built {
                stream_download_file(&mut stream, &zip_path, &dl_name, "application/zip", range_hdr.as_deref()).await;
                let _ = fs::remove_file(&zip_path);
                return;
            }
            write_response(&mut stream, "404 Not Found", "text/plain", b"not found", &[]).await;
            return;
        }

        if let Some(sid) = path_only.strip_prefix("/api/cover/") {
            let sid = sid.to_string();
            let blur = query
                .get("blur")
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false);
            let st = state.clone();
            let bytes =
                tokio::task::spawn_blocking(move || render_series_poster_jpeg(&sid, blur, &st))
                    .await
                    .ok()
                    .flatten();
            if let Some(data) = bytes {
                write_response(
                    &mut stream,
                    "200 OK",
                    "image/jpeg",
                    &data,
                    &[("Cache-Control", "public, max-age=86400".into())],
                )
                .await;
            } else {
                write_response(&mut stream, "404 Not Found", "text/plain", b"not found", &[]).await;
            }
            return;
        }

        if let Some(fname) = path_only.strip_prefix("/api/history-thumb/") {
            let fname = percent_decode(fname);
            if fname.contains('/') || fname.contains('\\') || fname.contains("..") {
                write_response(&mut stream, "400 Bad Request", "text/plain", b"bad", &[]).await;
                return;
            }
            let p = LibraryTracker::history_thumbs_dir().join(&fname);
            if let Ok(data) = fs::read(p) {
                write_response(
                    &mut stream,
                    "200 OK",
                    "image/jpeg",
                    &data,
                    &[("Cache-Control", "public, max-age=604800".into())],
                )
                .await;
            } else {
                write_response(&mut stream, "404 Not Found", "text/plain", b"not found", &[]).await;
            }
            return;
        }

        if let Some(rest) = path_only.strip_prefix("/api/chapter-cover/") {
            if let Some((sid, ch_enc)) = rest.split_once('/') {
                let sid = sid.to_string();
                let ch_key = percent_decode(ch_enc);
                let blur = query
                    .get("blur")
                    .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                    .unwrap_or(false);
                let st = state.clone();
                let bytes = tokio::task::spawn_blocking(move || {
                    render_chapter_cover_jpeg(&sid, &ch_key, blur, &st)
                })
                .await
                .ok()
                .flatten();
                if let Some(data) = bytes {
                    write_response(
                        &mut stream,
                        "200 OK",
                        "image/jpeg",
                        &data,
                        &[("Cache-Control", "public, max-age=86400".into())],
                    )
                    .await;
                } else {
                    write_response(&mut stream, "404 Not Found", "text/plain", b"not found", &[])
                        .await;
                }
                return;
            }
        }

        if let Some(rest) = path_only.strip_prefix("/api/mummified/") {
            let segs: Vec<&str> = rest.split('/').collect();
            if segs.len() == 2 && segs[1] == "cover" {
                let id = percent_decode(segs[0]);
                let st = state.clone();
                let bytes = tokio::task::spawn_blocking(move || render_mummified_cover_jpeg(&id, &st))
                    .await
                    .ok()
                    .flatten();
                if let Some(data) = bytes {
                    write_response(
                        &mut stream,
                        "200 OK",
                        "image/jpeg",
                        &data,
                        &[("Cache-Control", "public, max-age=86400".into())],
                    )
                    .await;
                } else {
                    write_response(&mut stream, "404 Not Found", "text/plain", b"not found", &[]).await;
                }
                return;
            }
            if segs.len() == 2 && segs[1] == "info" {
                let id = percent_decode(segs[0]);
                let val = tokio::task::spawn_blocking(move || build_mummified_read_info_json(&id))
                    .await
                    .ok()
                    .flatten();
                if let Some(v) = val {
                    write_json(&mut stream, "200 OK", &v).await;
                } else {
                    write_json(&mut stream, "404 Not Found", &json!({"error": "not found"})).await;
                }
                return;
            }
            if segs.len() == 3 && segs[1] == "page" {
                let id = percent_decode(segs[0]);
                let Ok(page_idx) = segs[2].parse::<usize>() else {
                    write_response(&mut stream, "400 Bad Request", "text/plain", b"bad page", &[]).await;
                    return;
                };
                let dark_mode = query
                    .get("dark")
                    .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                    .unwrap_or(false);
                let st_clone = state.clone();
                let res = tokio::task::spawn_blocking(move || {
                    serve_mummified_page(&id, page_idx, dark_mode, &st_clone)
                })
                .await
                .ok()
                .flatten();
                if let Some((ctype, data)) = res {
                    write_response(
                        &mut stream,
                        "200 OK",
                        ctype,
                        &data,
                        &[("Cache-Control", "public, max-age=3600".into())],
                    )
                    .await;
                } else {
                    write_response(&mut stream, "404 Not Found", "text/plain", b"not found", &[]).await;
                }
                return;
            }
            if segs.len() == 2 && segs[1] == "download" {
                let id = percent_decode(segs[0]);
                let file_opt = tokio::task::spawn_blocking(move || {
                    let store = aether_core::MummifiedStore::load();
                    let ch = store.find_by_id(&id)?.clone();
                    let fp = PathBuf::from(&ch.stored_path);
                    if !fp.exists() {
                        return None;
                    }
                    if fp.is_dir() {
                        let tmp_cbz = std::env::temp_dir().join(format!(
                            "aether_mum_{}_{}.cbz",
                            std::process::id(),
                            current_unix_secs()
                        ));
                        let f = fs::File::create(&tmp_cbz).ok()?;
                        let mut zw = zip::ZipWriter::new(f);
                        let opts = zip::write::SimpleFileOptions::default()
                            .compression_method(zip::CompressionMethod::Stored);
                        let mut imgs: Vec<(String, PathBuf)> = fs::read_dir(&fp)
                            .ok()?
                            .filter_map(Result::ok)
                            .filter_map(|e| {
                                let p = e.path();
                                if !p.is_file() || !aether_image::FormatRegistry::is_supported_image_extension(&p) {
                                    return None;
                                }
                                let n = e.file_name().to_string_lossy().to_string();
                                if n.starts_with('.') { return None; }
                                Some((n, p))
                            })
                            .collect();
                        imgs.sort_by(|a, b| natural_cmp(&a.0, &b.0));
                        let mut buf = vec![0u8; 64 * 1024];
                        for (name, p) in imgs {
                            if zw.start_file(&name, opts).is_err() { continue; }
                            if let Ok(mut src) = fs::File::open(&p) {
                                loop {
                                    match src.read(&mut buf) {
                                        Ok(0) | Err(_) => break,
                                        Ok(n) => {
                                            if zw.write_all(&buf[..n]).is_err() { break; }
                                        }
                                    }
                                }
                            }
                        }
                        zw.finish().ok()?;
                        return Some((tmp_cbz, format!("{}.cbz", ch.chapter_key), true));
                    }
                    Some((fp, ch.chapter_key, false))
                })
                .await
                .ok()
                .flatten();
                if let Some((fp, fname, cleanup)) = file_opt {
                    let lc = fname.to_ascii_lowercase();
                    let ctype = if lc.ends_with(".pdf") {
                        "application/pdf"
                    } else if lc.ends_with(".epub") {
                        "application/epub+zip"
                    } else {
                        "application/vnd.comicbook+zip"
                    };
                    stream_download_file(&mut stream, &fp, &fname, ctype, range_hdr.as_deref()).await;
                    if cleanup {
                        let _ = fs::remove_file(&fp);
                    }
                    return;
                }
                write_response(&mut stream, "404 Not Found", "text/plain", b"not found", &[]).await;
                return;
            }
        }

        if let Some(rest) = path_only.strip_prefix("/api/read/") {
            let segs: Vec<&str> = rest.split('/').collect();
            if segs.len() == 3 && segs[2] == "info" {
                let sid = segs[0].to_string();
                let ch_key = percent_decode(segs[1]);
                let st = state.clone();
                let val = tokio::task::spawn_blocking(move || build_read_info_json(&sid, &ch_key, &st))
                    .await
                    .ok()
                    .flatten();
                if let Some(v) = val {
                    write_json(&mut stream, "200 OK", &v).await;
                } else {
                    write_json(&mut stream, "404 Not Found", &json!({"error": "not found"})).await;
                }
                return;
            }
            if segs.len() == 4 && segs[2] == "page" {
                let sid = segs[0].to_string();
                let ch_key = percent_decode(segs[1]);
                let Ok(page_idx) = segs[3].parse::<usize>() else {
                    write_response(&mut stream, "400 Bad Request", "text/plain", b"bad page", &[])
                        .await;
                    return;
                };
                let dark_mode = query
                    .get("dark")
                    .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                    .unwrap_or(false);
                let st_clone = state.clone();
                let res = tokio::task::spawn_blocking(move || {
                    serve_chapter_page(&sid, &ch_key, page_idx, dark_mode, &st_clone)
                })
                .await
                .ok()
                .flatten();
                if let Some((ctype, data)) = res {
                    write_response(
                        &mut stream,
                        "200 OK",
                        ctype,
                        &data,
                        &[("Cache-Control", "public, max-age=3600".into())],
                    )
                    .await;
                } else {
                    write_response(&mut stream, "404 Not Found", "text/plain", b"not found", &[])
                        .await;
                }
                return;
            }
        }

        if let Some(rest) = path_only.strip_prefix("/api/download/") {
            if let Some((sid, ch_enc)) = rest.split_once('/') {
                let sid = sid.to_string();
                let ch_key = percent_decode(ch_enc);
                let st = state.clone();
                let file_opt = tokio::task::spawn_blocking(move || {
                    let snap = st.snapshot();
                    let (dir, _) = resolve_folder_by_sid(&sid, &snap)?;
                    let fp = safe_chapter_join(&dir, &ch_key)?;
                    if fp.is_dir() {
                        let tmp_cbz = std::env::temp_dir().join(format!(
                            "aether_ch_{}_{}.cbz",
                            std::process::id(),
                            current_unix_secs()
                        ));
                        let f = fs::File::create(&tmp_cbz).ok()?;
                        let mut zw = zip::ZipWriter::new(f);
                        let opts = zip::write::SimpleFileOptions::default()
                            .compression_method(zip::CompressionMethod::Stored);
                        let mut imgs: Vec<(String, PathBuf)> = fs::read_dir(&fp)
                            .ok()?
                            .filter_map(Result::ok)
                            .filter_map(|e| {
                                let p = e.path();
                                if !p.is_file()
                                    || !aether_image::FormatRegistry::is_supported_image_extension(&p)
                                {
                                    return None;
                                }
                                let n = e.file_name().to_string_lossy().to_string();
                                if n.starts_with('.') {
                                    return None;
                                }
                                Some((n, p))
                            })
                            .collect();
                        imgs.sort_by(|a, b| natural_cmp(&a.0, &b.0));
                        let mut buf = vec![0u8; 64 * 1024];
                        for (name, p) in imgs {
                            if zw.start_file(&name, opts).is_err() {
                                continue;
                            }
                            if let Ok(mut src) = fs::File::open(&p) {
                                loop {
                                    match src.read(&mut buf) {
                                        Ok(0) | Err(_) => break,
                                        Ok(n) => {
                                            if zw.write_all(&buf[..n]).is_err() {
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        zw.finish().ok()?;
                        return Some((tmp_cbz, format!("{ch_key}.cbz"), true));
                    }
                    Some((fp, ch_key, false))
                })
                .await
                .ok()
                .flatten();

                if let Some((fp, fname, cleanup)) = file_opt {
                    let lc = fname.to_ascii_lowercase();
                    let ctype = if lc.ends_with(".pdf") {
                        "application/pdf"
                    } else if lc.ends_with(".epub") {
                        "application/epub+zip"
                    } else {
                        "application/vnd.comicbook+zip"
                    };
                    stream_download_file(&mut stream, &fp, &fname, ctype, range_hdr.as_deref()).await;
                    if cleanup {
                        let _ = fs::remove_file(&fp);
                    }
                    return;
                }
                write_response(&mut stream, "404 Not Found", "text/plain", b"not found", &[]).await;
                return;
            }
        }
    }

    write_response(&mut stream, "404 Not Found", "text/plain", b"not found", &[]).await;
}

async fn stream_download_file(
    stream: &mut TcpStream,
    file_path: &Path,
    fname: &str,
    ctype: &str,
    range_hdr: Option<&str>,
) {
    let Ok(meta) = fs::metadata(file_path) else {
        write_response(stream, "404 Not Found", "text/plain", b"missing", &[]).await;
        return;
    };
    let file_len = meta.len();
    let safe_name = fname.replace('"', "_");

    let (status, start, end) = match range_hdr.and_then(|r| parse_range_header(r, file_len)) {
        Some((s, e)) => ("206 Partial Content", s, e),
        None => ("200 OK", 0, file_len.saturating_sub(1)),
    };
    let send_len = if file_len == 0 { 0 } else { end - start + 1 };

    let mut hdr = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {send_len}\r\nAccept-Ranges: bytes\r\nContent-Disposition: attachment; filename=\"{safe_name}\"\r\nConnection: close\r\n"
    );
    if status.starts_with("206") {
        hdr.push_str(&format!("Content-Range: bytes {start}-{end}/{file_len}\r\n"));
    }
    hdr.push_str("\r\n");
    if stream.write_all(hdr.as_bytes()).await.is_err() {
        return;
    }

    let Ok(mut file) = fs::File::open(file_path) else {
        return;
    };
    if start > 0 && file.seek(SeekFrom::Start(start)).is_err() {
        return;
    }
    let mut remaining = send_len;
    let mut chunk = vec![0u8; 64 * 1024];
    while remaining > 0 {
        let to_read = (chunk.len() as u64).min(remaining) as usize;
        match file.read(&mut chunk[..to_read]) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if stream.write_all(&chunk[..n]).await.is_err() {
                    break;
                }
                remaining -= n as u64;
            }
        }
    }
}

fn detect_device_label(ua: &str, client_hint: Option<&str>) -> String {
    if let Some(h) = client_hint.map(str::trim).filter(|s| !s.is_empty()) {
        let safe: String = h.chars().take(24).collect();
        return safe;
    }
    let u = ua.to_ascii_lowercase();
    if u.contains("ipad") {
        "iPad".into()
    } else if u.contains("iphone") {
        "iPhone".into()
    } else if u.contains("android") {
        "Android".into()
    } else if u.contains("macintosh") || u.contains("mac os") {
        "Mac".into()
    } else if u.contains("windows") {
        "Windows".into()
    } else if u.contains("linux") {
        "Linux".into()
    } else {
        "Web".into()
    }
}

fn compute_sync_version() -> u64 {
    let mut max_ms = 0u64;
    for p in [
        Some(LibraryTracker::storage_path()),
        aether_core::find_progress_file(),
        Some(AppConfig::config_file_path()),
        Some(aether_core::MummifiedStore::index_path()),
    ]
    .into_iter()
    .flatten()
    {
        if let Ok(m) = fs::metadata(p).and_then(|m| m.modified()) {
            let ms = m
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            if ms > max_ms {
                max_ms = ms;
            }
        }
    }
    max_ms
}

fn compute_home_bg_version(cfg: &AppConfig) -> String {
    let mut hasher = Sha256::new();
    if let Some(p) = &cfg.home_bg_image_path {
        hasher.update(p.to_string_lossy().as_bytes());
        if let Ok(m) = fs::metadata(p).and_then(|m| m.modified()) {
            let ms = m
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            hasher.update(ms.to_le_bytes());
        }
    }
    hasher.update(cfg.home_bg_blur.to_bits().to_le_bytes());
    hasher.update(cfg.home_bg_dim.to_bits().to_le_bytes());
    hasher.update([cfg.home_bg_fit as u8]);
    for c in cfg.home_bg_crop {
        hasher.update(c.to_bits().to_le_bytes());
    }
    let hex = format!("{:x}", hasher.finalize());
    hex[..12].to_string()
}

fn render_home_bg_jpeg(state: &ServerState) -> Option<Vec<u8>> {
    let snap = state.snapshot();
    if !snap.cfg.sync_home_bg_to_web {
        return None;
    }
    let bg_path = snap.cfg.home_bg_image_path.as_ref()?;
    if !bg_path.is_file() {
        return None;
    }
    let [cx, cy, cw, ch] = snap.cfg.home_bg_crop;
    let cache_key = format!(
        "home_bg:{}:{:.0}:{:.2}:{:.2}:{:.2}:{:.2}",
        bg_path.to_string_lossy(),
        snap.cfg.home_bg_blur,
        cx,
        cy,
        cw,
        ch
    );
    if let Some(hit) = state.pdf_page_cache.lock().get(&cache_key).cloned() {
        return Some(hit);
    }
    let (w, h, rgba) = aether_image::prepare_home_background_rgba(
        bg_path,
        snap.cfg.home_bg_crop,
        snap.cfg.home_bg_blur,
        1440,
        900,
    )?;
    let jpeg = encode_rgba_jpeg(w, h, &rgba, 80)?;
    state.pdf_page_cache.lock().put(cache_key, jpeg.clone());
    Some(jpeg)
}

fn is_archived_in_cfg(cfg: &AppConfig, dir: &Path) -> bool {
    let canon = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    cfg.archived_folders
        .iter()
        .any(|p| fs::canonicalize(p).unwrap_or_else(|_| p.clone()) == canon)
}

fn build_home_json(state: &ServerState) -> Value {
    let now = current_unix_secs();
    let snap = state.snapshot();
    let [ar, ag, ab] = snap.cfg.accent_rgb;
    let accent_hex = format!("#{:02x}{:02x}{:02x}", ar, ag, ab);

    let mut id_by_key: HashMap<String, String> = HashMap::new();
    for (sid, (dir, _)) in &snap.all_folders {
        id_by_key.insert(LibraryTracker::canonical_folder_key(dir), sid.clone());
    }

    let resume = snap
        .tracker
        .in_progress_resume_items_in_scope(&snap.roots, &snap.works);
    let in_prog_keys: HashSet<String> = resume
        .iter()
        .map(|r| LibraryTracker::canonical_folder_key(Path::new(&r.folder_path)))
        .collect();

    let reading_now: Vec<Value> = resume
        .iter()
        .filter(|r| !is_archived_in_cfg(&snap.cfg, Path::new(&r.folder_path)))
        .filter_map(|r| {
            let fk = LibraryTracker::canonical_folder_key(Path::new(&r.folder_path));
            let sid = id_by_key.get(&fk)?;
            Some(json!({
                "series_id": sid,
                "series_name": r.folder_name,
                "chapter_key": r.chapter_key,
                "chapter_title": r.chapter_title,
                "chapter_badge": extract_chapter_badge(&r.chapter_title, 0),
                "page": r.page,
                "total_pages": r.total_pages,
                "percent": r.percent,
                "device": r.device,
                "when": aether_core::format_relative_with_device(r.updated_at, now, r.device.as_deref()),
            }))
        })
        .collect();

    let mut next_up_items = Vec::new();
    let mut new_chapter_items = Vec::new();
    let mut series_json = Vec::new();
    let mut archived_json = Vec::new();
    let mut fav_chapters_json = Vec::new();
    let window_secs = 7 * 86_400;

    for (sid, dir, _) in &snap.series {
        let archived = is_archived_in_cfg(&snap.cfg, dir);
        let fk = LibraryTracker::canonical_folder_key(dir);
        let tf = snap.tracker.folders.get(&fk);
        let name = dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| sid.clone());
        let all_entries = scan_library_entries(dir, &snap.cfg, &snap.tracker);
        let entries: Vec<_> = all_entries
            .into_iter()
            .filter(|e| {
                if e.kind == crate::app::messages::LibraryItemKind::SubFolder {
                    return false;
                }
                let c = fs::canonicalize(&e.path)
                    .unwrap_or_else(|_| e.path.clone())
                    .to_string_lossy()
                    .to_string();
                !snap.hidden.contains(&c)
            })
            .collect();
        let (completed_count, total_chapters, updated_at, _) =
            crate::app::library::recursive_folder_stats(dir, &snap.tracker, 5);
        let updated_at = updated_at.max(tf.map(|f| f.updated_at).unwrap_or(0));
        let is_fav = snap.favorites.contains(&fk);
        let is_pinned = snap.tracker.is_folder_pinned(dir);
        let section =
            if aether_core::is_under_root_or_work(dir, &snap.novel_roots, &snap.novel_works) {
                "novels"
            } else {
                "manga"
            };

        if archived {
            archived_json.push(json!({
                "id": sid,
                "name": name,
                "section": section,
                "completed_count": completed_count,
                "total_chapters": total_chapters,
                "updated_at": updated_at,
                "is_favorite": is_fav,
                "is_pinned": is_pinned,
                "is_archived": true,
            }));
            continue;
        }

        if !in_prog_keys.contains(&fk) && completed_count > 0 {
            let last_done_idx = tf
                .and_then(|f| f.last_chapter_key.as_deref())
                .and_then(|lk| entries.iter().position(|e| e.chapter_key == lk))
                .filter(|&i| entries[i].completed)
                .or_else(|| {
                    entries.iter().rposition(|e| {
                        e.completed
                            && !tf
                                .and_then(|f| f.chapters.get(&e.chapter_key))
                                .map(|c| c.is_peek)
                                .unwrap_or(false)
                    })
                });
            let next_e = last_done_idx
                .and_then(|i| entries.iter().skip(i + 1).find(|e| !e.completed))
                .or_else(|| entries.iter().find(|e| !e.completed));
            if let Some(ne) = next_e {
                next_up_items.push((
                    updated_at,
                    json!({
                        "series_id": sid,
                        "series_name": name,
                        "chapter_key": ne.chapter_key,
                        "chapter_title": ne.title,
                        "chapter_badge": ne.chapter_badge,
                        "last_finished_title": last_done_idx.and_then(|i| entries.get(i)).map(|e| e.title.clone()).unwrap_or_default(),
                    }),
                ));
            }
        }

        // 7-day New Chapters batch
        let mut fresh: Vec<(u64, &_)> = entries
            .iter()
            .filter_map(|e| {
                let ts = file_newest_ts(&e.path);
                if ts > 0 && now.saturating_sub(ts) <= window_secs {
                    Some((ts, e))
                } else {
                    None
                }
            })
            .collect();
        if !fresh.is_empty() && !fresh.iter().all(|(_, e)| e.completed) {
            fresh.sort_by(|a, b| b.0.cmp(&a.0));
            let newest_ts = fresh[0].0;
            let lat = fresh[0].1;
            let badge = if fresh.len() == 1 {
                format!("{} Added", lat.chapter_badge)
            } else {
                format!("{} New", fresh.len())
            };
            let headline = if fresh.len() == 1 {
                lat.title.clone()
            } else {
                format!("{} New Chapters", fresh.len())
            };
            new_chapter_items.push((
                newest_ts,
                json!({
                    "series_id": sid,
                    "series_name": name,
                    "latest_key": lat.chapter_key,
                    "badge": badge,
                    "headline": headline,
                    "when": format_relative_timestamp(newest_ts, now),
                }),
            ));
        }

        for e in &entries {
            let c = fs::canonicalize(&e.path)
                .unwrap_or_else(|_| e.path.clone())
                .to_string_lossy()
                .to_string();
            if snap.favorites.contains(&c) {
                fav_chapters_json.push(json!({
                    "series_id": sid,
                    "series_name": name,
                    "chapter_key": e.chapter_key,
                    "chapter_badge": e.chapter_badge,
                    "title": e.title,
                    "completed": e.completed,
                }));
            }
        }

        let section =
            if aether_core::is_under_root_or_work(dir, &snap.novel_roots, &snap.novel_works) {
                "novels"
            } else {
                "manga"
            };
        series_json.push(json!({
            "id": sid,
            "name": name,
            "section": section,
            "completed_count": completed_count,
            "total_chapters": total_chapters,
            "updated_at": updated_at,
            "is_favorite": is_fav,
            "is_pinned": is_pinned,
        }));
    }
    next_up_items.sort_by(|a, b| b.0.cmp(&a.0));
    new_chapter_items.sort_by(|a, b| b.0.cmp(&a.0));

    let pinned_series: Vec<Value> = snap
        .tracker
        .pinned_folders_sorted()
        .into_iter()
        .filter_map(|pf| {
            let dir = Path::new(&pf.folder_path);
            let fk = LibraryTracker::canonical_folder_key(dir);
            let sid = id_by_key.get(&fk)?;
            let section =
                if aether_core::is_under_root_or_work(dir, &snap.novel_roots, &snap.novel_works) {
                    "novels"
                } else {
                    "manga"
                };
            Some(json!({
                "id": sid,
                "name": pf.display_name,
                "section": section,
                "is_archived": is_archived_in_cfg(&snap.cfg, dir),
            }))
        })
        .collect();

    let history_count = snap.tracker.history.len();
    let mummified_count = aether_core::MummifiedStore::load().chapters.len();

    let bg_enabled = snap.cfg.sync_home_bg_to_web
        && snap
            .cfg
            .home_bg_image_path
            .as_ref()
            .map(|p| p.is_file())
            .unwrap_or(false);
    let home_bg = json!({
        "enabled": bg_enabled,
        "dim": snap.cfg.home_bg_dim.clamp(0.0, 0.95),
        "fit": match snap.cfg.home_bg_fit {
            aether_core::HomeBgFitMode::AutoFit => "cover",
            aether_core::HomeBgFitMode::Contain => "contain",
            aether_core::HomeBgFitMode::Fill => "100% 100%",
        },
        "v": compute_home_bg_version(&snap.cfg),
    });

    json!({
        "accent_hex": accent_hex,
        "endless_reading": snap.cfg.endless_reading,
        "default_grid_filter": match snap.cfg.default_grid_filter {
            aether_core::DefaultGridFilter::All => "all",
            aether_core::DefaultGridFilter::Unread => "unread",
        },
        "sync_version": compute_sync_version(),
        "home_bg": home_bg,
        "reading_now": reading_now,
        "next_up": next_up_items.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
        "new_chapters": new_chapter_items.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
        "series": series_json,
        "pinned_series": pinned_series,
        "archived": archived_json,
        "favorite_chapters": fav_chapters_json,
        "history_count": history_count,
        "mummified_count": mummified_count,
    })
}

fn build_history_json(query: &HashMap<String, String>, state: &ServerState) -> Value {
    let now = current_unix_secs();
    let snap = state.snapshot();
    let mut id_by_key: HashMap<String, String> = HashMap::new();
    for (sid, (dir, _)) in &snap.all_folders {
        id_by_key.insert(LibraryTracker::canonical_folder_key(dir), sid.clone());
    }

    let page = query
        .get("page")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(1)
        .max(1);
    let per_page = query
        .get("per_page")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(50)
        .clamp(1, 100);
    let q_lower = query
        .get("q")
        .map(|s| s.trim().to_lowercase())
        .unwrap_or_default();
    let work_filter = query
        .get("work")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty());
    let vol_filter = query
        .get("vol")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty());
    let num_filter = query
        .get("num")
        .map(|s| s.trim().to_lowercase())
        .unwrap_or_default();

    let all_hist = snap.tracker.history_sorted();
    let mut works_set = std::collections::BTreeSet::new();
    let mut vols_set = std::collections::BTreeSet::new();
    for h in &all_hist {
        if !h.folder_name.is_empty() {
            works_set.insert(h.folder_name.clone());
        }
        if work_filter.map(|w| w == h.folder_name).unwrap_or(true) {
            let (ev, _) = aether_core::extract_volume_and_chapter_numbers(&h.chapter_title);
            if let Some(v) = h.volume_number.as_deref().or(ev.as_deref()) {
                vols_set.insert(v.to_string());
            }
        }
    }
    let mut works: Vec<String> = works_set.into_iter().collect();
    works.sort_by(|a, b| natural_cmp(a, b));
    let mut volumes: Vec<String> = vols_set.into_iter().collect();
    volumes.sort_by(|a, b| natural_cmp(a, b));

    let filtered: Vec<_> = all_hist
        .into_iter()
        .filter(|h| {
            if let Some(wf) = work_filter {
                if h.folder_name != wf {
                    return false;
                }
            }
            let (ev, ec) = aether_core::extract_volume_and_chapter_numbers(&h.chapter_title);
            let vol_val = h.volume_number.as_deref().or(ev.as_deref());
            let ch_val = h.chapter_number.as_deref().or(ec.as_deref());
            if let Some(vf) = vol_filter {
                if vol_val != Some(vf) {
                    return false;
                }
            }
            if !num_filter.is_empty() {
                let m_ch = ch_val
                    .map(|s| s.to_lowercase() == num_filter || s.to_lowercase().contains(&num_filter))
                    .unwrap_or(false);
                let m_vol = vol_val.map(|s| s.to_lowercase() == num_filter).unwrap_or(false);
                let m_badge = h
                    .chapter_badge
                    .as_deref()
                    .map(|s| s.to_lowercase().contains(&num_filter))
                    .unwrap_or(false);
                if !m_ch && !m_vol && !m_badge {
                    return false;
                }
            }
            if !q_lower.is_empty() {
                let ok = h.chapter_title.to_lowercase().contains(&q_lower)
                    || h.folder_name.to_lowercase().contains(&q_lower)
                    || h.read_date
                        .as_deref()
                        .map(|d| d.to_lowercase().contains(&q_lower))
                        .unwrap_or(false)
                    || h.chapter_badge
                        .as_deref()
                        .map(|b| b.to_lowercase().contains(&q_lower))
                        .unwrap_or(false);
                if !ok {
                    return false;
                }
            }
            true
        })
        .collect();

    let total = filtered.len();
    let total_pages = ((total + per_page - 1) / per_page).max(1);
    let clamped_page = page.min(total_pages);
    let start = (clamped_page - 1) * per_page;
    let end = (start + per_page).min(total);

    let items: Vec<Value> = filtered[start..end]
        .iter()
        .map(|h| {
            let exists = Path::new(&h.chapter_path).exists();
            let sid = id_by_key.get(&h.folder_key).cloned().unwrap_or_default();
            json!({
                "series_id": sid,
                "folder_key": h.folder_key,
                "folder_name": h.folder_name,
                "chapter_key": h.chapter_key,
                "chapter_title": h.chapter_title,
                "chapter_badge": extract_chapter_badge(&h.chapter_title, 0),
                "volume_number": h.volume_number,
                "chapter_number": h.chapter_number,
                "page": h.page,
                "total_pages": h.total_pages,
                "completed": h.completed,
                "device": h.device,
                "when": aether_core::format_relative_with_device(h.read_at, now, h.device.as_deref()),
                "thumb_file": h.thumb_file,
                "exists": exists,
            })
        })
        .collect();

    json!({
        "items": items,
        "total": total,
        "page": clamped_page,
        "per_page": per_page,
        "total_pages": total_pages,
        "works": works,
        "volumes": volumes,
    })
}

fn build_mummified_list_json() -> Value {
    let store = aether_core::MummifiedStore::load();
    json!({ "chapters": store.chapters })
}

fn build_mummified_read_info_json(id: &str) -> Option<Value> {
    let store = aether_core::MummifiedStore::load();
    let ch = store.find_by_id(id)?;
    let fp = PathBuf::from(&ch.stored_path);
    if !fp.exists() {
        return None;
    }
    let page_count = if fp.is_dir()
        || fp
            .extension()
            .and_then(|x| x.to_str())
            .map(|s| s.eq_ignore_ascii_case("cbz"))
            .unwrap_or(false)
    {
        CbzDocument::open(&fp).ok()?.page_count()
    } else {
        PdfDocumentHandle::open(&fp).ok()?.page_count()
    };
    Some(json!({
        "title": ch.chapter_title,
        "series_name": ch.series_name,
        "page_count": page_count,
        "page": 0,
        "completed": false,
        "prev_key": Value::Null,
        "next_key": Value::Null,
        "format": ch.format,
        "is_mummified": true,
        "mummified_id": ch.id,
    }))
}

fn render_mummified_cover_jpeg(id: &str, state: &ServerState) -> Option<Vec<u8>> {
    let store = aether_core::MummifiedStore::load();
    let ch = store.find_by_id(id)?;
    if let Some(tf) = &ch.thumb_file {
        let tp = aether_core::MummifiedStore::thumbs_dir().join(tf);
        if let Ok(bytes) = fs::read(tp) {
            return Some(bytes);
        }
    }
    let fp = PathBuf::from(&ch.stored_path);
    let kind = library_item_kind_for_path(&fp)?;
    let (w, h, raw) = decode_library_cover_cached(&fp, kind, &state.image_engine)?;
    encode_rgba_jpeg(w, h, &raw, 80)
}

fn serve_mummified_page(
    id: &str,
    page_idx: usize,
    dark_mode: bool,
    state: &ServerState,
) -> Option<(&'static str, Vec<u8>)> {
    let store = aether_core::MummifiedStore::load();
    let ch = store.find_by_id(id)?;
    let fp = PathBuf::from(&ch.stored_path);
    let cache_key = format!(
        "mum:{}:{}:{}",
        if dark_mode { "dark" } else { "norm" },
        id,
        page_idx
    );
    if let Some(hit) = state.pdf_page_cache.lock().get(&cache_key).cloned() {
        return Some(("image/jpeg", hit));
    }
    let is_cbz_or_dir = fp.is_dir()
        || fp
            .extension()
            .and_then(|x| x.to_str())
            .map(|s| s.eq_ignore_ascii_case("cbz"))
            .unwrap_or(false);
    if is_cbz_or_dir {
        let cbz = CbzDocument::open(&fp).ok()?;
        if dark_mode {
            let frame = cbz.decode_page(page_idx, &state.image_engine).ok()?;
            let mut buf = frame.rgba_pixels.to_vec();
            aether_image::apply_novel_dark_mode_rgba(
                &mut buf,
                frame.width,
                frame.height,
                &aether_image::DarkModeConfig::default(),
            );
            let jpeg = encode_rgba_jpeg(frame.width, frame.height, &buf, 86)?;
            state.pdf_page_cache.lock().put(cache_key, jpeg.clone());
            return Some(("image/jpeg", jpeg));
        }
        let (name, raw) = cbz.read_raw_page_bytes(page_idx).ok()?;
        return Some((content_type_for_image(&name), raw));
    }
    let pdf = PdfDocumentHandle::open(&fp).ok()?;
    let frame = pdf.render_page_surface(page_idx, 144, 0).ok()?;
    let jpeg = if dark_mode {
        let mut buf = frame.rgba_pixels.to_vec();
        aether_image::apply_novel_dark_mode_rgba(
            &mut buf,
            frame.width,
            frame.height,
            &aether_image::DarkModeConfig::default(),
        );
        encode_rgba_jpeg(frame.width, frame.height, &buf, 86)?
    } else {
        encode_rgba_jpeg(frame.width, frame.height, &frame.rgba_pixels, 85)?
    };
    state.pdf_page_cache.lock().put(cache_key, jpeg.clone());
    Some(("image/jpeg", jpeg))
}

fn filtered_series_entries(
    sid: &str,
    snap: &LibrarySnapshot,
) -> Option<(PathBuf, String, Vec<crate::app::messages::LibraryEntry>)> {
    let (dir, _) = resolve_folder_by_sid(sid, snap)?;
    let name = dir
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| sid.to_string());
    let entries = scan_library_entries(&dir, &snap.cfg, &snap.tracker)
        .into_iter()
        .filter(|e| {
            let c = fs::canonicalize(&e.path)
                .unwrap_or_else(|_| e.path.clone())
                .to_string_lossy()
                .to_string();
            !snap.hidden.contains(&c)
        })
        .collect();
    Some((dir, name, entries))
}

fn build_series_json(sid: &str, state: &ServerState) -> Option<Value> {
    let snap = state.snapshot();
    let (_, parent_id) = resolve_folder_by_sid(sid, &snap)?;
    let (dir, name, entries) = filtered_series_entries(sid, &snap)?;
    let fk = LibraryTracker::canonical_folder_key(&dir);
    let (completed_count, total_chapters, _, _) =
        crate::app::library::recursive_folder_stats(&dir, &snap.tracker, 5);

    let tf = snap.tracker.get_folder(&dir);
    let resume_key = tf
        .and_then(|f| f.last_chapter_key.clone())
        .filter(|k| {
            entries
                .iter()
                .any(|e| e.kind != crate::app::messages::LibraryItemKind::SubFolder && &e.chapter_key == k)
        })
        .or_else(|| {
            let last_non_peek_done = entries.iter().rposition(|e| {
                e.kind != crate::app::messages::LibraryItemKind::SubFolder
                    && e.completed
                    && !tf
                        .and_then(|f| f.chapters.get(&e.chapter_key))
                        .map(|c| c.is_peek)
                        .unwrap_or(false)
            });
            last_non_peek_done
                .and_then(|i| {
                    entries
                        .iter()
                        .skip(i + 1)
                        .find(|e| e.kind != crate::app::messages::LibraryItemKind::SubFolder && !e.completed)
                })
                .map(|e| e.chapter_key.clone())
        })
        .or_else(|| {
            entries
                .iter()
                .find(|e| e.kind != crate::app::messages::LibraryItemKind::SubFolder && !e.completed)
                .map(|e| e.chapter_key.clone())
        })
        .or_else(|| {
            entries
                .iter()
                .find(|e| e.kind != crate::app::messages::LibraryItemKind::SubFolder)
                .map(|e| e.chapter_key.clone())
        });

    let chapters: Vec<Value> = entries
        .iter()
        .map(|e| {
            let is_folder = e.kind == crate::app::messages::LibraryItemKind::SubFolder;
            let pages = e.total_pages.unwrap_or(0);
            let page = e.saved_page.unwrap_or(0);
            let progress = if is_folder {
                if e.sub_total > 0 {
                    (e.sub_completed as f64 / e.sub_total as f64).clamp(0.0, 1.0)
                } else {
                    0.0
                }
            } else if e.completed {
                1.0
            } else if pages > 0 {
                ((page + 1) as f64 / pages as f64).clamp(0.0, 0.99)
            } else {
                0.0
            };
            let c = fs::canonicalize(&e.path)
                .unwrap_or_else(|_| e.path.clone())
                .to_string_lossy()
                .to_string();
            json!({
                "key": e.chapter_key,
                "title": e.title,
                "chapter_badge": e.chapter_badge,
                "size_bytes": e.file_size_bytes,
                "pages": pages,
                "page": page,
                "completed": e.completed,
                "is_new": e.is_new,
                "is_favorite": snap.favorites.contains(&c),
                "progress": progress,
                "is_folder": is_folder,
                "sub_series_id": if is_folder { series_id_for(&e.path) } else { String::new() },
                "sub_completed": e.sub_completed,
                "sub_total": e.sub_total,
            })
        })
        .collect();

    Some(json!({
        "id": sid,
        "parent_id": parent_id,
        "name": name,
        "is_favorite": snap.favorites.contains(&fk),
        "is_pinned": snap.tracker.is_folder_pinned(&dir),
        "default_grid_filter": match snap.cfg.default_grid_filter {
            aether_core::DefaultGridFilter::All => "all",
            aether_core::DefaultGridFilter::Unread => "unread",
        },
        "blur_unread": snap.cfg.is_folder_blur_unread(&dir),
        "completed_count": completed_count,
        "total_chapters": total_chapters,
        "resume_key": resume_key,
        "chapters": chapters,
    }))
}

fn build_download_plan_json(sid: &str, state: &ServerState) -> Option<Value> {
    let snap = state.snapshot();
    let (_, _, entries) = filtered_series_entries(sid, &snap)?;
    let total_size_bytes: u64 = entries.iter().map(|e| e.file_size_bytes).sum();
    let mut parts = Vec::new();
    let mut start = 0usize;
    while start < entries.len() {
        let mut cur_bytes = 0u64;
        let mut end = start;
        while end < entries.len() {
            let sz = entries[end].file_size_bytes;
            if end > start && cur_bytes + sz > MAX_IOS_PART_BYTES {
                break;
            }
            cur_bytes += sz;
            end += 1;
        }
        let end_inc = end - 1;
        let part_num = parts.len() + 1;
        parts.push(json!({
            "part": part_num,
            "start": start,
            "end": end_inc,
            "chapter_count": end - start,
            "size_bytes": cur_bytes,
            "label": format!("Part {} (Ch {}–{})", part_num, start + 1, end_inc + 1),
        }));
        start = end;
    }

    Some(json!({
        "total_chapters": entries.len(),
        "total_size_bytes": total_size_bytes,
        "parts": parts,
    }))
}

fn build_series_zip_bundle(
    sid: &str,
    start: usize,
    end: usize,
    state: &ServerState,
) -> Option<(PathBuf, String)> {
    let snap = state.snapshot();
    let (_, name, entries) = filtered_series_entries(sid, &snap)?;
    if entries.is_empty() || start >= entries.len() {
        return None;
    }
    let end_inc = end.min(entries.len() - 1);
    if end_inc < start {
        return None;
    }
    let slice = &entries[start..=end_inc];
    let dl_name = if start == 0 && end_inc == entries.len() - 1 {
        format!("{}.zip", name)
    } else {
        format!("{} (Ch {}-{}).zip", name, start + 1, end_inc + 1)
    };
    let tmp_dir = AppConfig::cache_dir_path();
    let _ = fs::create_dir_all(&tmp_dir);
    let tmp_zip = tmp_dir.join(format!("bundle_{}_{}.zip", std::process::id(), current_unix_secs()));

    let file = fs::File::create(&tmp_zip).ok()?;
    let mut zw = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored)
        .large_file(true);

    let mut copy_buf = vec![0u8; 64 * 1024];
    for e in slice {
        if e.path.is_dir() && crate::app::library::folder_contains_supported_image(&e.path) {
            let mut imgs: Vec<(String, PathBuf)> = fs::read_dir(&e.path)
                .ok()
                .into_iter()
                .flatten()
                .filter_map(Result::ok)
                .filter_map(|ent| {
                    let p = ent.path();
                    if !p.is_file() || !aether_image::FormatRegistry::is_supported_image_extension(&p) {
                        return None;
                    }
                    let n = ent.file_name().to_string_lossy().to_string();
                    if n.starts_with('.') {
                        return None;
                    }
                    Some((n, p))
                })
                .collect();
            imgs.sort_by(|a, b| natural_cmp(&a.0, &b.0));
            for (name, p) in imgs {
                let zip_entry_name = format!("{}/{}", e.chapter_key, name);
                if zw.start_file(&zip_entry_name, opts).is_err() {
                    continue;
                }
                if let Ok(mut src) = fs::File::open(&p) {
                    loop {
                        match src.read(&mut copy_buf) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => {
                                if zw.write_all(&copy_buf[..n]).is_err() {
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            continue;
        }
        if !e.path.is_file() {
            continue;
        }
        if zw.start_file(&e.chapter_key, opts).is_err() {
            continue;
        }
        let Ok(mut src) = fs::File::open(&e.path) else {
            continue;
        };
        loop {
            match src.read(&mut copy_buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if zw.write_all(&copy_buf[..n]).is_err() {
                        break;
                    }
                }
            }
        }
    }
    zw.finish().ok()?;
    Some((tmp_zip, dl_name))
}

fn render_series_poster_jpeg(sid: &str, blur: bool, state: &ServerState) -> Option<Vec<u8>> {
    let cache_key = format!("s:{sid}");
    if blur {
        if let Some(hit) = state.blurred_cover_cache.lock().get(&cache_key).cloned() {
            return Some(hit);
        }
    }
    let snap = state.snapshot();
    let (dir, _) = resolve_folder_by_sid(sid, &snap)?;
    let custom_poster = snap
        .series
        .iter()
        .find(|(id, _, _)| id == sid)
        .and_then(|(_, _, p)| p.as_deref());
    let entries = scan_library_entries(&dir, &snap.cfg, &snap.tracker);
    let (w, h, raw) =
        decode_manga_poster_cached(&dir, custom_poster, &entries, &state.image_engine)?;
    if blur {
        let (bw, bh, braw) =
            aether_image::prepare_blurred_card_cover_rgba(w, h, &raw, 120, 168, 0.0, [24, 24, 28]);
        let jpeg = encode_rgba_jpeg(bw, bh, &braw, 72)?;
        state.blurred_cover_cache.lock().put(cache_key, jpeg.clone());
        Some(jpeg)
    } else {
        encode_rgba_jpeg(w, h, &raw, 82)
    }
}

fn render_chapter_cover_jpeg(
    sid: &str,
    ch_key: &str,
    blur: bool,
    state: &ServerState,
) -> Option<Vec<u8>> {
    let cache_key = format!("ch:{sid}:{ch_key}");
    if blur {
        if let Some(hit) = state.blurred_cover_cache.lock().get(&cache_key).cloned() {
            return Some(hit);
        }
    }
    let snap = state.snapshot();
    if let Some((dir, _)) = resolve_folder_by_sid(sid, &snap) {
        if let Some(fp) = safe_chapter_join(&dir, ch_key) {
            if let Some(kind) = library_item_kind_for_path(&fp) {
                if let Some((w, h, raw)) =
                    decode_library_cover_cached(&fp, kind, &state.image_engine)
                {
                    let _ = ensure_history_thumb_jpeg(&fp, kind, &state.image_engine);
                    if blur {
                        let (bw, bh, braw) = aether_image::prepare_blurred_card_cover_rgba(
                            w, h, &raw, 120, 168, 0.0, [24, 24, 28],
                        );
                        let jpeg = encode_rgba_jpeg(bw, bh, &braw, 72)?;
                        state
                            .blurred_cover_cache
                            .lock()
                            .put(cache_key, jpeg.clone());
                        return Some(jpeg);
                    }
                    return encode_rgba_jpeg(w, h, &raw, 80);
                }
            }
        }
    }
    if let Some(entry) = snap.tracker.history.iter().find(|h| h.chapter_key == ch_key) {
        if let Some(tf) = &entry.thumb_file {
            let data = fs::read(LibraryTracker::history_thumbs_dir().join(tf)).ok()?;
            if blur {
                let img = image::load_from_memory(&data).ok()?.to_rgba8();
                let (w, h) = img.dimensions();
                let (bw, bh, braw) = aether_image::prepare_blurred_card_cover_rgba(
                    w,
                    h,
                    img.as_raw(),
                    120,
                    168,
                    0.0,
                    [24, 24, 28],
                );
                let jpeg = encode_rgba_jpeg(bw, bh, &braw, 72)?;
                state.blurred_cover_cache.lock().put(cache_key, jpeg.clone());
                return Some(jpeg);
            }
            return Some(data);
        }
    }
    None
}

fn chapter_num_label(title: &str, one_based_idx: usize) -> String {
    let (ext_vol, ext_ch) = aether_core::extract_volume_and_chapter_numbers(title);
    ext_ch.or(ext_vol).unwrap_or_else(|| {
        let b = extract_chapter_badge(title, one_based_idx);
        b.strip_prefix('#').unwrap_or(&b).to_string()
    })
}

fn build_series_sync_status_from_tracker(
    dir: &Path,
    readable: &[crate::app::messages::LibraryEntry],
    tracker: &LibraryTracker,
) -> Value {
    let Some(folder) = tracker.get_folder(dir) else {
        return json!({
            "series_updated_at": 0,
            "last_chapter_key": Value::Null,
            "resume_chapter_key": Value::Null,
        });
    };
    let last_key = folder.last_chapter_key.clone();
    let last_pos = last_key
        .as_deref()
        .and_then(|lk| readable.iter().position(|e| e.chapter_key == lk));
    let last_entry = last_pos.and_then(|i| readable.get(i));
    let last_ch_prog = last_key.as_deref().and_then(|lk| folder.chapters.get(lk));
    let last_completed = last_ch_prog.map(|c| c.completed).unwrap_or(false);
    let last_page = last_ch_prog.map(|c| c.page).unwrap_or(folder.last_page);
    let last_total = last_ch_prog
        .map(|c| c.total_pages)
        .unwrap_or(folder.last_total_pages);
    let last_title = last_entry
        .map(|e| e.title.clone())
        .or_else(|| folder.last_chapter_title.clone())
        .or_else(|| last_key.clone())
        .unwrap_or_default();
    let last_num = chapter_num_label(&last_title, last_pos.map(|i| i + 1).unwrap_or(0));

    let (resume_key, resume_title, resume_num, resume_page, last_finished) =
        if last_completed {
            if let Some(next_e) = last_pos.and_then(|i| readable.get(i + 1)) {
                let npos = last_pos.unwrap_or(0) + 2;
                (
                    Some(next_e.chapter_key.clone()),
                    next_e.title.clone(),
                    chapter_num_label(&next_e.title, npos),
                    0usize,
                    true,
                )
            } else {
                (last_key.clone(), last_title.clone(), last_num.clone(), last_page, true)
            }
        } else {
            (last_key.clone(), last_title.clone(), last_num.clone(), last_page, false)
        };

    json!({
        "series_updated_at": folder.updated_at,
        "last_chapter_key": last_key,
        "last_chapter_title": last_title,
        "last_chapter_num": last_num,
        "last_page": last_page,
        "last_total_pages": last_total,
        "last_completed": last_completed,
        "last_finished": last_finished,
        "last_device": folder.last_device,
        "last_session_id": folder.last_session_id,
        "resume_chapter_key": resume_key,
        "resume_chapter_title": resume_title,
        "resume_chapter_num": resume_num,
        "resume_page": resume_page,
    })
}

fn build_series_sync_status_json(sid: &str, state: &ServerState) -> Option<Value> {
    let snap = state.snapshot();
    let (dir, _, entries) = filtered_series_entries(sid, &snap)?;
    let readable: Vec<_> = entries
        .into_iter()
        .filter(|e| e.kind != crate::app::messages::LibraryItemKind::SubFolder)
        .collect();
    Some(build_series_sync_status_from_tracker(&dir, &readable, &snap.tracker))
}

fn build_read_info_json(sid: &str, ch_key: &str, state: &ServerState) -> Option<Value> {
    let snap = state.snapshot();
    let (dir, series_name, entries) = filtered_series_entries(sid, &snap)?;
    let readable: Vec<_> = entries
        .into_iter()
        .filter(|e| e.kind != crate::app::messages::LibraryItemKind::SubFolder)
        .collect();
    let pos = readable.iter().position(|e| e.chapter_key == ch_key)?;
    let entry = &readable[pos];
    let fp = safe_chapter_join(&dir, ch_key)?;

    let (page_count, format) = if fp.is_dir() {
        (CbzDocument::open(&fp).ok()?.page_count(), "images")
    } else if fp
        .extension()
        .and_then(|x| x.to_str())
        .map(|s| s.eq_ignore_ascii_case("cbz"))
        .unwrap_or(false)
    {
        (CbzDocument::open(&fp).ok()?.page_count(), "cbz")
    } else if fp
        .extension()
        .and_then(|x| x.to_str())
        .map(|s| s.eq_ignore_ascii_case("epub"))
        .unwrap_or(false)
    {
        (PdfDocumentHandle::open(&fp).ok()?.page_count(), "epub")
    } else {
        (PdfDocumentHandle::open(&fp).ok()?.page_count(), "pdf")
    };

    let prev_key = pos
        .checked_sub(1)
        .and_then(|i| readable.get(i))
        .map(|e| e.chapter_key.clone());
    let next_key = readable.get(pos + 1).map(|e| e.chapter_key.clone());
    let chapter_num = chapter_num_label(&entry.title, pos + 1);

    let ordered_keys: Vec<String> = readable.iter().map(|e| e.chapter_key.clone()).collect();
    let folder = snap.tracker.get_folder(&dir);
    let series_updated_at = folder.map(|f| f.updated_at).unwrap_or(0);
    let is_peek_ahead = snap
        .tracker
        .is_far_ahead_peek(&dir, ch_key, &ordered_keys);
    let frontier_idx = snap.tracker.reading_frontier_index(&dir, &ordered_keys);
    let (frontier_key, frontier_title, frontier_num, frontier_page) =
        if let Some(fi) = frontier_idx.and_then(|i| readable.get(i).map(|e| (i, e))) {
            let f_prog = folder.and_then(|f| f.chapters.get(&fi.1.chapter_key));
            let f_pg = f_prog
                .map(|c| c.page)
                .or_else(|| folder.map(|f| f.last_page))
                .unwrap_or(0);
            (
                Some(fi.1.chapter_key.clone()),
                Some(fi.1.title.clone()),
                Some(chapter_num_label(&fi.1.title, fi.0 + 1)),
                f_pg,
            )
        } else {
            (None, None, None, 0)
        };

    let mum_store = aether_core::MummifiedStore::load();
    let is_mummified = mum_store.is_path_mummified(&fp);

    Some(json!({
        "title": entry.title,
        "chapter_num": chapter_num,
        "chapter_index": pos,
        "series_name": series_name,
        "page_count": page_count,
        "page": entry.saved_page.unwrap_or(0).min(page_count.saturating_sub(1)),
        "completed": entry.completed,
        "prev_key": prev_key,
        "next_key": next_key,
        "format": format,
        "is_mummified": is_mummified,
        "series_updated_at": series_updated_at,
        "is_peek_ahead": is_peek_ahead,
        "frontier_chapter_key": frontier_key,
        "frontier_chapter_title": frontier_title,
        "frontier_chapter_num": frontier_num,
        "frontier_page": frontier_page,
    }))
}

fn serve_chapter_page(
    sid: &str,
    ch_key: &str,
    page_idx: usize,
    dark_mode: bool,
    state: &ServerState,
) -> Option<(&'static str, Vec<u8>)> {
    let snap = state.snapshot();
    let (dir, _) = resolve_folder_by_sid(sid, &snap)?;
    let fp = safe_chapter_join(&dir, ch_key)?;

    let cache_key = format!(
        "{}:{}:{}:{}",
        if dark_mode { "dark" } else { "norm" },
        sid,
        ch_key,
        page_idx
    );
    if let Some(hit) = state.pdf_page_cache.lock().get(&cache_key).cloned() {
        return Some(("image/jpeg", hit));
    }

    let is_cbz_or_dir = fp.is_dir()
        || fp
            .extension()
            .and_then(|x| x.to_str())
            .map(|s| s.eq_ignore_ascii_case("cbz"))
            .unwrap_or(false);

    if is_cbz_or_dir {
        let cbz = CbzDocument::open(&fp).ok()?;
        if dark_mode {
            let frame = cbz.decode_page(page_idx, &state.image_engine).ok()?;
            let mut buf = frame.rgba_pixels.to_vec();
            aether_image::apply_novel_dark_mode_rgba(
                &mut buf,
                frame.width,
                frame.height,
                &aether_image::DarkModeConfig::default(),
            );
            let jpeg = encode_rgba_jpeg(frame.width, frame.height, &buf, 86)?;
            state.pdf_page_cache.lock().put(cache_key, jpeg.clone());
            return Some(("image/jpeg", jpeg));
        }
        let (name, raw) = cbz.read_raw_page_bytes(page_idx).ok()?;
        return Some((content_type_for_image(&name), raw));
    }

    let pdf = PdfDocumentHandle::open(&fp).ok()?;
    let frame = pdf.render_page_surface(page_idx, 144, 0).ok()?;
    let jpeg = if dark_mode {
        let mut buf = frame.rgba_pixels.to_vec();
        aether_image::apply_novel_dark_mode_rgba(
            &mut buf,
            frame.width,
            frame.height,
            &aether_image::DarkModeConfig::default(),
        );
        encode_rgba_jpeg(frame.width, frame.height, &buf, 86)?
    } else {
        encode_rgba_jpeg(frame.width, frame.height, &frame.rgba_pixels, 85)?
    };
    state.pdf_page_cache.lock().put(cache_key, jpeg.clone());
    Some(("image/jpeg", jpeg))
}

fn handle_progress_post(body: &[u8], ua: &str, state: &ServerState) -> Option<Value> {
    let val = serde_json::from_slice::<Value>(body).ok()?;
    let sid = val.get("series_id").and_then(Value::as_str)?;
    let ch_key = val.get("ch_key").and_then(Value::as_str)?;
    let page = val.get("page").and_then(Value::as_u64).unwrap_or(0) as usize;
    let total_pages = val.get("total_pages").and_then(Value::as_u64).unwrap_or(0) as usize;
    let completed = val.get("completed").and_then(Value::as_bool).unwrap_or(false);
    let client_session_at = val.get("client_session_at").and_then(Value::as_u64);
    let session_id = val.get("session_id").and_then(Value::as_str);
    let force_set_current = val
        .get("force_set_current")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let device = detect_device_label(ua, val.get("device").and_then(Value::as_str));

    let _guard = state.write_lock.lock();
    let snap = state.snapshot();
    let (dir, _, entries) = filtered_series_entries(sid, &snap)?;
    let readable: Vec<_> = entries
        .into_iter()
        .filter(|e| e.kind != crate::app::messages::LibraryItemKind::SubFolder)
        .collect();
    let ordered_keys: Vec<String> = readable.iter().map(|e| e.chapter_key.clone()).collect();
    let fp = safe_chapter_join(&dir, ch_key)?;

    let mut tracker = LibraryTracker::load();
    tracker.ensure_tracked_folder(&dir);
    let outcome = tracker.record_progress_smart(
        &dir,
        &fp,
        page,
        total_pages,
        completed,
        Some(&device),
        &ordered_keys,
        client_session_at,
        session_id,
        force_set_current,
    );

    if outcome.stale_rejected {
        let latest = build_series_sync_status_from_tracker(&dir, &readable, &tracker);
        return Some(json!({
            "ok": true,
            "stale": true,
            "is_peek_ahead": false,
            "series_updated_at": outcome.series_updated_at,
            "latest": latest,
        }));
    }

    if let Some(kind) = library_item_kind_for_path(&fp) {
        if let Some(tf) = ensure_history_thumb_jpeg(&fp, kind, &state.image_engine) {
            let fk = LibraryTracker::canonical_folder_key(&dir);
            tracker.set_history_thumb(&fk, ch_key, tf);
        }
    }
    let _ = tracker.save();
    let (is_done, ts) = tracker
        .chapter_progress(&dir, &fp)
        .map(|c| (c.completed, c.updated_at))
        .unwrap_or((completed, current_unix_secs()));
    sync_chapter_progress_to_find(&fp, page, total_pages, is_done, ts);
    state.invalidate_snapshot();
    Some(json!({
        "ok": true,
        "stale": false,
        "is_peek_ahead": outcome.is_peek_ahead,
        "frontier_updated": outcome.frontier_updated,
        "series_updated_at": outcome.series_updated_at,
    }))
}

fn handle_pin_post(body: &[u8], state: &ServerState) -> Option<bool> {
    let val = serde_json::from_slice::<Value>(body).ok()?;
    let sid = val.get("series_id").and_then(Value::as_str)?;
    let _guard = state.write_lock.lock();
    let snap = state.snapshot();
    let (dir, _) = resolve_folder_by_sid(sid, &snap)?;
    let mut tracker = LibraryTracker::load();
    let now_pinned = tracker.toggle_pin_folder(&dir);
    let _ = tracker.save();
    state.invalidate_snapshot();
    Some(now_pinned)
}

fn handle_blur_unread_post(body: &[u8], state: &ServerState) -> Option<bool> {
    let val = serde_json::from_slice::<Value>(body).ok()?;
    let sid = val.get("series_id").and_then(Value::as_str)?;
    let _guard = state.write_lock.lock();
    let snap = state.snapshot();
    let (mut cur_dir, mut parent_id) = resolve_folder_by_sid(sid, &snap)?;
    // Walk up to top-level work dir so nested subfolders share the work's blur state.
    let mut guard_hops = 0;
    while let Some(pid) = parent_id {
        if guard_hops >= 8 {
            break;
        }
        if let Some((pdir, next_pid)) = resolve_folder_by_sid(&pid, &snap) {
            cur_dir = pdir;
            parent_id = next_pid;
            guard_hops += 1;
        } else {
            break;
        }
    }
    let mut cfg = AppConfig::load();
    let now_blurred = cfg.toggle_folder_blur_unread(&cur_dir);
    let _ = cfg.save();
    state.invalidate_snapshot();
    Some(now_blurred)
}

fn handle_archive_post(body: &[u8], state: &ServerState) -> Option<bool> {
    let val = serde_json::from_slice::<Value>(body).ok()?;
    let sid = val.get("series_id").and_then(Value::as_str)?;
    let _guard = state.write_lock.lock();
    let snap = state.snapshot();
    let (dir, _) = resolve_folder_by_sid(sid, &snap)?;
    let canon = fs::canonicalize(&dir).unwrap_or(dir);
    let mut cfg = AppConfig::load();
    let before = cfg.archived_folders.len();
    cfg.archived_folders
        .retain(|p| fs::canonicalize(p).unwrap_or_else(|_| p.clone()) != canon);
    let now_archived = if cfg.archived_folders.len() == before {
        cfg.archived_folders.push(canon);
        true
    } else {
        false
    };
    let _ = cfg.save();
    state.invalidate_snapshot();
    Some(now_archived)
}

fn handle_settings_post(body: &[u8], state: &ServerState) -> bool {
    let Ok(val) = serde_json::from_slice::<Value>(body) else {
        return false;
    };
    let _guard = state.write_lock.lock();
    let mut cfg = AppConfig::load();
    if let Some(endless) = val.get("endless_reading").and_then(Value::as_bool) {
        cfg.endless_reading = endless;
    }
    let ok = cfg.save().is_ok();
    state.invalidate_snapshot();
    ok
}

fn handle_history_import_post(body: &[u8], state: &ServerState) -> Option<(usize, usize)> {
    let raw = std::str::from_utf8(body).ok()?;
    let _guard = state.write_lock.lock();
    let mut tracker = LibraryTracker::load();
    let (parsed, changed) = tracker.import_history_json(raw).ok()?;
    let _ = tracker.save();
    state.invalidate_snapshot();
    Some((parsed, changed))
}

fn handle_history_delete_post(body: &[u8], state: &ServerState) -> usize {
    let Ok(val) = serde_json::from_slice::<Value>(body) else {
        return 0;
    };
    let Some(items) = val.get("items").and_then(Value::as_array) else {
        return 0;
    };
    let keys: Vec<(String, String)> = items
        .iter()
        .filter_map(|it| {
            let fk = it.get("folder_key").and_then(Value::as_str)?;
            let ck = it.get("chapter_key").and_then(Value::as_str)?;
            Some((fk.to_string(), ck.to_string()))
        })
        .collect();
    if keys.is_empty() {
        return 0;
    }
    let _guard = state.write_lock.lock();
    let mut tracker = LibraryTracker::load();
    let removed = tracker.remove_history_entries(&keys);
    if removed > 0 {
        let _ = tracker.save();
        state.invalidate_snapshot();
    }
    removed
}

fn handle_mummify_post(
    body: &[u8],
    state: &ServerState,
) -> Result<aether_core::MummifiedChapter, String> {
    let val = serde_json::from_slice::<Value>(body).map_err(|e| e.to_string())?;
    let sid = val
        .get("series_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing series_id".to_string())?;
    let ch_key = val
        .get("ch_key")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing ch_key".to_string())?;

    let snap = state.snapshot();
    let (dir, _) = resolve_folder_by_sid(sid, &snap).ok_or_else(|| "series not found".to_string())?;
    let fp = safe_chapter_join(&dir, ch_key).ok_or_else(|| "chapter not found".to_string())?;
    let series_name = dir
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Series".into());
    let chapter_title = fp
        .file_stem()
        .or_else(|| fp.file_name())
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| ch_key.to_string());
    let (format, page_count) = if fp.is_dir() {
        ("images", CbzDocument::open(&fp).map(|d| d.page_count()).unwrap_or(0))
    } else if fp
        .extension()
        .and_then(|x| x.to_str())
        .map(|s| s.eq_ignore_ascii_case("cbz"))
        .unwrap_or(false)
    {
        ("cbz", CbzDocument::open(&fp).map(|d| d.page_count()).unwrap_or(0))
    } else if fp
        .extension()
        .and_then(|x| x.to_str())
        .map(|s| s.eq_ignore_ascii_case("epub"))
        .unwrap_or(false)
    {
        ("epub", PdfDocumentHandle::open(&fp).map(|d| d.page_count()).unwrap_or(0))
    } else {
        ("pdf", PdfDocumentHandle::open(&fp).map(|d| d.page_count()).unwrap_or(0))
    };
    let thumb_jpeg = library_item_kind_for_path(&fp).and_then(|kind| {
        let (w, h, raw) = decode_library_cover_cached(&fp, kind, &state.image_engine)?;
        encode_rgba_jpeg(w, h, &raw, 80)
    });

    let _guard = state.write_lock.lock();
    let ch = aether_core::MummifiedStore::mummify_chapter(
        &fp,
        &series_name,
        &chapter_title,
        format,
        page_count,
        thumb_jpeg.as_deref(),
    )
    .map_err(|e| e.to_string())?;
    state.invalidate_snapshot();
    Ok(ch)
}

fn handle_mummified_delete_post(body: &[u8], state: &ServerState) -> bool {
    let Ok(val) = serde_json::from_slice::<Value>(body) else {
        return false;
    };
    let Some(id) = val.get("id").and_then(Value::as_str) else {
        return false;
    };
    let _guard = state.write_lock.lock();
    let mut store = aether_core::MummifiedStore::load();
    let ok = store.remove_mummified(id).unwrap_or(false);
    if ok {
        state.invalidate_snapshot();
    }
    ok
}

fn handle_mark_read_post(body: &[u8], ua: &str, state: &ServerState) -> bool {
    let Ok(val) = serde_json::from_slice::<Value>(body) else {
        return false;
    };
    let completed = val.get("completed").and_then(Value::as_bool).unwrap_or(true);
    let device = detect_device_label(ua, val.get("device").and_then(Value::as_str));

    let _guard = state.write_lock.lock();
    let mut tracker = LibraryTracker::load();
    let mut cfg = AppConfig::load();
    let mut cfg_dirty = false;
    let ts = current_unix_secs();

    // Support direct `{ items: [{ folder_key, chapter_key }] }` (used by History select mode)
    if let Some(items_arr) = val.get("items").and_then(Value::as_array) {
        for it in items_arr {
            let Some(fk) = it.get("folder_key").and_then(Value::as_str) else {
                continue;
            };
            let Some(ck) = it.get("chapter_key").and_then(Value::as_str) else {
                continue;
            };
            let dir = PathBuf::from(fk);
            let fp = dir.join(ck);
            tracker.ensure_tracked_folder(&dir);
            let (pg, tot) = if let Some(folder) = tracker.folders.get_mut(fk) {
                let ch = folder.chapters.entry(ck.to_string()).or_default();
                ch.completed = completed;
                if completed {
                    ch.is_peek = false;
                    if ch.total_pages > 0 {
                        ch.page = ch.total_pages.saturating_sub(1);
                    }
                } else {
                    ch.page = 0;
                    ch.total_pages = 0;
                    if folder.last_chapter_key.as_deref() == Some(ck) {
                        folder.last_chapter_key = None;
                        folder.last_chapter_title = None;
                        folder.last_page = 0;
                        folder.last_total_pages = 0;
                    }
                }
                ch.updated_at = ts;
                ch.device = Some(device.clone());
                (ch.page, ch.total_pages)
            } else {
                (0, 0)
            };
            if let Some(h) = tracker
                .history
                .iter_mut()
                .find(|h| h.folder_key == fk && h.chapter_key == ck)
            {
                h.completed = completed;
                if !completed {
                    h.page = 0;
                }
            }
            if !completed {
                cfg.document_bookmarks
                    .remove(&fp.to_string_lossy().to_string());
                cfg_dirty = true;
            }
            sync_chapter_progress_to_find(&fp, pg, tot, completed, ts);
        }
        let _ = tracker.save();
        if cfg_dirty {
            let _ = cfg.save();
        }
        state.invalidate_snapshot();
        return true;
    }

    let Some(sid) = val.get("series_id").and_then(Value::as_str) else {
        return false;
    };
    let Some(keys_arr) = val.get("ch_keys").and_then(Value::as_array) else {
        return false;
    };

    let snap = state.snapshot();
    let Some((dir, _)) = resolve_folder_by_sid(sid, &snap) else {
        return false;
    };
    let fk = LibraryTracker::canonical_folder_key(&dir);
    tracker.ensure_tracked_folder(&dir);

    for kv in keys_arr {
        let Some(ch_key) = kv.as_str() else {
            continue;
        };
        let Some(fp) = safe_chapter_join(&dir, ch_key) else {
            continue;
        };
        let (pg, tot) = if let Some(folder) = tracker.folders.get_mut(&fk) {
            let ch = folder.chapters.entry(ch_key.to_string()).or_default();
            ch.completed = completed;
            if completed {
                ch.is_peek = false;
                if ch.total_pages > 0 {
                    ch.page = ch.total_pages.saturating_sub(1);
                }
            } else {
                ch.page = 0;
                ch.total_pages = 0;
                if folder.last_chapter_key.as_deref() == Some(ch_key) {
                    folder.last_chapter_key = None;
                    folder.last_chapter_title = None;
                    folder.last_page = 0;
                    folder.last_total_pages = 0;
                }
            }
            ch.updated_at = ts;
            ch.device = Some(device.clone());
            (ch.page, ch.total_pages)
        } else {
            (0, 0)
        };
        if !completed {
            cfg.document_bookmarks
                .remove(&fp.to_string_lossy().to_string());
            cfg_dirty = true;
            if let Some(h) = tracker
                .history
                .iter_mut()
                .find(|h| h.folder_key == fk && h.chapter_key == ch_key)
            {
                h.completed = false;
                h.page = 0;
            }
        } else {
            let tf = library_item_kind_for_path(&fp)
                .and_then(|k| ensure_history_thumb_jpeg(&fp, k, &state.image_engine));
            tracker.upsert_history_entry_with_device(
                &dir,
                &fp,
                pg,
                tot,
                true,
                ts,
                tf,
                Some(&device),
            );
        }
        sync_chapter_progress_to_find(&fp, pg, tot, completed, ts);
    }
    let _ = tracker.save();
    if cfg_dirty {
        let _ = cfg.save();
    }
    state.invalidate_snapshot();
    true
}

fn handle_favorite_post(body: &[u8], state: &ServerState) -> Option<bool> {
    let val = serde_json::from_slice::<Value>(body).ok()?;
    let sid = val.get("series_id").and_then(Value::as_str)?;
    let ch_key = val.get("ch_key").and_then(Value::as_str).filter(|s| !s.is_empty());

    let _guard = state.write_lock.lock();
    let snap = state.snapshot();
    let (dir, _) = resolve_folder_by_sid(sid, &snap)?;
    let target = match ch_key {
        Some(ck) => safe_chapter_join(&dir, ck)?,
        None => dir,
    };
    let fav = toggle_find_favorite(&target);
    state.invalidate_snapshot();
    Some(fav)
}

fn handle_hide_post(body: &[u8], state: &ServerState) -> bool {
    let Ok(val) = serde_json::from_slice::<Value>(body) else {
        return false;
    };
    let Some(sid) = val.get("series_id").and_then(Value::as_str) else {
        return false;
    };
    let ch_key = val.get("ch_key").and_then(Value::as_str).filter(|s| !s.is_empty());
    let hidden = val.get("hidden").and_then(Value::as_bool).unwrap_or(true);

    let _guard = state.write_lock.lock();
    let snap = state.snapshot();
    let Some((dir, _)) = resolve_folder_by_sid(sid, &snap) else {
        return false;
    };
    let target = match ch_key {
        Some(ck) => match safe_chapter_join(&dir, ck) {
            Some(p) => p,
            None => return false,
        },
        None => dir,
    };
    set_find_hidden(&target, hidden);
    state.invalidate_snapshot();
    true
}

fn handle_delete_post(body: &[u8], state: &ServerState) -> bool {
    let Ok(val) = serde_json::from_slice::<Value>(body) else {
        return false;
    };
    let Some(sid) = val.get("series_id").and_then(Value::as_str) else {
        return false;
    };
    let Some(ch_key) = val.get("ch_key").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
        return false;
    };

    let _guard = state.write_lock.lock();
    let snap = state.snapshot();
    let Some((dir, _)) = resolve_folder_by_sid(sid, &snap) else {
        return false;
    };
    let Some(target) = safe_chapter_join(&dir, ch_key) else {
        return false;
    };
    if trash_or_delete_path(&target).is_err() {
        return false;
    }
    state.invalidate_snapshot();
    true
}

pub async fn run_embedded_server(
    port: u16,
    mut shutdown: watch::Receiver<bool>,
) -> Result<(), String> {
    let mut last_err = None;
    let mut bound = None;
    for attempt in 0..5 {
        match TcpListener::bind(("0.0.0.0", port)).await {
            Ok(l) => {
                bound = Some(l);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse && attempt < 4 => {
                last_err = Some(e);
                tokio::time::sleep(Duration::from_millis(60)).await;
            }
            Err(e) => {
                last_err = Some(e);
                break;
            }
        }
    }
    let Some(listener) = bound else {
        let e = last_err
            .map(|x| x.to_string())
            .unwrap_or_else(|| "port unavailable".into());
        return Err(format!("Failed to bind port {port}: {e}"));
    };
    let state = Arc::new(ServerState::new());
    tracing::info!("AetherView LAN Manga Server listening on {}", lan_url(port));
    let mut sweeper = tokio::time::interval(Duration::from_secs(30));
    sweeper.tick().await;

    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    break;
                }
            }
            _ = sweeper.tick() => {
                state.sweep_idle_memory(Duration::from_secs(45));
            }
            accepted = listener.accept() => {
                match accepted {
                    Ok((stream, _addr)) => {
                        let st = state.clone();
                        tokio::spawn(async move {
                            handle_client(stream, st).await;
                        });
                    }
                    Err(e) => {
                        tracing::warn!("Server accept error: {e}");
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn run_headless_server(port: u16) {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(4)
        .enable_all()
        .build()
        .expect("Failed to start Tokio runtime");
    let url = lan_url(port);
    println!("AetherView Manga LAN Server running at {url}");
    let (_tx, rx) = watch::channel(false);
    rt.block_on(async move {
        if let Err(e) = run_embedded_server(port, rx).await {
            eprintln!("Server error: {e}");
            std::process::exit(1);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_percent_decode_and_range_and_path_safety() {
        assert_eq!(
            percent_decode("%D8%A7%D9%84%D9%81%D8%B5%D9%84%2061.cbz"),
            "الفصل 61.cbz"
        );
        assert_eq!(parse_range_header("bytes=0-99", 1000), Some((0, 99)));
        assert_eq!(parse_range_header("bytes=500-", 1000), Some((500, 999)));
        assert_eq!(parse_range_header("bytes=-100", 1000), Some((900, 999)));
        assert_eq!(parse_range_header("bytes=1000-1200", 1000), None);
        let q = parse_query_params("start=0&end=4");
        assert_eq!(q.get("start").map(String::as_str), Some("0"));
        assert_eq!(q.get("end").map(String::as_str), Some("4"));

        let tmp = std::env::temp_dir().join(format!("aether_srv_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let ch = tmp.join("Ch 01.cbz");
        fs::write(&ch, b"ok").unwrap();
        let img_dir = tmp.join("Chapter 1");
        fs::create_dir_all(&img_dir).unwrap();
        fs::write(img_dir.join("001.png"), b"png").unwrap();
        assert!(safe_chapter_join(&tmp, "Ch 01.cbz").is_some());
        assert!(safe_chapter_join(&tmp, "Chapter 1").is_some());
        assert!(safe_chapter_join(&tmp, "../etc/passwd").is_none());
        assert!(safe_chapter_join(&tmp, "sub/Ch 01.cbz").is_none());
        let _ = fs::remove_dir_all(&tmp);
    }
}
