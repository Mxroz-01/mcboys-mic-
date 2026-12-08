use std::f32::consts::PI;
use serde::{Deserialize, Serialize};
use crate::biquad::BiquadFilter;
use crate::pitch::PitchShifter;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DestructionParams {
    pub power_boost: f32,
    pub word_clarity: f32,
    pub max_distortion_enabled: bool,
    pub max_distortion_intensity: f32,
    pub potato_mic_enabled: bool,
    pub potato_mic_intensity: f32,
    pub underwater_enabled: bool,
    pub underwater_intensity: f32,
    pub radio_hell_enabled: bool,
    pub radio_hell_intensity: f32,
    pub robot_nightmare_enabled: bool,
    pub robot_nightmare_intensity: f32,
    pub demon_mode_enabled: bool,
    pub demon_mode_intensity: f32,
    pub static_chaos_enabled: bool,
    pub static_chaos_intensity: f32,
    pub ear_destroyer_enabled: bool,
    pub ear_destroyer_intensity: f32,
    pub random_chaos_enabled: bool,
    pub random_chaos_intensity: f32,
    pub limiter_ceiling_db: f32,
}

impl Default for DestructionParams {
    fn default() -> Self {
        Self {
            power_boost: 85.0,
            word_clarity: 60.0,
            max_distortion_enabled: true,
            max_distortion_intensity: 90.0,
            potato_mic_enabled: true,
            potato_mic_intensity: 60.0,
            underwater_enabled: false,
            underwater_intensity: 75.0,
            radio_hell_enabled: false,
            radio_hell_intensity: 75.0,
            robot_nightmare_enabled: false,
            robot_nightmare_intensity: 75.0,
            demon_mode_enabled: false,
            demon_mode_intensity: 75.0,
            static_chaos_enabled: false,
            static_chaos_intensity: 50.0,
            ear_destroyer_enabled: true,
            ear_destroyer_intensity: 85.0,
            random_chaos_enabled: false,
            random_chaos_intensity: 75.0,
            limiter_ceiling_db: -0.8,
        }
    }
}

pub fn destruction_presets() -> Vec<(&'static str, DestructionParams)> {
    vec![
        (
            "MAX CLEAR DESTRUCTION",
            DestructionParams {
                power_boost: 100.0,
                word_clarity: 85.0,
                max_distortion_enabled: true,
                max_distortion_intensity: 95.0,
                ear_destroyer_enabled: true,
                ear_destroyer_intensity: 90.0,
                potato_mic_enabled: true,
                potato_mic_intensity: 60.0,
                ..Default::default()
            },
        ),
        (
            "2009 Xbox Mic",
            DestructionParams {
                power_boost: 80.0,
                word_clarity: 65.0,
                potato_mic_enabled: true,
                potato_mic_intensity: 88.0,
                max_distortion_enabled: true,
                max_distortion_intensity: 65.0,
                static_chaos_enabled: true,
                static_chaos_intensity: 35.0,
                ear_destroyer_enabled: false,
                ..Default::default()
            },
        ),
        (
            "Submarine Toilet",
            DestructionParams {
                power_boost: 70.0,
                word_clarity: 30.0,
                underwater_enabled: true,
                underwater_intensity: 92.0,
                potato_mic_enabled: true,
                potato_mic_intensity: 55.0,
                demon_mode_enabled: true,
                demon_mode_intensity: 35.0,
                max_distortion_enabled: false,
                ear_destroyer_enabled: false,
                ..Default::default()
            },
        ),
        (
            "Radio From Hell",
            DestructionParams {
                power_boost: 85.0,
                word_clarity: 60.0,
                radio_hell_enabled: true,
                radio_hell_intensity: 92.0,
                static_chaos_enabled: true,
                static_chaos_intensity: 55.0,
                max_distortion_enabled: true,
                max_distortion_intensity: 60.0,
                potato_mic_enabled: false,
                ear_destroyer_enabled: false,
                ..Default::default()
            },
        ),
        (
            "Cursed Cyberdemon",
            DestructionParams {
                power_boost: 90.0,
                word_clarity: 45.0,
                demon_mode_enabled: true,
                demon_mode_intensity: 85.0,
                robot_nightmare_enabled: true,
                robot_nightmare_intensity: 72.0,
                max_distortion_enabled: true,
                max_distortion_intensity: 70.0,
                potato_mic_enabled: false,
                ear_destroyer_enabled: false,
                ..Default::default()
            },
        ),
        (
            "Ear Destroyer",
            DestructionParams {
                power_boost: 100.0,
                word_clarity: 55.0,
                ear_destroyer_enabled: true,
                ear_destroyer_intensity: 100.0,
                max_distortion_enabled: true,
                max_distortion_intensity: 90.0,
                potato_mic_enabled: true,
                potato_mic_intensity: 70.0,
                ..Default::default()
            },
        ),
        (
            "Total Chaos",
            DestructionParams {
                power_boost: 95.0,
                word_clarity: 40.0,
                random_chaos_enabled: true,
                random_chaos_intensity: 95.0,
                static_chaos_enabled: true,
                static_chaos_intensity: 55.0,
                max_distortion_enabled: false,
                potato_mic_enabled: false,
                ear_destroyer_enabled: false,
                ..Default::default()
            },
        ),
    ]
}

pub struct DestructionDspChain {
    sample_rate: f32,
    rng: u32,
    clarity_hp: BiquadFilter,
    clarity_peak: BiquadFilter,
    cached_clarity: f32,
    speech_rms_sq: f32,
    speech_agc: f32,

    max_dist_hold: f32,
    max_dist_cnt: i32,

    potato_hp: BiquadFilter,
    potato_lp: BiquadFilter,
    potato_mid: BiquadFilter,
    potato_hold: f32,
    potato_cnt: i32,
    cached_potato: f32,

    uw_lp1: BiquadFilter,
    uw_lp2: BiquadFilter,
    uw_sub: BiquadFilter,
    uw_delay: [f32; 2048],
    uw_idx: usize,
    uw_lfo: f32,
    uw_bubble: f32,

    radio_bp1: BiquadFilter,
    radio_bp2: BiquadFilter,
    radio_carrier: f32,
    radio_lfo: f32,
    radio_dropout: f32,
    cached_radio: f32,

    robot_p1: f32,
    robot_p2: f32,
    robot_comb: [f32; 1024],
    robot_idx: usize,

    demon_pitch: PitchShifter,
    demon_sub: BiquadFilter,
    cached_demon: f32,
    demon_prev_sign: bool,
    demon_sub_sign: f32,

    stutter_buf: [f32; 8192],
    stutter_write: usize,
    stutter_read: usize,
    stutter_len: usize,
    stutter_rem: usize,

    ear_screech: BiquadFilter,
    cached_ear: f32,
    limiter_env: f32,

    chaos_counter: i32,
    chaos_weights: [f32; 8],
    pub chaos_summary: String,
}

impl Default for DestructionDspChain {
    fn default() -> Self {
        Self {
            sample_rate: 48000.0,
            rng: 0x9E37_79B9,
            clarity_hp: BiquadFilter::default(),
            clarity_peak: BiquadFilter::default(),
            cached_clarity: -1.0,
            speech_rms_sq: 0.0,
            speech_agc: 1.0,
            max_dist_hold: 0.0,
            max_dist_cnt: 0,
            potato_hp: BiquadFilter::default(),
            potato_lp: BiquadFilter::default(),
            potato_mid: BiquadFilter::default(),
            potato_hold: 0.0,
            potato_cnt: 0,
            cached_potato: -1.0,
            uw_lp1: BiquadFilter::default(),
            uw_lp2: BiquadFilter::default(),
            uw_sub: BiquadFilter::default(),
            uw_delay: [0.0; 2048],
            uw_idx: 0,
            uw_lfo: 0.0,
            uw_bubble: 0.0,
            radio_bp1: BiquadFilter::default(),
            radio_bp2: BiquadFilter::default(),
            radio_carrier: 0.0,
            radio_lfo: 0.0,
            radio_dropout: 1.0,
            cached_radio: -1.0,
            robot_p1: 0.0,
            robot_p2: 0.0,
            robot_comb: [0.0; 1024],
            robot_idx: 0,
            demon_pitch: PitchShifter::default(),
            demon_sub: BiquadFilter::default(),
            cached_demon: -1.0,
            demon_prev_sign: false,
            demon_sub_sign: 1.0,
            stutter_buf: [0.0; 8192],
            stutter_write: 0,
            stutter_read: 0,
            stutter_len: 0,
            stutter_rem: 0,
            ear_screech: BiquadFilter::default(),
            cached_ear: -1.0,
            limiter_env: 0.0,
            chaos_counter: 0,
            chaos_weights: [0.0; 8],
            chaos_summary: "OFF".to_string(),
        }
    }
}

impl DestructionDspChain {
    pub fn configure(&mut self, sr: u32) {
        self.sample_rate = sr.max(8000) as f32;
        self.reset();
    }

    pub fn reset(&mut self) {
        self.clarity_hp.reset();
        self.clarity_peak.reset();
        self.cached_clarity = -1.0;
        self.speech_rms_sq = 0.0;
        self.speech_agc = 1.0;
        self.max_dist_hold = 0.0;
        self.max_dist_cnt = 0;
        self.potato_hp.reset();
        self.potato_lp.reset();
        self.potato_mid.reset();
        self.potato_hold = 0.0;
        self.potato_cnt = 0;
        self.cached_potato = -1.0;
        self.uw_lp1.reset();
        self.uw_lp2.reset();
        self.uw_sub.reset();
        self.uw_delay.fill(0.0);
        self.uw_idx = 0;
        self.uw_lfo = 0.0;
        self.uw_bubble = 0.0;
        self.radio_bp1.reset();
        self.radio_bp2.reset();
        self.radio_carrier = 0.0;
        self.radio_lfo = 0.0;
        self.radio_dropout = 1.0;
        self.cached_radio = -1.0;
        self.robot_p1 = 0.0;
        self.robot_p2 = 0.0;
        self.robot_comb.fill(0.0);
        self.robot_idx = 0;
        self.demon_pitch.reset();
        self.demon_sub.reset();
        self.cached_demon = -1.0;
        self.demon_prev_sign = false;
        self.demon_sub_sign = 1.0;
        self.stutter_buf.fill(0.0);
        self.stutter_write = 0;
        self.stutter_read = 0;
        self.stutter_len = 0;
        self.stutter_rem = 0;
        self.ear_screech.reset();
        self.cached_ear = -1.0;
        self.limiter_env = 0.0;
        self.chaos_counter = 0;
        self.chaos_weights = [0.0; 8];
        self.chaos_summary = "OFF".to_string();
    }

    pub fn process(&mut self, samples: &mut [f32], p: &DestructionParams) -> (f32, f32) {
        let sr = self.sample_rate;
        let chaos_amt = (p.random_chaos_intensity / 100.0).clamp(0.0, 1.0);
        if p.random_chaos_enabled && chaos_amt > 0.01 {
            self.update_chaos(samples.len(), sr, chaos_amt);
        } else {
            self.chaos_weights = [0.0; 8];
            if self.chaos_summary != "OFF" {
                self.chaos_summary = "OFF".to_string();
            }
        }

        let eff = |en: bool, val: f32, idx: usize| -> f32 {
            let m = if en { (val / 100.0).clamp(0.0, 1.0) } else { 0.0 };
            let c = if p.random_chaos_enabled { self.chaos_weights[idx] } else { 0.0 };
            m.max(c)
        };

        let e_max = eff(p.max_distortion_enabled, p.max_distortion_intensity, 0);
        let e_potato = eff(p.potato_mic_enabled, p.potato_mic_intensity, 1);
        let e_under = eff(p.underwater_enabled, p.underwater_intensity, 2);
        let e_radio = eff(p.radio_hell_enabled, p.radio_hell_intensity, 3);
        let e_robot = eff(p.robot_nightmare_enabled, p.robot_nightmare_intensity, 4);
        let e_demon = eff(p.demon_mode_enabled, p.demon_mode_intensity, 5);
        let e_static = eff(p.static_chaos_enabled, p.static_chaos_intensity, 6);
        let e_ear = eff(p.ear_destroyer_enabled, p.ear_destroyer_intensity, 7);

        let power_mult = 1.0 + (p.power_boost / 100.0).clamp(0.0, 1.0) * 2.5;
        let clarity = (p.word_clarity / 100.0).clamp(0.0, 1.0);

        self.update_filters(sr, e_potato, e_radio, e_demon, e_ear, clarity);

        let rms_att = 1.0 - (-1.0 / (0.005 * sr)).exp();
        let rms_rel = 1.0 - (-1.0 / (0.110 * sr)).exp();
        let agc_att = 1.0 - (-1.0 / (0.018 * sr)).exp();
        let agc_rel = 1.0 - (-1.0 / (0.250 * sr)).exp();

        let ceiling = 10.0f32.powf(p.limiter_ceiling_db.clamp(-12.0, -0.2) / 20.0);
        let lim_rel = 1.0 - (-1.0 / (0.040 * sr)).exp();
        let mut max_lim_red = 1.0f32;
        let mut block_peak = 0.0f32;

        for (i, sample) in samples.iter_mut().enumerate() {
            let raw = *sample;
            let sq = raw * raw;
            self.speech_rms_sq += (sq - self.speech_rms_sq) * if sq > self.speech_rms_sq { rms_att } else { rms_rel };
            let rms = self.speech_rms_sq.max(0.0).sqrt();
            if rms > 0.002 {
                let desired = ((0.18 + (power_mult - 1.0) * 0.14) / rms).clamp(1.0, 14.0 * power_mult);
                self.speech_agc += (desired - self.speech_agc) * if desired < self.speech_agc { agc_att } else { agc_rel };
            } else {
                self.speech_agc += (1.0 - self.speech_agc) * (agc_rel * 0.25);
            }

            let speech_pre = self.clarity_peak.process(self.clarity_hp.process(raw)) * self.speech_agc;
            let mut x = raw * self.speech_agc * (1.0 - clarity * 0.4) + speech_pre * (clarity * 0.65);

            if e_demon > 0.01 {
                let pitched = self.demon_pitch.process(x, -(3.5 + e_demon * 7.5));
                let sign = pitched >= 0.0;
                if sign != self.demon_prev_sign {
                    self.demon_prev_sign = sign;
                    if sign {
                        self.demon_sub_sign = -self.demon_sub_sign;
                    }
                }
                let combined = self.demon_sub.process(pitched + self.demon_sub_sign * pitched.abs() * (0.35 * e_demon));
                x = x * (1.0 - e_demon * 0.85) + (combined * (2.5 + e_demon * 6.5 * power_mult)).tanh() * (0.95 + e_demon * 0.45);
            }

            if e_potato > 0.01 {
                let hold = 1 + (e_potato * 10.0) as i32;
                if self.potato_cnt <= 0 {
                    self.potato_hold = x;
                    self.potato_cnt = hold;
                }
                self.potato_cnt -= 1;
                let mut pp = self.potato_mid.process(self.potato_lp.process(self.potato_hp.process(self.potato_hold)));
                pp = quantize((pp * (2.2 + e_potato * 10.0 * power_mult)).tanh(), 8.5 - e_potato * 4.5);
                x = x * (1.0 - e_potato) + pp * e_potato;
            }

            if e_under > 0.01 {
                self.uw_lfo = (self.uw_lfo + (0.45 + e_under * 1.4) / sr).fract();
                self.uw_bubble = (self.uw_bubble + (3.8 + e_under * 5.5) / sr).fract();
                let lfo = (2.0 * PI * self.uw_lfo).sin();
                if (i & 31) == 0 {
                    let cutoff = (950.0 - e_under * 680.0 + lfo * (120.0 + e_under * 180.0)).clamp(170.0, 1600.0);
                    self.uw_lp1.set_low_pass(sr, cutoff, 1.3 + e_under * 1.8);
                    self.uw_lp2.set_low_pass(sr, cutoff * 1.15, 0.9);
                    self.uw_sub.set_low_shelf(sr, 135.0, 0.8, 3.0 + e_under * 7.0);
                }
                self.uw_delay[self.uw_idx] = x;
                let warbled = read_circ(&self.uw_delay, self.uw_idx, 60.0 + (0.5 + 0.5 * lfo) * (140.0 + e_under * 220.0));
                self.uw_idx = (self.uw_idx + 1) & 2047;
                let muffled = self.uw_sub.process(self.uw_lp2.process(self.uw_lp1.process(warbled)));
                let bmod = 1.0 - e_under * 0.32 * (0.5 + 0.5 * (2.0 * PI * self.uw_bubble).sin());
                x = x * (1.0 - e_under) + (muffled * bmod * 1.45) * e_under;
            }

            if e_robot > 0.01 {
                self.robot_p1 = (self.robot_p1 + (55.0 + e_robot * 115.0) / sr).fract();
                self.robot_p2 = (self.robot_p2 + (125.0 + e_robot * 220.0) / sr).fract();
                let ring = (2.0 * PI * self.robot_p1).sin() * 0.65 + (2.0 * PI * self.robot_p2).sin() * 0.35;
                let rm = x * ring * 2.1;
                let delay = ((sr * (0.0045 + (1.0 - e_robot) * 0.008)) as usize).clamp(32, 900);
                let comb_read = (self.robot_idx + 1024 - delay) & 1023;
                let comb_out = rm + self.robot_comb[comb_read] * (0.44 + e_robot * 0.42);
                self.robot_comb[self.robot_idx] = comb_out.clamp(-1.5, 1.5);
                self.robot_idx = (self.robot_idx + 1) & 1023;
                let met = (comb_out * (2.0 + e_robot * 5.0 * power_mult)).tanh();
                x = x * (1.0 - e_robot * 0.9) + met * (e_robot * 0.95);
            }

            if e_radio > 0.01 {
                self.radio_lfo = (self.radio_lfo + 0.35 / sr).fract();
                self.radio_carrier = (self.radio_carrier + (1850.0 + 500.0 * (2.0 * PI * self.radio_lfo).sin()) / sr).fract();
                if self.next_01() < 0.0005 * (0.2 + e_radio) {
                    self.radio_dropout = if self.next_01() < 0.5 { 0.14 } else { 1.0 };
                } else {
                    self.radio_dropout += (1.0 - self.radio_dropout) * 0.0015;
                }
                let crackle = if self.next_01() < 0.0045 * e_radio { self.next_signed() * (0.5 + e_radio * 0.8) } else { 0.0 };
                let hiss = self.next_signed() * (0.025 * e_radio);
                let whine = (2.0 * PI * self.radio_carrier).sin() * (0.035 * e_radio);
                let mut rad = self.radio_bp2.process(self.radio_bp1.process(x * (3.5 + e_radio * 11.0 * power_mult) + hiss + crackle));
                rad = (rad * (2.6 + e_radio * 5.5)).tanh() * self.radio_dropout + whine + crackle * 0.5;
                x = x * (1.0 - e_radio * 0.92) + rad * (e_radio * 0.95);
            }

            if e_static > 0.01 {
                self.stutter_buf[self.stutter_write] = x;
                if self.stutter_rem > 0 {
                    x = self.stutter_buf[self.stutter_read];
                    self.stutter_read = (self.stutter_read + 1) & 8191;
                    self.stutter_rem -= 1;
                    if self.stutter_rem > 0 && self.stutter_len > 0 && (self.stutter_rem % self.stutter_len) == 0 {
                        self.stutter_read = (self.stutter_write + 8192 - self.stutter_len) & 8191;
                    }
                } else if self.next_01() < 0.0004 * e_static {
                    self.stutter_len = ((sr * (0.015 + self.next_01() * 0.04)) as usize).clamp(128, 3000);
                    self.stutter_rem = self.stutter_len * (2 + (self.next_01() * 3.0) as usize);
                    self.stutter_read = (self.stutter_write + 8192 - self.stutter_len) & 8191;
                }
                self.stutter_write = (self.stutter_write + 1) & 8191;
                let mut snoise = self.next_signed() * (0.05 + e_static * 0.25);
                if self.next_01() < 0.0025 * e_static { snoise *= 2.8; }
                if self.next_01() < 0.015 * e_static { x *= 0.06; }
                x += snoise;
            }

            if e_max > 0.01 {
                let hold = 1 + (e_max * 4.0) as i32;
                if self.max_dist_cnt <= 0 {
                    self.max_dist_hold = x;
                    self.max_dist_cnt = hold;
                }
                self.max_dist_cnt -= 1;
                let driven = self.max_dist_hold * (2.0 + e_max * 50.0 * power_mult);
                let mut shaped = (driven + 0.45 * driven * driven * e_max).tanh();
                if driven.abs() > 1.0 {
                    shaped = shaped * 0.6 + (driven.clamp(-10.0, 10.0) * 1.5).sin() * 0.4;
                }
                let crushed = quantize(shaped, 9.5 - e_max * 7.2);
                x = x * (1.0 - e_max) + crushed * e_max;
            }

            if e_ear > 0.01 {
                let d = self.ear_screech.process(x) * ((16.0 + e_ear * 150.0) * power_mult);
                let mut folded = (d.clamp(-16.0, 16.0) * 1.05).sin() * 0.35 + d.clamp(-1.0, 1.0) * 0.65;
                folded = quantize(folded, 5.5 - e_ear * 3.3);
                folded = (folded * (2.2 + power_mult * 0.8)).tanh();
                x = x * (1.0 - e_ear) + folded * e_ear;
            }

            if clarity > 0.02 {
                let clear_edge = (speech_pre * (2.5 + power_mult * 1.5)).clamp(-0.95, 0.95);
                x = x * (1.0 - clarity * 0.15) + clear_edge * (clarity * 0.42);
            }

            x *= 1.0 + (power_mult - 1.0) * 0.45;

            let ax = x.abs();
            if ax > self.limiter_env {
                self.limiter_env = ax;
            } else {
                self.limiter_env += (ax - self.limiter_env) * lim_rel;
            }
            let lim_gain = if self.limiter_env > ceiling { ceiling / self.limiter_env } else { 1.0 };
            if lim_gain < max_lim_red {
                max_lim_red = lim_gain;
            }
            let out = (x * lim_gain).clamp(-ceiling, ceiling);
            *sample = out;
            if out.abs() > block_peak {
                block_peak = out.abs();
            }
        }

        let gr_db = if max_lim_red < 0.999 { 20.0 * max_lim_red.log10() } else { 0.0 };
        (block_peak, gr_db)
    }

    fn update_chaos(&mut self, len: usize, sr: f32, chaos_amt: f32) {
        self.chaos_counter -= len as i32;
        if self.chaos_counter > 0 {
            return;
        }
        let sec = 2.1 - chaos_amt * 1.65;
        self.chaos_counter = (sr * sec * (0.65 + self.next_01() * 0.7)).max(4000.0) as i32;
        self.chaos_weights = [0.0; 8];
        let picks = 2 + (self.next_01() * (2.0 + chaos_amt * 3.0)) as usize;
        const NAMES: [&str; 8] = ["DIST", "POTATO", "WATER", "RADIO", "ROBOT", "DEMON", "STATIC", "EAR"];
        let mut s = String::new();
        for _ in 0..picks {
            let idx = (self.next_01() * 8.0) as usize & 7;
            let w = (0.45 + self.next_01() * 0.55) * chaos_amt;
            if w > self.chaos_weights[idx] {
                self.chaos_weights[idx] = w;
                if !s.is_empty() {
                    s.push_str(" + ");
                }
                s.push_str(NAMES[idx]);
            }
        }
        self.chaos_summary = if s.is_empty() { "CHAOS".to_string() } else { s };
    }

    fn update_filters(&mut self, sr: f32, e_pot: f32, e_rad: f32, e_dem: f32, e_ear: f32, clarity: f32) {
        if (clarity - self.cached_clarity).abs() > 0.01 {
            self.cached_clarity = clarity;
            self.clarity_hp.set_high_pass(sr, 110.0 + clarity * 70.0, 0.707);
            self.clarity_peak.set_peaking_eq(sr, 2600.0, 1.0, 2.0 + clarity * 9.0);
        }
        if (e_pot - self.cached_potato).abs() > 0.01 {
            self.cached_potato = e_pot;
            self.potato_hp.set_high_pass(sr, 280.0 + e_pot * 380.0, 0.9);
            self.potato_lp.set_low_pass(sr, 3400.0 - e_pot * 1700.0, 0.9);
            self.potato_mid.set_peaking_eq(sr, 1250.0, 2.6, 4.0 + e_pot * 11.0);
        }
        if (e_rad - self.cached_radio).abs() > 0.01 {
            self.cached_radio = e_rad;
            self.radio_bp1.set_band_pass(sr, 950.0, 1.8 + e_rad * 2.2);
            self.radio_bp2.set_peaking_eq(sr, 1650.0, 2.2, 5.0 + e_rad * 7.0);
        }
        if (e_dem - self.cached_demon).abs() > 0.01 {
            self.cached_demon = e_dem;
            self.demon_sub.set_low_shelf(sr, 115.0, 0.85, 4.0 + e_dem * 10.0);
        }
        if (e_ear - self.cached_ear).abs() > 0.01 {
            self.cached_ear = e_ear;
            self.ear_screech.set_peaking_eq(sr, 3400.0, 1.4, 4.0 + e_ear * 11.0);
        }
    }

    #[inline]
    fn next_01(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x & 0x00FF_FFFF) as f32 / 16_777_216.0
    }

    #[inline]
    fn next_signed(&mut self) -> f32 {
        self.next_01() * 2.0 - 1.0
    }
}

#[inline]
fn quantize(s: f32, bits: f32) -> f32 {
    let levels = 2.0f32.powf(bits.clamp(2.0, 16.0) - 1.0);
    (s.clamp(-1.0, 1.0) * levels).round() / levels
}

#[inline]
fn read_circ(buf: &[f32; 2048], write_idx: usize, delay: f32) -> f32 {
    let mut pos = write_idx as f32 - delay;
    while pos < 0.0 {
        pos += 2048.0;
    }
    let i0 = (pos as usize) & 2047;
    let i1 = (i0 + 1) & 2047;
    let frac = pos - (pos as usize as f32);
    buf[i0] + (buf[i1] - buf[i0]) * frac
}
