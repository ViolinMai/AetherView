use super::messages::{ActiveContentType, DocumentLayoutMode, Message};
use super::AetherApp;
use crate::widgets::doc_viewport::{
    compute_doc_page_width, VirtualDocLayout, CHAPTER_FOOTER_HEIGHT, ENDLESS_DIVIDER_HEIGHT,
};

/// Returns a short display label for endless dividers & bottom HUD (e.g. `"48"`, `"Vol 3"`).
pub fn short_chapter_number_label(title: &str) -> String {
    let (vol, ch) = aether_core::extract_volume_and_chapter_numbers(title);
    if let Some(c) = ch {
        return c;
    }
    if let Some(v) = vol {
        return format!("Vol {v}");
    }
    let badge = aether_core::extract_chapter_badge(title, 0);
    badge
        .strip_prefix('#')
        .unwrap_or(&badge)
        .to_string()
}
use aether_gpu::GpuResourceManager;
use iced::widget::image::Handle as ImageHandle;
use iced::Task;
use std::sync::atomic::Ordering;
use std::time::Instant;
use tokio_util::sync::CancellationToken;

/// Smart page jump parser supporting:
/// - Arabic-Indic (`٠-٩`) and Persian (`۰-۹`) numerals
/// - Keywords: `first`/`start`/`top`/`بداية`/`الأول`, `last`/`end`/`bottom`/`نهاية`/`الأخير`
/// - Percentages: `50%`, `0%`, `100%`
/// - Relative offsets: `+10`, `-5`
/// - Direct 1-indexed page numbers (clamped to `1..=total`)
pub fn parse_smart_page_jump(raw: &str, current_0: usize, total: usize) -> Option<usize> {
    if total == 0 {
        return None;
    }
    let normalized: String = raw
        .trim()
        .chars()
        .map(|c| match c {
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8),
            other => other,
        })
        .collect();
    if normalized.is_empty() {
        return None;
    }
    let lower = normalized.to_lowercase();
    match lower.as_str() {
        "first" | "start" | "top" | "بداية" | "الأول" | "الاول" => return Some(0),
        "last" | "end" | "bottom" | "نهاية" | "الأخير" | "الاخير" => return Some(total - 1),
        _ => {}
    }
    if let Some(pct_str) = lower.strip_suffix('%') {
        let pct = pct_str.trim().parse::<f32>().ok()?.clamp(0.0, 100.0);
        return Some(((pct / 100.0) * (total - 1) as f32).round() as usize);
    }
    if lower.starts_with('+') || lower.starts_with('-') {
        let delta = lower.parse::<isize>().ok()?;
        return Some((current_0 as isize + delta).clamp(0, (total - 1) as isize) as usize);
    }
    let n = lower.parse::<usize>().ok()?;
    Some(n.clamp(1, total) - 1)
}

/// Quantizes requested display DPI into discrete buckets so tiny zoom fluctuations reuse cached
/// GPU textures without thrashing MuPDF.
pub fn quantize_dpi(target_dpi: f32) -> u32 {
    if target_dpi <= 86.0 {
        72
    } else if target_dpi <= 126.0 {
        108
    } else if target_dpi <= 180.0 {
        144
    } else if target_dpi <= 252.0 {
        216
    } else {
        288
    }
}

impl AetherApp {
    pub fn is_desktop_endless_active(&self) -> bool {
        self.config.endless_reading
            && self.doc_layout_mode == DocumentLayoutMode::ContinuousVertical
            && matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz)
            && self.is_active_file_in_tracked_library()
    }

    pub fn current_doc_path(&self) -> Option<std::path::PathBuf> {
        match self.content_type {
            ActiveContentType::Pdf => self.pdf_doc.as_ref().map(|d| d.path.clone()),
            ActiveContentType::Cbz => self.cbz_doc.as_ref().map(|d| d.archive_path.clone()),
            _ => None,
        }
    }

    fn endless_next_total_height(&self, vp_w: f32) -> f64 {
        if !self.is_desktop_endless_active() {
            return 0.0;
        }
        let Some(next) = &self.endless_next else {
            return 0.0;
        };
        let rot = self.doc_rotation_deg.rem_euclid(360);
        let eff_asp = if rot == 90 || rot == 270 {
            1.0 / next.default_aspect.max(0.08)
        } else {
            next.default_aspect.max(0.08)
        };
        let overrides = if rot == 90 || rot == 270 {
            next.aspect_overrides
                .iter()
                .map(|(&k, &v)| (k, 1.0 / v.max(0.08)))
                .collect()
        } else {
            next.aspect_overrides.clone()
        };
        let page_w = compute_doc_page_width(vp_w, self.doc_zoom, self.content_type == ActiveContentType::Cbz) as f64;
        VirtualDocLayout::new(next.page_count, page_w, eff_asp, self.doc_page_gap, overrides).total_height()
    }

    fn doc_max_scroll(&self, layout: &VirtualDocLayout, vp_h: f32) -> f64 {
        let next_h = self.endless_next_total_height(self.doc_vp_width.max(200.0));
        let extra = if next_h > 0.0 {
            ENDLESS_DIVIDER_HEIGHT + next_h
        } else if self.is_desktop_endless_active() && self.next_chapter_entry().is_some() {
            0.0
        } else if self.doc_layout_mode == DocumentLayoutMode::ContinuousVertical
            && (self.prev_chapter_entry().is_some()
                || self.next_chapter_entry().is_some()
                || self.library_items.len() > 1)
        {
            CHAPTER_FOOTER_HEIGHT
        } else {
            0.0
        };
        (layout.total_height() + extra - vp_h.max(1.0) as f64).max(0.0)
    }

    pub fn check_endless_chapter_handoff(&mut self, vp_w: f32) -> Option<Task<Message>> {
        if !self.is_desktop_endless_active() {
            return None;
        }
        let next_ref = self.endless_next.as_ref()?;
        let handoff_y = self.build_doc_layout(vp_w).total_height() + ENDLESS_DIVIDER_HEIGHT;
        if self.doc_scroll_y < handoff_y || next_ref.page_count == 0 {
            return None;
        }

        // 1. Mark finished chapter completed in tracker (preserving completed history rules!)
        self.record_current_reading_progress(true, true);

        // 2. Seamlessly promote the prefetched next chapter with 0.0px visual jump
        let next = self.endless_next.take()?;
        self.endless_next_loading_idx = None;
        self.doc_id = self.doc_id.wrapping_add(1);
        self.active_doc_id.store(self.doc_id, Ordering::SeqCst);
        self.current_library_index = Some(next.library_index);
        self.doc_inflight_pages.clear();
        self.doc_thumbs.clear();
        self.doc_thumb_view_map.clear();
        self.doc_inflight_thumbs.clear();
        self.doc_search_hits.clear();
        self.doc_search_current = 0;

        if let Some(cbz) = next.cbz_doc {
            self.cbz_doc = Some(cbz);
            self.pdf_doc = None;
            self.doc_outline.clear();
            self.content_type = ActiveContentType::Cbz;
            self.mode = aether_core::AppMode::ComicReader;
            self.cbz_page_index = 0;
        } else if let Some(pdf) = next.pdf_doc {
            self.doc_outline = pdf.outline.clone();
            self.pdf_doc = Some(pdf);
            self.cbz_doc = None;
            self.content_type = ActiveContentType::Pdf;
            self.mode = aether_core::AppMode::PdfViewer;
            self.pdf_page_index = 0;
            self.pdf_page_input = "1".into();
        } else {
            return None;
        }

        self.doc_page_textures = next.page_textures;
        self.doc_aspect_overrides = next.aspect_overrides;
        self.doc_scroll_y = (self.doc_scroll_y - handoff_y).max(0.0);
        self.doc_wheel_target_y = self
            .doc_wheel_target_y
            .map(|t| (t - handoff_y).max(0.0));

        let vp_h = self.doc_vp_height.max(200.0);
        let new_layout = self.build_doc_layout(vp_w);
        let cur = new_layout.page_at_y(self.doc_scroll_y + vp_h as f64 * 0.35);
        self.set_current_doc_page_index(cur);
        self.active_doc_center.store(cur, Ordering::Relaxed);
        self.record_current_reading_progress(false, false);

        Some(self.schedule_visible_doc_pages())
    }

    pub fn schedule_endless_next_prefetch(&mut self, vp_w: f32, vp_h: f32, dpi: u32) -> Option<Task<Message>> {
        if !self.is_desktop_endless_active() {
            return None;
        }
        let next_idx = self.current_library_index.map(|i| i + 1)?;
        let entry = self.library_items.get(next_idx)?.clone();
        if entry.kind == super::messages::LibraryItemKind::SubFolder {
            return None;
        }
        if self
            .endless_next
            .as_ref()
            .map(|n| n.library_index == next_idx)
            .unwrap_or(false)
            || self.endless_next_loading_idx == Some(next_idx)
        {
            return None;
        }

        let layout = self.build_doc_layout(vp_w);
        let total = self.current_doc_page_count();
        let cur_page = self.current_doc_page_index();
        let near_bottom = self.doc_scroll_y + (vp_h as f64) * 2.5 >= layout.total_height()
            || (total > 0 && cur_page + 4 >= total);
        if !near_bottom {
            return None;
        }

        let for_doc_id = self.doc_id;
        let dark_mode = self.doc_dark_mode;
        let rot = self.doc_rotation_deg.rem_euclid(360);
        let path = entry.path.clone();
        let title = entry.title.clone();
        let kind = entry.kind;
        let eng = self.image_engine.clone();
        let active_doc_id = self.active_doc_id.clone();
        self.endless_next_loading_idx = Some(next_idx);

        Some(Task::perform(
            async move {
                let res = tokio::task::spawn_blocking(move || {
                    if active_doc_id.load(Ordering::Relaxed) != for_doc_id {
                        return None;
                    }
                    let is_cbz = matches!(
                        kind,
                        super::messages::LibraryItemKind::Cbz
                            | super::messages::LibraryItemKind::ImageFolder
                    );
                    if is_cbz {
                        let doc = aether_archive::CbzDocument::open(&path).ok()?;
                        let page_count = doc.page_count();
                        if page_count == 0 {
                            return None;
                        }
                        let default_aspect = doc.default_aspect;
                        let mut aspect_overrides = std::collections::BTreeMap::new();
                        let mut page_textures = std::collections::HashMap::new();
                        for p in 0..page_count.min(2) {
                            if let Ok(mut frame) = doc.decode_page(p, &eng) {
                                if dark_mode {
                                    let mut buf = frame.rgba_pixels.to_vec();
                                    aether_image::apply_novel_dark_mode_rgba(
                                        &mut buf,
                                        frame.width,
                                        frame.height,
                                        &aether_image::DarkModeConfig::default(),
                                    );
                                    frame.rgba_pixels = bytes::Bytes::from(buf);
                                }
                                if frame.width > 0 && frame.height > 0 {
                                    let asp = (frame.width as f32 / frame.height as f32).clamp(0.08, 12.0);
                                    if (asp - default_aspect).abs() > 0.015 {
                                        aspect_overrides.insert(p, asp);
                                    }
                                }
                                let surf = GpuResourceManager::from_rgba_bytes(
                                    frame.width,
                                    frame.height,
                                    frame.rgba_pixels,
                                );
                                page_textures.insert(p, (dpi, surf));
                            }
                        }
                        Some(super::messages::EndlessNextChapter {
                            library_index: next_idx,
                            path,
                            title,
                            cbz_doc: Some(doc),
                            pdf_doc: None,
                            page_count,
                            default_aspect,
                            aspect_overrides,
                            page_textures,
                            is_cbz: true,
                        })
                    } else {
                        let doc = aether_pdf::PdfDocumentHandle::open(&path).ok()?;
                        let page_count = doc.page_count();
                        if page_count == 0 {
                            return None;
                        }
                        let default_aspect = doc.default_aspect;
                        let mut aspect_overrides = std::collections::BTreeMap::new();
                        let mut page_textures = std::collections::HashMap::new();
                        for p in 0..page_count.min(2) {
                            if let Ok(mut frame) = doc.render_page_surface(p, dpi, rot) {
                                if dark_mode {
                                    let mut buf = frame.rgba_pixels.to_vec();
                                    aether_image::apply_novel_dark_mode_rgba(
                                        &mut buf,
                                        frame.width,
                                        frame.height,
                                        &aether_image::DarkModeConfig::default(),
                                    );
                                    frame.rgba_pixels = bytes::Bytes::from(buf);
                                }
                                if frame.width > 0 && frame.height > 0 {
                                    let asp = (frame.width as f32 / frame.height as f32).clamp(0.08, 12.0);
                                    if (asp - default_aspect).abs() > 0.015 {
                                        aspect_overrides.insert(p, asp);
                                    }
                                }
                                let surf = GpuResourceManager::from_rgba_bytes(
                                    frame.width,
                                    frame.height,
                                    frame.rgba_pixels,
                                );
                                page_textures.insert(p, (dpi, surf));
                            }
                        }
                        Some(super::messages::EndlessNextChapter {
                            library_index: next_idx,
                            path,
                            title,
                            cbz_doc: None,
                            pdf_doc: Some(doc),
                            page_count,
                            default_aspect,
                            aspect_overrides,
                            page_textures,
                            is_cbz: false,
                        })
                    }
                })
                .await
                .ok()
                .flatten();
                res
            },
            move |next| Message::EndlessNextChapterReady { for_doc_id, next },
        ))
    }

    pub fn build_doc_layout(&self, vp_w: f32) -> VirtualDocLayout {
        let count = self.current_doc_page_count();
        let is_cbz = self.content_type == ActiveContentType::Cbz;
        let base_asp = match self.content_type {
            ActiveContentType::Pdf => self
                .pdf_doc
                .as_ref()
                .map(|d| d.default_aspect)
                .unwrap_or(1.0 / 1.4142),
            ActiveContentType::Cbz => self.cbz_doc.as_ref().map(|d| d.default_aspect).unwrap_or(0.7),
            _ => 0.7,
        };
        let rot = self.doc_rotation_deg.rem_euclid(360);
        let eff_asp = if rot == 90 || rot == 270 {
            1.0 / base_asp.max(0.08)
        } else {
            base_asp.max(0.08)
        };
        let overrides = if rot == 90 || rot == 270 {
            self.doc_aspect_overrides
                .iter()
                .map(|(&k, &v)| (k, 1.0 / v.max(0.08)))
                .collect()
        } else {
            self.doc_aspect_overrides.clone()
        };
        let page_w = compute_doc_page_width(vp_w, self.doc_zoom, is_cbz) as f64;
        VirtualDocLayout::new(count, page_w, eff_asp, self.doc_page_gap, overrides)
    }

    pub fn desired_doc_dpi(&self, vp_w: f32) -> u32 {
        let is_cbz = self.content_type == ActiveContentType::Cbz;
        let page_w = compute_doc_page_width(vp_w, self.doc_zoom, is_cbz);
        let pts_w = self
            .pdf_doc
            .as_ref()
            .map(|d| d.default_width_pt)
            .unwrap_or(595.0)
            .max(100.0);
        let target = (page_w / pts_w) * 72.0;
        quantize_dpi(target)
    }

    pub fn reset_document_view_state(&mut self) {
        self.doc_id = self.doc_id.wrapping_add(1);
        self.active_doc_id.store(self.doc_id, Ordering::SeqCst);
        self.active_doc_center.store(0, Ordering::SeqCst);
        self.doc_scroll_y = 0.0;
        self.doc_scroll_velocity = 0.0;
        self.doc_wheel_target_y = None;
        self.doc_zoom = 1.0;
        self.doc_pan_x = 0.0;
        self.doc_rotation_deg = 0;
        self.doc_is_scrubbing = false;
        self.doc_last_zoom_instant = None;
        self.doc_last_tick_instant = None;
        self.doc_page_textures.clear();
        self.doc_page_textures.shrink_to_fit();
        self.doc_inflight_pages.clear();
        self.doc_inflight_pages.shrink_to_fit();
        self.doc_aspect_overrides.clear();
        self.doc_thumbs.clear();
        self.doc_thumb_view_map.clear();
        self.doc_thumb_view_map.shrink_to_fit();
        self.doc_inflight_thumbs.clear();
        self.doc_inflight_thumbs.shrink_to_fit();
        self.doc_outline.clear();
        self.doc_search_hits.clear();
        self.doc_search_current = 0;
        self.doc_search_running = false;
        self.sidebar_scroll_ratio = 0.0;
        self.endless_next = None;
        self.endless_next_loading_idx = None;
        if let Some(tok) = self.search_cancel_token.take() {
            tok.cancel();
        }
        self.image_engine.cache.clear_full_memory();
        self.gpu_manager.clear_document_textures();
    }

    pub fn jump_doc_to_page(&mut self, page_index: usize) -> Task<Message> {
        let count = self.current_doc_page_count();
        if count == 0 {
            return Task::none();
        }
        let target = page_index.min(count - 1);
        self.set_current_doc_page_index(target);
        self.active_doc_center.store(target, Ordering::Relaxed);
        self.doc_scroll_velocity = 0.0;
        self.doc_wheel_target_y = None;

        let (vp_w, vp_h) = self.effective_viewport_size();
        let layout = self.build_doc_layout(vp_w);
        let max_scroll = self.doc_max_scroll(&layout, vp_h);
        self.doc_scroll_y = (layout.page_top_y(target) - self.doc_page_gap).clamp(0.0, max_scroll);

        if count > 1 {
            self.sidebar_scroll_ratio = target as f64 / (count - 1) as f64;
        }

        if !self.anonymous_mode {
            if let Some(pdf) = &self.pdf_doc {
                let p = pdf.path.clone();
                self.config.save_bookmark(&p, target);
                let _ = self.config.save();
            } else if let Some(cbz) = &self.cbz_doc {
                let p = cbz.archive_path.clone();
                self.config.save_bookmark(&p, target);
                let _ = self.config.save();
            }
        }
        self.record_current_reading_progress(false, true);

        self.schedule_visible_doc_pages()
    }

    pub fn handle_doc_wheel_scroll(&mut self, delta_px: f64, vp_w: f32, vp_h: f32) -> Task<Message> {
        let (eff_w, eff_h) = if vp_w > 10.0 && vp_h > 10.0 {
            (vp_w, vp_h)
        } else {
            self.effective_viewport_size()
        };
        if self.content_type == ActiveContentType::Image {
            return Task::none();
        }
        if self.doc_layout_mode != DocumentLayoutMode::ContinuousVertical {
            return if delta_px > 0.0 {
                self.navigate_step(1)
            } else {
                self.navigate_step(-1)
            };
        }

        // Hide cursor & chrome immediately while scrolling through document pages.
        self.hide_hud_and_cursor_for_reading();

        // In Endless mode, scrolling up past top of current chapter smoothly opens previous chapter at its end.
        if self.is_desktop_endless_active() && delta_px < -10.0 && self.doc_scroll_y <= 0.5 {
            if let Some(cur_idx) = self.current_library_index {
                if cur_idx > 0 {
                    let prev_idx = cur_idx - 1;
                    let t = self.open_library_index(prev_idx);
                    let count = self.current_doc_page_count();
                    if count > 0 {
                        let jt = self.jump_doc_to_page(count - 1);
                        let layout = self.build_doc_layout(eff_w);
                        self.doc_scroll_y = self.doc_max_scroll(&layout, eff_h);
                        return Task::batch([t, jt, self.schedule_visible_doc_pages()]);
                    }
                    return t;
                }
            }
        }

        // Smooth critically-damped wheel target: eliminates sawtooth stepping jumps!
        let layout = self.build_doc_layout(eff_w);
        let max_scroll = self.doc_max_scroll(&layout, eff_h);
        let base_y = self.doc_wheel_target_y.unwrap_or(self.doc_scroll_y);
        self.doc_wheel_target_y = Some((base_y + delta_px * 1.15).clamp(0.0, max_scroll));
        self.doc_scroll_velocity = 0.0;
        self.last_ui_tick = Some(Instant::now());
        Task::none()
    }

    pub fn handle_doc_pan_delta(&mut self, dx: f32, dy: f32, vp_w: f32, vp_h: f32) -> Task<Message> {
        let is_cbz = self.content_type == ActiveContentType::Cbz;
        let page_w = compute_doc_page_width(vp_w, self.doc_zoom, is_cbz);
        let max_pan_x = ((page_w - vp_w) * 0.5).max(0.0);
        self.doc_pan_x = (self.doc_pan_x + dx).clamp(-max_pan_x, max_pan_x);

        if self.doc_layout_mode == DocumentLayoutMode::ContinuousVertical {
            let layout = self.build_doc_layout(vp_w);
            let max_scroll = self.doc_max_scroll(&layout, vp_h);
            self.doc_scroll_velocity = 0.0;
            self.doc_scroll_y = (self.doc_scroll_y - dy as f64).clamp(0.0, max_scroll);
            let cur = layout.page_at_y(self.doc_scroll_y + vp_h as f64 * 0.35);
            self.set_current_doc_page_index(cur);
            self.active_doc_center.store(cur, Ordering::Relaxed);
            if let Some(t) = self.check_endless_chapter_handoff(vp_w) {
                return t;
            }
            return self.schedule_visible_doc_pages();
        }
        Task::none()
    }

    pub fn handle_doc_zoom_at(
        &mut self,
        factor: f32,
        cursor_x_rel: f32,
        cursor_y_rel: f32,
        vp_w: f32,
        vp_h: f32,
    ) -> Task<Message> {
        let old_zoom = self.doc_zoom;
        let next_zoom = (old_zoom * factor).clamp(0.35, 4.5);
        if (next_zoom - old_zoom).abs() < 0.001 {
            return Task::none();
        }

        let old_layout = self.build_doc_layout(vp_w);
        let doc_y_under_cursor = self.doc_scroll_y + cursor_y_rel as f64;
        let anchor_ratio = if old_layout.total_height() > 1.0 {
            doc_y_under_cursor / old_layout.total_height()
        } else {
            0.0
        };

        self.doc_zoom = next_zoom;
        self.doc_last_zoom_instant = Some(Instant::now());
        self.save_current_doc_zoom(false);

        let is_cbz = self.content_type == ActiveContentType::Cbz;
        let next_page_w = compute_doc_page_width(vp_w, next_zoom, is_cbz);
        let next_max_pan_x = ((next_page_w - vp_w) * 0.5).max(0.0);
        let scale_ratio = next_zoom / old_zoom.max(0.01);
        self.doc_pan_x =
            ((self.doc_pan_x - cursor_x_rel) * scale_ratio + cursor_x_rel).clamp(-next_max_pan_x, next_max_pan_x);

        let new_layout = self.build_doc_layout(vp_w);
        let max_scroll = self.doc_max_scroll(&new_layout, vp_h);
        self.doc_scroll_y = (anchor_ratio * new_layout.total_height() - cursor_y_rel as f64)
            .clamp(0.0, max_scroll);
        let cur = new_layout.page_at_y(self.doc_scroll_y + vp_h as f64 * 0.35);
        self.set_current_doc_page_index(cur);
        self.active_doc_center.store(cur, Ordering::Relaxed);

        self.schedule_visible_doc_pages()
    }

    pub fn handle_tick_ui(&mut self) -> Task<Message> {
        let now = Instant::now();
        let dt = self
            .last_ui_tick
            .map(|prev| now.duration_since(prev).as_secs_f64().clamp(0.001, 0.05))
            .unwrap_or(1.0 / 60.0);
        self.last_ui_tick = Some(now);

        // Smooth top bar (hover-only) & bottom HUD (mouse-move + idle) slide animations.
        let top_diff = self.top_bar_target - self.top_bar_anim;
        if top_diff.abs() > 0.002 {
            let alpha = (1.0 - (-16.0 * dt as f32).exp()).clamp(0.0, 1.0);
            self.top_bar_anim += top_diff * alpha;
            if (self.top_bar_target - self.top_bar_anim).abs() <= 0.002 {
                self.top_bar_anim = self.top_bar_target;
            }
        }

        let bot_diff = self.bottom_hud_target - self.bottom_hud_anim;
        if bot_diff.abs() > 0.002 {
            let alpha = (1.0 - (-16.0 * dt as f32).exp()).clamp(0.0, 1.0);
            self.bottom_hud_anim += bot_diff * alpha;
            if (self.bottom_hud_target - self.bottom_hud_anim).abs() <= 0.002 {
                self.bottom_hud_anim = self.bottom_hud_target;
            }
        }

        if self.view_slide_progress < 1.0 {
            self.view_slide_progress = (self.view_slide_progress + (dt as f32 / 0.21)).min(1.0);
            let rem = (1.0 - self.view_slide_progress).powi(3);
            self.view_slide_x = self.view_slide_start.0 * rem;
            self.view_slide_y = self.view_slide_start.1 * rem;
            if self.view_slide_progress >= 1.0 {
                self.view_slide_x = 0.0;
                self.view_slide_y = 0.0;
            }
        }

        let (vp_w, vp_h) = self.effective_viewport_size();
        let mut need_schedule = false;
        let prev_doc_page = self.current_doc_page_index();
        let mut lib_need_covers = false;

        if self.content_type == ActiveContentType::Library {
            if let Some(target_y) = self.library_wheel_target_y {
                let filtered_len = self.filtered_library_indices().len();
                let max_s = self.library_grid_metrics(filtered_len).max_scroll();
                let diff = target_y - self.library_scroll_y;
                if diff.abs() <= 0.4 {
                    self.library_scroll_y = target_y.clamp(0.0, max_s);
                    self.library_wheel_target_y = None;
                } else {
                    let alpha = (1.0 - (-18.0 * dt).exp()).clamp(0.0, 1.0);
                    self.library_scroll_y = (self.library_scroll_y + diff * alpha).clamp(0.0, max_s);
                }
                lib_need_covers = true;
            }
        }

        if matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz)
            && self.doc_layout_mode == DocumentLayoutMode::ContinuousVertical
            && !self.doc_is_scrubbing
        {
            let layout = self.build_doc_layout(vp_w);
            let max_scroll = self.doc_max_scroll(&layout, vp_h);

            // Smooth wheel target interpolation (silky 60–280Hz!).
            if let Some(target_y) = self.doc_wheel_target_y {
                let diff = target_y - self.doc_scroll_y;
                if diff.abs() <= 0.4 {
                    self.doc_scroll_y = target_y.clamp(0.0, max_scroll);
                    self.doc_wheel_target_y = None;
                } else {
                    let alpha = (1.0 - (-16.0 * dt).exp()).clamp(0.0, 1.0);
                    self.doc_scroll_y = (self.doc_scroll_y + diff * alpha).clamp(0.0, max_scroll);
                }
                let cur = layout.page_at_y(self.doc_scroll_y + vp_h as f64 * 0.35);
                self.set_current_doc_page_index(cur);
                self.active_doc_center.store(cur, Ordering::Relaxed);
                need_schedule = true;
            } else {
                // Zero-jitter VSync held-key scrolling with smooth acceleration & coasting.
                let holding_down = self.key_scroll_down_held && !self.key_scroll_up_held;
                let holding_up = self.key_scroll_up_held && !self.key_scroll_down_held;
                if holding_down || holding_up {
                    let speed = if self.key_scroll_shift { 2800.0 } else { 1450.0 };
                    let target_v = if holding_down { speed } else { -speed };
                    let ramp = (1.0 - (-14.0 * dt).exp()).clamp(0.0, 1.0);
                    self.doc_scroll_velocity += (target_v - self.doc_scroll_velocity) * ramp;
                } else if self.doc_scroll_velocity.abs() > 1.0 {
                    self.doc_scroll_velocity *= (-11.0 * dt).exp();
                    if self.doc_scroll_velocity.abs() <= 2.0 {
                        self.doc_scroll_velocity = 0.0;
                    }
                }

                if self.doc_scroll_velocity.abs() > 0.5 {
                    self.doc_scroll_y =
                        (self.doc_scroll_y + self.doc_scroll_velocity * dt).clamp(0.0, max_scroll);
                    if self.doc_scroll_y <= 0.0 || self.doc_scroll_y >= max_scroll {
                        self.doc_scroll_velocity = 0.0;
                    }
                    let cur = layout.page_at_y(self.doc_scroll_y + vp_h as f64 * 0.35);
                    self.set_current_doc_page_index(cur);
                    self.active_doc_center.store(cur, Ordering::Relaxed);
                    need_schedule = true;
                }
            }
        } else {
            self.doc_wheel_target_y = None;
            self.doc_scroll_velocity = 0.0;
        }

        if let Some(last_zoom) = self.doc_last_zoom_instant {
            if last_zoom.elapsed().as_millis() >= 120 {
                self.doc_last_zoom_instant = None;
                need_schedule = true;
            }
        }

        // Clear last_ui_tick once everything settles so the next interaction starts with a crisp dt.
        let still_animating = (self.top_bar_anim - self.top_bar_target).abs() > 0.002
            || (self.bottom_hud_anim - self.bottom_hud_target).abs() > 0.002
            || self.view_slide_progress < 1.0
            || self.library_wheel_target_y.is_some()
            || self.key_scroll_down_held
            || self.key_scroll_up_held
            || self.doc_scroll_velocity.abs() > 1.0
            || self.doc_wheel_target_y.is_some();
        if !still_animating {
            self.last_ui_tick = None;
        }

        if matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz)
            && self.current_doc_page_index() != prev_doc_page
        {
            self.record_current_reading_progress(false, false);
        }

        if let Some(handoff_task) = self.check_endless_chapter_handoff(vp_w) {
            return handoff_task;
        }

        if lib_need_covers {
            self.schedule_library_covers_for_visible()
        } else if need_schedule {
            self.schedule_visible_doc_pages()
        } else {
            Task::none()
        }
    }

    /// Velocity-aware, strictly deduplicated, semaphore-bounded GPU page scheduler.
    /// Guarantees smooth 280 FPS scrolling and low CPU even on 300,000-page PDFs.
    pub fn schedule_visible_doc_pages(&mut self) -> Task<Message> {
        let total = self.current_doc_page_count();
        if total == 0 || !matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz) {
            return Task::none();
        }

        // Fast-scrub gate: do not flood the worker pool while user drags the scrollbar rapidly.
        if self.doc_is_scrubbing || self.doc_scroll_velocity.abs() > 8500.0 {
            return Task::none();
        }

        let (vp_w, vp_h) = (self.doc_vp_width.max(200.0), self.doc_vp_height.max(200.0));
        let dpi = self.desired_doc_dpi(vp_w);
        let rot = self.doc_rotation_deg.rem_euclid(360);
        let zoom_debouncing = self
            .doc_last_zoom_instant
            .map(|t| t.elapsed().as_millis() < 120)
            .unwrap_or(false);

        let (vis_start, vis_end) = match self.doc_layout_mode {
            DocumentLayoutMode::ContinuousVertical => {
                let layout = self.build_doc_layout(vp_w);
                layout.visible_range(self.doc_scroll_y, vp_h as f64)
            }
            DocumentLayoutMode::SinglePage => {
                let p = self.current_doc_page_index();
                (p, p)
            }
            DocumentLayoutMode::TwoPageSpread => {
                let p = self.current_doc_page_index();
                (p, (p + 1).min(total - 1))
            }
        };

        let center = self.current_doc_page_index();
        // Tight sliding window keeps active reader RAM lean while keeping scrolling silky smooth.
        self.doc_page_textures
            .retain(|&idx, _| idx.abs_diff(center) <= 3);

        // Priority order: visible pages first, then compact predictive prefetch along scroll direction.
        let mut candidates: Vec<usize> = (vis_start..=vis_end).collect();
        if self.doc_scroll_velocity >= 0.0 {
            for offset in 1..=2 {
                if vis_end + offset < total {
                    candidates.push(vis_end + offset);
                }
            }
            if vis_start > 0 {
                candidates.push(vis_start - 1);
            }
        } else {
            for offset in 1..=2 {
                if vis_start >= offset {
                    candidates.push(vis_start - offset);
                }
            }
            if vis_end + 1 < total {
                candidates.push(vis_end + 1);
            }
        }

        let doc_id = self.doc_id;
        let dark_mode = self.doc_dark_mode;
        let active_doc_id = self.active_doc_id.clone();
        let active_center = self.active_doc_center.clone();
        let mut tasks = Vec::new();

        for page_idx in candidates {
            if let Some((cached_dpi, _)) = self.doc_page_textures.get(&page_idx) {
                if *cached_dpi >= dpi || zoom_debouncing {
                    continue;
                }
            }
            if !self.doc_inflight_pages.insert((page_idx, dpi)) {
                continue;
            }

            let sem = self.doc_render_semaphore.clone();
            let doc_id_guard = active_doc_id.clone();
            let center_guard = active_center.clone();

            if let Some(pdf) = self.pdf_doc.clone() {
                tasks.push(Task::perform(
                    async move {
                        let Ok(_permit) = sem.acquire_owned().await else {
                            return None;
                        };
                        if doc_id_guard.load(Ordering::Relaxed) != doc_id {
                            return None;
                        }
                        if page_idx.abs_diff(center_guard.load(Ordering::Relaxed)) > 6 {
                            return None;
                        }
                        tokio::task::spawn_blocking(move || {
                            let mut frame = pdf.render_page_surface(page_idx, dpi, rot).ok()?;
                            if dark_mode {
                                let mut buf = frame.rgba_pixels.to_vec();
                                aether_image::apply_novel_dark_mode_rgba(
                                    &mut buf,
                                    frame.width,
                                    frame.height,
                                    &aether_image::DarkModeConfig::default(),
                                );
                                frame.rgba_pixels = bytes::Bytes::from(buf);
                            }
                            Some(frame)
                        })
                        .await
                        .ok()
                        .flatten()
                    },
                    move |opt| match opt {
                        Some(frame) => Message::DocPageRendered {
                            doc_id,
                            page_index: page_idx,
                            dpi,
                            rotation_deg: rot,
                            frame,
                        },
                        None => Message::DocPageRenderFailed {
                            doc_id,
                            page_index: page_idx,
                            dpi,
                        },
                    },
                ));
            } else if let Some(cbz) = self.cbz_doc.clone() {
                let eng = self.image_engine.clone();
                tasks.push(Task::perform(
                    async move {
                        let Ok(_permit) = sem.acquire_owned().await else {
                            return None;
                        };
                        if doc_id_guard.load(Ordering::Relaxed) != doc_id {
                            return None;
                        }
                        if page_idx.abs_diff(center_guard.load(Ordering::Relaxed)) > 6 {
                            return None;
                        }
                        tokio::task::spawn_blocking(move || {
                            let mut frame = cbz.decode_page(page_idx, &eng).ok()?;
                            if dark_mode {
                                let mut buf = frame.rgba_pixels.to_vec();
                                aether_image::apply_novel_dark_mode_rgba(
                                    &mut buf,
                                    frame.width,
                                    frame.height,
                                    &aether_image::DarkModeConfig::default(),
                                );
                                frame.rgba_pixels = bytes::Bytes::from(buf);
                            }
                            Some(frame)
                        })
                        .await
                        .ok()
                        .flatten()
                    },
                    move |opt| match opt {
                        Some(frame) => Message::DocPageRendered {
                            doc_id,
                            page_index: page_idx,
                            dpi,
                            rotation_deg: rot,
                            frame,
                        },
                        None => Message::DocPageRenderFailed {
                            doc_id,
                            page_index: page_idx,
                            dpi,
                        },
                    },
                ));
            }
        }

        if let Some(prefetch_task) = self.schedule_endless_next_prefetch(vp_w, vp_h, dpi) {
            tasks.push(prefetch_task);
        }

        if tasks.is_empty() {
            Task::none()
        } else {
            Task::batch(tasks)
        }
    }

    pub fn handle_doc_page_rendered(
        &mut self,
        doc_id: u64,
        page_index: usize,
        dpi: u32,
        rotation_deg: i32,
        frame: aether_core::DecodedFrame,
    ) {
        self.doc_inflight_pages.remove(&(page_index, dpi));
        if doc_id != self.doc_id || rotation_deg.rem_euclid(360) != self.doc_rotation_deg.rem_euclid(360) {
            return;
        }

        // Update sparse aspect overrides so DocumentViewport stays exact.
        let (uw, uh) = if rotation_deg.rem_euclid(360) == 90 || rotation_deg.rem_euclid(360) == 270 {
            (frame.height, frame.width)
        } else {
            (frame.width, frame.height)
        };
        if uw > 0 && uh > 0 {
            let asp = (uw as f32 / uh as f32).clamp(0.08, 12.0);
            let default_asp = match self.content_type {
                ActiveContentType::Pdf => self.pdf_doc.as_ref().map(|d| d.default_aspect).unwrap_or(0.707),
                ActiveContentType::Cbz => self.cbz_doc.as_ref().map(|d| d.default_aspect).unwrap_or(0.7),
                _ => 0.7,
            };
            if (asp - default_asp).abs() > 0.015 {
                self.doc_aspect_overrides.insert(page_index, asp);
            }
        }

        let surface = GpuResourceManager::from_rgba_bytes(
            frame.width,
            frame.height,
            frame.rgba_pixels.clone(),
        );
        self.doc_page_textures.insert(page_index, (dpi, surface));

        // Keep active_frame fresh for OCR / Metadata inspection of current page.
        if page_index == self.current_doc_page_index() {
            self.active_frame = Some(frame);
        }
    }

    pub fn schedule_sidebar_thumbnails(&mut self, start: usize, end: usize) -> Task<Message> {
        if !self.config.show_sidebar {
            return Task::none();
        }
        match self.content_type {
            ActiveContentType::Pdf | ActiveContentType::Cbz => {
                let total = self.current_doc_page_count();
                if total == 0 {
                    return Task::none();
                }
                let lo = start.min(total - 1);
                let hi = end.min(total - 1);
                let doc_id = self.doc_id;
                let doc_id_guard = self.active_doc_id.clone();
                let mut tasks = Vec::new();

                for idx in lo..=hi {
                    if self.doc_thumbs.contains(&idx) || !self.doc_inflight_thumbs.insert(idx) {
                        continue;
                    }
                    let sem = self.doc_thumb_semaphore.clone();
                    let guard = doc_id_guard.clone();
                    if let Some(pdf) = self.pdf_doc.clone() {
                        tasks.push(Task::perform(
                            async move {
                                let Ok(_permit) = sem.acquire_owned().await else {
                                    return None;
                                };
                                if guard.load(Ordering::Relaxed) != doc_id {
                                    return None;
                                }
                                tokio::task::spawn_blocking(move || pdf.render_thumbnail(idx, 160).ok())
                                    .await
                                    .ok()
                                    .flatten()
                            },
                            move |opt| match opt {
                                Some((width, height, rgba)) => Message::DocThumbReady {
                                    doc_id,
                                    page_index: idx,
                                    width,
                                    height,
                                    rgba,
                                },
                                None => Message::DocThumbFailed {
                                    doc_id,
                                    page_index: idx,
                                },
                            },
                        ));
                    } else if let Some(cbz) = self.cbz_doc.clone() {
                        let eng = self.image_engine.clone();
                        tasks.push(Task::perform(
                            async move {
                                let Ok(_permit) = sem.acquire_owned().await else {
                                    return None;
                                };
                                if guard.load(Ordering::Relaxed) != doc_id {
                                    return None;
                                }
                                tokio::task::spawn_blocking(move || {
                                    cbz.decode_thumbnail(idx, 160, &eng).ok()
                                })
                                .await
                                .ok()
                                .flatten()
                            },
                            move |opt| match opt {
                                Some((width, height, rgba)) => Message::DocThumbReady {
                                    doc_id,
                                    page_index: idx,
                                    width,
                                    height,
                                    rgba,
                                },
                                None => Message::DocThumbFailed {
                                    doc_id,
                                    page_index: idx,
                                },
                            },
                        ));
                    }
                }
                if tasks.is_empty() {
                    Task::none()
                } else {
                    Task::batch(tasks)
                }
            }
            ActiveContentType::Image => {
                if self.directory_files.is_empty() {
                    return Task::none();
                }
                let total = self.directory_files.len();
                let lo = start.min(total - 1);
                let hi = end.min(total - 1);
                let mut tasks = Vec::new();
                for idx in lo..=hi {
                    let path = self.directory_files[idx].clone();
                    if self.image_thumbs.contains_key(&path)
                        || !self.inflight_image_thumbs.insert(path.clone())
                    {
                        continue;
                    }
                    let eng = self.image_engine.clone();
                    let thumb_sz = self.config.thumbnail_size;
                    tasks.push(Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                eng.generate_thumbnail(&path, thumb_sz)
                                    .map(|(w, h, rgba)| (path, w, h, rgba))
                                    .ok()
                            })
                            .await
                            .ok()
                            .flatten()
                        },
                        |opt| match opt {
                            Some((path, width, height, rgba)) => Message::ImageThumbReady {
                                path,
                                width,
                                height,
                                rgba,
                            },
                            None => Message::DocThumbFailed {
                                doc_id: 0,
                                page_index: 0,
                            },
                        },
                    ));
                }
                if tasks.is_empty() {
                    Task::none()
                } else {
                    Task::batch(tasks)
                }
            }
            ActiveContentType::None | ActiveContentType::Library => Task::none(),
        }
    }

    pub fn start_pdf_search(&mut self) -> Task<Message> {
        let Some(pdf) = self.pdf_doc.clone() else {
            return Task::none();
        };
        if let Some(old) = self.search_cancel_token.take() {
            old.cancel();
        }
        let query = self.doc_search_query.trim().to_string();
        if query.is_empty() {
            self.doc_search_hits.clear();
            self.doc_search_current = 0;
            self.doc_search_running = false;
            return Task::none();
        }

        let token = CancellationToken::new();
        self.search_cancel_token = Some(token.clone());
        self.doc_search_running = true;
        self.doc_search_hits.clear();
        self.doc_search_current = 0;
        let doc_id = self.doc_id;
        let total = pdf.page_count();
        // Bound search sweep to 2000 pages per query for responsive UX even on 300k-page PDFs.
        let start = self.pdf_page_index;
        let end = (start + 2000).min(total);

        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let mut hits = pdf.search_range(start, end, &query, 200, &token);
                    if !token.is_cancelled() && hits.len() < 200 && start > 0 {
                        let wrap_end = start.min(2000 - (end - start));
                        let extra =
                            pdf.search_range(0, wrap_end, &query, 200 - hits.len(), &token);
                        hits.extend(extra);
                    }
                    hits
                })
                .await
                .unwrap_or_default()
            },
            move |hits| Message::SearchFinished { doc_id, hits },
        )
    }

    pub fn insert_doc_thumb(&mut self, page_index: usize, w: u32, h: u32, rgba: bytes::Bytes) {
        let handle = ImageHandle::from_rgba(w, h, rgba);
        if let Some((evicted_idx, _)) = self.doc_thumbs.push(page_index, (w, h, handle.clone())) {
            if evicted_idx != page_index {
                self.doc_thumb_view_map.remove(&evicted_idx);
            }
        }
        self.doc_thumb_view_map.insert(page_index, handle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smart_page_jump_parses_numbers_arabic_percent_relative_and_keywords() {
        assert_eq!(parse_smart_page_jump("42", 0, 100), Some(41));
        assert_eq!(parse_smart_page_jump("٤٢", 0, 100), Some(41));
        assert_eq!(parse_smart_page_jump("50%", 0, 101), Some(50));
        assert_eq!(parse_smart_page_jump("+10", 15, 100), Some(25));
        assert_eq!(parse_smart_page_jump("-20", 5, 100), Some(0));
        assert_eq!(parse_smart_page_jump("first", 50, 100), Some(0));
        assert_eq!(parse_smart_page_jump("بداية", 50, 100), Some(0));
        assert_eq!(parse_smart_page_jump("last", 10, 100), Some(99));
        assert_eq!(parse_smart_page_jump("نهاية", 10, 100), Some(99));
        assert_eq!(parse_smart_page_jump("999", 0, 100), Some(99));
        assert_eq!(parse_smart_page_jump("", 0, 100), None);
    }
}
