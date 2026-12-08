use serde::{Deserialize, Serialize};
use crate::biquad::BiquadFilter;
use crate::pitch::PitchShifter;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NuclearParams {
    pub intensity: f32,
    pub vad_enabled: bool,
    pub vad_threshold_db: f32,
    pub comp_threshold_db: f32,
    pub comp_attack_ms: f32,
    pub comp_release_ms: f32,
    pub limiter_ceiling_db: f32,
    pub eq_low_db: f32,
    pub eq_presence_db: f32,
    pub eq_air_db: f32,
    pub high_pass_hz: f32,
    pub pitch_semitones: f32,
}

impl Default for NuclearParams {
    fn default() -> Self {
        Self {
            intensity: 65.0,
            vad_enabled: true,
            vad_threshold_db: -48.0,
            comp_threshold_db: -24.0,
            comp_attack_ms: 4.0,
            comp_release_ms: 120.0,
            limiter_ceiling_db: -1.0,
            eq_low_db: 3.0,
            eq_presence_db: 5.0,
            eq_air_db: 3.0,
            high_pass_hz: 75.0,
            pitch_semitones: 0.0,
        }
    }
}

pub fn nuclear_presets() -> Vec<(&'static str, NuclearParams)> {
    vec![
        (
            "LOUD",
            NuclearParams {
                intensity: 55.0,
                vad_enabled: true,
                vad_threshold_db: -48.0,
                comp_threshold_db: -22.0,
                comp_attack_ms: 5.0,
                comp_release_ms: 130.0,
                limiter_ceiling_db: -1.2,
                eq_low_db: 3.0,
                eq_presence_db: 5.0,
                eq_air_db: 3.0,
                high_pass_hz: 75.0,
                pitch_semitones: 0.0,
            },
        ),
        (
            "SUPER LOUD",
            NuclearParams {
                intensity: 80.0,
                vad_enabled: true,
                vad_threshold_db: -50.0,
                comp_threshold_db: -28.0,
                comp_attack_ms: 2.5,
                comp_release_ms: 95.0,
                limiter_ceiling_db: -0.8,
                eq_low_db: 5.0,
                eq_presence_db: 7.0,
                eq_air_db: 4.0,
                high_pass_hz: 85.0,
                pitch_semitones: 0.0,
            },
        ),
        (
            "NUCLEAR",
            NuclearParams {
                intensity: 100.0,
                vad_enabled: true,
                vad_threshold_db: -52.0,
                comp_threshold_db: -34.0,
                comp_attack_ms: 1.0,
                comp_release_ms: 70.0,
                limiter_ceiling_db: -0.5,
                eq_low_db: 7.0,
                eq_presence_db: 9.0,
                eq_air_db: 5.0,
                high_pass_hz: 95.0,
                pitch_semitones: 0.0,
            },
        ),
        (
            "MEGAPHONE",
            NuclearParams {
                intensity: 85.0,
                vad_enabled: true,
                vad_threshold_db: -46.0,
                comp_threshold_db: -30.0,
                comp_attack_ms: 1.5,
                comp_release_ms: 80.0,
                limiter_ceiling_db: -0.8,
                eq_low_db: -8.0,
                eq_presence_db: 11.0,
                eq_air_db: -4.0,
                high_pass_hz: 360.0,
                pitch_semitones: 0.0,
            },
        ),
        (
            "MONSTER VOICE",
            NuclearParams {
                intensity: 90.0,
                vad_enabled: true,
                vad_threshold_db: -48.0,
                comp_threshold_db: -30.0,
                comp_attack_ms: 2.0,
                comp_release_ms: 100.0,
                limiter_ceiling_db: -0.7,
                eq_low_db: 10.0,
                eq_presence_db: 5.0,
                eq_air_db: 1.0,
                high_pass_hz: 55.0,
                pitch_semitones: -4.5,
            },
        ),
    ]
}

pub struct NuclearDspChain {
    sample_rate: f32,
    hp: BiquadFilter,
    low_shelf: BiquadFilter,
    presence: BiquadFilter,
    air_shelf: BiquadFilter,
    pitch: PitchShifter,
    cached_hp: f32,
    cached_low: f32,
    cached_pres: f32,
    cached_air: f32,
    vad_rms_sq: f32,
    vad_hold: f32,
    gate_gain: f32,
    agc_gain: f32,
    comp_env: f32,
    limiter_env: f32,
    pub voice_detected: bool,
    pub auto_gain_db: f32,
}

impl Default for NuclearDspChain {
    fn default() -> Self {
        Self {
            sample_rate: 48000.0,
            hp: BiquadFilter::default(),
            low_shelf: BiquadFilter::default(),
            presence: BiquadFilter::default(),
            air_shelf: BiquadFilter::default(),
            pitch: PitchShifter::default(),
            cached_hp: -1.0,
            cached_low: f32::NAN,
            cached_pres: f32::NAN,
            cached_air: f32::NAN,
            vad_rms_sq: 0.0,
            vad_hold: 0.0,
            gate_gain: 1.0,
            agc_gain: 1.0,
            comp_env: 0.0,
            limiter_env: 0.0,
            voice_detected: false,
            auto_gain_db: 0.0,
        }
    }
}

impl NuclearDspChain {
    pub fn configure(&mut self, sr: u32) {
        self.sample_rate = sr.max(8000) as f32;
        self.reset();
    }

    pub fn reset(&mut self) {
        self.hp.reset();
        self.low_shelf.reset();
        self.presence.reset();
        self.air_shelf.reset();
        self.pitch.reset();
        self.cached_hp = -1.0;
        self.cached_low = f32::NAN;
        self.cached_pres = f32::NAN;
        self.cached_air = f32::NAN;
        self.vad_rms_sq = 0.0;
        self.vad_hold = 0.0;
        self.gate_gain = 1.0;
        self.agc_gain = 1.0;
        self.comp_env = 0.0;
        self.limiter_env = 0.0;
        self.voice_detected = false;
        self.auto_gain_db = 0.0;
    }

    pub fn process(&mut self, samples: &mut [f32], p: &NuclearParams) -> (f32, f32) {
        let sr = self.sample_rate;
        let t = (p.intensity / 100.0).clamp(0.0, 1.0);

        let hp = p.high_pass_hz.clamp(40.0, 500.0);
        if (hp - self.cached_hp).abs() > 0.5 {
            self.cached_hp = hp;
            self.hp.set_high_pass(sr, hp, 0.707);
        }
        let low = p.eq_low_db.clamp(-12.0, 12.0);
        let pres = p.eq_presence_db.clamp(-12.0, 12.0);
        let air = p.eq_air_db.clamp(-12.0, 12.0);
        if low != self.cached_low {
            self.cached_low = low;
            self.low_shelf.set_low_shelf(sr, 110.0, 0.9, low);
        }
        if pres != self.cached_pres {
            self.cached_pres = pres;
            self.presence.set_peaking_eq(sr, 2800.0, 1.1, pres);
        }
        if air != self.cached_air {
            self.cached_air = air;
            self.air_shelf.set_high_shelf(sr, 7500.0, 0.9, air);
        }

        let vad_lin = 10.0f32.powf(p.vad_threshold_db.clamp(-65.0, -25.0) / 20.0);
        let vad_att = 1.0 - (-1.0 / (0.008 * sr)).exp();
        let vad_rel = 1.0 - (-1.0 / (0.140 * sr)).exp();

        let target_rms = 0.08 + t * 0.42;
        let max_agc = 1.5 + t * 38.0;
        let agc_att = 1.0 - (-1.0 / (0.045 * sr)).exp();
        let agc_rel = 1.0 - (-1.0 / (0.350 * sr)).exp();

        let comp_thresh = 10.0f32.powf(p.comp_threshold_db.clamp(-45.0, -6.0) / 20.0);
        let comp_ratio = 2.5 + t * 14.0;
        let comp_makeup = 1.0 + t * 2.2;
        let comp_att = 1.0 - (-1.0 / (p.comp_attack_ms.clamp(0.5, 50.0) * 0.001 * sr)).exp();
        let comp_rel = 1.0 - (-1.0 / (p.comp_release_ms.clamp(20.0, 400.0) * 0.001 * sr)).exp();

        let ceiling = 10.0f32.powf(p.limiter_ceiling_db.clamp(-6.0, -0.3) / 20.0);
        let lim_rel = 1.0 - (-1.0 / (0.055 * sr)).exp();

        let mut max_lim_red = 1.0f32;
        let mut block_peak = 0.0f32;

        for s in samples.iter_mut() {
            let mut x = self.hp.process(*s);
            if p.pitch_semitones.abs() >= 0.1 {
                x = self.pitch.process(x, p.pitch_semitones);
            }

            let sq = x * x;
            self.vad_rms_sq += (sq - self.vad_rms_sq) * if sq > self.vad_rms_sq { vad_att } else { vad_rel };
            let rms = self.vad_rms_sq.max(0.0).sqrt();

            let active = if !p.vad_enabled {
                self.voice_detected = rms >= vad_lin;
                self.gate_gain = 1.0;
                true
            } else {
                if rms >= vad_lin {
                    self.vad_hold = 0.25 * sr;
                } else if self.vad_hold > 0.0 {
                    self.vad_hold -= 1.0;
                }
                let act = self.vad_hold > 0.0;
                self.voice_detected = act;
                let tg = if act { 1.0 } else { 0.08 };
                self.gate_gain += (tg - self.gate_gain) * if tg > self.gate_gain { vad_att } else { vad_rel };
                act
            };

            if active && rms > 1e-5 {
                let desired = (target_rms / rms).clamp(1.0, max_agc);
                self.agc_gain += (desired - self.agc_gain) * if desired < self.agc_gain { agc_att } else { agc_rel };
            } else {
                self.agc_gain += (1.0 - self.agc_gain) * (agc_rel * 0.2);
            }

            x *= self.agc_gain * self.gate_gain;
            x = self.air_shelf.process(self.presence.process(self.low_shelf.process(x)));

            let ax = x.abs();
            self.comp_env += (ax - self.comp_env) * if ax > self.comp_env { comp_att } else { comp_rel };
            let comp_gain = if self.comp_env > comp_thresh && self.comp_env > 1e-6 {
                let over = self.comp_env / comp_thresh;
                (comp_thresh * over.powf(1.0 / comp_ratio)) / self.comp_env
            } else {
                1.0
            };
            x *= comp_gain * comp_makeup;
            x = 1.35 * ((x * (1.0 + t * 1.45)) / 1.35).tanh();

            let am = x.abs();
            if am > self.limiter_env {
                self.limiter_env = am;
            } else {
                self.limiter_env += (am - self.limiter_env) * lim_rel;
            }
            let lim_gain = if self.limiter_env > ceiling { ceiling / self.limiter_env } else { 1.0 };
            if lim_gain < max_lim_red {
                max_lim_red = lim_gain;
            }
            let out = (x * lim_gain).clamp(-ceiling, ceiling);
            *s = out;
            if out.abs() > block_peak {
                block_peak = out.abs();
            }
        }

        self.auto_gain_db = 20.0 * self.agc_gain.max(1.0).log10();
        let gr_db = if max_lim_red < 0.999 { 20.0 * max_lim_red.log10() } else { 0.0 };
        (block_peak, gr_db)
    }
}
