use aether_core::{AetherError, AetherResult, DecodedFrame, OcrLanguageMode};
use image::{ImageFormat, RgbaImage};
use lopdf::{dictionary, Document, Object, Stream};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TextBoundingBox {
    pub norm_x: f32,
    pub norm_y: f32,
    pub norm_w: f32,
    pub norm_h: f32,
}

impl TextBoundingBox {
    pub fn right(&self) -> f32 {
        (self.norm_x + self.norm_w).min(1.0)
    }

    pub fn bottom(&self) -> f32 {
        (self.norm_y + self.norm_h).min(1.0)
    }

    pub fn center_x(&self) -> f32 {
        self.norm_x + self.norm_w * 0.5
    }

    pub fn center_y(&self) -> f32 {
        self.norm_y + self.norm_h * 0.5
    }

    pub fn union(&self, other: &Self) -> Self {
        let x0 = self.norm_x.min(other.norm_x);
        let y0 = self.norm_y.min(other.norm_y);
        let x1 = self.right().max(other.right());
        let y1 = self.bottom().max(other.bottom());
        Self {
            norm_x: x0.clamp(0.0, 1.0),
            norm_y: y0.clamp(0.0, 1.0),
            norm_w: (x1 - x0).max(0.001).clamp(0.0, 1.0 - x0.clamp(0.0, 1.0)),
            norm_h: (y1 - y0).max(0.001).clamp(0.0, 1.0 - y0.clamp(0.0, 1.0)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrWord {
    pub text: String,
    pub confidence: f32,
    pub bbox: TextBoundingBox,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrTextBlock {
    pub id: usize,
    pub text_logical: String,
    pub text_visual_display: String,
    pub is_rtl: bool,
    pub confidence: f32,
    pub bbox: TextBoundingBox,
    pub line_boxes: Vec<TextBoundingBox>,
    pub words: Vec<OcrWord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrDocumentResult {
    pub execution_provider: String,
    pub language_mode: OcrLanguageMode,
    pub blocks: Vec<OcrTextBlock>,
    pub full_text: String,
    pub inference_ms: u64,
}

pub struct OcrEngine {
    models_dir: PathBuf,
}

#[derive(Debug, Clone)]
struct RawTsvWord {
    text: String,
    conf: f32,
    left: f32,
    top: f32,
    w: f32,
    h: f32,
}

impl RawTsvWord {
    fn right(&self) -> f32 {
        self.left + self.w
    }
    fn bottom(&self) -> f32 {
        self.top + self.h
    }
    fn center_x(&self) -> f32 {
        self.left + self.w * 0.5
    }
    fn center_y(&self) -> f32 {
        self.top + self.h * 0.5
    }
    fn to_ocr_word(&self, img_w: f32, img_h: f32) -> OcrWord {
        let nx = (self.left / img_w).clamp(0.0, 1.0);
        let ny = (self.top / img_h).clamp(0.0, 1.0);
        OcrWord {
            text: self.text.clone(),
            confidence: (self.conf / 100.0).clamp(0.0, 1.0),
            bbox: TextBoundingBox {
                norm_x: nx,
                norm_y: ny,
                norm_w: (self.w / img_w).max(0.002).min(1.0 - nx),
                norm_h: (self.h / img_h).max(0.002).min(1.0 - ny),
            },
        }
    }
}

impl OcrEngine {
    pub fn new(models_dir: PathBuf, _use_cuda: bool) -> Self {
        Self { models_dir }
    }

    pub fn execution_provider_label(&self) -> &'static str {
        "Tesseract OCR Engine (LSTM Neural Net • ara+eng)"
    }

    pub fn models_status(&self) -> (bool, PathBuf) {
        let ok = Command::new("tesseract").arg("--version").output().is_ok();
        (ok, self.models_dir.clone())
    }

    pub fn contains_arabic(text: &str) -> bool {
        text.chars().any(|c| {
            let u = c as u32;
            (0x0600..=0x06FF).contains(&u)
                || (0x0750..=0x077F).contains(&u)
                || (0x08A0..=0x08FF).contains(&u)
                || (0xFB50..=0xFDFF).contains(&u)
                || (0xFE70..=0xFEFF).contains(&u)
        })
    }

    fn is_isolated_noise_token(token: &str) -> bool {
        let mut chars = token.chars();
        let Some(first) = chars.next() else {
            return true;
        };
        if chars.next().is_some() {
            return false;
        }
        if first.is_alphanumeric() || Self::contains_arabic(token) {
            return false;
        }
        matches!(
            first,
            '\\' | '|' | '/' | '_' | '~' | '.' | '-' | '=' | '^' | '`' | '\'' | '"' | '•' | '·'
        )
    }

    fn resolve_tesseract_lang_arg(lang: OcrLanguageMode) -> AetherResult<String> {
        let output = Command::new("tesseract")
            .arg("--list-langs")
            .output()
            .map_err(|e| {
                AetherError::OcrError(format!(
                    "Tesseract not installed ({}). Run: sudo pacman -S tesseract tesseract-data-ara tesseract-data-eng",
                    e
                ))
            })?;

        let combined = String::from_utf8_lossy(&output.stdout).to_string()
            + &String::from_utf8_lossy(&output.stderr);

        let has_ara = combined.lines().any(|l| l.trim() == "ara");
        let has_eng = combined.lines().any(|l| l.trim() == "eng");

        if !has_ara && !has_eng {
            return Err(AetherError::OcrError(
                "No Tesseract language data found! Run: sudo pacman -S tesseract-data-ara tesseract-data-eng"
                    .into(),
            ));
        }

        match lang {
            OcrLanguageMode::ArabicOnly => {
                if has_ara {
                    Ok("ara".to_string())
                } else {
                    Err(AetherError::OcrError(
                        "Arabic OCR pack missing! Install via: sudo pacman -S tesseract-data-ara"
                            .into(),
                    ))
                }
            }
            OcrLanguageMode::EnglishOnly => {
                if has_eng {
                    Ok("eng".to_string())
                } else {
                    Ok("ara".to_string())
                }
            }
            OcrLanguageMode::ArabicAndEnglish | OcrLanguageMode::Auto => {
                if has_ara && has_eng {
                    Ok("ara+eng".to_string())
                } else if has_ara {
                    Ok("ara".to_string())
                } else {
                    Ok("eng".to_string())
                }
            }
        }
    }

    pub fn recognize_frame(
        &self,
        frame: &DecodedFrame,
        lang: OcrLanguageMode,
        cancel_token: &CancellationToken,
    ) -> AetherResult<OcrDocumentResult> {
        let started = std::time::Instant::now();

        if cancel_token.is_cancelled() {
            return Err(AetherError::Cancelled);
        }

        let lang_arg = Self::resolve_tesseract_lang_arg(lang)?;

        let rgba = RgbaImage::from_raw(frame.width, frame.height, frame.rgba_pixels.to_vec())
            .ok_or_else(|| AetherError::OcrError("Invalid image buffer for OCR".into()))?;

        let temp_path =
            std::env::temp_dir().join(format!("aetherview_ocr_{}.png", std::process::id()));

        rgba.save_with_format(&temp_path, ImageFormat::Png)
            .map_err(|e| AetherError::OcrError(format!("Failed to stage temp PNG for OCR: {}", e)))?;

        // First try PSM 11 (Sparse Text — great for manga bubbles & anime subtitles)
        let mut blocks =
            self.run_tesseract_tsv(&temp_path, &lang_arg, "11", frame.width, frame.height)?;

        // Fallback to PSM 3 (Automatic page layout) when PSM 11 finds nothing
        if blocks.is_empty() && !cancel_token.is_cancelled() {
            blocks =
                self.run_tesseract_tsv(&temp_path, &lang_arg, "3", frame.width, frame.height)?;
        }

        let _ = fs::remove_file(&temp_path);

        if cancel_token.is_cancelled() {
            return Err(AetherError::Cancelled);
        }

        let full_text = blocks
            .iter()
            .map(|b| b.text_logical.as_str())
            .collect::<Vec<_>>()
            .join("\n\n");

        Ok(OcrDocumentResult {
            execution_provider: format!("Tesseract LSTM ({})", lang_arg),
            language_mode: lang,
            blocks,
            full_text,
            inference_ms: started.elapsed().as_millis() as u64,
        })
    }

    fn run_tesseract_tsv(
        &self,
        img_path: &Path,
        lang_arg: &str,
        psm: &str,
        width: u32,
        height: u32,
    ) -> AetherResult<Vec<OcrTextBlock>> {
        let output = Command::new("tesseract")
            .arg(img_path)
            .arg("stdout")
            .args(["-l", lang_arg, "--oem", "1", "--psm", psm, "tsv"])
            .output()
            .map_err(|e| AetherError::OcrError(format!("Failed to execute tesseract: {}", e)))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(AetherError::OcrError(format!(
                "Tesseract failed: {}",
                stderr.trim()
            )));
        }

        let tsv_text = String::from_utf8_lossy(&output.stdout);
        Ok(Self::cluster_tsv_words(&tsv_text, width, height))
    }

    /// Smart spatial clustering pipeline:
    /// 1. Filters isolated punctuation noise (`\`, `|`, etc.) & low-confidence clutter.
    /// 2. Merges horizontally proximate words on the same baseline into cohesive lines (sorting RTL for Arabic!).
    /// 3. Merges stacked lines inside the same subtitle / speech bubble into one logical selectable block.
    pub fn cluster_tsv_words(tsv_text: &str, width: u32, height: u32) -> Vec<OcrTextBlock> {
        let img_w = width.max(1) as f32;
        let img_h = height.max(1) as f32;

        let mut raw_words: Vec<RawTsvWord> = Vec::new();
        for line in tsv_text.lines().skip(1) {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() < 12 {
                continue;
            }
            if cols[0].parse::<i32>().unwrap_or(0) != 5 {
                continue;
            }
            let word = cols[11].trim();
            if word.is_empty() {
                continue;
            }
            let conf: f32 = cols[10].parse().unwrap_or(-1.0);
            if conf < 12.0 {
                continue;
            }
            let left: f32 = cols[6].parse().unwrap_or(0.0);
            let top: f32 = cols[7].parse().unwrap_or(0.0);
            let w: f32 = cols[8].parse::<f32>().unwrap_or(1.0).max(1.0);
            let h: f32 = cols[9].parse::<f32>().unwrap_or(1.0).max(1.0);
            raw_words.push(RawTsvWord {
                text: word.to_string(),
                conf,
                left,
                top,
                w,
                h,
            });
        }

        // Step 1: Drop isolated single-char noise tokens unless adjacent to a real word.
        let mut filtered: Vec<RawTsvWord> = Vec::with_capacity(raw_words.len());
        for (i, w) in raw_words.iter().enumerate() {
            let has_neighbor = raw_words.iter().enumerate().any(|(j, other)| {
                if i == j || Self::is_isolated_noise_token(&other.text) || other.conf < 35.0 {
                    return false;
                }
                let dy = (w.center_y() - other.center_y()).abs();
                let max_h = w.h.max(other.h);
                if dy > max_h * 0.75 {
                    return false;
                }
                let h_gap = if w.right() < other.left {
                    other.left - w.right()
                } else if other.right() < w.left {
                    w.left - other.right()
                } else {
                    0.0
                };
                h_gap <= max_h * 1.4
            });

            if Self::is_isolated_noise_token(&w.text) && !has_neighbor {
                continue;
            }
            if w.conf < 20.0 && !has_neighbor {
                continue;
            }
            filtered.push(w.clone());
        }

        if filtered.is_empty() {
            return Vec::new();
        }

        // Sort top-to-bottom for baseline clustering.
        filtered.sort_by(|a, b| a.center_y().total_cmp(&b.center_y()));

        // Step 2: Cluster into visual baseline bands.
        struct LineCluster {
            words: Vec<RawTsvWord>,
            left: f32,
            top: f32,
            right: f32,
            bottom: f32,
            avg_h: f32,
        }

        impl LineCluster {
            fn from_word(w: RawTsvWord) -> Self {
                let left = w.left;
                let top = w.top;
                let right = w.right();
                let bottom = w.bottom();
                let avg_h = w.h;
                Self {
                    words: vec![w],
                    left,
                    top,
                    right,
                    bottom,
                    avg_h,
                }
            }
            fn push(&mut self, w: RawTsvWord) {
                self.left = self.left.min(w.left);
                self.top = self.top.min(w.top);
                self.right = self.right.max(w.right());
                self.bottom = self.bottom.max(w.bottom());
                let n = self.words.len() as f32;
                self.avg_h = (self.avg_h * n + w.h) / (n + 1.0);
                self.words.push(w);
            }
            fn height(&self) -> f32 {
                (self.bottom - self.top).max(1.0)
            }
        }

        let mut bands: Vec<Vec<RawTsvWord>> = Vec::new();
        for w in filtered {
            if let Some(band) = bands.iter_mut().find(|b| {
                let sum_cy: f32 = b.iter().map(RawTsvWord::center_y).sum();
                let avg_cy = sum_cy / b.len() as f32;
                let max_h = b
                    .iter()
                    .map(|x| x.h)
                    .fold(w.h, f32::max);
                (w.center_y() - avg_cy).abs() <= max_h * 0.6
            }) {
                band.push(w);
            } else {
                bands.push(vec![w]);
            }
        }

        // Split each baseline band into cohesive lines when horizontal gap exceeds threshold.
        let mut lines: Vec<LineCluster> = Vec::new();
        for mut band in bands {
            band.sort_by(|a, b| a.left.total_cmp(&b.left));
            let mut cur = LineCluster::from_word(band[0].clone());
            for w in band.into_iter().skip(1) {
                let gap = w.left - cur.right;
                let max_gap = (cur.avg_h * 2.6).max(img_w * 0.08);
                if gap <= max_gap {
                    cur.push(w);
                } else {
                    lines.push(cur);
                    cur = LineCluster::from_word(w);
                }
            }
            lines.push(cur);
        }

        // Order lines top-to-bottom, then left-to-right.
        lines.sort_by(|a, b| {
            a.top
                .total_cmp(&b.top)
                .then_with(|| a.left.total_cmp(&b.left))
        });

        // Step 3: Merge stacked lines (speech bubbles / multi-line subtitles) into logical blocks.
        struct BlockAccum {
            lines: Vec<LineCluster>,
            left: f32,
            top: f32,
            right: f32,
            bottom: f32,
        }

        impl BlockAccum {
            fn from_line(l: LineCluster) -> Self {
                Self {
                    left: l.left,
                    top: l.top,
                    right: l.right,
                    bottom: l.bottom,
                    lines: vec![l],
                }
            }
            fn push(&mut self, l: LineCluster) {
                self.left = self.left.min(l.left);
                self.top = self.top.min(l.top);
                self.right = self.right.max(l.right);
                self.bottom = self.bottom.max(l.bottom);
                self.lines.push(l);
            }
            fn can_merge(&self, next: &LineCluster) -> bool {
                let last = self.lines.last().unwrap();
                let v_gap = next.top - last.bottom;
                let max_h = last.height().max(next.height());
                if v_gap > max_h * 0.85 || v_gap < -max_h * 0.6 {
                    return false;
                }
                let avg_h = (last.avg_h + next.avg_h) * 0.5;
                let h_overlap = self.right.min(next.right) - self.left.max(next.left);
                h_overlap >= -avg_h * 0.5
            }
        }

        let mut groups: Vec<BlockAccum> = Vec::new();
        for line in lines {
            if let Some(group) = groups.iter_mut().find(|g| g.can_merge(&line)) {
                group.push(line);
            } else {
                groups.push(BlockAccum::from_line(line));
            }
        }

        let mut blocks = Vec::with_capacity(groups.len());
        for (idx, group) in groups.into_iter().enumerate() {
            let mut block_lines_text = Vec::with_capacity(group.lines.len());
            let mut line_boxes = Vec::with_capacity(group.lines.len());
            let mut ordered_words: Vec<OcrWord> = Vec::new();
            let mut conf_sum = 0.0_f32;
            let mut conf_count = 0usize;
            let mut any_rtl = false;

            for mut line in group.lines {
                let line_is_rtl = line.words.iter().any(|w| Self::contains_arabic(&w.text));
                if line_is_rtl {
                    any_rtl = true;
                    // Arabic reading order: right-to-left (descending X center).
                    line.words
                        .sort_by(|a, b| b.center_x().total_cmp(&a.center_x()));
                } else {
                    line.words
                        .sort_by(|a, b| a.center_x().total_cmp(&b.center_x()));
                }

                let text_line = line
                    .words
                    .iter()
                    .map(|w| w.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                block_lines_text.push(text_line);

                let nx = (line.left / img_w).clamp(0.0, 1.0);
                let ny = (line.top / img_h).clamp(0.0, 1.0);
                line_boxes.push(TextBoundingBox {
                    norm_x: nx,
                    norm_y: ny,
                    norm_w: ((line.right - line.left) / img_w).max(0.005).min(1.0 - nx),
                    norm_h: ((line.bottom - line.top) / img_h).max(0.005).min(1.0 - ny),
                });

                for rw in line.words {
                    conf_sum += rw.conf;
                    conf_count += 1;
                    ordered_words.push(rw.to_ocr_word(img_w, img_h));
                }
            }

            let logical = block_lines_text.join("\n");
            let avg_conf = (conf_sum / conf_count.max(1) as f32 / 100.0).clamp(0.0, 1.0);
            let bx = (group.left / img_w).clamp(0.0, 1.0);
            let by = (group.top / img_h).clamp(0.0, 1.0);

            blocks.push(OcrTextBlock {
                id: idx + 1,
                text_visual_display: logical.clone(),
                text_logical: logical,
                is_rtl: any_rtl,
                confidence: avg_conf,
                bbox: TextBoundingBox {
                    norm_x: bx,
                    norm_y: by,
                    norm_w: ((group.right - group.left) / img_w).max(0.01).min(1.0 - bx),
                    norm_h: ((group.bottom - group.top) / img_h).max(0.01).min(1.0 - by),
                },
                line_boxes,
                words: ordered_words,
            });
        }

        blocks
    }

    pub fn export_searchable_pdf(
        ocr_result: &OcrDocumentResult,
        target_path: &Path,
    ) -> AetherResult<()> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();

        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });

        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! {
                "F1" => font_id,
            },
        });

        let mut content_ops = String::from("BT\n/F1 12 Tf\n");
        for block in &ocr_result.blocks {
            let pdf_x = (block.bbox.norm_x * 595.0).clamp(36.0, 540.0);
            let pdf_y = ((1.0 - block.bbox.norm_y) * 842.0).clamp(48.0, 800.0);
            let sanitized = block
                .text_logical
                .replace('\\', "\\\\")
                .replace('(', "\\(")
                .replace(')', "\\)");
            content_ops.push_str(&format!(
                "1 0 0 1 {:.1} {:.1} Tm ({}) Tj\n",
                pdf_x, pdf_y, sanitized
            ));
        }
        content_ops.push_str("ET\n");

        let content_id = doc.add_object(Stream::new(dictionary! {}, content_ops.into_bytes()));

        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
            "Resources" => resources_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.0.into()],
        });

        let pages = dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        };
        doc.objects.insert(pages_id, Object::Dictionary(pages));

        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);

        doc.save(target_path).map_err(|e| {
            AetherError::OcrError(format!("Failed to export searchable PDF: {}", e))
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_isolated_noise_and_merges_arabic_subtitle_rtl() {
        let tsv = "\
level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext
5\t1\t1\t1\t1\t1\t50\t40\t12\t20\t92\t\\
5\t1\t2\t1\t1\t1\t300\t900\t80\t40\t88\tأخرى.
5\t1\t3\t1\t1\t1\t410\t902\t70\t38\t86\tمرة
5\t1\t4\t1\t1\t1\t510\t899\t100\t42\t91\tسأحرص
";
        let blocks = OcrEngine::cluster_tsv_words(tsv, 1920, 1080);
        assert_eq!(blocks.len(), 1);
        assert!(blocks[0].is_rtl);
        assert_eq!(blocks[0].text_logical, "سأحرص مرة أخرى.");
        assert_eq!(blocks[0].words.len(), 3);
        assert_eq!(blocks[0].line_boxes.len(), 1);
    }

    #[test]
    fn merges_stacked_multiline_speech_bubble() {
        let tsv = "\
level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext
5\t1\t1\t1\t1\t1\t100\t200\t60\t30\t95\tHello
5\t1\t1\t1\t1\t2\t170\t200\t70\t30\t95\tworld
5\t1\t2\t1\t1\t1\t110\t242\t60\t30\t92\tfrom
5\t1\t2\t1\t1\t2\t180\t242\t60\t30\t92\tRust
";
        let blocks = OcrEngine::cluster_tsv_words(tsv, 800, 600);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].text_logical, "Hello world\nfrom Rust");
        assert_eq!(blocks[0].line_boxes.len(), 2);
        assert_eq!(blocks[0].words.len(), 4);
    }
}
