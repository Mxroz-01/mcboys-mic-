use std::fs::File;
use std::path::Path;
use serde::{Deserialize, Serialize};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SoundClipEntry {
    pub id: String,
    pub name: String,
    pub path: String,
    pub volume: f32,
}

struct PlayingClip {
    id: String,
    mono_samples: Vec<f32>,
    pos: f64,
    step: f64,
    volume: f32,
}

pub struct SoundboardMixer {
    active: Vec<PlayingClip>,
    pub master_volume: f32,
}

impl Default for SoundboardMixer {
    fn default() -> Self {
        Self {
            active: Vec::new(),
            master_volume: 1.0,
        }
    }
}

impl SoundboardMixer {
    pub fn is_playing(&self, id: &str) -> bool {
        self.active.iter().any(|c| c.id == id)
    }

    pub fn stop_clip(&mut self, id: &str) {
        self.active.retain(|c| c.id != id);
    }

    pub fn stop_all(&mut self) {
        self.active.clear();
    }

    pub fn update_clip_volume(&mut self, id: &str, vol: f32) {
        for c in &mut self.active {
            if c.id == id {
                c.volume = vol.clamp(0.0, 1.2);
            }
        }
    }

    pub fn play_decoded(&mut self, id: String, mono: Vec<f32>, clip_sr: u32, out_sr: u32, volume: f32) {
        self.stop_clip(&id);
        if mono.is_empty() {
            return;
        }
        let step = clip_sr.max(8000) as f64 / out_sr.max(8000) as f64;
        self.active.push(PlayingClip {
            id,
            mono_samples: mono,
            pos: 0.0,
            step,
            volume: volume.clamp(0.0, 1.2),
        });
    }

    pub fn mix_mono(&mut self, dest: &mut [f32]) -> usize {
        if self.active.is_empty() {
            return 0;
        }
        let master = self.master_volume.clamp(0.0, 1.2);
        let mut i = self.active.len();
        while i > 0 {
            i -= 1;
            let clip = &mut self.active[i];
            let gain = clip.volume * master;
            let len = clip.mono_samples.len();
            let mut finished = false;
            for out in dest.iter_mut() {
                let idx = clip.pos as usize;
                if idx >= len {
                    finished = true;
                    break;
                }
                let frac = (clip.pos - idx as f64) as f32;
                let s0 = clip.mono_samples[idx];
                let s1 = if idx + 1 < len { clip.mono_samples[idx + 1] } else { s0 };
                *out += (s0 + (s1 - s0) * frac) * gain;
                clip.pos += clip.step;
            }
            if finished || (clip.pos as usize) >= len {
                self.active.remove(i);
            }
        }
        self.active.len()
    }
}

pub fn decode_audio_to_mono(path: &Path) -> Result<(Vec<f32>, u32), String> {
    let file = File::open(path).map_err(|e| format!("Open failed: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| format!("Unsupported format: {e}"))?;

    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| "No audio track found".to_string())?;
    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(48000);
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Decoder init failed: {e}"))?;

    let mut mono = Vec::new();
    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != track_id {
            continue;
        }
        if let Ok(decoded) = decoder.decode(&packet) {
            let spec = *decoded.spec();
            let ch = spec.channels.count().max(1);
            let mut sb = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
            sb.copy_interleaved_ref(decoded);
            let samples = sb.samples();
            for frame in samples.chunks_exact(ch) {
                let sum: f32 = frame.iter().copied().sum();
                mono.push(sum / ch as f32);
            }
        }
    }

    if mono.is_empty() {
        Err("File contained no decodable audio frames".to_string())
    } else {
        Ok((mono, sample_rate))
    }
}
