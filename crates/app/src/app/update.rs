use super::messages::{
    ActiveContentType, DocumentLayoutMode, EditorTab, Message, SidebarTab,
};
use super::AetherApp;
use crate::widgets::image_viewport::compute_image_placement;
use aether_archive::CbzDocument;
use aether_core::{natural_cmp, AppMode, OcrLanguageMode, ReadingDirection, ZoomMode};
use aether_editing::{EditOperation, NonDestructivePipeline};
use aether_image::{DetectedFormat, FormatRegistry};
use aether_ocr::OcrEngine;
use aether_pdf::PdfDocumentHandle;
use aether_platform::{
    open_directory_dialog, open_file_dialog, save_file_dialog, PlatformDiagnostics,
    WaylandDndEvent,
};
use iced::{Point, Rectangle, Size, Task};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

impl AetherApp {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            // File & Folder Operations
            Message::RequestOpenFiles => Task::perform(open_file_dialog(), Message::FilesSelected),
            Message::RequestOpenDirectory => {
                Task::perform(open_directory_dialog(), Message::DirectorySelected)
            }
            Message::FilesSelected(Some(paths)) => {
                if let Some(first) = paths.first().cloned() {
                    if paths.len() > 1 {
                        self.directory_files = paths;
                        self.current_index = 0;
                    } else {
                        self.directory_files.clear();
                    }
                    return self.load_path_command(first);
                }
                Task::none()
            }
            Message::FilesSelected(None) | Message::DirectorySelected(None) => Task::none(),
            Message::DirectorySelected(Some(dir)) => self.open_directory(&dir),

            // Unified Folder Library & Chapter Navigation
            Message::GoHome => self.go_home(),
            Message::OpenTrackedSeries {
                folder_path,
                resume_directly,
            } => {
                if !folder_path.is_dir() {
                    self.error_banner = Some(format!("Folder not found: {}", folder_path.display()));
                    return Task::none();
                }
                let open_task = self.open_library_folder(&folder_path);
                if resume_directly {
                    let resume_task = self.resume_reading();
                    return Task::batch(vec![open_task, resume_task]);
                }
                open_task
            }
            Message::UntrackFolderPath(folder_path) => {
                let key = aether_core::LibraryTracker::canonical_folder_key(&folder_path);
                if self.tracker.is_folder_tracked(&folder_path) {
                    self.tracker.toggle_track_folder(&folder_path);
                    let _ = self.tracker.save();
                }
                self.home_series_covers.remove(&key);
                self.home_inflight_covers.remove(&key);
                Task::none()
            }
            Message::HomeSeriesCoverReady {
                folder_key,
                width,
                height,
                rgba,
            } => {
                self.home_inflight_covers.remove(&folder_key);
                let handle = iced::widget::image::Handle::from_rgba(width, height, rgba);
                self.home_series_covers
                    .insert(folder_key, (width, height, handle));
                Task::none()
            }
            Message::HomeSeriesCoverFailed(folder_key) => {
                self.home_inflight_covers.remove(&folder_key);
                Task::none()
            }
            Message::ReturnToLibrary => self.return_to_library(),
            Message::ResumeReading => self.resume_reading(),
            Message::ToggleTrackCurrentFolder => {
                if let Some(root) = self.library_root.clone() {
                    let tracked = self.tracker.toggle_track_folder(&root);
                    if tracked {
                        self.tracker.set_folder_total_chapters(&root, self.library_items.len());
                        if matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz) {
                            self.tracker.set_folder_zoom(&root, self.doc_zoom);
                        }
                        self.record_current_reading_progress(false, true);
                        let _ = self.tracker.save();
                        self.status_message = "Series tracking enabled ★".into();
                    } else {
                        self.library_filter_mode = super::messages::LibraryFilterMode::All;
                        let _ = self.tracker.save();
                        self.status_message = "Series tracking paused".into();
                    }
                    self.refresh_library_progress();
                }
                Task::none()
            }
            Message::ToggleChapterRead(idx) => {
                if let (Some(root), Some(entry)) = (
                    self.library_root.clone(),
                    self.library_items.get(idx).cloned(),
                ) {
                    let completed = self.tracker.toggle_chapter_completed(&root, &entry.path);
                    let _ = self.tracker.save();
                    if let Some(item) = self.library_items.get_mut(idx) {
                        item.completed = completed;
                    }
                }
                Task::none()
            }
            Message::SetLibraryFilterMode(mode) => {
                self.library_filter_mode = mode;
                self.library_scroll_y = 0.0;
                self.library_wheel_target_y = None;
                self.schedule_library_covers_for_visible()
            }
            Message::OpenLibraryItem(idx) => self.open_library_index(idx),
            Message::LibraryFilterChanged(q) => {
                self.library_filter = q;
                self.library_scroll_y = 0.0;
                self.library_wheel_target_y = None;
                self.schedule_library_covers_for_visible()
            }
            Message::LibraryScrollWheel(delta_px) => {
                let filtered_len = self.filtered_library_indices().len();
                let max_s = self.library_grid_metrics(filtered_len).max_scroll();
                let base_y = self.library_wheel_target_y.unwrap_or(self.library_scroll_y);
                self.library_wheel_target_y = Some((base_y + delta_px * 1.15).clamp(0.0, max_s));
                self.last_ui_tick = Some(std::time::Instant::now());
                Task::none()
            }
            Message::LibraryScrollToY(y) => {
                let filtered_len = self.filtered_library_indices().len();
                let max_s = self.library_grid_metrics(filtered_len).max_scroll();
                self.library_wheel_target_y = None;
                self.library_scroll_y = y.clamp(0.0, max_s);
                self.schedule_library_covers_for_visible()
            }
            Message::LibraryViewportBounds(w, h) => {
                self.library_vp_size = (w.max(200.0), h.max(120.0));
                if let Some(target_idx) = self.library_pending_autoscroll.take() {
                    self.library_scroll_y = self.compute_library_autoscroll_y(target_idx);
                } else {
                    let filtered_len = self.filtered_library_indices().len();
                    let max_s = self.library_grid_metrics(filtered_len).max_scroll();
                    self.library_scroll_y = self.library_scroll_y.clamp(0.0, max_s);
                }
                self.schedule_library_covers_for_visible()
            }
            Message::LibraryVisibleRange { start: _, end: _ } => {
                self.schedule_library_covers_for_visible()
            }
            Message::LibraryCoverReady {
                path,
                width,
                height,
                rgba,
            } => {
                self.library_inflight_covers.remove(&path);
                let handle = iced::widget::image::Handle::from_rgba(width, height, rgba);
                self.library_covers.put(path, (width, height, handle));
                Task::none()
            }
            Message::LibraryCoverFailed(path) => {
                self.library_inflight_covers.remove(&path);
                Task::none()
            }
            Message::NextChapter => {
                if let Some(cur) = self.current_library_index {
                    if cur + 1 < self.library_items.len() {
                        // Persist zoom & mark finished chapter as READ when advancing.
                        self.save_current_doc_zoom(true);
                        self.record_current_reading_progress(true, true);
                        return self.open_library_index(cur + 1);
                    }
                }
                Task::none()
            }
            Message::PrevChapter => {
                if let Some(cur) = self.current_library_index {
                    if cur > 0 {
                        self.save_current_doc_zoom(true);
                        return self.open_library_index(cur - 1);
                    }
                }
                Task::none()
            }

            // Interactive Bottom-Left Smart Page Jump
            Message::StartPageJumpEdit => {
                let total = match self.content_type {
                    ActiveContentType::Pdf | ActiveContentType::Cbz => self.current_doc_page_count(),
                    ActiveContentType::Image => self.directory_files.len(),
                    _ => 0,
                };
                if total == 0 {
                    return Task::none();
                }
                let cur = match self.content_type {
                    ActiveContentType::Pdf | ActiveContentType::Cbz => {
                        self.current_doc_page_index() + 1
                    }
                    ActiveContentType::Image => self.current_index + 1,
                    _ => 1,
                };
                self.page_jump_editing = true;
                self.page_jump_input = cur.to_string();
                self.bottom_hud_target = 1.0;
                self.set_cursor_hidden_state(false);
                let id = self.page_jump_input_id.clone();
                Task::batch(vec![
                    iced::widget::text_input::focus(id.clone()),
                    iced::widget::text_input::select_all(id),
                ])
            }
            Message::PageJumpInputChanged(val) => {
                self.page_jump_input = val;
                Task::none()
            }
            Message::PageJumpSubmit => {
                self.page_jump_editing = false;
                let (cur, total) = match self.content_type {
                    ActiveContentType::Pdf | ActiveContentType::Cbz => (
                        self.current_doc_page_index(),
                        self.current_doc_page_count(),
                    ),
                    ActiveContentType::Image => (self.current_index, self.directory_files.len()),
                    _ => (0, 0),
                };
                if let Some(target) =
                    super::document::parse_smart_page_jump(&self.page_jump_input, cur, total)
                {
                    return self.select_index(target);
                }
                Task::none()
            }
            Message::CancelPageJumpEdit => {
                self.page_jump_editing = false;
                Task::none()
            }

            // Window, Auto-Hide Chrome, Cursor Idle & Native Wayland Drag & Drop
            Message::WindowResized(w, h) => {
                self.window_width = w.max(320.0);
                self.window_height = h.max(240.0);
                if self.content_type == ActiveContentType::Image {
                    self.clamp_current_image_pan();
                }
                Task::none()
            }
            Message::WindowUnfocused => {
                self.key_scroll_down_held = false;
                self.key_scroll_up_held = false;
                if self.is_auto_hide_mode() {
                    self.top_bar_target = 0.0;
                }
                self.set_cursor_hidden_state(false);
                Task::none()
            }
            Message::MouseMovedOnWindow(x, y) => {
                let moved = (x - self.last_cursor_pos.0).abs() > 1.2
                    || (y - self.last_cursor_pos.1).abs() > 1.2;
                self.last_cursor_pos = (x, y);
                self.update_top_bar_hover(y);
                if moved {
                    self.wake_bottom_hud_and_cursor();
                }
                Task::none()
            }
            Message::KeyScrollDown(pressed) => {
                if pressed {
                    if !self.key_scroll_down_held {
                        self.key_scroll_down_held = true;
                        self.doc_wheel_target_y = None;
                        self.hide_hud_and_cursor_for_reading();
                        self.last_ui_tick = Some(std::time::Instant::now());
                    }
                } else {
                    self.key_scroll_down_held = false;
                }
                Task::none()
            }
            Message::KeyScrollUp(pressed) => {
                if pressed {
                    if !self.key_scroll_up_held {
                        self.key_scroll_up_held = true;
                        self.doc_wheel_target_y = None;
                        self.hide_hud_and_cursor_for_reading();
                        self.last_ui_tick = Some(std::time::Instant::now());
                    }
                } else {
                    self.key_scroll_up_held = false;
                }
                Task::none()
            }
            Message::CheckIdleTimeout => {
                if self.is_auto_hide_mode()
                    && !self.page_jump_editing
                    && self.last_mouse_activity.elapsed().as_secs_f32() >= 1.0
                {
                    let (cx, cy) = self.last_cursor_pos;
                    if !self.is_cursor_over_chrome(cx, cy) {
                        self.bottom_hud_target = 0.0;
                        self.set_cursor_hidden_state(true);
                    }
                }
                Task::none()
            }
            Message::TickUi => self.handle_tick_ui(),

            // Theme & Appearance Settings (Ctrl+Alt+S)
            Message::ToggleSettingsModal => {
                self.show_settings_modal = !self.show_settings_modal;
                if self.show_settings_modal {
                    self.top_bar_target = 1.0;
                    self.wake_bottom_hud_and_cursor();
                }
                Task::none()
            }
            Message::SetUiTheme(preset) => {
                self.config.ui_theme = preset;
                self.sync_palette_and_save();
                Task::none()
            }
            Message::SetAccentRgb(rgb) => {
                self.config.accent_rgb = rgb;
                self.accent_hsv = crate::theme::rgb_to_hsv(rgb[0], rgb[1], rgb[2]);
                self.sync_palette_and_save();
                Task::none()
            }
            Message::SetAccentHsv { h, s, v } => {
                self.accent_hsv = (h.rem_euclid(360.0), s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
                self.config.accent_rgb = crate::theme::hsv_to_rgb(
                    self.accent_hsv.0,
                    self.accent_hsv.1,
                    self.accent_hsv.2,
                );
                self.sync_palette_and_save();
                Task::none()
            }
            Message::SetAccentR(r) => {
                self.config.accent_rgb[0] = r;
                let [rr, gg, bb] = self.config.accent_rgb;
                self.accent_hsv = crate::theme::rgb_to_hsv(rr, gg, bb);
                self.sync_palette_and_save();
                Task::none()
            }
            Message::SetAccentG(g) => {
                self.config.accent_rgb[1] = g;
                let [rr, gg, bb] = self.config.accent_rgb;
                self.accent_hsv = crate::theme::rgb_to_hsv(rr, gg, bb);
                self.sync_palette_and_save();
                Task::none()
            }
            Message::SetAccentB(b) => {
                self.config.accent_rgb[2] = b;
                let [rr, gg, bb] = self.config.accent_rgb;
                self.accent_hsv = crate::theme::rgb_to_hsv(rr, gg, bb);
                self.sync_palette_and_save();
                Task::none()
            }
            Message::ResetAppearance => {
                self.config.ui_theme = aether_core::UiThemePreset::Midnight;
                self.config.accent_rgb = [139, 92, 246];
                self.accent_hsv = crate::theme::rgb_to_hsv(139, 92, 246);
                self.sync_palette_and_save();
                Task::none()
            }
            Message::WaylandDnd(ev) => match ev {
                WaylandDndEvent::Entered => {
                    self.is_dragging_files = true;
                    Task::none()
                }
                WaylandDndEvent::Left => {
                    self.is_dragging_files = false;
                    self.hovered_drop_files.clear();
                    Task::none()
                }
                WaylandDndEvent::Dropped(paths) => {
                    self.is_dragging_files = false;
                    self.hovered_drop_files.clear();
                    self.open_dropped_paths(paths)
                }
            },
            Message::FileHovered(path) => {
                self.is_dragging_files = true;
                if !self.hovered_drop_files.contains(&path) {
                    self.hovered_drop_files.push(path);
                }
                Task::none()
            }
            Message::FilesHoveredLeft => {
                self.is_dragging_files = false;
                self.hovered_drop_files.clear();
                Task::none()
            }
            Message::FileDropped(path) => {
                self.is_dragging_files = false;
                self.hovered_drop_files.clear();
                self.open_dropped_paths(vec![path])
            }
            Message::FullscreenCursorTop(show) => {
                self.fullscreen_hud_visible = show;
                Task::none()
            }

            // Image Decode Lifecycle
            Message::FullImageDecoded {
                generation,
                frame: Ok(full_frame),
            } => {
                if generation != self.scheduler.current_generation() {
                    return Task::none();
                }
                self.error_banner = None;
                self.resize_w_val = full_frame.width;
                self.resize_h_val = full_frame.height;
                self.interactive_crop_rect =
                    Some((0, 0, full_frame.width.max(1), full_frame.height.max(1)));
                self.compare_original = false;
                self.ocr_result = None;
                self.selected_ocr_words.clear();

                let surface = self.gpu_manager.get_or_upload(&full_frame, 0);
                self.status_message = format!(
                    "{} ({}×{} • {})",
                    full_frame.metadata.file_name,
                    full_frame.width,
                    full_frame.height,
                    full_frame.metadata.format_name
                );
                self.base_surface = Some(surface.clone());
                self.active_surface = Some(surface);
                self.base_frame = Some(full_frame.clone());
                self.active_frame = Some(full_frame);
                self.edit_pipeline.reset();
                self.trigger_auto_fit();

                if self.config.show_sidebar {
                    return self.schedule_sidebar_thumbnails(
                        self.current_index.saturating_sub(4),
                        self.current_index + 8,
                    );
                }
                Task::none()
            }
            Message::FullImageDecoded {
                generation,
                frame: Err(err),
            } => {
                if generation == self.scheduler.current_generation() {
                    self.error_banner = Some(err.clone());
                    self.status_message = format!("Decode error: {}", err);
                }
                Task::none()
            }
            Message::ImageThumbReady {
                path,
                width,
                height,
                rgba,
            } => {
                self.inflight_image_thumbs.remove(&path);
                let handle = iced::widget::image::Handle::from_rgba(width, height, rgba);
                self.image_thumbs.insert(path, (width, height, handle));
                Task::none()
            }

            // Navigation, Modes & Global Chrome
            Message::NextItem => self.navigate_step(1),
            Message::PrevItem => self.navigate_step(-1),
            Message::SelectIndex(idx) => self.select_index(idx),
            Message::SetMode(mode) => {
                if matches!(
                    self.content_type,
                    ActiveContentType::None | ActiveContentType::Library
                ) {
                    return Task::none();
                }
                self.mode = mode;
                self.compare_original = false;
                if mode == AppMode::ImageEditor {
                    self.crop_overlay_enabled = self.editor_tab == EditorTab::CropAndTransform;
                    if self.interactive_crop_rect.is_none() {
                        self.init_full_image_crop_border();
                    }
                    self.refresh_edited_surface();
                } else {
                    self.crop_overlay_enabled = false;
                }
                self.trigger_auto_fit();
                Task::none()
            }
            Message::ToggleSidebar => {
                if self.is_fullscreen || self.content_type == ActiveContentType::Library {
                    return Task::none();
                }
                self.config.show_sidebar = !self.config.show_sidebar;
                if self.content_type == ActiveContentType::Image {
                    self.clamp_current_image_pan();
                }
                if self.config.show_sidebar {
                    let cur = self.current_doc_page_index();
                    if self.content_type == ActiveContentType::Image {
                        return self.schedule_sidebar_thumbnails(
                            self.current_index.saturating_sub(4),
                            self.current_index + 8,
                        );
                    }
                    return self.schedule_sidebar_thumbnails(cur.saturating_sub(3), cur + 7);
                }
                Task::none()
            }
            Message::SetSidebarTab(tab) => {
                self.sidebar_tab = tab;
                Task::none()
            }
            Message::ToggleInfoPanel => {
                if self.is_fullscreen || self.content_type == ActiveContentType::Library {
                    return Task::none();
                }
                if matches!(self.mode, AppMode::ImageEditor | AppMode::OcrInspector) {
                    self.mode = match self.content_type {
                        ActiveContentType::Pdf => AppMode::PdfViewer,
                        ActiveContentType::Cbz => AppMode::ComicReader,
                        _ => AppMode::ImageViewer,
                    };
                    self.crop_overlay_enabled = false;
                    self.config.show_info_panel = true;
                } else {
                    self.config.show_info_panel = !self.config.show_info_panel;
                }
                if self.content_type == ActiveContentType::Image {
                    self.clamp_current_image_pan();
                }
                Task::none()
            }
            Message::ToggleDiagnosticsModal => {
                self.show_diagnostics_modal = !self.show_diagnostics_modal;
                if self.show_diagnostics_modal {
                    self.diagnostics = PlatformDiagnostics::detect(self.config.gpu_backend);
                }
                Task::none()
            }
            Message::ToggleFullscreen => {
                self.is_fullscreen = !self.is_fullscreen;
                self.fullscreen_hud_visible = false;
                if self.content_type == ActiveContentType::Image {
                    self.trigger_auto_fit();
                }
                if self.is_fullscreen {
                    self.hide_hud_and_cursor_for_reading();
                } else {
                    self.wake_bottom_hud_and_cursor();
                }
                let mode = if self.is_fullscreen {
                    iced::window::Mode::Fullscreen
                } else {
                    iced::window::Mode::Windowed
                };
                iced::window::get_latest().and_then(move |id| iced::window::change_mode(id, mode))
            }
            Message::HandleEscape => {
                if self.page_jump_editing {
                    self.page_jump_editing = false;
                    return Task::none();
                }
                if self.show_settings_modal {
                    self.show_settings_modal = false;
                    return Task::none();
                }
                if self.show_diagnostics_modal {
                    self.show_diagnostics_modal = false;
                    return Task::none();
                }
                if self.is_fullscreen {
                    self.is_fullscreen = false;
                    self.fullscreen_hud_visible = false;
                    if self.content_type == ActiveContentType::Image {
                        self.trigger_auto_fit();
                    }
                    return iced::window::get_latest().and_then(|id| {
                        iced::window::change_mode(id, iced::window::Mode::Windowed)
                    });
                }
                if self.content_type == ActiveContentType::Library
                    && self.last_reading_session.is_some()
                {
                    return self.resume_reading();
                }
                if self.mode == AppMode::ImageEditor || self.mode == AppMode::OcrInspector {
                    self.mode = match self.content_type {
                        ActiveContentType::Pdf => AppMode::PdfViewer,
                        ActiveContentType::Cbz => AppMode::ComicReader,
                        _ => AppMode::ImageViewer,
                    };
                    self.crop_overlay_enabled = false;
                    self.compare_original = false;
                    self.selected_ocr_words.clear();
                    return Task::none();
                }
                if self.sidebar_tab == SidebarTab::Search && self.config.show_sidebar {
                    self.sidebar_tab = SidebarTab::Pages;
                }
                Task::none()
            }

            // Image Zoom & Strict In-Frame Pan
            Message::ZoomIn => {
                if matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz) {
                    let (vp_w, vp_h) = self.effective_viewport_size();
                    return self.handle_doc_zoom_at(1.2, 0.0, vp_h * 0.5, vp_w, vp_h);
                }
                if let Some(surface) = &self.active_surface {
                    let (vp_w, vp_h) = self.effective_viewport_size();
                    let bounds = Rectangle::new(Point::ORIGIN, Size::new(vp_w, vp_h));
                    let placement = compute_image_placement(
                        bounds,
                        surface.width,
                        surface.height,
                        self.zoom_mode,
                        self.zoom_scale,
                        self.pan_x,
                        self.pan_y,
                        self.crop_overlay_enabled && self.mode == AppMode::ImageEditor,
                    );
                    let next = (placement.effective_scale * 1.22).clamp(placement.fit_scale, 32.0);
                    self.zoom_mode = ZoomMode::Custom;
                    self.zoom_scale = next;
                    self.clamp_current_image_pan();
                }
                Task::none()
            }
            Message::ZoomOut => {
                if matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz) {
                    let (vp_w, vp_h) = self.effective_viewport_size();
                    return self.handle_doc_zoom_at(1.0 / 1.2, 0.0, vp_h * 0.5, vp_w, vp_h);
                }
                if let Some(surface) = &self.active_surface {
                    let (vp_w, vp_h) = self.effective_viewport_size();
                    let bounds = Rectangle::new(Point::ORIGIN, Size::new(vp_w, vp_h));
                    let placement = compute_image_placement(
                        bounds,
                        surface.width,
                        surface.height,
                        self.zoom_mode,
                        self.zoom_scale,
                        self.pan_x,
                        self.pan_y,
                        self.crop_overlay_enabled && self.mode == AppMode::ImageEditor,
                    );
                    let next = placement.effective_scale / 1.22;
                    if next <= placement.fit_scale * 1.02 {
                        self.trigger_auto_fit();
                    } else {
                        self.zoom_mode = ZoomMode::Custom;
                        self.zoom_scale = next;
                        self.clamp_current_image_pan();
                    }
                }
                Task::none()
            }
            Message::ToggleFitOrActual => {
                if matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz) {
                    let (vp_w, vp_h) = self.effective_viewport_size();
                    let target = if (self.doc_zoom - 1.0).abs() < 0.05 {
                        1.5
                    } else {
                        1.0
                    };
                    let factor = target / self.doc_zoom.max(0.1);
                    let t = self.handle_doc_zoom_at(factor, 0.0, vp_h * 0.5, vp_w, vp_h);
                    self.save_current_doc_zoom(true);
                    return t;
                }
                if self.zoom_mode == ZoomMode::FitWindow {
                    self.zoom_mode = ZoomMode::ActualSize;
                    self.zoom_scale = 1.0;
                    self.pan_x = 0.0;
                    self.pan_y = 0.0;
                } else {
                    self.trigger_auto_fit();
                }
                Task::none()
            }
            Message::SetZoomMode(mode) => {
                if matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz) {
                    let (vp_w, vp_h) = self.effective_viewport_size();
                    let factor = 1.0 / self.doc_zoom.max(0.1);
                    self.doc_pan_x = 0.0;
                    return self.handle_doc_zoom_at(factor, 0.0, vp_h * 0.5, vp_w, vp_h);
                }
                self.zoom_mode = mode;
                self.pan_x = 0.0;
                self.pan_y = 0.0;
                if mode == ZoomMode::ActualSize {
                    self.zoom_scale = 1.0;
                }
                Task::none()
            }
            Message::ViewportZoomAt {
                scale,
                pan_x,
                pan_y,
            } => {
                self.zoom_mode = ZoomMode::Custom;
                self.zoom_scale = scale;
                self.pan_x = pan_x;
                self.pan_y = pan_y;
                Task::none()
            }
            Message::ViewportPan { pan_x, pan_y } => {
                self.pan_x = pan_x;
                self.pan_y = pan_y;
                Task::none()
            }

            // Document Viewport Messages (PDF & CBZ)
            Message::CycleDocLayoutMode => {
                if matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz) {
                    self.doc_layout_mode = self.doc_layout_mode.next();
                    self.doc_pan_x = 0.0;
                    return self.jump_doc_to_page(self.current_doc_page_index());
                }
                Task::none()
            }
            Message::SetDocLayoutMode(mode) => {
                self.doc_layout_mode = mode;
                self.doc_pan_x = 0.0;
                self.jump_doc_to_page(self.current_doc_page_index())
            }
            Message::ToggleReadingDirection => {
                self.cbz_direction = match self.cbz_direction {
                    ReadingDirection::LeftToRight => ReadingDirection::RightToLeft,
                    ReadingDirection::RightToLeft => ReadingDirection::LeftToRight,
                };
                self.config.default_cbz_direction = self.cbz_direction;
                let _ = self.config.save();
                Task::none()
            }
            Message::ToggleDocGap => {
                self.doc_page_gap = if self.doc_page_gap > 0.0 { 0.0 } else { 12.0 };
                self.jump_doc_to_page(self.current_doc_page_index())
            }
            Message::DocRotateCw => {
                if self.content_type == ActiveContentType::Pdf {
                    self.doc_rotation_deg = (self.doc_rotation_deg + 90).rem_euclid(360);
                    self.doc_page_textures.clear();
                    self.doc_inflight_pages.clear();
                    return self.jump_doc_to_page(self.pdf_page_index);
                } else if self.content_type == ActiveContentType::Image {
                    self.apply_geometric_edit(EditOperation::Rotate90Cw);
                }
                Task::none()
            }
            Message::DocWheelScroll {
                delta_px,
                vp_w,
                vp_h,
            } => self.handle_doc_wheel_scroll(delta_px, vp_w, vp_h),
            Message::DocPanDelta { dx, dy, vp_w, vp_h } => {
                self.handle_doc_pan_delta(dx, dy, vp_w, vp_h)
            }
            Message::DocZoomAt {
                factor,
                cursor_x_rel,
                cursor_y_rel,
                vp_w,
                vp_h,
            } => self.handle_doc_zoom_at(factor, cursor_x_rel, cursor_y_rel, vp_w, vp_h),
            Message::DocScrubStart => {
                self.doc_is_scrubbing = true;
                self.doc_scroll_velocity = 0.0;
                Task::none()
            }
            Message::DocScrubToRatio(ratio) => {
                let (vp_w, vp_h) = (self.doc_vp_width, self.doc_vp_height);
                let layout = self.build_doc_layout(vp_w);
                let max_scroll = layout.max_scroll_y(vp_h as f64);
                self.doc_scroll_y = ratio.clamp(0.0, 1.0) * max_scroll;
                let cur = layout.page_at_y(self.doc_scroll_y + vp_h as f64 * 0.35);
                self.set_current_doc_page_index(cur);
                self.active_doc_center.store(cur, Ordering::Relaxed);
                self.sidebar_scroll_ratio = ratio.clamp(0.0, 1.0);
                Task::none()
            }
            Message::DocScrubEnd => {
                self.doc_is_scrubbing = false;
                self.schedule_visible_doc_pages()
            }
            Message::DocJumpToPage(idx) => self.jump_doc_to_page(idx),
            Message::DocViewportBounds(w, h) => {
                let changed =
                    (self.doc_vp_width - w).abs() > 2.0 || (self.doc_vp_height - h).abs() > 2.0;
                self.doc_vp_width = w.max(64.0);
                self.doc_vp_height = h.max(64.0);
                if changed
                    && matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz)
                {
                    return self.schedule_visible_doc_pages();
                }
                Task::none()
            }
            Message::DocPageRendered {
                doc_id,
                page_index,
                dpi,
                rotation_deg,
                frame,
            } => {
                self.handle_doc_page_rendered(doc_id, page_index, dpi, rotation_deg, frame);
                Task::none()
            }
            Message::DocPageRenderFailed {
                doc_id,
                page_index,
                dpi,
            } => {
                if doc_id == self.doc_id {
                    self.doc_inflight_pages.remove(&(page_index, dpi));
                }
                Task::none()
            }
            Message::DocThumbReady {
                doc_id,
                page_index,
                width,
                height,
                rgba,
            } => {
                self.doc_inflight_thumbs.remove(&page_index);
                if doc_id == self.doc_id {
                    self.insert_doc_thumb(page_index, width, height, rgba);
                }
                Task::none()
            }
            Message::DocThumbFailed { doc_id, page_index } => {
                if doc_id == self.doc_id {
                    self.doc_inflight_thumbs.remove(&page_index);
                }
                Task::none()
            }
            Message::TickDocPhysics => self.handle_tick_ui(),

            // Virtualized Sidebar
            Message::SidebarScrollToRatio(ratio) => {
                self.sidebar_scroll_ratio = ratio.clamp(0.0, 1.0);
                Task::none()
            }
            Message::SidebarVisibleRange { start, end } => {
                self.schedule_sidebar_thumbnails(start, end)
            }

            // PDF Structure & Search
            Message::PdfMovePageUp(idx) => {
                if idx > 0 {
                    if let Some(pdf) = &mut self.pdf_doc {
                        if pdf.move_page(idx, idx - 1) {
                            self.doc_page_textures.clear();
                            self.doc_inflight_pages.clear();
                            self.doc_thumbs.clear();
                            self.doc_thumb_view_map.clear();
                            self.doc_aspect_overrides.clear();
                            return self.jump_doc_to_page(idx - 1);
                        }
                    }
                }
                Task::none()
            }
            Message::PdfMovePageDown(idx) => {
                if let Some(pdf) = &mut self.pdf_doc {
                    if idx + 1 < pdf.page_count() && pdf.move_page(idx, idx + 1) {
                        self.doc_page_textures.clear();
                        self.doc_inflight_pages.clear();
                        self.doc_thumbs.clear();
                        self.doc_thumb_view_map.clear();
                        self.doc_aspect_overrides.clear();
                        return self.jump_doc_to_page(idx + 1);
                    }
                }
                Task::none()
            }
            Message::PdfDeletePage(idx) => {
                if let Some(pdf) = &mut self.pdf_doc {
                    if pdf.delete_page(idx) {
                        let next_idx = idx.min(pdf.page_count().saturating_sub(1));
                        self.doc_page_textures.clear();
                        self.doc_inflight_pages.clear();
                        self.doc_thumbs.clear();
                        self.doc_thumb_view_map.clear();
                        self.doc_aspect_overrides.clear();
                        return self.jump_doc_to_page(next_idx);
                    }
                }
                Task::none()
            }
            Message::PdfJumpToPageInput(val) => {
                self.pdf_page_input = val;
                Task::none()
            }
            Message::PdfJumpSubmit => {
                if let (Ok(page_num), Some(pdf)) =
                    (self.pdf_page_input.trim().parse::<usize>(), &self.pdf_doc)
                {
                    if page_num >= 1 && page_num <= pdf.page_count() {
                        return self.jump_doc_to_page(page_num - 1);
                    }
                }
                Task::none()
            }
            Message::PdfRequestSave => {
                let default_name = self
                    .pdf_doc
                    .as_ref()
                    .map(|d| format!("edited_{}", d.title))
                    .unwrap_or_else(|| "modified.pdf".into());
                Task::perform(
                    save_file_dialog(default_name, vec!["pdf"]),
                    Message::PdfSaveTo,
                )
            }
            Message::PdfSaveTo(Some(target)) => {
                if let Some(pdf) = &mut self.pdf_doc {
                    match pdf.save_reordered(&target) {
                        Ok(()) => {
                            self.status_message = format!("Saved PDF to '{}'", target.display());
                        }
                        Err(e) => self.error_banner = Some(e.to_string()),
                    }
                }
                Task::none()
            }
            Message::PdfSaveTo(None) => Task::none(),
            Message::OpenSearch => {
                if self.content_type == ActiveContentType::Pdf {
                    self.config.show_sidebar = true;
                    self.sidebar_tab = SidebarTab::Search;
                }
                Task::none()
            }
            Message::SearchQueryChanged(q) => {
                self.doc_search_query = q;
                Task::none()
            }
            Message::SearchSubmit => self.start_pdf_search(),
            Message::SearchFinished { doc_id, hits } => {
                if doc_id == self.doc_id {
                    self.doc_search_running = false;
                    self.doc_search_current = 0;
                    let first_page = hits.first().map(|h| h.page_index);
                    self.doc_search_hits = hits;
                    if let Some(p) = first_page {
                        return self.jump_doc_to_page(p);
                    }
                }
                Task::none()
            }
            Message::SearchNextHit => {
                if !self.doc_search_hits.is_empty() {
                    self.doc_search_current =
                        (self.doc_search_current + 1) % self.doc_search_hits.len();
                    let p = self.doc_search_hits[self.doc_search_current].page_index;
                    return self.jump_doc_to_page(p);
                }
                Task::none()
            }
            Message::SearchPrevHit => {
                if !self.doc_search_hits.is_empty() {
                    let len = self.doc_search_hits.len();
                    self.doc_search_current = (self.doc_search_current + len - 1) % len;
                    let p = self.doc_search_hits[self.doc_search_current].page_index;
                    return self.jump_doc_to_page(p);
                }
                Task::none()
            }
            Message::SearchJumpToHit(hit_idx) => {
                if let Some(hit) = self.doc_search_hits.get(hit_idx) {
                    self.doc_search_current = hit_idx;
                    let p = hit.page_index;
                    return self.jump_doc_to_page(p);
                }
                Task::none()
            }

            // Revamped 3-Tab Editor (Preserves Pending Crop Across Tabs!)
            Message::SetEditorTab(tab) => {
                self.editor_tab = tab;
                self.crop_overlay_enabled =
                    tab == EditorTab::CropAndTransform && self.mode == AppMode::ImageEditor;
                // Re-evaluate preview: full uncropped frame on Crop tab, cropped preview on Adjust/Export tabs.
                self.refresh_edited_surface();
                self.trigger_auto_fit();
                Task::none()
            }
            Message::ToggleCropOverlay(enabled) => {
                self.crop_overlay_enabled = enabled;
                if enabled && self.interactive_crop_rect.is_none() {
                    self.init_full_image_crop_border();
                }
                self.clamp_current_image_pan();
                Task::none()
            }
            Message::ToggleCompareOriginal(cmp) => {
                self.compare_original = cmp;
                Task::none()
            }
            Message::InteractiveCropChanged { x, y, w, h } => {
                self.interactive_crop_rect = Some((x, y, w, h));
                Task::none()
            }
            Message::ScrubCropX(nx) => {
                if let Some(base) = &self.base_frame {
                    let (fw, fh) = self.edit_pipeline.geometric_dimensions(base.width, base.height);
                    let (_, cy, cw, ch) = self.interactive_crop_rect.unwrap_or((0, 0, fw, fh));
                    let clamped_x = nx.min(fw.saturating_sub(1));
                    let clamped_w = cw.min(fw.saturating_sub(clamped_x)).max(1);
                    self.interactive_crop_rect = Some((clamped_x, cy, clamped_w, ch));
                }
                Task::none()
            }
            Message::ScrubCropY(ny) => {
                if let Some(base) = &self.base_frame {
                    let (fw, fh) = self.edit_pipeline.geometric_dimensions(base.width, base.height);
                    let (cx, _, cw, ch) = self.interactive_crop_rect.unwrap_or((0, 0, fw, fh));
                    let clamped_y = ny.min(fh.saturating_sub(1));
                    let clamped_h = ch.min(fh.saturating_sub(clamped_y)).max(1);
                    self.interactive_crop_rect = Some((cx, clamped_y, cw, clamped_h));
                }
                Task::none()
            }
            Message::ScrubCropW(nw) => {
                if let Some(base) = &self.base_frame {
                    let (fw, fh) = self.edit_pipeline.geometric_dimensions(base.width, base.height);
                    let (cx, cy, _, ch) = self.interactive_crop_rect.unwrap_or((0, 0, fw, fh));
                    let clamped_w = nw.clamp(1, fw.saturating_sub(cx));
                    let clamped_h = if let Some((rw, rh)) = self.crop_aspect.ratio() {
                        ((clamped_w * rh) / rw).clamp(1, fh.saturating_sub(cy))
                    } else {
                        ch
                    };
                    self.interactive_crop_rect = Some((cx, cy, clamped_w, clamped_h));
                }
                Task::none()
            }
            Message::ScrubCropH(nh) => {
                if let Some(base) = &self.base_frame {
                    let (fw, fh) = self.edit_pipeline.geometric_dimensions(base.width, base.height);
                    let (cx, cy, cw, _) = self.interactive_crop_rect.unwrap_or((0, 0, fw, fh));
                    let clamped_h = nh.clamp(1, fh.saturating_sub(cy));
                    let clamped_w = if let Some((rw, rh)) = self.crop_aspect.ratio() {
                        ((clamped_h * rw) / rh).clamp(1, fw.saturating_sub(cx))
                    } else {
                        cw
                    };
                    self.interactive_crop_rect = Some((cx, cy, clamped_w, clamped_h));
                }
                Task::none()
            }
            Message::SetCropAspect(preset) => {
                self.set_crop_aspect_preset(preset);
                Task::none()
            }
            Message::CommitCrop => {
                if self.mode == AppMode::ImageEditor
                    && self.editor_tab == EditorTab::CropAndTransform
                    && self.crop_overlay_enabled
                {
                    if let Some((x, y, width, height)) = self.interactive_crop_rect {
                        self.apply_geometric_edit(EditOperation::Crop {
                            x,
                            y,
                            width,
                            height,
                        });
                    }
                }
                Task::none()
            }
            Message::ResetCropBoxToFull => {
                self.init_full_image_crop_border();
                self.refresh_edited_surface();
                Task::none()
            }
            Message::ApplyEdit(op) => {
                if self.content_type == ActiveContentType::Pdf {
                    if matches!(op, EditOperation::Rotate90Cw) {
                        return self.update(Message::DocRotateCw);
                    }
                    return Task::none();
                }
                if self.content_type == ActiveContentType::Image {
                    self.apply_geometric_edit(op);
                }
                Task::none()
            }
            Message::SetBrightness(v) => {
                self.apply_adjustment_update(|a| a.brightness = v.clamp(-100, 100));
                Task::none()
            }
            Message::SetContrast(v) => {
                self.apply_adjustment_update(|a| a.contrast = v.clamp(-100, 100));
                Task::none()
            }
            Message::SetSaturation(v) => {
                self.apply_adjustment_update(|a| a.saturation = v.clamp(-100, 100));
                Task::none()
            }
            Message::SetTemperature(v) => {
                self.apply_adjustment_update(|a| a.temperature = v.clamp(-100, 100));
                Task::none()
            }
            Message::SetSharpen(v) => {
                self.apply_adjustment_update(|a| a.sharpen = v.clamp(0, 100));
                Task::none()
            }
            Message::ToggleGrayscale => {
                self.apply_adjustment_update(|a| a.grayscale = !a.grayscale);
                Task::none()
            }
            Message::ToggleInvert => {
                self.apply_adjustment_update(|a| a.invert = !a.invert);
                Task::none()
            }
            Message::ToggleAutoEnhance => {
                self.apply_adjustment_update(|a| a.auto_enhance = !a.auto_enhance);
                Task::none()
            }
            Message::ResetAdjustments => {
                self.edit_pipeline.reset_adjustments();
                self.refresh_edited_surface();
                Task::none()
            }
            Message::ScrubResizeW(nw) => {
                let nw = nw.clamp(16, 16384);
                if self.resize_keep_aspect {
                    if let Some(frame) = &self.active_frame {
                        let ratio = frame.height as f32 / frame.width.max(1) as f32;
                        self.resize_h_val = ((nw as f32 * ratio).round() as u32).clamp(16, 16384);
                    }
                }
                self.resize_w_val = nw;
                Task::none()
            }
            Message::ScrubResizeH(nh) => {
                let nh = nh.clamp(16, 16384);
                if self.resize_keep_aspect {
                    if let Some(frame) = &self.active_frame {
                        let ratio = frame.width as f32 / frame.height.max(1) as f32;
                        self.resize_w_val = ((nh as f32 * ratio).round() as u32).clamp(16, 16384);
                    }
                }
                self.resize_h_val = nh;
                Task::none()
            }
            Message::ApplyResizePercent(pct) => {
                self.apply_resize_percent(pct);
                Task::none()
            }
            Message::ToggleKeepAspect(keep) => {
                self.resize_keep_aspect = keep;
                Task::none()
            }
            Message::SetResizeFilter(filter) => {
                self.resize_filter = filter;
                Task::none()
            }
            Message::ApplyResize => {
                // Commit pending crop first if active so resize matches what user sees!
                if let Some((x, y, width, height)) = self.pending_crop_rect() {
                    self.edit_pipeline.push(EditOperation::Crop {
                        x,
                        y,
                        width,
                        height,
                    });
                }
                let op = EditOperation::Resize {
                    width: self.resize_w_val.max(1),
                    height: self.resize_h_val.max(1),
                    filter: self.resize_filter,
                };
                self.apply_geometric_edit(op);
                Task::none()
            }
            Message::SetExportFormat(fmt) => {
                self.export_format = fmt;
                Task::none()
            }
            Message::SetExportQuality(q) => {
                self.export_quality = q.clamp(1, 100) as u8;
                Task::none()
            }
            Message::UndoEdit => {
                if self.edit_pipeline.undo() {
                    self.compare_original = false;
                    self.init_full_image_crop_border();
                    self.refresh_edited_surface();
                    self.trigger_auto_fit();
                }
                Task::none()
            }
            Message::RedoEdit => {
                if self.edit_pipeline.redo() {
                    self.compare_original = false;
                    self.init_full_image_crop_border();
                    self.refresh_edited_surface();
                    self.trigger_auto_fit();
                }
                Task::none()
            }
            Message::ResetEdits => {
                self.compare_original = false;
                self.edit_pipeline.reset();
                self.init_full_image_crop_border();
                self.refresh_edited_surface();
                self.trigger_auto_fit();
                Task::none()
            }
            Message::RequestSaveAs => {
                if self.content_type == ActiveContentType::Pdf {
                    return self.update(Message::PdfRequestSave);
                }
                if self.active_frame.is_none() {
                    return Task::none();
                }
                let ext = self.export_format.extension();
                let stem = self
                    .active_frame
                    .as_ref()
                    .and_then(|f| {
                        Path::new(&f.metadata.file_name)
                            .file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                    })
                    .unwrap_or_else(|| "image".into());
                let default_name = format!("edited_{}.{}", stem, ext);
                Task::perform(
                    save_file_dialog(default_name, vec![ext, "png", "jpg", "webp", "tiff", "qoi"]),
                    Message::SaveImageTo,
                )
            }
            Message::SaveImageTo(Some(target)) => {
                // Always export with pending crop included so output matches user's selection!
                let frame_to_save = if let Some(base) = &self.base_frame {
                    self.edit_pipeline
                        .evaluate_with_optional_crop(base, self.pending_crop_rect())
                        .ok()
                } else {
                    self.active_frame.clone()
                };
                if let Some(frame) = frame_to_save {
                    match NonDestructivePipeline::export_frame(&frame, &target, self.export_quality)
                    {
                        Ok(()) => {
                            self.status_message = format!("Exported to '{}'", target.display());
                        }
                        Err(e) => self.error_banner = Some(e.to_string()),
                    }
                }
                Task::none()
            }
            Message::SaveImageTo(None) => Task::none(),

            // OCR & Live Text Spotlight Selection
            Message::RunOcrCurrent => {
                let Some(frame) = self.active_frame.clone() else {
                    return Task::none();
                };
                self.mode = AppMode::OcrInspector;
                self.crop_overlay_enabled = false;
                self.ocr_running = true;
                self.selected_ocr_words.clear();
                self.status_message = "Running OCR (AR/EN)...".into();
                let token = self.scheduler.start_ocr_job();
                let engine = self.ocr_engine.clone();
                let lang = self.config.ocr_language;

                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            engine
                                .recognize_frame(&frame, lang, &token)
                                .map_err(|e| e.to_string())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::OcrFinished,
                )
            }
            Message::CancelOcr => {
                self.scheduler.cancel_ocr_job();
                self.ocr_running = false;
                self.status_message = "OCR cancelled".into();
                Task::none()
            }
            Message::OcrFinished(Ok(result)) => {
                self.ocr_running = false;
                self.error_banner = None;
                self.selected_ocr_words.clear();
                self.status_message = format!(
                    "OCR finished in {} ms ({} blocks)",
                    result.inference_ms,
                    result.blocks.len()
                );
                self.selected_ocr_block = result.blocks.first().map(|b| b.id);
                self.ocr_result = Some(result);
                Task::none()
            }
            Message::OcrFinished(Err(err)) => {
                self.ocr_running = false;
                self.error_banner = Some(err);
                Task::none()
            }
            Message::SelectOcrBlock(id) => {
                self.selected_ocr_block = Some(id);
                Task::none()
            }
            Message::OcrSelectBlockWords(block_id) => {
                self.selected_ocr_block = Some(block_id);
                self.selected_ocr_words.clear();
                if let Some(res) = &self.ocr_result {
                    if let Some(block) = res.blocks.iter().find(|b| b.id == block_id) {
                        for wi in 0..block.words.len() {
                            self.selected_ocr_words.insert((block_id, wi));
                        }
                    }
                }
                Task::none()
            }
            Message::OcrSetSelectedWords(set) => {
                self.selected_ocr_words = set;
                Task::none()
            }
            Message::OcrClearSelection => {
                self.selected_ocr_words.clear();
                Task::none()
            }
            Message::CycleOcrLanguage => {
                self.config.ocr_language = match self.config.ocr_language {
                    OcrLanguageMode::ArabicAndEnglish => OcrLanguageMode::ArabicOnly,
                    OcrLanguageMode::ArabicOnly => OcrLanguageMode::EnglishOnly,
                    OcrLanguageMode::EnglishOnly => OcrLanguageMode::Auto,
                    OcrLanguageMode::Auto => OcrLanguageMode::ArabicAndEnglish,
                };
                let _ = self.config.save();
                Task::none()
            }
            Message::CopyOcrSelection => {
                if self.mode == AppMode::OcrInspector {
                    let txt = self.selected_ocr_text_joined();
                    if !txt.is_empty() {
                        self.status_message = "Copied selected OCR text".into();
                        return iced::clipboard::write(txt);
                    }
                }
                Task::none()
            }
            Message::CopyAllOcrText => {
                if let Some(res) = &self.ocr_result {
                    self.status_message = "Copied all OCR text".into();
                    return iced::clipboard::write(res.full_text.clone());
                }
                Task::none()
            }
            Message::RequestExportSearchablePdf => Task::perform(
                save_file_dialog("searchable_ocr_output.pdf".to_string(), vec!["pdf"]),
                Message::ExportSearchablePdfTo,
            ),
            Message::ExportSearchablePdfTo(Some(target)) => {
                if let Some(ocr) = &self.ocr_result {
                    match OcrEngine::export_searchable_pdf(ocr, &target) {
                        Ok(()) => {
                            self.status_message =
                                format!("Exported searchable PDF to '{}'", target.display());
                        }
                        Err(e) => self.error_banner = Some(e.to_string()),
                    }
                }
                Task::none()
            }
            Message::ExportSearchablePdfTo(None) => Task::none(),
        }
    }

    fn clamp_current_image_pan(&mut self) {
        if let Some(surface) = &self.active_surface {
            let (vp_w, vp_h) = self.effective_viewport_size();
            let bounds = Rectangle::new(Point::ORIGIN, Size::new(vp_w, vp_h));
            let p = compute_image_placement(
                bounds,
                surface.width,
                surface.height,
                self.zoom_mode,
                self.zoom_scale,
                self.pan_x,
                self.pan_y,
                self.crop_overlay_enabled && self.mode == AppMode::ImageEditor,
            );
            self.pan_x = p.clamped_pan_x;
            self.pan_y = p.clamped_pan_y;
            if self.zoom_mode == ZoomMode::Custom && p.effective_scale <= p.fit_scale * 1.005 {
                self.zoom_mode = ZoomMode::FitWindow;
                self.pan_x = 0.0;
                self.pan_y = 0.0;
            }
        }
    }

    fn open_dropped_paths(&mut self, paths: Vec<PathBuf>) -> Task<Message> {
        let Some(first) = paths.first().cloned() else {
            return Task::none();
        };
        if first.is_dir() {
            return self.open_directory(&first);
        }
        if paths.len() > 1 {
            self.directory_files = paths;
            self.current_index = 0;
        } else {
            self.directory_files.clear();
        }
        self.load_path_command(first)
    }

    pub fn open_directory(&mut self, dir: &Path) -> Task<Message> {
        // Prefer unified Manga/CBZ/PDF/Folder Library Grid when chapters/documents exist!
        let lib_entries = super::library::scan_library_entries(dir, &self.config, &self.tracker);
        if !lib_entries.is_empty() {
            return self.open_library_folder(dir);
        }
        self.open_loose_images_in_folder(dir)
    }

    pub fn load_path_command(&mut self, path: PathBuf) -> Task<Message> {
        if !path.exists() {
            self.error_banner = Some(format!("File not found: {}", path.display()));
            return Task::none();
        }
        self.error_banner = None;
        self.config.record_recent_file(&path);
        let _ = self.config.save();

        let mut header = [0u8; 64];
        if let Ok(mut f) = fs::File::open(&path) {
            let _ = std::io::Read::read(&mut f, &mut header);
        }

        match FormatRegistry::detect(&path, &header) {
            Some(DetectedFormat::Pdf) => match PdfDocumentHandle::open(&path) {
                Ok(doc) => {
                    self.discover_sibling_chapters(&path);
                    self.reset_document_view_state();
                    self.directory_files.clear();
                    self.ocr_result = None;
                    self.selected_ocr_words.clear();
                    let saved_page = self
                        .library_root
                        .as_ref()
                        .and_then(|r| {
                            if self.tracker.is_folder_tracked(r) {
                                self.tracker.chapter_progress(r, &path).map(|c| c.page)
                            } else {
                                None
                            }
                        })
                        .or_else(|| self.config.get_bookmark(&path))
                        .unwrap_or(0);
                    let start_page = saved_page.min(doc.page_count().saturating_sub(1));
                    self.doc_outline = doc.outline.clone();
                    self.doc_page_gap = 12.0;
                    self.doc_layout_mode = DocumentLayoutMode::ContinuousVertical;
                    self.pdf_doc = Some(doc);
                    self.cbz_doc = None;
                    self.content_type = ActiveContentType::Pdf;
                    self.mode = AppMode::PdfViewer;
                    self.sidebar_tab = SidebarTab::Pages;
                    self.active_surface = None;
                    self.base_surface = None;
                    self.doc_zoom = self.restore_doc_zoom_for(&path);
                    self.top_bar_target = 0.0;
                    self.top_bar_anim = 0.0;
                    return self.jump_doc_to_page(start_page);
                }
                Err(e) => {
                    self.error_banner = Some(e.to_string());
                    Task::none()
                }
            },
            Some(DetectedFormat::Cbz) => match CbzDocument::open(&path) {
                Ok(doc) => {
                    self.discover_sibling_chapters(&path);
                    self.reset_document_view_state();
                    self.directory_files.clear();
                    self.ocr_result = None;
                    self.selected_ocr_words.clear();
                    let saved_page = self
                        .library_root
                        .as_ref()
                        .and_then(|r| {
                            if self.tracker.is_folder_tracked(r) {
                                self.tracker.chapter_progress(r, &path).map(|c| c.page)
                            } else {
                                None
                            }
                        })
                        .or_else(|| self.config.get_bookmark(&path))
                        .unwrap_or(0);
                    let start_page = saved_page.min(doc.page_count().saturating_sub(1));
                    self.doc_page_gap = 0.0;
                    self.doc_layout_mode = DocumentLayoutMode::ContinuousVertical;
                    self.cbz_doc = Some(doc);
                    self.pdf_doc = None;
                    self.content_type = ActiveContentType::Cbz;
                    self.mode = AppMode::ComicReader;
                    self.sidebar_tab = SidebarTab::Pages;
                    self.active_surface = None;
                    self.base_surface = None;
                    self.doc_zoom = self.restore_doc_zoom_for(&path);
                    self.top_bar_target = 0.0;
                    self.top_bar_anim = 0.0;
                    return self.jump_doc_to_page(start_page);
                }
                Err(e) => {
                    self.error_banner = Some(e.to_string());
                    Task::none()
                }
            },
            _ => {
                self.reset_document_view_state();
                self.pdf_doc = None;
                self.cbz_doc = None;
                self.content_type = ActiveContentType::Image;
                if matches!(self.mode, AppMode::PdfViewer | AppMode::ComicReader) {
                    self.mode = AppMode::ImageViewer;
                }

                if self.directory_files.is_empty() || !self.directory_files.contains(&path) {
                    if let Some(parent) = path.parent() {
                        if let Ok(entries) = fs::read_dir(parent) {
                            let mut siblings: Vec<PathBuf> = entries
                                .filter_map(|e| e.ok().map(|d| d.path()))
                                .filter(|p| {
                                    p.is_file() && FormatRegistry::is_supported_image_extension(p)
                                })
                                .collect();
                            siblings.sort_by(|a, b| {
                                natural_cmp(
                                    &a.file_name().unwrap_or_default().to_string_lossy(),
                                    &b.file_name().unwrap_or_default().to_string_lossy(),
                                )
                            });
                            if let Some(pos) = siblings.iter().position(|p| p == &path) {
                                self.current_index = pos;
                            }
                            self.directory_files = siblings;
                            self.image_thumbs.clear();
                            self.inflight_image_thumbs.clear();
                        }
                    }
                } else if let Some(pos) = self.directory_files.iter().position(|p| p == &path) {
                    self.current_index = pos;
                }

                let (generation, _token) = self.scheduler.next_navigation_epoch();
                self.base_frame = None;
                let engine_full = self.image_engine.clone();
                let path_full = path;
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            engine_full
                                .decode_file(&path_full)
                                .map_err(|e| e.to_string())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    move |frame| Message::FullImageDecoded { generation, frame },
                )
            }
        }
    }

    pub fn navigate_step(&mut self, delta: isize) -> Task<Message> {
        match self.content_type {
            ActiveContentType::Pdf => {
                let count = self.current_doc_page_count() as isize;
                if count == 0 {
                    return Task::none();
                }
                let step = if self.doc_layout_mode == DocumentLayoutMode::TwoPageSpread {
                    delta * 2
                } else {
                    delta
                };
                let next = (self.pdf_page_index as isize + step).clamp(0, count - 1) as usize;
                if next != self.pdf_page_index {
                    return self.jump_doc_to_page(next);
                }
                Task::none()
            }
            ActiveContentType::Cbz => {
                let count = self.current_doc_page_count() as isize;
                if count == 0 {
                    return Task::none();
                }
                let step = if self.doc_layout_mode == DocumentLayoutMode::TwoPageSpread {
                    delta * 2
                } else {
                    delta
                };
                let eff_delta = if self.doc_layout_mode == DocumentLayoutMode::ContinuousVertical {
                    step
                } else {
                    match self.cbz_direction {
                        ReadingDirection::LeftToRight => step,
                        ReadingDirection::RightToLeft => -step,
                    }
                };
                let next = (self.cbz_page_index as isize + eff_delta).clamp(0, count - 1) as usize;
                if next != self.cbz_page_index {
                    return self.jump_doc_to_page(next);
                }
                Task::none()
            }
            ActiveContentType::Image => {
                if self.directory_files.is_empty() {
                    return Task::none();
                }
                let len = self.directory_files.len() as isize;
                let next = (self.current_index as isize + delta).rem_euclid(len) as usize;
                self.current_index = next;
                self.record_current_reading_progress(false, true);
                let path = self.directory_files[next].clone();
                self.load_path_command(path)
            }
            ActiveContentType::None | ActiveContentType::Library => Task::none(),
        }
    }

    fn select_index(&mut self, idx: usize) -> Task<Message> {
        match self.content_type {
            ActiveContentType::Pdf | ActiveContentType::Cbz => self.jump_doc_to_page(idx),
            ActiveContentType::Image => {
                if idx < self.directory_files.len() {
                    self.current_index = idx;
                    self.record_current_reading_progress(false, true);
                    let path = self.directory_files[idx].clone();
                    return self.load_path_command(path);
                }
                Task::none()
            }
            ActiveContentType::None | ActiveContentType::Library => Task::none(),
        }
    }
}
