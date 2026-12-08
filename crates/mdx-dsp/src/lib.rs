pub mod biquad;
pub mod destruction;
pub mod fft;
pub mod nuclear;
pub mod pitch;
pub mod soundboard;
pub mod vocal_obliterator;

use serde::{Deserialize, Serialize};
use destruction::{DestructionDspChain, DestructionParams};
use fft::{BAND_COUNT, FastFft};
use nuclear::{NuclearDspChain, NuclearParams};
use soundboard::SoundboardMixer;
use vocal_obliterator::{VocalObliteratorDspChain, VocalObliteratorParams};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MicMode {
    Bypass,
    Destruction,
    VocalObliterator,
    Nuclear,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DspConfig {
    pub mode: MicMode,
    pub muted: bool,
    pub destruction: DestructionParams,
    pub vocal: VocalObliteratorParams,
    pub nuclear: NuclearParams,
}

impl Default for DspConfig {
    fn default() -> Self {
        Self {
            mode: MicMode::Destruction,
            muted: false,
            destruction: DestructionParams::default(),
            vocal: VocalObliteratorParams::default(),
            nuclear: NuclearParams::default(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct TelemetrySnapshot {
    pub input_peak: f32,
    pub output_peak: f32,
    pub gain_reduction_db: f32,
    pub voice_detected: bool,
    pub auto_gain_db: f32,
    pub chaos_summary: String,
    pub bands: [f32; BAND_COUNT],
    pub waveform: [f32; 160],
}

impl Default for TelemetrySnapshot {
    fn default() -> Self {
        Self {
            input_peak: 0.0,
            output_peak: 0.0,
            gain_reduction_db: 0.0,
            voice_detected: false,
            auto_gain_db: 0.0,
            chaos_summary: "OFF".to_string(),
            bands: [0.0; BAND_COUNT],
            waveform: [0.0; 160],
        }
    }
}

pub struct AudioDspEngine {
    pub config: DspConfig,
    pub soundboard: SoundboardMixer,
    sample_rate: u32,
    prev_mode: MicMode,
    destruction: DestructionDspChain,
    vocal: VocalObliteratorDspChain,
    nuclear: NuclearDspChain,
    fft: FastFft,
    vis_ring: [f32; 512],
    vis_idx: usize,
    input_peak: f32,
    output_peak: f32,
    last_gr_db: f32,
    sb_scratch: Vec<f32>,
}

impl Default for AudioDspEngine {
    fn default() -> Self {
        Self {
            config: DspConfig::default(),
            soundboard: SoundboardMixer::default(),
            sample_rate: 48000,
            prev_mode: MicMode::Destruction,
            destruction: DestructionDspChain::default(),
            vocal: VocalObliteratorDspChain::default(),
            nuclear: NuclearDspChain::default(),
            fft: FastFft::default(),
            vis_ring: [0.0; 512],
            vis_idx: 0,
            input_peak: 0.0,
            output_peak: 0.0,
            last_gr_db: 0.0,
            sb_scratch: vec![0.0; 2048],
        }
    }
}

impl AudioDspEngine {
    pub fn configure(&mut self, sample_rate: u32) {
        self.sample_rate = sample_rate.max(8000);
        self.destruction.configure(self.sample_rate);
        self.vocal.configure(self.sample_rate);
        self.nuclear.configure(self.sample_rate);
        self.vis_ring.fill(0.0);
        self.vis_idx = 0;
        self.input_peak = 0.0;
        self.output_peak = 0.0;
        self.last_gr_db = 0.0;
    }

    pub fn process_in_place(&mut self, mic_mono: &mut [f32]) {
        if self.config.mode != self.prev_mode {
            self.prev_mode = self.config.mode;
            self.destruction.reset();
            self.vocal.reset();
            self.nuclear.reset();
            self.last_gr_db = 0.0;
        }

        let mut raw_peak = 0.0f32;
        for &s in mic_mono.iter() {
            let a = s.abs();
            if a > raw_peak {
                raw_peak = a;
            }
        }
        if raw_peak > self.input_peak {
            self.input_peak = raw_peak;
        }

        let mut out_peak = 0.0f32;
        if self.config.muted {
            mic_mono.fill(0.0);
            self.last_gr_db = 0.0;
        } else {
            match self.config.mode {
                MicMode::Bypass => {
                    for s in mic_mono.iter_mut() {
                        *s = s.clamp(-0.99, 0.99);
                    }
                    out_peak = raw_peak;
                    self.last_gr_db = 0.0;
                }
                MicMode::Destruction => {
                    let (pk, gr) = self.destruction.process(mic_mono, &self.config.destruction);
                    out_peak = pk;
                    self.last_gr_db = gr;
                }
                MicMode::VocalObliterator => {
                    let (pk, gr) = self.vocal.process(mic_mono, &self.config.vocal);
                    out_peak = pk;
                    self.last_gr_db = gr;
                }
                MicMode::Nuclear => {
                    let (pk, gr) = self.nuclear.process(mic_mono, &self.config.nuclear);
                    out_peak = pk;
                    self.last_gr_db = gr;
                }
            }
        }

        // Mix soundboard clips directly into output stream
        if self.sb_scratch.len() < mic_mono.len() {
            self.sb_scratch.resize(mic_mono.len(), 0.0);
        }
        let sb_slice = &mut self.sb_scratch[..mic_mono.len()];
        sb_slice.fill(0.0);
        self.soundboard.mix_mono(sb_slice);

        for (m, &sb) in mic_mono.iter_mut().zip(sb_slice.iter()) {
            let mixed = (*m + sb).clamp(-0.99, 0.99);
            *m = mixed;
            let a = mixed.abs();
            if a > out_peak {
                out_peak = a;
            }
        }

        if out_peak > self.output_peak {
            self.output_peak = out_peak;
        }

        for &s in mic_mono.iter() {
            self.vis_ring[self.vis_idx] = s;
            self.vis_idx = (self.vis_idx + 1) & 511;
        }
    }

    pub fn take_telemetry(&mut self) -> TelemetrySnapshot {
        let mut snap = TelemetrySnapshot {
            input_peak: self.input_peak,
            output_peak: self.output_peak,
            gain_reduction_db: self.last_gr_db,
            voice_detected: self.nuclear.voice_detected,
            auto_gain_db: self.nuclear.auto_gain_db,
            chaos_summary: self.destruction.chaos_summary.clone(),
            ..Default::default()
        };
        self.input_peak = 0.0;
        self.output_peak = 0.0;

        let mut linear = [0.0f32; 512];
        for i in 0..512 {
            linear[i] = self.vis_ring[(self.vis_idx + i) & 511];
        }
        self.fft.compute_bands(&linear, &mut snap.bands, self.sample_rate);
        let step = 512 / 160;
        for i in 0..160 {
            snap.waveform[i] = linear[(i * step).min(511)];
        }
        snap
    }
}
