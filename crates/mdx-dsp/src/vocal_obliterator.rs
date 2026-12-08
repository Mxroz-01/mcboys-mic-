use serde::{Deserialize, Serialize};
use crate::biquad::BiquadFilter;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VocalObliteratorParams {
    pub destructive_power: f32,
    pub word_clarity: f32,
    pub crunch_grit: f32,
    pub speech_boost: f32,
    pub sub_punch_db: f32,
    pub limiter_ceiling_db: f32,
}

impl Default for VocalObliteratorParams {
    fn default() -> Self {
        Self {
            destructive_power: 85.0,
            word_clarity: 90.0,
            crunch_grit: 70.0,
            speech_boost: 90.0,
            sub_punch_db: 3.0,
            limiter_ceiling_db: -0.4,
        }
    }
}

pub fn vocal_presets() -> Vec<(&'static str, VocalObliteratorParams)> {
    vec![
        (
            "COD LOBBY SCREAMER",
            VocalObliteratorParams {
                destructive_power: 85.0,
                word_clarity: 90.0,
                crunch_grit: 70.0,
                speech_boost: 90.0,
                sub_punch_db: 3.0,
                limiter_ceiling_db: -0.4,
            },
        ),
        (
            "CLEAR OBLITERATION",
            VocalObliteratorParams {
                destructive_power: 100.0,
                word_clarity: 95.0,
                crunch_grit: 85.0,
                speech_boost: 95.0,
                sub_punch_db: 4.0,
                limiter_ceiling_db: -0.3,
            },
        ),
        (
            "TRUCKER MEGA-CRUNCH",
            VocalObliteratorParams {
                destructive_power: 75.0,
                word_clarity: 85.0,
                crunch_grit: 95.0,
                speech_boost: 80.0,
                sub_punch_db: 2.0,
                limiter_ceiling_db: -0.6,
            },
        ),
        (
            "BASS-CLIPPED VOICE",
            VocalObliteratorParams {
                destructive_power: 90.0,
                word_clarity: 80.0,
                crunch_grit: 55.0,
                speech_boost: 88.0,
                sub_punch_db: 10.0,
                limiter_ceiling_db: -0.5,
            },
        ),
        (
            "RADIO OVERLORD",
            VocalObliteratorParams {
                destructive_power: 80.0,
                word_clarity: 100.0,
                crunch_grit: 75.0,
                speech_boost: 92.0,
                sub_punch_db: -4.0,
                limiter_ceiling_db: -0.5,
            },
        ),
    ]
}

pub struct VocalObliteratorDspChain {
    sample_rate: f32,
    hp: BiquadFilter,
    pre_formant: BiquadFilter,
    pre_air: BiquadFilter,
    sub_punch: BiquadFilter,
    post_presence: BiquadFilter,
    cached_clarity: f32,
    cached_sub: f32,
    rms_sq: f32,
    agc_gain: f32,
    limiter_env: f32,
}

impl Default for VocalObliteratorDspChain {
    fn default() -> Self {
        Self {
            sample_rate: 48000.0,
            hp: BiquadFilter::default(),
            pre_formant: BiquadFilter::default(),
            pre_air: BiquadFilter::default(),
            sub_punch: BiquadFilter::default(),
            post_presence: BiquadFilter::default(),
            cached_clarity: -1.0,
            cached_sub: f32::NAN,
            rms_sq: 0.0,
            agc_gain: 1.0,
            limiter_env: 0.0,
        }
    }
}

impl VocalObliteratorDspChain {
    pub fn configure(&mut self, sr: u32) {
        self.sample_rate = sr.max(8000) as f32;
        self.reset();
    }

    pub fn reset(&mut self) {
        self.hp.reset();
        self.pre_formant.reset();
        self.pre_air.reset();
        self.sub_punch.reset();
        self.post_presence.reset();
        self.cached_clarity = -1.0;
        self.cached_sub = f32::NAN;
        self.rms_sq = 0.0;
        self.agc_gain = 1.0;
        self.limiter_env = 0.0;
    }

    pub fn process(&mut self, samples: &mut [f32], p: &VocalObliteratorParams) -> (f32, f32) {
        let sr = self.sample_rate;
        let power = (p.destructive_power / 100.0).clamp(0.0, 1.0);
        let clarity = (p.word_clarity / 100.0).clamp(0.0, 1.0);
        let crunch = (p.crunch_grit / 100.0).clamp(0.0, 1.0);
        let boost = (p.speech_boost / 100.0).clamp(0.0, 1.0);

        if (clarity - self.cached_clarity).abs() > 0.01 {
            self.cached_clarity = clarity;
            self.hp.set_high_pass(sr, 120.0 + clarity * 65.0, 0.707);
            self.pre_formant.set_peaking_eq(sr, 2500.0, 1.1, 3.0 + clarity * 10.0);
            self.pre_air.set_high_shelf(sr, 4500.0, 0.9, 2.0 + clarity * 7.0);
            self.post_presence.set_peaking_eq(sr, 2900.0, 1.0, 2.0 + clarity * 5.0);
        }
        let sub_db = p.sub_punch_db.clamp(-12.0, 12.0);
        if sub_db != self.cached_sub {
            self.cached_sub = sub_db;
            self.sub_punch.set_low_shelf(sr, 130.0, 0.85, sub_db);
        }

        let rms_att = 1.0 - (-1.0 / (0.004 * sr)).exp();
        let rms_rel = 1.0 - (-1.0 / (0.095 * sr)).exp();
        let agc_att = 1.0 - (-1.0 / (0.015 * sr)).exp();
        let agc_rel = 1.0 - (-1.0 / (0.220 * sr)).exp();

        let target_rms = 0.22 + boost * 0.45;
        let max_agc = 2.0 + boost * 36.0;
        let drive = 2.5 + power * 85.0;
        let ceiling = 10.0f32.powf(p.limiter_ceiling_db.clamp(-12.0, -0.2) / 20.0);
        let lim_rel = 1.0 - (-1.0 / (0.045 * sr)).exp();

        let mut max_lim_red = 1.0f32;
        let mut block_peak = 0.0f32;

        for s in samples.iter_mut() {
            let clean = self.hp.process(*s);
            let pre = self.pre_air.process(self.pre_formant.process(clean));

            let sq = clean * clean;
            self.rms_sq += (sq - self.rms_sq) * if sq > self.rms_sq { rms_att } else { rms_rel };
            let rms = self.rms_sq.max(0.0).sqrt();

            if rms > 0.0022 {
                let desired = (target_rms / rms).clamp(1.0, max_agc);
                self.agc_gain += (desired - self.agc_gain) * if desired < self.agc_gain { agc_att } else { agc_rel };
            } else {
                self.agc_gain += (1.0 - self.agc_gain) * (agc_rel * 0.25);
            }

            let leveled = self.sub_punch.process(pre * self.agc_gain);
            let driven = leveled * drive;
            let hard_edge = driven.clamp(-1.0, 1.0);
            let warm_edge = (driven * 0.7 + 0.22 * driven * driven * power).tanh();
            let mut dist = hard_edge * (0.45 + clarity * 0.25) + warm_edge * (0.55 - clarity * 0.25);

            if crunch > 0.01 {
                let levels = 2.0f32.powf((10.0 - crunch * 5.2) - 1.0);
                let crushed = (dist * levels).round() / levels;
                dist = dist * (1.0 - crunch * 0.65) + crushed * (crunch * 0.65);
            }

            let clear_vocal = (leveled * 3.5).tanh();
            let blended = dist * (1.0 - clarity * 0.28) + self.post_presence.process(clear_vocal) * (clarity * 0.55);

            let ab = blended.abs();
            if ab > self.limiter_env {
                self.limiter_env = ab;
            } else {
                self.limiter_env += (ab - self.limiter_env) * lim_rel;
            }
            let lim_gain = if self.limiter_env > ceiling { ceiling / self.limiter_env } else { 1.0 };
            if lim_gain < max_lim_red {
                max_lim_red = lim_gain;
            }
            let out = (blended * lim_gain).clamp(-ceiling, ceiling);
            *s = out;
            if out.abs() > block_peak {
                block_peak = out.abs();
            }
        }

        let gr_db = if max_lim_red < 0.999 { 20.0 * max_lim_red.log10() } else { 0.0 };
        (block_peak, gr_db)
    }
}
