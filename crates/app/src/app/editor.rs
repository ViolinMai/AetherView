use super::messages::EditorTab;
use super::AetherApp;
use aether_core::AppMode;
use aether_editing::{AspectRatioPreset, EditOperation};

impl AetherApp {
    pub fn init_full_image_crop_border(&mut self) {
        if let Some(base) = &self.base_frame {
            let (gw, gh) = self.edit_pipeline.geometric_dimensions(base.width, base.height);
            self.interactive_crop_rect = Some((0, 0, gw.max(1), gh.max(1)));
        }
    }

    pub fn pending_crop_rect(&self) -> Option<(u32, u32, u32, u32)> {
        let base = self.base_frame.as_ref()?;
        let (gw, gh) = self.edit_pipeline.geometric_dimensions(base.width, base.height);
        let rect @ (x, y, w, h) = self.interactive_crop_rect?;
        if x == 0 && y == 0 && w >= gw && h >= gh {
            None
        } else {
            Some(rect)
        }
    }

    pub fn refresh_edited_surface(&mut self) {
        let Some(base) = self.base_frame.clone() else {
            return;
        };
        // Non-destructive preview: when in Adjust or Export tabs, frame & edit ONLY the
        // pending crop region without destructively committing it; in Crop tab show full frame.
        let use_preview_crop = self.mode == AppMode::ImageEditor
            && matches!(self.editor_tab, EditorTab::Adjust | EditorTab::ResizeAndExport);
        let preview_crop = if use_preview_crop {
            self.pending_crop_rect()
        } else {
            None
        };

        if let Ok(transformed) = self
            .edit_pipeline
            .evaluate_with_optional_crop(&base, preview_crop)
        {
            let cache_rev = self.edit_pipeline.revision().wrapping_mul(1_000_003)
                ^ preview_crop
                    .map(|(x, y, w, h)| {
                        ((x as u64) << 42)
                            ^ ((y as u64) << 28)
                            ^ ((w as u64) << 14)
                            ^ (h as u64)
                    })
                    .unwrap_or(0);
            let surface = self.gpu_manager.get_or_upload(&transformed, cache_rev);
            self.resize_w_val = transformed.width;
            self.resize_h_val = transformed.height;
            self.active_surface = Some(surface);
            self.active_frame = Some(transformed);
        }
    }

    pub fn set_crop_aspect_preset(&mut self, preset: AspectRatioPreset) {
        self.crop_aspect = preset;
        let Some(base) = &self.base_frame else {
            return;
        };
        let (fw, fh) = self.edit_pipeline.geometric_dimensions(base.width, base.height);
        let (w, h) = match preset.ratio() {
            None => (fw, fh),
            Some((rw, rh)) => {
                let h_try = (fw * rh) / rw;
                if h_try <= fh {
                    (fw, h_try.max(1))
                } else {
                    (((fh * rw) / rh).max(1), fh)
                }
            }
        };
        let cx = fw.saturating_sub(w) / 2;
        let cy = fh.saturating_sub(h) / 2;
        self.interactive_crop_rect = Some((cx, cy, w.max(1), h.max(1)));
    }

    pub fn apply_geometric_edit(&mut self, op: EditOperation) {
        self.compare_original = false;
        self.edit_pipeline.push(op);
        self.init_full_image_crop_border();
        self.refresh_edited_surface();
        self.trigger_auto_fit();
    }

    pub fn apply_adjustment_update(
        &mut self,
        f: impl FnOnce(&mut aether_editing::ColorAdjustments),
    ) {
        self.compare_original = false;
        let mut adj = self.edit_pipeline.adjustments();
        f(&mut adj);
        self.edit_pipeline.set_adjustments(adj);
        self.refresh_edited_surface();
    }

    pub fn apply_resize_percent(&mut self, pct: u32) {
        if let Some(frame) = &self.active_frame {
            let nw = ((frame.width as f32 * pct as f32 / 100.0).round() as u32).clamp(16, 16384);
            let nh = ((frame.height as f32 * pct as f32 / 100.0).round() as u32).clamp(16, 16384);
            self.resize_w_val = nw;
            self.resize_h_val = nh;
        }
    }
}
