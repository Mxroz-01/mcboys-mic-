use egui::{Color32, Pos2, Rect, Stroke, Ui, Vec2};
use mdx_dsp::fft::BAND_COUNT;
use mdx_dsp::MicMode;

pub struct VisualizerState {
    smooth_bands: [f32; BAND_COUNT],
    peak_caps: [f32; BAND_COUNT],
    smooth_wave: [f32; 160],
}

impl Default for VisualizerState {
    fn default() -> Self {
        Self {
            smooth_bands: [0.0; BAND_COUNT],
            peak_caps: [0.0; BAND_COUNT],
            smooth_wave: [0.0; 160],
        }
    }
}

impl VisualizerState {
    pub fn update(&mut self, bands: &[f32; BAND_COUNT], wave: &[f32; 160], is_live: bool, muted: bool) {
        for i in 0..BAND_COUNT {
            let target = if is_live && !muted { bands[i] } else { 0.0 };
            if target > self.smooth_bands[i] {
                self.smooth_bands[i] += (target - self.smooth_bands[i]) * 0.58;
            } else {
                self.smooth_bands[i] *= 0.84;
            }
            if self.smooth_bands[i] >= self.peak_caps[i] {
                self.peak_caps[i] = self.smooth_bands[i];
            } else {
                self.peak_caps[i] = (self.peak_caps[i] - 0.018).max(0.0);
            }
        }
        for i in 0..160 {
            if is_live && !muted {
                self.smooth_wave[i] = self.smooth_wave[i] * 0.3 + wave[i] * 0.7;
            } else {
                self.smooth_wave[i] *= 0.75;
            }
        }
    }

    pub fn draw(&self, ui: &mut Ui, height: f32, mode: MicMode, is_live: bool, muted: bool) {
        let width = ui.available_width().max(120.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
        let p = ui.painter_at(rect);

        p.rect_filled(rect, 8.0, Color32::from_rgba_unmultiplied(6, 8, 14, 210));
        p.line_segment(
            [
                Pos2::new(rect.left(), rect.center().y),
                Pos2::new(rect.right(), rect.center().y),
            ],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 22)),
        );

        let (bar_col, wave_col) = match (is_live && !muted, mode) {
            (false, _) => (
                Color32::from_rgba_unmultiplied(77, 184, 255, 100),
                Color32::from_rgba_unmultiplied(150, 170, 200, 90),
            ),
            (true, MicMode::Destruction) => (
                Color32::from_rgba_unmultiplied(255, 65, 50, 200),
                Color32::from_rgb(255, 125, 80),
            ),
            (true, MicMode::VocalObliterator) => (
                Color32::from_rgba_unmultiplied(205, 75, 255, 205),
                Color32::from_rgb(235, 130, 255),
            ),
            (true, MicMode::Nuclear) => (
                Color32::from_rgba_unmultiplied(57, 255, 20, 195),
                Color32::from_rgb(130, 255, 95),
            ),
            (true, MicMode::Bypass) => (
                Color32::from_rgba_unmultiplied(77, 184, 255, 195),
                Color32::from_rgb(130, 225, 255),
            ),
        };

        let slot_w = rect.width() / BAND_COUNT as f32;
        let bar_w = (slot_w * 0.62).max(2.0);
        let gap = (slot_w - bar_w) * 0.5;
        let max_h = (rect.height() - 8.0).max(4.0);

        for i in 0..BAND_COUNT {
            let x = rect.left() + i as f32 * slot_w + gap;
            let bh = (self.smooth_bands[i] * max_h).max(2.0);
            let bar_rect = Rect::from_min_max(
                Pos2::new(x, rect.bottom() - bh),
                Pos2::new(x + bar_w, rect.bottom()),
            );
            p.rect_filled(bar_rect, 2.0, bar_col);

            if self.peak_caps[i] > 0.03 {
                let cy = (rect.bottom() - self.peak_caps[i] * max_h - 2.0).max(rect.top() + 1.0);
                p.rect_filled(
                    Rect::from_min_max(Pos2::new(x, cy), Pos2::new(x + bar_w, cy + 2.0)),
                    1.0,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 210),
                );
            }
        }

        let mut pts = Vec::with_capacity(160);
        let mid_y = rect.center().y;
        let amp = rect.height() * 0.43;
        for i in 0..160 {
            let x = rect.left() + (i as f32 / 159.0) * rect.width();
            let y = (mid_y - self.smooth_wave[i] * amp).clamp(rect.top() + 2.0, rect.bottom() - 2.0);
            pts.push(Pos2::new(x, y));
        }
        p.add(egui::Shape::line(pts, Stroke::new(1.8_f32, wave_col)));
    }
}
