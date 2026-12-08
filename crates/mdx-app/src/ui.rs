use std::path::PathBuf;
use egui::{Color32, ColorImage, RichText, Rounding, Stroke, TextureHandle, Ui, Vec2};
use mdx_dsp::destruction::destruction_presets;
use mdx_dsp::nuclear::nuclear_presets;
use mdx_dsp::soundboard::SoundClipEntry;
use mdx_dsp::vocal_obliterator::vocal_presets;
use mdx_dsp::{MicMode, TelemetrySnapshot};

use crate::audio_cpal::{AudioController, AudioDeviceItem};
use crate::settings::{load_settings, save_settings, AppSettings};
use crate::visualizer::VisualizerState;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Mic,
    Destroy,
    ClearFx,
    Nuclear,
    Sounds,
}

pub struct MdxApp {
    android_data_dir: Option<PathBuf>,
    settings: AppSettings,
    audio: AudioController,
    inputs: Vec<AudioDeviceItem>,
    outputs: Vec<AudioDeviceItem>,
    has_vb_cable: bool,
    tab: ActiveTab,
    vis: VisualizerState,
    telemetry: TelemetrySnapshot,
    smooth_in: f32,
    smooth_out: f32,
    logo_tex: Option<TextureHandle>,
    dirty_save: bool,
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
new_clip_path_buf: String,
}

impl MdxApp {
    pub fn new(cc: &eframe::CreationContext<'_>, android_data_dir: Option<PathBuf>) -> Self {
        Self::apply_theme(&cc.egui_ctx);
        let logo_tex = Self::load_logo_texture(&cc.egui_ctx);

        let mut settings = load_settings(android_data_dir.as_ref());
        if settings.dsp.nuclear.vad_threshold_db > -25.0 {
            settings.dsp.nuclear.vad_threshold_db = -48.0;
        }
        settings.soundboard_master_vol = settings.soundboard_master_vol.clamp(0.0, 1.2);

        let audio = AudioController::new(settings.dsp.clone());
        audio.sync_config(&settings.dsp, settings.soundboard_master_vol);

        let mut app = Self {
            android_data_dir,
            settings,
            audio,
            inputs: Vec::new(),
            outputs: Vec::new(),
            has_vb_cable: false,
            tab: ActiveTab::Mic,
            vis: VisualizerState::default(),
            telemetry: TelemetrySnapshot::default(),
            smooth_in: 0.0,
            smooth_out: 0.0,
            logo_tex,
            dirty_save: false,
            new_clip_path_buf: String::new(),
        };
        app.refresh_devices();
        app
    }

    fn apply_theme(ctx: &egui::Context) {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(6, 8, 14);
        visuals.window_fill = Color32::from_rgb(10, 14, 24);
        visuals.widgets.inactive.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 22);
        visuals.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(77, 184, 255, 55);
        visuals.widgets.active.bg_fill = Color32::from_rgba_unmultiplied(77, 184, 255, 95);
        visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(77, 184, 255, 110);
        ctx.set_visuals(visuals);
    }

    fn load_logo_texture(ctx: &egui::Context) -> Option<TextureHandle> {
        let bytes = include_bytes!("../assets/logo.png");
        let img = image::load_from_memory(bytes).ok()?.to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let color_image = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
        Some(ctx.load_texture("mdx_logo", color_image, egui::TextureOptions::LINEAR))
    }

    fn refresh_devices(&mut self) {
        let (inputs, outputs, has_vb) = AudioController::enumerate_devices();
        self.inputs = inputs;
        self.outputs = outputs;
        self.has_vb_cable = has_vb;

        if self
            .settings
            .selected_input
            .as_ref()
            .is_none_or(|n| !self.inputs.iter().any(|d| &d.name == n))
        {
            self.settings.selected_input = self
                .inputs
                .iter()
                .find(|d| !d.is_vb_cable)
                .or_else(|| self.inputs.first())
                .map(|d| d.name.clone());
        }

        let preferred_vb = self.outputs.iter().find(|d| d.is_preferred_vb_cable);
        let saved_is_16ch = self
            .settings
            .selected_output
            .as_ref()
            .and_then(|n| self.outputs.iter().find(|d| &d.name == n))
            .is_some_and(|d| d.is_vb_16ch);

        if saved_is_16ch && preferred_vb.is_some() {
            self.settings.selected_output = preferred_vb.map(|d| d.name.clone());
        } else if self
            .settings
            .selected_output
            .as_ref()
            .is_none_or(|n| !self.outputs.iter().any(|d| &d.name == n))
        {
            self.settings.selected_output = preferred_vb
                .or_else(|| self.outputs.iter().find(|d| d.is_vb_cable))
                .or_else(|| self.outputs.first())
                .map(|d| d.name.clone());
        }
    }

    fn toggle_audio(&mut self) {
        if self.audio.is_live {
            self.audio.stop();
            self.smooth_in = 0.0;
            self.smooth_out = 0.0;
        } else {
            self.audio.start(
                self.settings.selected_input.as_deref(),
                self.settings.selected_output.as_deref(),
            );
        }
    }

    fn activate_mode(&mut self, mode: MicMode, tab: Option<ActiveTab>) {
        self.settings.dsp.mode = mode;
        self.dirty_save = true;
        if let Some(t) = tab {
            self.tab = t;
        }
        if !self.audio.is_live {
            self.audio.start(
                self.settings.selected_input.as_deref(),
                self.settings.selected_output.as_deref(),
            );
        }
    }

    fn sync_and_save_if_needed(&mut self) {
        self.audio.sync_config(&self.settings.dsp, self.settings.soundboard_master_vol);
        if self.dirty_save {
            self.dirty_save = false;
            save_settings(self.android_data_dir.as_ref(), &self.settings);
        }
    }

    fn draw_left_panel(&mut self, ui: &mut Ui, time: f64, compact: bool) {
        ui.vertical_centered(|ui| {
            if let Some(tex) = &self.logo_tex {
                let sz = if compact { 110.0 } else { 195.0 };
                let float_y = (time * 1.8).sin() as f32 * if compact { 2.0 } else { 6.0 };
                ui.add_space(if compact { 4.0 } else { 12.0 + float_y });
                ui.add(egui::Image::new(tex).fit_to_exact_size(Vec2::splat(sz)));
                ui.add_space(if compact { 4.0 } else { 10.0 - float_y });
            }

            ui.label(
                RichText::new("M I C   D E S T R U C T I O N   X")
                    .size(if compact { 15.0 } else { 18.0 })
                    .color(Color32::WHITE),
            );
            ui.label(
                RichText::new("RUST EDITION · PC & ANDROID")
                    .size(10.0)
                    .color(Color32::from_rgb(77, 184, 255)),
            );
            ui.add_space(10.0);
        });

        egui::Frame::none()
            .fill(Color32::from_rgba_unmultiplied(12, 16, 26, 210))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 35)))
            .rounding(Rounding::same(12.0))
            .inner_margin(10.0)
            .show(ui, |ui| {
                self.vis.draw(
                    ui,
                    if compact { 58.0 } else { 78.0 },
                    self.settings.dsp.mode,
                    self.audio.is_live,
                    self.settings.dsp.muted,
                );
                ui.add_space(8.0);

                let in_db = if self.smooth_in > 0.0005 {
                    format!("{:.1} dB", 20.0 * self.smooth_in.log10())
                } else {
                    "-inf dB".to_string()
                };
                let out_db = if self.smooth_out > 0.0005 {
                    format!("{:.1} dB", 20.0 * self.smooth_out.log10())
                } else {
                    "-inf dB".to_string()
                };

                ui.horizontal(|ui| {
                    ui.label(RichText::new("IN (ORIG)").size(10.0).color(Color32::GRAY));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(in_db).size(10.0).strong().color(Color32::WHITE));
                    });
                });
                ui.add(egui::ProgressBar::new(self.smooth_in.min(1.0)).desired_height(6.0));
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("OUT (PROC)").size(10.0).color(Color32::GRAY));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "GR {:.1} dB · {}",
                                self.telemetry.gain_reduction_db, out_db
                            ))
                            .size(10.0)
                            .strong()
                            .color(Color32::WHITE),
                        );
                    });
                });
                ui.add(egui::ProgressBar::new(self.smooth_out.min(1.0)).desired_height(7.0));
            });
    }

    fn draw_card(&mut self, ui: &mut Ui) {
        egui::Frame::none()
            .fill(Color32::from_rgba_unmultiplied(10, 14, 24, 235))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(77, 184, 255, 60)))
            .rounding(Rounding::same(16.0))
            .inner_margin(16.0)
            .show(ui, |ui| {
                // Header status + tabs
                let status_str = if !self.audio.is_live {
                    "OFFLINE"
                } else if self.settings.dsp.muted {
                    "MUTED"
                } else {
                    match self.settings.dsp.mode {
                        MicMode::Destruction => "DESTRUCTION ACTIVE",
                        MicMode::VocalObliterator => "CLEAR DESTROY ACTIVE",
                        MicMode::Nuclear => "NUCLEAR MIC ACTIVE",
                        MicMode::Bypass => "ORIGINAL BYPASS",
                    }
                };
                let status_col = if !self.audio.is_live {
                    Color32::GRAY
                } else if self.settings.dsp.muted {
                    Color32::from_rgb(255, 176, 32)
                } else {
                    match self.settings.dsp.mode {
                        MicMode::Destruction => Color32::from_rgb(255, 69, 58),
                        MicMode::VocalObliterator => Color32::from_rgb(217, 107, 255),
                        MicMode::Nuclear => Color32::from_rgb(57, 255, 20),
                        MicMode::Bypass => Color32::from_rgb(77, 184, 255),
                    }
                };

                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("● {status_str}")).strong().size(11.5).color(status_col));
                    ui.add_space(10.0);
                    for (label, t) in [
                        ("MIC", ActiveTab::Mic),
                        ("DESTROY", ActiveTab::Destroy),
                        ("CLEAR FX", ActiveTab::ClearFx),
                        ("NUCLEAR", ActiveTab::Nuclear),
                        ("SOUNDS", ActiveTab::Sounds),
                    ] {
                        if ui.selectable_label(self.tab == t, RichText::new(label).strong().size(11.0)).clicked() {
                            self.tab = t;
                        }
                    }
                });
                ui.separator();

                if let Some(err) = self.audio.last_error.clone() {
                    egui::Frame::none()
                        .fill(Color32::from_rgba_unmultiplied(255, 60, 50, 50))
                        .rounding(Rounding::same(8.0))
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(err).color(Color32::from_rgb(255, 200, 195)).size(11.0));
                                if ui.button("✕").clicked() {
                                    self.audio.last_error = None;
                                }
                            });
                        });
                    ui.add_space(6.0);
                }

                let avail_h = (ui.available_height() - 62.0).max(160.0);
                egui::ScrollArea::vertical().max_height(avail_h).show(ui, |ui| {
                    match self.tab {
                        ActiveTab::Mic => self.draw_tab_mic(ui),
                        ActiveTab::Destroy => self.draw_tab_destroy(ui),
                        ActiveTab::ClearFx => self.draw_tab_clear(ui),
                        ActiveTab::Nuclear => self.draw_tab_nuclear(ui),
                        ActiveTab::Sounds => self.draw_tab_sounds(ui),
                    }
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let start_lbl = if self.audio.is_live { "STOP AUDIO" } else { "START AUDIO" };
                    let start_btn = egui::Button::new(RichText::new(start_lbl).strong().size(14.0).color(Color32::BLACK))
                        .fill(Color32::WHITE)
                        .min_size(Vec2::new((ui.available_width() - 98.0).max(120.0), 42.0));
                    if ui.add(start_btn).clicked() {
                        self.toggle_audio();
                    }

                    let mute_lbl = if self.settings.dsp.muted { "UNMUTE" } else { "MUTE" };
                    if ui
                        .add(egui::Button::new(RichText::new(mute_lbl).strong()).min_size(Vec2::new(88.0, 42.0)))
                        .clicked()
                    {
                        self.settings.dsp.muted = !self.settings.dsp.muted;
                        self.dirty_save = true;
                    }
                });
            });
    }

    fn draw_tab_mic(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("MICROPHONE INPUT").size(10.5).color(Color32::GRAY));
            if ui.small_button("↻ Refresh").clicked() {
                self.refresh_devices();
            }
        });
        let cur_in = self.settings.selected_input.clone().unwrap_or_else(|| "Default".to_string());
        egui::ComboBox::from_id_salt("in_dev")
            .selected_text(cur_in)
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for d in &self.inputs {
                    let sel = self.settings.selected_input.as_deref() == Some(d.name.as_str());
                    if ui.selectable_label(sel, &d.name).clicked() {
                        self.settings.selected_input = Some(d.name.clone());
                        self.dirty_save = true;
                    }
                }
            });

        ui.add_space(8.0);
        ui.label(RichText::new("OUTPUT (CABLE INPUT / HEADSET)").size(10.5).color(Color32::GRAY));
        let cur_out = self.settings.selected_output.clone().unwrap_or_else(|| "Default".to_string());
        egui::ComboBox::from_id_salt("out_dev")
            .selected_text(cur_out)
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for d in &self.outputs {
                    let sel = self.settings.selected_output.as_deref() == Some(d.name.as_str());
                    if ui.selectable_label(sel, &d.name).clicked() {
                        self.settings.selected_output = Some(d.name.clone());
                        self.dirty_save = true;
                    }
                }
            });

        #[cfg(not(target_os = "android"))]
        if !self.has_vb_cable {
            ui.label(
                RichText::new("Tip: Install VB-Cable & pick CABLE Input here, then CABLE Output in Discord.")
                    .size(10.5)
                    .color(Color32::from_rgb(255, 190, 60)),
            );
        }

        ui.add_space(12.0);
        if ui
            .add(
                egui::Button::new(RichText::new("☠  ACTIVATE DESTRUCTION").strong().size(15.0).color(Color32::WHITE))
                    .fill(if self.settings.dsp.mode == MicMode::Destruction {
                        Color32::from_rgb(215, 42, 32)
                    } else {
                        Color32::from_rgba_unmultiplied(255, 59, 48, 55)
                    })
                    .min_size(Vec2::new(ui.available_width(), 46.0)),
            )
            .clicked()
        {
            self.activate_mode(MicMode::Destruction, Some(ActiveTab::Destroy));
        }

        ui.add_space(8.0);
        if ui
            .add(
                egui::Button::new(RichText::new("⚡  CLEAR DESTRUCTION (HEAR EVERY WORD)").strong().size(13.0).color(Color32::WHITE))
                    .fill(if self.settings.dsp.mode == MicMode::VocalObliterator {
                        Color32::from_rgb(155, 42, 245)
                    } else {
                        Color32::from_rgba_unmultiplied(200, 77, 255, 55)
                    })
                    .min_size(Vec2::new(ui.available_width(), 42.0)),
            )
            .clicked()
        {
            self.activate_mode(MicMode::VocalObliterator, Some(ActiveTab::ClearFx));
        }

        ui.add_space(8.0);
        ui.columns(2, |cols| {
            if cols[0]
                .add(
                    egui::Button::new(RichText::new("☢ NUCLEAR MIC").strong().color(Color32::WHITE))
                        .fill(if self.settings.dsp.mode == MicMode::Nuclear {
                            Color32::from_rgb(30, 175, 10)
                        } else {
                            Color32::from_rgba_unmultiplied(57, 255, 20, 45)
                        })
                        .min_size(Vec2::new(cols[0].available_width(), 40.0)),
                )
                .clicked()
            {
                self.activate_mode(MicMode::Nuclear, Some(ActiveTab::Nuclear));
            }
            if cols[1]
                .add(
                    egui::Button::new(RichText::new("ORIGINAL BYPASS").strong())
                        .min_size(Vec2::new(cols[1].available_width(), 40.0)),
                )
                .clicked()
            {
                self.settings.dsp.mode = MicMode::Bypass;
                self.dirty_save = true;
            }
        });
    }

    fn draw_tab_destroy(&mut self, ui: &mut Ui) {
        let presets = destruction_presets();
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("dest_preset")
                .selected_text(&self.settings.destruction_preset)
                .width(ui.available_width() - 80.0)
                .show_ui(ui, |ui| {
                    for (name, p) in &presets {
                        if ui.selectable_label(self.settings.destruction_preset == *name, *name).clicked() {
                            self.settings.destruction_preset = (*name).to_string();
                            self.settings.dsp.destruction = p.clone();
                            self.dirty_save = true;
                        }
                    }
                });
            if ui.button("Reset FX").clicked() {
                let d = &mut self.settings.dsp.destruction;
                d.max_distortion_enabled = false;
                d.potato_mic_enabled = false;
                d.underwater_enabled = false;
                d.radio_hell_enabled = false;
                d.robot_nightmare_enabled = false;
                d.demon_mode_enabled = false;
                d.static_chaos_enabled = false;
                d.ear_destroyer_enabled = false;
                d.random_chaos_enabled = false;
                self.settings.destruction_preset = "Custom".to_string();
                self.dirty_save = true;
            }
        });

        let d = &mut self.settings.dsp.destruction;
        let mut edited = false;
        edited |= ui.add(egui::Slider::new(&mut d.power_boost, 0.0..=100.0).text("Destructive Power %")).changed();
        edited |= ui.add(egui::Slider::new(&mut d.word_clarity, 0.0..=100.0).text("Word Clarity Mix %")).changed();
        edited |= ui.add(egui::Slider::new(&mut d.limiter_ceiling_db, -12.0..=-0.2).text("Safety Limiter dB")).changed();
        ui.separator();

        let mut fx_row = |ui: &mut Ui, label: &str, en: &mut bool, val: &mut f32| {
            ui.horizontal(|ui| {
                if ui.checkbox(en, RichText::new(label).strong()).changed() {
                    edited = true;
                }
                if ui.add(egui::Slider::new(val, 0.0..=100.0).suffix("%")).changed() {
                    edited = true;
                }
            });
        };

        fx_row(ui, "1. MAX DISTORTION", &mut d.max_distortion_enabled, &mut d.max_distortion_intensity);
        fx_row(ui, "2. POTATO MIC", &mut d.potato_mic_enabled, &mut d.potato_mic_intensity);
        fx_row(ui, "3. UNDERWATER", &mut d.underwater_enabled, &mut d.underwater_intensity);
        fx_row(ui, "4. RADIO FROM HELL", &mut d.radio_hell_enabled, &mut d.radio_hell_intensity);
        fx_row(ui, "5. ROBOT NIGHTMARE", &mut d.robot_nightmare_enabled, &mut d.robot_nightmare_intensity);
        fx_row(ui, "6. DEMON MODE", &mut d.demon_mode_enabled, &mut d.demon_mode_intensity);
        fx_row(ui, "7. STATIC CHAOS", &mut d.static_chaos_enabled, &mut d.static_chaos_intensity);
        fx_row(ui, "8. EAR DESTROYER", &mut d.ear_destroyer_enabled, &mut d.ear_destroyer_intensity);
        fx_row(ui, "9. RANDOM CHAOS", &mut d.random_chaos_enabled, &mut d.random_chaos_intensity);
        if d.random_chaos_enabled {
            ui.label(RichText::new(format!("Chaos active: {}", self.telemetry.chaos_summary)).size(10.5).color(Color32::from_rgb(255, 176, 32)));
        }

        if edited {
            self.dirty_save = true;
        }
    }

    fn draw_tab_clear(&mut self, ui: &mut Ui) {
        let presets = vocal_presets();
        egui::ComboBox::from_id_salt("vocal_preset")
            .selected_text(&self.settings.vocal_preset)
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for (name, p) in &presets {
                    if ui.selectable_label(self.settings.vocal_preset == *name, *name).clicked() {
                        self.settings.vocal_preset = (*name).to_string();
                        self.settings.dsp.vocal = p.clone();
                        self.dirty_save = true;
                    }
                }
            });

        ui.add_space(6.0);
        let v = &mut self.settings.dsp.vocal;
        let mut edited = false;
        edited |= ui.add(egui::Slider::new(&mut v.destructive_power, 0.0..=100.0).text("Destructive Power %")).changed();
        edited |= ui.add(egui::Slider::new(&mut v.word_clarity, 0.0..=100.0).text("Word Clarity %")).changed();
        edited |= ui.add(egui::Slider::new(&mut v.crunch_grit, 0.0..=100.0).text("Crunch & Grit %")).changed();
        edited |= ui.add(egui::Slider::new(&mut v.speech_boost, 0.0..=100.0).text("Speech Auto-Boost %")).changed();
        edited |= ui.add(egui::Slider::new(&mut v.sub_punch_db, -12.0..=12.0).text("Sub Punch dB")).changed();
        edited |= ui.add(egui::Slider::new(&mut v.limiter_ceiling_db, -12.0..=-0.2).text("Safety Limiter dB")).changed();
        if edited {
            self.dirty_save = true;
        }
    }

    fn draw_tab_nuclear(&mut self, ui: &mut Ui) {
        let presets = nuclear_presets();
        egui::ComboBox::from_id_salt("nuc_preset")
            .selected_text(&self.settings.nuclear_preset)
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for (name, p) in &presets {
                    if ui.selectable_label(self.settings.nuclear_preset == *name, *name).clicked() {
                        self.settings.nuclear_preset = (*name).to_string();
                        self.settings.dsp.nuclear = p.clone();
                        self.dirty_save = true;
                    }
                }
            });

        let n = &mut self.settings.dsp.nuclear;
        let mut edited = false;
        ui.horizontal(|ui| {
            if ui.checkbox(&mut n.vad_enabled, "Voice Detection (VAD)").changed() {
                edited = true;
            }
            ui.label(
                RichText::new(format!(
                    "{} · AGC +{:.1} dB",
                    if self.telemetry.voice_detected { "SPEECH" } else { "IDLE" },
                    self.telemetry.auto_gain_db
                ))
                .size(11.0)
                .color(Color32::from_rgb(57, 255, 20)),
            );
        });
        edited |= ui.add(egui::Slider::new(&mut n.intensity, 0.0..=100.0).text("Nuclear Intensity %")).changed();
        edited |= ui.add(egui::Slider::new(&mut n.vad_threshold_db, -65.0..=-25.0).text("VAD Threshold dB")).changed();
        edited |= ui.add(egui::Slider::new(&mut n.comp_threshold_db, -45.0..=-6.0).text("Comp Threshold dB")).changed();
        edited |= ui.add(egui::Slider::new(&mut n.comp_attack_ms, 0.5..=50.0).text("Attack ms")).changed();
        edited |= ui.add(egui::Slider::new(&mut n.comp_release_ms, 20.0..=400.0).text("Release ms")).changed();
        edited |= ui.add(egui::Slider::new(&mut n.limiter_ceiling_db, -6.0..=-0.3).text("Smart Limiter dB")).changed();
        edited |= ui.add(egui::Slider::new(&mut n.eq_low_db, -12.0..=12.0).text("Low Punch dB")).changed();
        edited |= ui.add(egui::Slider::new(&mut n.eq_presence_db, -12.0..=12.0).text("Presence dB")).changed();
        edited |= ui.add(egui::Slider::new(&mut n.eq_air_db, -12.0..=12.0).text("Air dB")).changed();
        edited |= ui.add(egui::Slider::new(&mut n.high_pass_hz, 40.0..=500.0).text("High-Pass Hz")).changed();
        edited |= ui.add(egui::Slider::new(&mut n.pitch_semitones, -8.0..=0.0).text("Monster Pitch st")).changed();
        if edited {
            self.dirty_save = true;
        }
    }

    fn draw_tab_sounds(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            #[cfg(not(target_os = "android"))]
            if ui.button("+ Add Sound").clicked() {
                if let Some(files) = rfd::FileDialog::new()
                    .add_filter("Audio", &["mp3", "wav", "m4a", "aac"])
                    .pick_files()
                {
                    for f in files {
                        let name = f.file_stem().and_then(|s| s.to_str()).unwrap_or("Clip").to_string();
                        let id = format!("{}_{}", name, self.settings.sound_clips.len());
                        self.settings.sound_clips.push(SoundClipEntry {
                            id,
                            name,
                            path: f.to_string_lossy().into_owned(),
                            volume: 1.0,
                        });
                    }
                    self.dirty_save = true;
                }
            }
            if ui.button("■ Stop All").clicked() {
                self.audio.stop_all_sounds();
            }
        });

        #[cfg(target_os = "android")]
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.new_clip_path_buf);
            if ui.button("+ Add Path").clicked() && !self.new_clip_path_buf.trim().is_empty() {
                let p = PathBuf::from(self.new_clip_path_buf.trim());
                let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("Clip").to_string();
                let id = format!("{}_{}", name, self.settings.sound_clips.len());
                self.settings.sound_clips.push(SoundClipEntry {
                    id,
                    name,
                    path: self.new_clip_path_buf.trim().to_string(),
                    volume: 1.0,
                });
                self.new_clip_path_buf.clear();
                self.dirty_save = true;
            }
        });

        if ui
            .add(egui::Slider::new(&mut self.settings.soundboard_master_vol, 0.0..=1.2).text("Mic Send Vol"))
            .changed()
        {
            self.dirty_save = true;
        }
        ui.separator();

        let mut remove_idx = None;
        let mut play_req: Option<(String, PathBuf, f32)> = None;
        let mut vol_update: Option<(String, f32)> = None;

        for (idx, clip) in self.settings.sound_clips.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                let playing = self
                    .audio
                    .shared_dsp
                    .lock()
                    .map(|d| d.soundboard.is_playing(&clip.id))
                    .unwrap_or(false);
                if ui.button(if playing { "■" } else { "▶" }).clicked() {
                    play_req = Some((clip.id.clone(), PathBuf::from(&clip.path), clip.volume));
                }
                ui.label(&clip.name);
                if ui.add(egui::Slider::new(&mut clip.volume, 0.0..=1.2).show_value(false)).changed() {
                    vol_update = Some((clip.id.clone(), clip.volume));
                    self.dirty_save = true;
                }
                if ui.button("✕").clicked() {
                    remove_idx = Some(idx);
                }
            });
        }

        if let Some((id, vol)) = vol_update {
            if let Ok(mut d) = self.audio.shared_dsp.lock() {
                d.soundboard.update_clip_volume(&id, vol);
            }
        }
        if let Some((id, path, vol)) = play_req {
            if !self.audio.is_live {
                self.audio.start(
                    self.settings.selected_input.as_deref(),
                    self.settings.selected_output.as_deref(),
                );
            }
            if self.audio.is_live {
                self.audio.play_or_toggle_clip(&id, &path, vol);
            }
        }
        if let Some(i) = remove_idx {
            let removed = self.settings.sound_clips.remove(i);
            if let Ok(mut d) = self.audio.shared_dsp.lock() {
                d.soundboard.stop_clip(&removed.id);
            }
            self.dirty_save = true;
        }
    }
}

impl eframe::App for MdxApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.telemetry = self.audio.take_telemetry();
        let in_pk = if self.audio.is_live { self.telemetry.input_peak } else { 0.0 };
        let out_pk = if self.audio.is_live && !self.settings.dsp.muted {
            self.telemetry.output_peak
        } else {
            0.0
        };
        self.smooth_in = if in_pk > self.smooth_in {
            self.smooth_in + (in_pk - self.smooth_in) * 0.65
        } else {
            self.smooth_in * 0.88
        };
        self.smooth_out = if out_pk > self.smooth_out {
            self.smooth_out + (out_pk - self.smooth_out) * 0.65
        } else {
            self.smooth_out * 0.88
        };

        self.vis.update(
            &self.telemetry.bands,
            &self.telemetry.waveform,
            self.audio.is_live,
            self.settings.dsp.muted,
        );

        let time = ctx.input(|i| i.time);
        egui::CentralPanel::default().show(ctx, |ui| {
            let compact = ui.available_width() < 780.0;
            if compact {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.draw_left_panel(ui, time, true);
                    ui.add_space(10.0);
                    self.draw_card(ui);
                });
            } else {
                ui.columns(2, |cols| {
                    self.draw_left_panel(&mut cols[0], time, false);
                    self.draw_card(&mut cols[1]);
                });
            }
        });

        self.sync_and_save_if_needed();
        if self.audio.is_live {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
    }
}
